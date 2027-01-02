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
            link: None,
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
            focused: false,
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

/// What stands on `drawn`, by rank: its chosen tab, each button as written,
/// the title, the tabs to the chosen one's right and to its left, what counts
/// the rest, and each quiet node as written. A row one column narrower never ranks over it.
fn rank(header: &Header, drawn: &Drawn) -> Vec<usize> {
    let lead = match &header.title {
        Heading::Node(node) => Some(node.as_ref()),
        _ => None,
    };
    let stands = |node: &Node| usize::from(!drawn.headed.left_out.contains(&node.id));
    let all = || lead.into_iter().chain(&header.trailing);
    let kinds = |buttons: bool| {
        all()
            .filter(move |node| !matches!(node.kind, NodeKind::Tabs { .. }))
            .filter(move |node| matches!(node.kind, NodeKind::Button { .. }) == buttons)
            .map(stands)
    };
    let titled = match &header.title {
        Heading::Text(text) => drawn.row().starts_with(&format!(" {}", &text[..1])),
        _ => false,
    };
    let (right, left) = all()
        .find_map(|node| match &node.kind {
            NodeKind::Tabs { tabs } => Some((node.id, strip::chosen(tabs))),
            _ => None,
        })
        .map_or((0, 0), |(id, chosen)| {
            let beside = |at: &dyn Fn(usize) -> bool| {
                let on = |hit: &ViewHit| {
                    matches!(hit, ViewHit::Node { node, act: NodeAct::Tab(index) }
                        if *node == id && at(*index))
                };
                drawn.hits.iter().filter(|(_, hit)| on(hit)).count()
            };
            (
                beside(&|index| index > chosen),
                beside(&|index| index < chosen),
            )
        });
    let counted = usize::from((1..4).any(|more| drawn.row().contains(&format!("+{more}"))));
    kinds(true)
        .chain([usize::from(titled), right, left, counted])
        .chain(kinds(false))
        .collect()
}

fn pips(id: usize, done: u16, total: u16) -> Node {
    Node::new(id, NodeKind::Pips { done, total })
}

/// Rows of every shape a header has, each with a unique first letter for a
/// title.
fn rows_of_every_shape() -> Vec<Header> {
    let states = |chosen| tabs(3, chosen, &["open", "merged", "closed"]);
    let lead = |chosen| Heading::Node(Box::new(states(chosen)));
    let long = "synchronise every mailbox now";
    vec![
        crowded(NOW - 5_000),
        titled("Milestone", vec![states(0), press(4, long)]),
        titled("Milestone", vec![pips(1, 4, 60), words(2, "4 open")]),
        titled(
            "Milestone",
            vec![press(4, long), since(1, NOW), press(5, "x"), words(2, "4")],
        ),
        titled(
            "Work",
            vec![
                words(1, LONG),
                pips(2, 1, 3),
                states(1),
                words(5, "a"),
                press(4, "go"),
            ],
        ),
        header(lead(1), vec![words(1, "4 open"), press(4, long)]),
        header(lead(2), vec![pips(1, 1, 30), words(2, "ok")]),
        header(Heading::Hidden, vec![words(1, LONG), press(4, "sync")]),
    ]
}

/// The longest run of cells inside the row's padding that nothing takes.
fn blank(header: &Header, width: u16) -> u16 {
    let arranged = arrange("Contributions", header, width, held(None, NOW).clock);
    let taken = |x: u16| {
        let over = |placed: &Placed| (placed.x..placed.x + placed.width).contains(&x);
        arranged.placed.iter().any(over)
    };
    let inside = TRAILING_PAD..width.saturating_sub(TRAILING_PAD);
    let (_, longest) = inside.fold((0, 0), |(run, longest), x| {
        let run = if taken(x) { 0 } else { run + 1 };
        (run, longest.max(run))
    });
    longest
}

#[test]
fn what_does_not_fit_leaves_in_order_and_whole() {
    everywhere(|set| {
        for (shape, header) in rows_of_every_shape().iter().enumerate() {
            let all = rest(header, 160);
            assert!(all.headed.left_out.is_empty(), "{set}: {}", all.row());
            // What each node is drawn as alone, and the cells it takes so.
            let alone: BTreeMap<usize, String> = header
                .trailing
                .iter()
                .filter(|node| !matches!(node.kind, NodeKind::Tabs { .. }))
                .map(|node| {
                    let bare = Header {
                        title: Heading::Hidden,
                        trailing: vec![node.clone()],
                    };
                    (node.id, rest(&bare, 160).row().trim_start().to_owned())
                })
                .collect();
            let mut above = rank(header, &all);
            for width in (0..160).rev() {
                let drawn = rest(header, width);
                let row = drawn.row();
                let at = format!("{set}, shape {shape} at {width}: {row:?}");
                let now = rank(header, &drawn);
                assert!(now <= above, "{at}: {above:?} to {now:?}");
                above = now;

                for (id, said) in &alone {
                    let stands = !drawn.headed.left_out.contains(id);
                    assert!(!stands || row.contains(said.trim()), "{at}: {said:?}");
                }
                let free = blank(header, width);
                for id in &drawn.headed.left_out {
                    let mut nodes = header.trailing.iter();
                    let left = nodes.find(|node| node.id == *id).unwrap();
                    let takes = match Asks::of(left, held(None, NOW).clock, 160) {
                        Asks::Cells(candidate) => candidate.width,
                        _ => panic!("{at}: {id} asks for nothing"),
                    };
                    assert!(
                        free < takes + NODE_GAP + TITLE_GAP,
                        "{at}: {id} fits {free} cells"
                    );
                }

                for (index, (rect, hit)) in drawn.hits.iter().enumerate() {
                    assert!(rect.width > 0 && rect.right() < width, "{at}: {hit:?}");
                    for (other, _) in &drawn.hits[index + 1..] {
                        assert!(!rect.intersects(*other), "{at}");
                    }
                }
            }
        }
    });
}

#[test]
fn the_tabs_stand_whole_around_the_chosen_one_and_the_rest_are_counted() {
    let crowded = crowded(NOW - 5_000);
    for width in 0..=90 {
        let drawn = rest(&crowded, width);
        let row = drawn.row();
        let standing: Vec<usize> = (0..3)
            .filter(|index| drawn.hits.iter().any(|(_, hit)| *hit == tab(*index)))
            .collect();
        let at = format!("at {width}: {row:?}");
        if width >= 3 {
            assert!(standing.contains(&2), "{at}: the chosen one always");
        }
        for more in 1..3 {
            let says = row.contains(&format!("+{more}"));
            assert!(!says || more == 3 - standing.len(), "{at}");
        }
        for (rect, hit) in &drawn.hits {
            let said: String = (rect.x..rect.right())
                .map(|x| drawn.buffer[(x, 0)].symbol())
                .collect();
            let whole = match hit {
                _ if *hit == tab(0) => "open",
                _ if *hit == tab(1) => "merged",
                _ if *hit == tab(2) && width >= 8 => "closed",
                _ if *hit == PRESS => "sync",
                _ => continue,
            };
            assert_eq!(said.trim(), whole, "{at}");
        }
        if row.starts_with(" A") {
            let title = &row[1..row[1..].find("  ").map_or(row.len(), |end| end + 1)];
            assert!(cells(title) >= TITLE_MIN, "{at}");
        }
    }
}

/// What something wide gave up is filled by what fits it, the title first.
#[test]
fn the_room_something_wide_gives_up_is_used() {
    let button = "synchronise every mailbox now";
    let wide = titled(
        "Milestone",
        vec![tabs(3, 0, &["open", "merged"]), press(4, button)],
    );
    assert!(rest(&wide, 70).row().contains(button));
    let drawn = rest(&wide, 36);
    assert_eq!(drawn.headed.left_out, [4]);
    assert_eq!(drawn.row(), " Milestone            open · merged");
    assert_eq!(drawn.end(), 35);

    let counted = titled("Work", vec![pips(1, 4, 60), words(2, "4 open")]);
    let drawn = rest(&counted, 40);
    assert_eq!(drawn.headed.left_out, [1]);
    assert!(drawn.row().ends_with("  4 open"), "{}", drawn.row());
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
    const MINUTE: u64 = 60 * SECOND;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    // Each side of every time at which what a clock says changes its form.
    let edges = [
        10 * SECOND,
        MINUTE,
        10 * MINUTE,
        HOUR,
        10 * HOUR,
        DAY,
        100 * HOUR,
        10 * DAY,
        100 * DAY,
        1_000 * DAY,
        200_000 * DAY,
    ];
    let beats: Vec<u64> = edges
        .iter()
        .flat_map(|edge| [edge - SECOND, *edge, edge + SECOND])
        .collect();
    let until = |left: u64| {
        let mut row = crowded(0);
        row.trailing[1].kind = NodeKind::Elapsed {
            since_ms: Some(0),
            until_ms: Some(NOW + left),
            role: Role::Muted,
        };
        row
    };
    let since = |past: u64| crowded(NOW.saturating_sub(past));
    everywhere(|set| {
        for (way, room) in [("since", ELAPSED_WIDTH), ("until", COUNTDOWN_WIDTH)] {
            let row_at = |beat| match way {
                "since" => since(beat),
                _ => until(beat),
            };
            for width in (0..=90).step_by(if set == "default" { 1 } else { 7 }) {
                let at_rest = rest(&row_at(SECOND), width);
                let pointed = at_rest.hits.iter().map(|(_, hit)| Some(*hit));
                for hovered in pointed.chain([None]) {
                    for beat in &beats {
                        let drawn = draw(&row_at(*beat), width, held(hovered, NOW));
                        let at = format!("{set} {way} at {width}, {beat}ms, on {hovered:?}");
                        assert_eq!(drawn.hits, at_rest.hits, "{at}");
                        assert_eq!(drawn.headed.left_out, at_rest.headed.left_out, "{at}");
                        let but_the_clock = |drawn: &Drawn| -> Vec<String> {
                            let stands = !drawn.headed.left_out.contains(&2);
                            let end = match drawn.hits.iter().find(|(_, hit)| *hit != PRESS) {
                                Some((first, _)) => first.x - NODE_GAP,
                                None => 0,
                            };
                            (0..width)
                                .filter(|x| !stands || !(end - room..end).contains(x))
                                .map(|x| drawn.buffer[(x, 0)].symbol().to_owned())
                                .collect()
                        };
                        assert_eq!(but_the_clock(&drawn), but_the_clock(&at_rest), "{at}");
                    }
                }
            }
        }
    });
}

#[test]
fn a_clock_past_its_cells_is_said_by_its_hours_and_its_days() {
    const SECOND: u64 = 1_000;
    const HOUR: u64 = 3_600 * SECOND;
    let clock = |since_ms, until_ms| {
        let clock = NodeKind::Elapsed {
            since_ms,
            until_ms,
            role: Role::Muted,
        };
        let only = header(Heading::Hidden, vec![Node::new(1, clock)]);
        rest(&only, 40).row().trim().to_owned()
    };
    for (left, said) in [
        (10 * HOUR - SECOND, "9:59:59"),
        (10 * HOUR, "10h00m"),
        (100 * HOUR, "4d04h"),
        (99 * 24 * HOUR, "99d00h"),
        (100 * 24 * HOUR, "100d"),
        (u64::MAX - NOW, "99999d"),
    ] {
        assert_eq!(clock(None, Some(NOW + left)), said);
    }
    assert_eq!(clock(Some(NOW - 100 * 24 * HOUR), None), "100d");
    assert_eq!(clock(Some(NOW - 23 * HOUR), None), "23h00m");
}

/// The table of what a header holds and what the painter draws are one
/// list: each node it allows puts ink on the row.
#[test]
fn every_node_a_header_may_hold_is_drawn() {
    use uze_contract::NodeName;
    let node = |name: NodeName| match name {
        NodeName::Text => words(1, "4 open"),
        NodeName::Badge => Node::new(
            1,
            NodeKind::Badge {
                text: "new".to_owned(),
                role: Role::Info,
            },
        ),
        NodeName::Icon => Node::new(
            1,
            NodeKind::Icon {
                glyph: IconGlyph::Host("clock".to_owned()),
                role: Role::Info,
            },
        ),
        NodeName::Pips => pips(1, 1, 3),
        NodeName::Elapsed => since(1, NOW - 5_000),
        NodeName::Activity => Node::new(1, NodeKind::Activity { busy: true }),
        NodeName::Tabs => tabs(1, 0, &["open", "merged"]),
        NodeName::Button => press(1, "sync"),
        unknown => panic!("no header draws `{unknown}` yet"),
    };
    for spec in uze_contract::REGIONS {
        for name in spec.nodes {
            let held = node(*name);
            let row = match spec.region.starts_empty() {
                true => header(Heading::Hidden, vec![held]),
                false => header(Heading::Node(Box::new(held)), vec![]),
            };
            let drawn = rest(&row, 46);
            assert!(!drawn.row().is_empty(), "{name} in {:?}", spec.region);
            assert!(drawn.headed.left_out.is_empty(), "{name}");
        }
    }
    let unheard = Node::new(
        7,
        NodeKind::Rule {
            label: None,
            role: Role::Muted,
        },
    );
    for row in [
        titled("Work", vec![unheard.clone()]),
        header(Heading::Node(Box::new(unheard)), vec![]),
    ] {
        assert_eq!(
            rest(&row, 46).headed.left_out,
            [7],
            "said, never passed over"
        );
    }
}

/// What a row costs is bounded by the row, whatever the data holds.
#[test]
fn a_header_is_measured_no_further_than_it_is_drawn() {
    use crate::ui::widget::text::WALKED;
    let long = "x".repeat(250);
    let many: Vec<&str> = std::iter::repeat_n(long.as_str(), 500).collect();
    let short: Vec<&str> = std::iter::repeat_n("a", 500).collect();
    let walked = |row: &Header| {
        WALKED.set(0);
        let _ = rest(row, 46);
        WALKED.get()
    };
    let note = Node::new(
        2,
        NodeKind::Text {
            spans: vec![Span::new("y".repeat(200), Role::Muted); 400],
            truncate: true,
            still: false,
            link: None,
        },
    );
    for (what, row) in [
        ("long tabs", titled("Work", vec![tabs(3, 250, &many)])),
        ("many tabs", titled("Work", vec![tabs(3, 250, &short)])),
        ("a long text", titled("Work", vec![note])),
    ] {
        let walked = walked(&row);
        assert!(walked < 46 * 8, "{what}: {walked} graphemes");
    }
    let pips = titled("Work", vec![pips(1, 60_000, 60_000), words(2, "4 open")]);
    let Asks::Cells(candidate) = Asks::of(&pips.trailing[0], held(None, NOW).clock, 44) else {
        panic!("it asks for cells");
    };
    let Standing::Quiet { line, .. } = candidate.kind else {
        panic!("it is quiet");
    };
    assert!(line.spans.is_empty(), "never laid out");
    assert!(rest(&pips, 46).row().ends_with("4 open"));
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
        link: None,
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
