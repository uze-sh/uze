use std::collections::BTreeMap;

use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};
use uze_extensions::view::{IconGlyph, Role};

use super::*;

const SETS: [&str; 3] = ["default", "nerd", "ascii"];

/// Runs `check` in both bundled themes, and the dark one in the three glyph
/// sets, on this thread alone.
fn everywhere(check: impl Fn(&str)) {
    let light = uze_theme::builtin("light").expect("bundled").clone();
    uze_theme::with_active(light, || check("light"));
    for set in SETS {
        let mut layers = vec![uze_theme::default_file()];
        layers.extend(uze_theme::glyph_set_file(set));
        let identity = uze_theme::Identity::from_file(set, uze_theme::default_file());
        let theme = uze_theme::resolve_stack(&identity, &layers)
            .expect("the bundled set resolves")
            .theme;
        uze_theme::with_active(theme, || check(set));
    }
}

struct Drawn {
    buffer: Buffer,
    hits: Vec<(Rect, ViewHit)>,
    headed: Headed,
}

impl Drawn {
    fn row(&self) -> String {
        let (mut said, mut x) = (String::new(), 0);
        while x < self.buffer.area.width {
            let symbol = self.buffer[(x, 0)].symbol();
            said.push_str(symbol);
            x += cells(symbol).max(1);
        }
        said.trim_end().to_owned()
    }

    /// The column after the last one with ink on it.
    fn end(&self) -> u16 {
        cells(&self.row())
    }

    /// Where `needle` starts, in cells.
    fn at(&self, needle: &str) -> u16 {
        let row = self.row();
        let from = row
            .find(needle)
            .unwrap_or_else(|| panic!("{needle:?} in {row:?}"));
        cells(&row[..from])
    }
}

const NOW: u64 = 1_000_000_000_000;

fn held(hovered: Option<ViewHit>, now_ms: u64) -> TreeFrame {
    TreeFrame {
        clock: Clock {
            now_ms,
            instant: std::time::Instant::now(),
        },
        hovered,
        rested: 0,
        fold: false,
    }
}

fn draw(header: &Header, width: u16, held: TreeFrame) -> Drawn {
    let mut terminal = Terminal::new(TestBackend::new(width, 1)).unwrap();
    let mut hits = Vec::new();
    let mut headed = Headed::default();
    terminal
        .draw(|frame| {
            let area = frame.area();
            headed = render_header(frame, area, "Contributions", Some(header), held, &mut hits);
        })
        .unwrap();
    Drawn {
        buffer: terminal.backend().buffer().clone(),
        hits,
        headed,
    }
}

fn rest(header: &Header, width: u16) -> Drawn {
    draw(header, width, held(None, NOW))
}

fn words(id: usize, said: &str) -> Node {
    Node::new(
        id,
        NodeKind::Text {
            spans: vec![Span::new(said, Role::Muted)],
            truncate: true,
            still: false,
        },
    )
}

fn tabs(id: usize, chosen: usize, labels: &[&str]) -> Node {
    let tabs = labels.iter().enumerate().map(|(index, label)| Tab {
        label: (*label).to_owned(),
        active: index == chosen,
    });
    Node::new(
        id,
        NodeKind::Tabs {
            tabs: tabs.collect(),
        },
    )
}

fn press(id: usize, label: &str) -> Node {
    Node::new(
        id,
        NodeKind::Button {
            label: label.to_owned(),
            primary: false,
        },
    )
}

fn since(id: usize, since_ms: u64) -> Node {
    Node::new(
        id,
        NodeKind::Elapsed {
            since_ms: Some(since_ms),
            until_ms: None,
            role: Role::Muted,
        },
    )
}

fn header(title: Heading, trailing: Vec<Node>) -> Header {
    Header { title, trailing }
}

fn titled(title: &str, trailing: Vec<Node>) -> Header {
    header(Heading::Text(title.to_owned()), trailing)
}

#[test]
fn no_header_is_drawn_as_the_title_alone() {
    let title = "Contributions";
    for width in 0..=80u16 {
        for height in 0..=2u16 {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            let mut under = Rect::default();
            terminal
                .draw(|frame| under = render_title(frame, frame.area(), title))
                .unwrap();
            let taken = height.min(1);
            assert_eq!(under, Rect::new(0, taken, width, height - taken));
            let room = usize::from(width.saturating_sub(2));
            let said = match room {
                0 => String::new(),
                _ if room >= title.len() => format!(" {title}"),
                _ => format!(" {}…", &title[..room - 1]),
            };
            let buffer = terminal.backend().buffer();
            for y in 0..height {
                let row: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
                let expected = if y == 0 { said.as_str() } else { "" };
                assert_eq!(row.trim_end(), expected, "{width}x{height}");
            }
        }
    }
}

#[test]
fn a_header_lines_up_with_the_title_and_the_right_edge() {
    everywhere(|set| {
        let plain = titled("Work", vec![]);
        assert_eq!(rest(&plain, 46).at("Work"), 1, "{set}");

        let wide = titled("日本 e\u{301}t", vec![words(1, "4 open")]);
        let drawn = rest(&wide, 46);
        assert_eq!((drawn.at("日本"), drawn.end()), (1, 45), "{set}");

        let labels = ["日本", "e\u{301}t", "open"];
        let strip = cells(&labels.join(&theme::glyph(Symbol::HintSeparator)));
        let lead = header(Heading::Node(Box::new(tabs(7, 0, &labels))), vec![]);
        let drawn = rest(&lead, 46);
        assert_eq!(drawn.at("日本"), 1, "{set}: under the title's letter");
        assert_eq!(drawn.end(), 1 + strip, "{set}");

        let drawn = rest(&titled("Work", vec![tabs(7, 2, &labels)]), 46);
        assert_eq!(drawn.end(), 45, "{set}");
        for (index, label) in labels.iter().enumerate() {
            let hit = ViewHit::Node {
                node: 7,
                act: NodeAct::Tab(index),
            };
            let (rect, _) = drawn.hits.iter().find(|(_, own)| *own == hit).unwrap();
            assert_eq!(
                (rect.x, rect.width),
                (drawn.at(label), cells(label)),
                "{set}"
            );
            let ink = drawn.buffer[(rect.x, 0)].fg;
            let token = match index {
                2 => Token::Accent,
                _ => Token::TextMuted,
            };
            assert_eq!(ink, theme::color(token), "{set}");
        }

        let quiet = [
            words(1, "4 open"),
            Node::new(
                1,
                NodeKind::Icon {
                    glyph: IconGlyph::Host("clock".to_owned()),
                    role: Role::Info,
                },
            ),
            Node::new(1, NodeKind::Pips { done: 1, total: 3 }),
            Node::new(1, NodeKind::Activity { busy: false }),
            since(1, NOW - 5_000),
        ];
        for node in quiet {
            let drawn = rest(&titled("Work", vec![node.clone()]), 46);
            assert_eq!(drawn.end(), 45, "{set}: {node:?}");
        }
        let badge = Node::new(
            1,
            NodeKind::Badge {
                text: "new".to_owned(),
                role: Role::Info,
            },
        );
        for node in [badge, press(1, "sync")] {
            let drawn = rest(&titled("Work", vec![node.clone()]), 46);
            let (inked, bare) = (drawn.buffer[(44, 0)].bg, drawn.buffer[(45, 0)].bg);
            assert_ne!(inked, bare, "{set}: its ground ends at the edge: {node:?}");
        }
    });
}

const LONG: &str = "a note much longer than what one node of a header may be at";

/// A title, two quiet nodes, three tabs with the last one chosen and a
/// button; `since` is what the clock of the second quiet node counts from.
fn crowded(since_ms: u64) -> Header {
    titled(
        "A title of its own",
        vec![
            words(1, LONG),
            since(2, since_ms),
            tabs(3, 2, &["open", "merged", "closed"]),
            press(4, "sync"),
        ],
    )
}

fn tab(index: usize) -> ViewHit {
    ViewHit::Node {
        node: 3,
        act: NodeAct::Tab(index),
    }
}

const PRESS: ViewHit = ViewHit::Node {
    node: 4,
    act: NodeAct::Press,
};

#[test]
fn what_does_not_fit_leaves_in_order_and_whole() {
    everywhere(|set| {
        let crowded = crowded(NOW - 5_000);
        let all = rest(&crowded, 120);
        assert!(all.headed.left_out.is_empty(), "{set}");
        let capped = text::elide_laid_out(LONG, usize::from(HEADER_NODE_MAX));
        assert!(all.row().contains(&capped), "{set}: {}", all.row());

        // How far along the order each width is; narrower is never less.
        let mut before = 0;
        for width in (0..=90).rev() {
            let drawn = rest(&crowded, width);
            let row = drawn.row();
            let at = format!("{set} at {width}: {row:?}");
            let left = &drawn.headed.left_out;
            let standing: Vec<usize> = (0..3)
                .filter(|index| drawn.hits.iter().any(|(_, hit)| *hit == tab(*index)))
                .collect();
            let title = row.starts_with(" A");
            let button = drawn.hits.iter().any(|(_, hit)| *hit == PRESS);
            let cut = !row.contains("closed");

            let gone = [2, 1, 4];
            assert!(gone.starts_with(left), "{at}: {left:?}");
            let step = match left.len() {
                0 => 0,
                1 => 1,
                2 if standing.len() == 3 && title => 2,
                2 if title => 3,
                2 => 4,
                _ if !cut => 5,
                _ => 6,
            };
            assert!(
                step >= before && step <= before + 1,
                "{at}: {before} to {step}"
            );
            before = step;
            assert_eq!(row.contains(&capped), !left.contains(&1), "{at}");
            assert_eq!(button, !left.contains(&4), "{at}");
            assert!(!left.contains(&3), "{at}");
            if button {
                assert!(row.contains("sync"), "{at}");
            }
            if width >= 2 + theme::width(Symbol::Ellipsis) {
                assert!(standing.contains(&2), "{at}: the chosen one always");
            }

            let missing = 3 - standing.len();
            for more in 1..3 {
                let says = row.contains(&format!("+{more}"));
                assert!(!says || more == missing, "{at}");
            }
            if title {
                assert!(cells(&row[..row.find("  ").unwrap_or(row.len())]) > TITLE_MIN);
            }

            for (index, (rect, hit)) in drawn.hits.iter().enumerate() {
                assert!(rect.width > 0 && rect.right() < width, "{at}: {hit:?}");
                for (other, _) in &drawn.hits[index + 1..] {
                    assert!(!rect.intersects(*other), "{at}");
                }
                let said: String = (rect.x..rect.right())
                    .map(|x| drawn.buffer[(x, 0)].symbol())
                    .collect();
                let whole = match hit {
                    _ if *hit == tab(0) => "open",
                    _ if *hit == tab(1) => "merged",
                    _ if *hit == tab(2) && !cut => "closed",
                    _ if *hit == PRESS => "sync",
                    _ => continue,
                };
                assert_eq!(said.trim(), whole, "{at}");
            }
        }
        assert_eq!(before, 6, "{set}: every step was met");
    });
}

#[test]
fn what_is_left_of_a_strip_is_counted_where_no_tab_could_stand() {
    let strip = header(
        Heading::Node(Box::new(tabs(3, 0, &["open", "merged", "closed"]))),
        vec![],
    );
    // ` open · merged · closed `: 4 and 3 and 6 and 3 and 6, in the padding.
    assert_eq!(rest(&strip, 24).row(), " open · merged · closed");
    let drawn = rest(&strip, 23);
    assert_eq!(drawn.row(), " open · merged +1");
    assert_eq!(drawn.hits.len(), 2, "the count is no target");
    assert_eq!(drawn.buffer[(15, 0)].fg, theme::color(Token::TextFaint));
    assert_eq!(rest(&strip, 17).row(), " open · merged");
    assert_eq!(rest(&strip, 14).row(), " open +2");
    assert_eq!(rest(&strip, 5).row(), " op…");
}

#[test]
fn a_title_alone_is_cut_rather_than_left_out() {
    let quiet = titled("Contributions", vec![words(1, "4 open")]);
    let both = rest(&quiet, 22);
    assert_eq!(both.row(), " Contributio…  4 open");
    assert_eq!(rest(&quiet, 10).row(), " Contrib…");
    assert_eq!(rest(&quiet, 10).headed.left_out, [1]);
}

#[test]
fn the_pointer_and_the_clock_move_nothing() {
    const SECOND: u64 = 1_000;
    const HOUR: u64 = 3_600 * SECOND;
    let beats = [
        9 * SECOND,
        10 * SECOND,
        59 * SECOND,
        60 * SECOND,
        HOUR - SECOND,
        HOUR,
        23 * HOUR + 59 * 60 * SECOND,
        24 * HOUR,
    ];
    everywhere(|set| {
        let crowded = crowded(NOW);
        for width in 0..=90 {
            let at_rest = draw(&crowded, width, held(None, NOW));
            let pointed = at_rest.hits.iter().map(|(_, hit)| Some(*hit));
            for hovered in pointed.chain([None]) {
                for beat in beats {
                    let drawn = draw(&crowded, width, held(hovered, NOW + beat));
                    let at = format!("{set} at {width}, {beat}ms, on {hovered:?}");
                    assert_eq!(drawn.hits, at_rest.hits, "{at}");
                    assert_eq!(drawn.headed.left_out, at_rest.headed.left_out, "{at}");
                    let but_the_clock = |drawn: &Drawn| {
                        let mut row = drawn.row();
                        if !drawn.headed.left_out.contains(&2) {
                            let strip = drawn.at("open");
                            let clock = strip - NODE_GAP - ELAPSED_WIDTH..strip - NODE_GAP;
                            let blank: BTreeMap<u16, &str> = clock.map(|x| (x, " ")).collect();
                            row = (0..width)
                                .map(|x| {
                                    let drawn = drawn.buffer[(x, 0)].symbol();
                                    blank.get(&x).copied().unwrap_or(drawn)
                                })
                                .collect();
                        }
                        row
                    };
                    assert_eq!(but_the_clock(&drawn), but_the_clock(&at_rest), "{at}");
                }
            }
        }
    });
}

#[test]
fn a_header_moves_while_something_drawn_on_it_does() {
    let clock = titled("Work", vec![since(1, NOW)]);
    assert!(rest(&clock, 46).headed.animates);
    assert!(
        !rest(&clock, 10).headed.animates,
        "nothing moves once it left"
    );
    assert!(!rest(&titled("Work", vec![]), 46).headed.animates);
}

#[test]
fn a_quiet_node_keeps_the_room_it_asks_for_within_the_cap() {
    let mut count = words(1, "4");
    count.min_width = 3;
    let drawn = rest(&titled("Work", vec![count.clone(), press(2, "x")]), 30);
    assert_eq!(drawn.at("4"), drawn.hits[0].0.x - NODE_GAP - 3);
    count.min_width = 90;
    let drawn = rest(&titled("Work", vec![count, press(2, "x")]), 60);
    assert_eq!(
        drawn.at("4"),
        drawn.hits[0].0.x - NODE_GAP - HEADER_NODE_MAX
    );
}

#[test]
fn a_text_cut_at_the_cap_keeps_the_ink_of_each_part() {
    let mut note = words(1, "");
    note.kind = NodeKind::Text {
        spans: vec![
            Span::new("open ", Role::Success),
            Span::new("a long second part of it", Role::Danger),
        ],
        truncate: true,
        still: false,
    };
    let drawn = rest(&titled("Work", vec![note]), 60);
    assert!(
        drawn.row().ends_with("open a long second part…"),
        "{}",
        drawn.row()
    );
    let from = drawn.at("open");
    assert_eq!(drawn.buffer[(from, 0)].fg, color(Role::Success));
    assert_eq!(drawn.buffer[(from + 5, 0)].fg, color(Role::Danger));
}
