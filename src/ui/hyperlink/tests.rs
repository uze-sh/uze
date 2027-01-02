use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use ratatui::Terminal;
use ratatui::backend::{Backend, CrosstermBackend, TestBackend};
use ratatui::text::Line;
use ratatui::widgets::{Clear, Paragraph, Widget};

use super::*;
use crate::ui::settle_frame;
use crate::ui::widget::{Surface, scrim};

fn address(text: &str) -> WebAddress {
    let host = text
        .strip_prefix("https://")
        .and_then(|rest| rest.split('/').next())
        .unwrap();
    WebAddress::read(text, &BTreeSet::from([host.to_owned()])).expect(text)
}

/// Draws `text` at `(x, y)` as a link to `to`, known by `known_by`.
fn link(buffer: &mut Buffer, (x, y): (u16, u16), text: &str, known_by: &str, to: &str) {
    buffer.set_string(x, y, text, Style::default());
    let area = Rect::new(x, y, u16::try_from(text.width()).unwrap(), 1);
    stamp(buffer, &[area], known_by, &address(to));
}

fn screen(width: u16, height: u16) -> Buffer {
    Buffer::empty(Rect::new(0, 0, width, height))
}

/// The bytes the terminal is sent to go from `before` to `after`.
fn written(before: &Buffer, after: &Buffer) -> Vec<u8> {
    let mut bytes = Vec::new();
    CrosstermBackend::new(&mut bytes)
        .draw(before.diff(after).into_iter())
        .unwrap();
    bytes
}

/// What a terminal shows: each cell's glyph, and the identifier and address
/// of the link it is part of.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Shown {
    glyph: String,
    link: Option<(String, String)>,
}

/// A terminal that knows cursor moves, colours, text and OSC 8, and fails on
/// anything else.
struct Reader {
    width: usize,
    cells: Vec<Shown>,
}

impl Reader {
    fn new(width: u16, height: u16) -> Self {
        let blank = Shown {
            glyph: " ".to_owned(),
            link: None,
        };
        Self {
            width: usize::from(width),
            cells: vec![blank; usize::from(width) * usize::from(height)],
        }
    }

    fn read(&mut self, bytes: &[u8]) {
        let mut rest = std::str::from_utf8(bytes).expect("a frame is text");
        let mut at = 0;
        let mut link: Option<(String, String)> = None;
        while let Some(next) = rest.chars().next() {
            if let Some(body) = rest.strip_prefix("\u{1b}]8;") {
                let (held, after) = body.split_once("\u{1b}\\").expect("the sequence ends");
                let (id, address) = held.split_once(';').expect("two parts");
                link = (!address.is_empty()).then(|| {
                    let id = id.strip_prefix("id=").expect("an identifier");
                    (id.to_owned(), address.to_owned())
                });
                rest = after;
            } else if let Some(body) = rest.strip_prefix("\u{1b}[") {
                let end = body
                    .find(|ch: char| ch.is_ascii_alphabetic())
                    .expect("a final byte");
                match &body[end..=end] {
                    "H" => {
                        assert_eq!(link, None, "the cursor moved inside a link");
                        let (row, column) = body[..end].split_once(';').expect("a place");
                        let (row, column): (usize, usize) =
                            (row.parse().unwrap(), column.parse().unwrap());
                        at = (row - 1) * self.width + column - 1;
                    }
                    "m" => {}
                    other => panic!("CSI {other}"),
                }
                rest = &body[end + 1..];
            } else {
                assert!(!next.is_control(), "{next:?} in {rest:?}");
                assert_ne!(next, STAMP, "a stamp is left in the frame");
                rest = &rest[next.len_utf8()..];
                let width = unicode_width::UnicodeWidthChar::width(next).unwrap();
                if width == 0 {
                    self.cells[at - 1].glyph.push(next);
                    continue;
                }
                self.put(at, width, next, link.clone());
                at += width;
            }
        }
        assert_eq!(link, None, "a link is left open");
    }

    /// A glyph over half of a wide one leaves the other half blank.
    fn put(&mut self, at: usize, width: usize, glyph: char, link: Option<(String, String)>) {
        let blank = Shown {
            glyph: " ".to_owned(),
            link: None,
        };
        if self.cells[at].glyph.is_empty() {
            self.cells[at - 1] = blank.clone();
        }
        if let Some(after) = self.cells.get_mut(at + width)
            && after.glyph.is_empty()
        {
            *after = blank;
        }
        for half in 0..width {
            self.cells[at + half] = Shown {
                glyph: if half == 0 {
                    glyph.to_string()
                } else {
                    String::new()
                },
                link: link.clone(),
            };
        }
    }

    /// The text of a row, each run of a link's cells as `[text](address)`.
    fn row(&self, y: usize) -> String {
        let mut said = String::new();
        let mut open: Option<&(String, String)> = None;
        for cell in &self.cells[y * self.width..(y + 1) * self.width] {
            if open != cell.link.as_ref() {
                if let Some((_, address)) = open {
                    said.push_str(&format!("]({address})"));
                }
                if cell.link.is_some() {
                    said.push('[');
                }
                open = cell.link.as_ref();
            }
            said.push_str(&cell.glyph);
        }
        if let Some((_, address)) = open {
            said.push_str(&format!("]({address})"));
        }
        said.trim_end().to_owned()
    }

    fn ids(&self) -> BTreeSet<String> {
        self.cells
            .iter()
            .filter_map(|cell| cell.link.as_ref().map(|(id, _)| id.clone()))
            .collect()
    }
}

/// A frame as a terminal that was blank shows it.
fn shown(frame: &Buffer) -> Reader {
    let mut reader = Reader::new(frame.area.width, frame.area.height);
    reader.read(&written(
        &screen(frame.area.width, frame.area.height),
        frame,
    ));
    reader
}

/// The links a settled `frame` writes, in the order a terminal reads them:
/// the text of each and where it goes.
pub(crate) fn links_of(frame: &Buffer) -> Vec<(String, String)> {
    let mut told: Vec<(String, String)> = Vec::new();
    let mut before = None;
    for cell in &frame.content {
        let link = cell.symbol().strip_prefix("\u{1b}]8;").map(|link| {
            let (opening, rest) = link.split_once("\u{1b}\\").expect("it ends");
            let (glyph, _) = rest.split_once('\u{1b}').expect("it closes");
            (opening.to_owned(), glyph.to_owned())
        });
        if let Some((opening, glyph)) = &link {
            if before.as_ref() == Some(opening) {
                told.last_mut().expect("one is open").0.push_str(glyph);
            } else {
                let (_, address) = opening.split_once(';').expect("two parts");
                told.push((glyph.clone(), address.to_owned()));
            }
        }
        before = link.map(|(opening, _)| opening);
    }
    told
}

/// A small generator, so a failure names the seed it came from.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % bound
    }

    fn text(&mut self, from: &[char], most: usize) -> String {
        (0..self.below(most))
            .map(|_| from[self.below(from.len())])
            .collect()
    }
}

#[test]
fn a_sequence_holds_the_address_and_nothing_else() {
    let drawn: Vec<char> = "ab 日é;\u{1b}\u{7}\u{9d}\u{9c}\u{202e}\u{301}]8\\"
        .chars()
        .collect();
    let written_in: Vec<char> = "aZ09/?&=%#'$,;é \\\"\u{1b}\u{7}\u{9c}".chars().collect();
    let site = BTreeSet::from(["gitlab.com".to_owned()]);
    let mut links = 0;
    for seed in 0..2_000 {
        let mut seeded = Seeded(seed);
        let asked = format!("https://gitlab.com/{}", seeded.text(&written_in, 12));
        let Ok(to) = WebAddress::read(&asked, &site) else {
            continue;
        };
        let mut frame = screen(24, 1);
        let text = seeded.text(&drawn, 12);
        frame.set_string(0, 0, &text, Style::default());
        let area = Rect::new(0, 0, 12, 1);
        stamp(&mut frame, &[area], (seed, &text), &to);
        settle_frame(&mut frame);
        let bytes = written(&screen(24, 1), &frame);
        let sent = std::str::from_utf8(&bytes).unwrap();
        for (at, _) in sent.match_indices("\u{1b}]8;") {
            let (held, _) = sent[at + 4..].split_once("\u{1b}\\").expect("it ends");
            let (parameters, address) = held.split_once(';').unwrap();
            if address.is_empty() {
                assert_eq!(parameters, "", "seed {seed}");
                continue;
            }
            links += 1;
            let id = parameters.strip_prefix("id=").unwrap();
            assert_eq!(id.len(), 16, "seed {seed}");
            assert!(id.bytes().all(|byte| byte.is_ascii_hexdigit()), "{id}");
            assert_eq!(address, to.as_str(), "seed {seed}");
            assert!(
                address
                    .bytes()
                    .all(|byte| byte.is_ascii_graphic() && byte != b';'),
                "seed {seed}: {address:?}"
            );
        }
        shown(&frame);
    }
    assert!(links > 1_000, "{links}");
}

#[test]
fn a_partial_update_leaves_no_link_open() {
    const A: &str = "https://gitlab.com/a";
    const B: &str = "https://gitlab.com/b";
    let frame = |text: &str, to: Option<&str>| {
        let mut buffer = screen(16, 2);
        buffer.set_string(0, 0, "see", Style::default());
        match to {
            Some(to) => link(&mut buffer, (4, 0), text, "one", to),
            None => buffer.set_string(4, 0, text, Style::default()),
        }
        settle_frame(&mut buffer);
        buffer
    };
    for (before, after, said, kept) in [
        (
            frame("issue 1", Some(A)),
            frame("issue 2", Some(A)),
            format!("see [issue 2]({A})"),
            true,
        ),
        (
            frame("issue 1", Some(A)),
            frame("issue 1", Some(B)),
            format!("see [issue 1]({B})"),
            false,
        ),
        (
            frame("issue 1", Some(A)),
            frame("issue 1", None),
            "see issue 1".to_owned(),
            false,
        ),
        (
            frame("日本 x", Some(A)),
            frame("ab本 x", Some(A)),
            format!("see [ab本 x]({A})"),
            true,
        ),
        (
            frame("日本", Some(A)),
            frame("a", Some(A)),
            format!("see [a]({A})"),
            true,
        ),
    ] {
        let mut reader = shown(&before);
        let ids = reader.ids();
        assert_eq!(ids.len(), 1);
        reader.read(&written(&before, &after));
        assert_eq!(reader.row(0), said);
        assert_eq!(reader.ids() == ids, kept, "{said}");
    }
}

#[test]
fn two_links_to_one_address_are_two() {
    const A: &str = "https://gitlab.com/a";
    let mut frame = screen(16, 1);
    link(&mut frame, (0, 0), "one", "row 1", A);
    link(&mut frame, (3, 0), "two", "row 2", A);
    settle_frame(&mut frame);
    assert_eq!(shown(&frame).ids().len(), 2);
}

#[test]
fn what_covers_a_link_takes_it_away() {
    const TEXT: &str = "a link of words";
    const TO: &str = "https://gitlab.com/a";
    type Cover = fn(&mut ratatui::Frame<'_>, Rect);
    let over = Rect::new(4, 0, 6, 3);
    let covers: [(&str, Cover); 6] = [
        ("nothing", |_, _| {}),
        ("a floating surface", |frame, area| {
            frame.render_widget(Clear, area);
            Surface::floating().render(frame, area);
        }),
        ("a card with blank cells", |frame, area| {
            frame.render_widget(Clear, area);
            Surface::card().render(frame, area);
        }),
        ("a line of text", |frame, area| {
            frame.render_widget(Paragraph::new("toast!\ntoast!\ntoast!"), area);
        }),
        ("a scrim", scrim::render),
        ("the same glyphs in the same style", |frame, area| {
            Line::raw(&TEXT[4..10]).render(Rect::new(area.x, 1, 6, 1), frame.buffer_mut());
        }),
    ];
    for (name, cover) in covers {
        let mut terminal = Terminal::new(TestBackend::new(20, 3)).unwrap();
        let frame = terminal
            .draw(|frame| {
                link(frame.buffer_mut(), (0, 1), TEXT, "one", TO);
                cover(frame, over);
                settle_frame(frame.buffer_mut());
            })
            .unwrap()
            .buffer
            .clone();
        assert!(
            !frame
                .content
                .iter()
                .any(|cell| cell.symbol().contains(STAMP)),
            "{name}"
        );
        let linked: Vec<bool> = shown(&frame).cells[20..40]
            .iter()
            .map(|cell| cell.link.is_some())
            .collect();
        let meant: Vec<bool> = (0..20)
            .map(|x| x < TEXT.len() && (name == "nothing" || !(4..10).contains(&x)))
            .collect();
        assert_eq!(linked, meant, "{name}");
    }
}

#[test]
fn a_link_drawn_over_another_has_its_cells_to_itself() {
    const UNDER: &str = "https://gitlab.com/1";
    const OVER: &str = "https://gitlab.com/2";
    for (over, row) in [
        ("issue2", format!("[issue2]({OVER})")),
        ("issue1", format!("[issue1]({OVER})")),
        ("iss", format!("[iss]({OVER})[ue1]({UNDER})")),
    ] {
        let mut frame = screen(8, 1);
        link(&mut frame, (0, 0), "issue1", "one", UNDER);
        let covered = Rect::new(0, 0, u16::try_from(over.len()).unwrap(), 1);
        Clear.render(covered, &mut frame);
        link(&mut frame, (0, 0), over, "two", OVER);
        settle_frame(&mut frame);
        assert_eq!(shown(&frame).row(0), row);
    }
}

/// What a covered link cannot write it does not spend.
#[test]
fn a_covered_link_costs_the_frame_nothing() {
    let mut frame = full(60, 500);
    for _ in 0..3 {
        for row in 0..60 {
            let text = "a link of some words";
            link(
                &mut frame,
                (0, row),
                text,
                "row",
                "https://gitlab.com/short",
            );
        }
    }
    settle_frame(&mut frame);
    assert_eq!(linked_rows(&frame).len(), 60);
}

#[test]
fn an_address_the_sequence_cannot_carry_is_a_link_without_it() {
    let long = |bytes: usize| {
        let start = "https://gitlab.com/";
        format!("{start}{}", "a".repeat(bytes - start.len()))
    };
    for (to, carried) in [
        (long(ADDRESS_MAX), true),
        (long(ADDRESS_MAX + 1), false),
        ("https://gitlab.com/a;b".to_owned(), false),
    ] {
        let mut frame = screen(8, 1);
        link(&mut frame, (0, 0), "words", "one", &to);
        settle_frame(&mut frame);
        let reader = shown(&frame);
        assert_eq!(!reader.ids().is_empty(), carried, "{to}");
        assert!(reader.row(0).contains("words"));
    }
}

/// A screen of `rows` links, each of 20 cells to an address of `bytes`.
fn full(rows: u16, bytes: usize) -> Buffer {
    let mut frame = screen(20, rows);
    for row in 0..rows {
        let start = format!("https://gitlab.com/{row:03}/");
        let to = format!("{start}{}", "a".repeat(bytes - start.len()));
        link(&mut frame, (0, row), "a link of some words", "row", &to);
    }
    frame
}

fn linked_rows(frame: &Buffer) -> Vec<usize> {
    let reader = shown(frame);
    (0..usize::from(frame.area.height))
        .filter(|row| reader.cells[row * reader.width].link.is_some())
        .collect()
}

#[test]
fn a_frame_spends_no_more_than_its_budget_on_links() {
    let settled = |rows, bytes| {
        let mut frame = full(rows, bytes);
        settle_frame(&mut frame);
        frame
    };
    assert_eq!(linked_rows(&settled(60, 60)).len(), 60);

    let heavy = settled(60, 500);
    let sequences: usize = heavy
        .content
        .iter()
        .filter(|cell| cell.symbol().contains("\u{1b}]8;"))
        .map(|cell| cell.symbol().len())
        .sum();
    assert!((1..=FRAME_MAX).contains(&sequences), "{sequences}");
    let linked = linked_rows(&heavy);
    assert_eq!(linked, (0..linked.len()).collect::<Vec<_>>());

    let again = settled(60, 500);
    assert_eq!(linked_rows(&again), linked);
    assert_eq!(heavy.diff(&again), []);
}

#[test]
fn settling_a_screen_of_links_is_a_small_part_of_a_frame() {
    let quickest = (0..20)
        .map(|_| {
            let mut frame = full(60, 60);
            let started = Instant::now();
            settle(&mut frame);
            started.elapsed()
        })
        .min()
        .unwrap();
    assert!(quickest < Duration::from_millis(8), "{quickest:?}");
}

#[test]
fn a_sequence_in_a_texts_own_characters_links_nothing() {
    let mut frame = screen(40, 1);
    let text = "\u{1b}]8;;https://gitlab.com/a\u{1b}\\x\u{1b}]8;;\u{1b}\\";
    for (at, ch) in text.chars().enumerate() {
        frame.content[at].set_symbol(&format!("{ch}{STAMP}"));
    }
    let area = Rect::new(0, 0, 40, 1);
    stamp(&mut frame, &[area], "one", &address("https://gitlab.com/b"));
    settle_frame(&mut frame);
    for cell in &shown(&frame).cells {
        let to = cell.link.as_ref().map(|(_, address)| address.as_str());
        assert!(matches!(to, None | Some("https://gitlab.com/b")), "{to:?}");
    }
}
