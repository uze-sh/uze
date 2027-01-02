use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};
use uze_extensions::view::{Section, Sight, Sought, Span};

use super::*;
use crate::ui::extension_view::{SectionState, render_section};

/// Runs `check` once in the default dark theme and once in the light one,
/// each on this thread alone, so no neighbour drawing at the same moment
/// sees either.
fn in_both(check: impl Fn(&str)) {
    for (name, palette) in [
        ("uze", uze_theme::default_theme().clone()),
        (
            "light",
            uze_theme::builtin("light").expect("bundled").clone(),
        ),
    ] {
        uze_theme::with_active(palette, || check(name));
    }
}

fn at(now_ms: u64) -> TreeFrame {
    TreeFrame {
        clock: Clock {
            now_ms,
            instant: std::time::Instant::now(),
        },
        hovered: None,
        rested: 0,
        fold: false,
    }
}

struct Drawn {
    buffer: Buffer,
    hits: Vec<(Rect, ViewHit)>,
    tree: TreeDrawn,
}

impl Drawn {
    fn rows(&self) -> Vec<String> {
        let area = self.buffer.area;
        (0..area.height)
            .map(|y| {
                (0..area.width)
                    .map(|x| self.buffer[(x, y)].symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }

    fn fg(&self, x: u16, y: u16) -> Color {
        self.buffer[(x, y)].fg
    }

    fn bg(&self, x: u16, y: u16) -> Color {
        self.buffer[(x, y)].bg
    }

    fn hit_at(&self, x: u16, y: u16) -> Option<ViewHit> {
        self.hits
            .iter()
            .find(|(rect, _)| rect.contains(ratatui::layout::Position { x, y }))
            .map(|(_, hit)| *hit)
    }

    /// Where `needle` starts on row `y`, in cells.
    fn column_of(&self, y: u16, needle: &str) -> Option<u16> {
        let row = &self.rows()[usize::from(y)];
        let at = row.find(needle)?;
        Some(text::columns(&row[..at]) as u16)
    }
}

fn draw(root: &Node, width: u16, height: u16, scroll: usize, held: TreeFrame) -> Drawn {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let mut hits = Vec::new();
    let mut tree = TreeDrawn::default();
    terminal
        .draw(|frame| {
            tree = render_tree(frame, frame.area(), scroll, root, held, &mut hits);
        })
        .unwrap();
    Drawn {
        buffer: terminal.backend().buffer().clone(),
        hits,
        tree,
    }
}

fn node(id: usize, kind: NodeKind) -> Node {
    Node::new(id, kind)
}

fn holding(mut parent: Node, children: Vec<Node>) -> Node {
    parent.children = children;
    parent
}

fn growing(mut child: Node) -> Node {
    child.grow = true;
    child
}

fn words(id: usize, said: &str, role: Role) -> Node {
    node(
        id,
        NodeKind::Text {
            spans: vec![Span::new(said, role)],
            truncate: true,
            still: false,
            link: None,
        },
    )
}

fn stack(id: usize, gap: u16, children: Vec<Node>) -> Node {
    holding(node(id, NodeKind::Stack { gap }), children)
}

fn row(id: usize, gap: u16, align: Align, children: Vec<Node>) -> Node {
    holding(node(id, NodeKind::Row { gap, align }), children)
}

fn segment(weight: u32, filled: u16, role: Role) -> Segment {
    Segment {
        weight,
        filled,
        role,
    }
}

fn tab(label: &str, active: bool) -> Tab {
    Tab {
        label: label.to_owned(),
        active,
    }
}

#[test]
fn a_stack_puts_its_children_a_gap_apart() {
    in_both(|theme| {
        let root = stack(
            0,
            1,
            vec![
                words(1, "first", Role::Default),
                words(2, "second", Role::Muted),
            ],
        );
        let drawn = draw(&root, 20, 4, 0, at(0));
        assert_eq!(drawn.rows()[..3], ["first", "", "second"], "{theme}");
        assert_eq!(drawn.fg(0, 0), color(Role::Default), "{theme}");
        assert_eq!(drawn.fg(0, 2), color(Role::Muted), "{theme}");
    });
}

#[test]
fn a_row_shares_what_is_left_with_its_growing_children_and_aligns_the_rest() {
    in_both(|theme| {
        let grown = row(
            0,
            1,
            Align::Start,
            vec![
                growing(words(1, "name", Role::Default)),
                words(2, "end", Role::Muted),
            ],
        );
        let drawn = draw(&grown, 20, 1, 0, at(0));
        assert_eq!(
            drawn.rows()[0],
            format!("name{}end", " ".repeat(13)),
            "{theme}"
        );

        let ended = row(
            0,
            1,
            Align::End,
            vec![words(1, "a", Role::Default), words(2, "b", Role::Default)],
        );
        assert_eq!(
            draw(&ended, 10, 1, 0, at(0)).rows()[0],
            "       a b",
            "{theme}"
        );
        let centred = row(0, 0, Align::Center, vec![words(1, "ab", Role::Default)]);
        assert_eq!(
            draw(&centred, 10, 1, 0, at(0)).rows()[0],
            "    ab",
            "{theme}"
        );
    });
}

/// A row without room folds its wrapping text onto a second row, widest
/// first, rather than cutting the last word to a sliver or losing it.
#[test]
fn a_crowded_row_wraps_its_widest_text_and_keeps_the_last_whole() {
    let paragraph = |id, said: &str, role| {
        node(
            id,
            NodeKind::Text {
                spans: vec![Span::new(said, role)],
                truncate: false,
                still: false,
                link: None,
            },
        )
    };
    let crowded = row(
        0,
        2,
        Align::Start,
        vec![
            paragraph(
                1,
                "12 · A long phase name that takes the row",
                Role::Default,
            ),
            paragraph(2, "2 plans left", Role::Muted),
        ],
    );
    let rows = draw(&crowded, 40, 3, 0, at(0)).rows();
    assert!(rows[0].ends_with("2 plans left"), "{rows:#?}");
    assert!(rows[1].contains("takes the row"), "{rows:#?}");

    let tight = row(
        0,
        1,
        Align::Start,
        vec![
            paragraph(1, "412 passed", Role::Success),
            paragraph(2, "2 failed", Role::Danger),
            paragraph(3, "9 skipped", Role::Faint),
        ],
    );
    let rows = draw(&tight, 28, 2, 0, at(0)).rows();
    assert!(rows[0].ends_with("9 skipped"), "{rows:#?}");
}

#[test]
fn a_min_width_holds_a_column_open() {
    let mut name = words(1, "a", Role::Default);
    name.min_width = 6;
    let root = row(0, 1, Align::Start, vec![name, words(2, "b", Role::Default)]);
    assert_eq!(draw(&root, 20, 1, 0, at(0)).rows()[0], "a      b");
}

#[test]
fn text_that_does_not_fit_elides_with_the_house_ellipsis_or_wraps() {
    in_both(|theme| {
        let cut = words(0, "a name far too long", Role::Accent);
        let drawn = draw(&cut, 8, 1, 0, at(0));
        let ellipsis = theme::glyph(Symbol::Ellipsis);
        assert_eq!(drawn.rows()[0], format!("a name {ellipsis}"), "{theme}");
        assert_eq!(drawn.fg(0, 0), color(Role::Accent), "{theme}");

        let folded = node(
            0,
            NodeKind::Text {
                spans: vec![Span::new("one two three", Role::Default)],
                truncate: false,
                still: false,
                link: None,
            },
        );
        assert_eq!(
            draw(&folded, 8, 3, 0, at(0)).rows(),
            ["one two", "three", ""],
            "{theme}"
        );
    });
}

#[test]
fn a_badge_stands_on_a_ground_of_its_own_in_its_role() {
    in_both(|theme| {
        let badge = node(
            0,
            NodeKind::Badge {
                text: "new".into(),
                role: Role::Info,
            },
        );
        let drawn = draw(&badge, 10, 1, 0, at(0));
        assert_eq!(drawn.rows()[0], " new", "{theme}");
        assert_eq!(drawn.fg(1, 0), color(Role::Info), "{theme}");
        assert_eq!(
            drawn.bg(0, 0),
            theme::color(Token::SurfaceRaisedSubtle),
            "{theme}"
        );
        assert_eq!(
            drawn.bg(4, 0),
            theme::color(Token::SurfaceRaisedSubtle),
            "{theme}"
        );
    });
}

#[test]
fn marks_in_three_roles_are_one_strip_of_three_hues() {
    in_both(|theme| {
        let marks = node(
            0,
            NodeKind::Marks(vec![Role::Success, Role::Warning, Role::Danger]),
        );
        let drawn = draw(&marks, 10, 1, 0, at(0));
        let mark = theme::glyph(Symbol::MarkFacet);
        assert_eq!(drawn.rows()[0], mark.repeat(3), "{theme}");
        for (x, role) in [Role::Success, Role::Warning, Role::Danger]
            .into_iter()
            .enumerate()
        {
            assert_eq!(drawn.fg(x as u16, 0), color(role), "{theme}: mark {x}");
        }
        assert_ne!(drawn.fg(0, 0), drawn.fg(2, 0), "{theme}");
    });
}

#[test]
fn pips_fill_as_many_as_are_done() {
    in_both(|theme| {
        let pips = node(0, NodeKind::Pips { done: 3, total: 5 });
        let drawn = draw(&pips, 10, 1, 0, at(0));
        let (filled, empty) = (
            theme::glyph(Symbol::PipFilled),
            theme::glyph(Symbol::PipEmpty),
        );
        assert_eq!(
            drawn.rows()[0],
            format!("{}{}", filled.repeat(3), empty.repeat(2)),
            "{theme}"
        );
        assert_ne!(
            drawn.fg(0, 0),
            drawn.fg(4, 0),
            "{theme}: done and to do read apart"
        );
        // More done than there are is all of them, not a panic.
        let over = node(0, NodeKind::Pips { done: 9, total: 2 });
        assert_eq!(
            draw(&over, 10, 1, 0, at(0)).rows()[0],
            filled.repeat(2),
            "{theme}"
        );
    });
}

#[test]
fn a_plain_progress_bar_fills_to_its_share() {
    in_both(|theme| {
        let bar = node(
            0,
            NodeKind::Progress {
                line: false,
                segments: vec![segment(1, 500, Role::Success)],
            },
        );
        let drawn = draw(&bar, 10, 1, 0, at(0));
        let full = theme::frames(Symbol::ProgressFill).last().cloned().unwrap();
        let track = theme::glyph(Symbol::ProgressTrack);
        assert_eq!(
            drawn.rows()[0],
            format!("{}{}", full.repeat(5), track.repeat(5)),
            "{theme}"
        );
        assert_eq!(drawn.fg(0, 0), color(Role::Success), "{theme}");
        assert_eq!(drawn.fg(9, 0), theme::color(Token::TextFaint), "{theme}");
    });
}

/// Six segments, each as wide as its weight and filled to its own share
/// in its own role, to the eighth of a cell.
#[test]
fn a_segmented_progress_bar_has_one_segment_per_entry() {
    in_both(|theme| {
        let segments = vec![
            segment(1, 1000, Role::Success),
            segment(1, 500, Role::Warning),
            segment(2, 0, Role::Danger),
            segment(2, 250, Role::Info),
            segment(3, 1000, Role::Accent),
            segment(3, 125, Role::Muted),
        ];
        // 36 cells for the segments, five between them: 3, 3, 6, 6, 9, 9.
        let bar = node(
            0,
            NodeKind::Progress {
                line: false,
                segments: segments.clone(),
            },
        );
        let drawn = draw(&bar, 41, 1, 0, at(0));
        let steps = theme::frames(Symbol::ProgressFill);
        let full = steps.last().cloned().unwrap();
        let half = steps[3].clone();
        let eighth = steps[0].clone();
        let t = theme::glyph(Symbol::ProgressTrack);
        let expected = [
            full.repeat(3),
            format!("{full}{half}{t}"),
            t.repeat(6),
            format!("{full}{half}{}", t.repeat(4)),
            full.repeat(9),
            format!("{full}{eighth}{}", t.repeat(7)),
        ]
        .join(" ");
        assert_eq!(drawn.rows()[0], expected, "{theme}");
        let starts = [0u16, 4, 8, 15, 22, 32];
        for (start, segment) in starts.into_iter().zip(&segments) {
            if segment.filled > 0 {
                assert_eq!(
                    drawn.fg(start, 0),
                    color(segment.role),
                    "{theme}: at {start}"
                );
            }
        }
        for gap in [3u16, 7, 14, 21, 31] {
            assert_eq!(
                drawn.buffer[(gap, 0)].symbol(),
                " ",
                "{theme}: gap at {gap}"
            );
        }
    });
}

#[test]
fn a_bar_too_narrow_for_gaps_still_draws_every_weighted_segment() {
    let bar = node(
        0,
        NodeKind::Progress {
            line: false,
            segments: vec![
                segment(100, 1000, Role::Success),
                segment(1, 1000, Role::Danger),
            ],
        },
    );
    let drawn = draw(&bar, 4, 1, 0, at(0));
    assert_eq!(drawn.fg(3, 0), color(Role::Danger));
    assert_eq!(drawn.fg(0, 0), color(Role::Success));
}

#[test]
fn a_list_marks_its_selected_row_and_answers_a_click_on_each() {
    in_both(|theme| {
        let list = holding(
            node(
                7,
                NodeKind::List {
                    selected: Some(1),
                    empty: None,
                    gap: 0,
                },
            ),
            vec![
                words(1, "alpha", Role::Default),
                words(2, "beta", Role::Default),
                words(3, "gamma", Role::Default),
            ],
        );
        let drawn = draw(&list, 12, 3, 0, at(0));
        assert_eq!(drawn.rows(), [" alpha", " beta", " gamma"], "{theme}");
        assert_eq!(
            drawn.bg(0, 1),
            theme::color(Token::SurfaceSelected),
            "{theme}"
        );
        assert_eq!(
            drawn.bg(11, 1),
            theme::color(Token::SurfaceSelected),
            "{theme}"
        );
        assert_ne!(
            drawn.bg(0, 0),
            theme::color(Token::SurfaceSelected),
            "{theme}"
        );
        for index in 0..3 {
            assert_eq!(
                drawn.hit_at(5, index as u16),
                Some(ViewHit::Node {
                    node: 7,
                    act: NodeAct::Row(index)
                }),
                "{theme}"
            );
        }
    });
}

#[test]
fn a_row_under_the_pointer_takes_the_hover_ground() {
    let list = holding(
        node(
            7,
            NodeKind::List {
                selected: None,
                empty: None,
                gap: 0,
            },
        ),
        vec![
            words(1, "alpha", Role::Default),
            words(2, "beta", Role::Default),
        ],
    );
    let held = TreeFrame {
        hovered: Some(ViewHit::Node {
            node: 7,
            act: NodeAct::Row(1),
        }),
        ..at(0)
    };
    let drawn = draw(&list, 12, 2, 0, held);
    assert_eq!(drawn.bg(3, 1), theme::color(Token::SurfaceHover));
    assert_ne!(drawn.bg(3, 0), theme::color(Token::SurfaceHover));
}

fn list_of(id: usize, selected: Option<usize>, gap: u16, items: Vec<Node>) -> Node {
    let kind = NodeKind::List {
        selected,
        empty: None,
        gap,
    };
    holding(node(id, kind), items)
}

/// An item two lines tall, its second line shorter.
fn two_lines(id: usize, said: &str) -> Node {
    stack(
        id,
        0,
        vec![
            words(id + 1, &format!("{said} title"), Role::Default),
            words(id + 2, said, Role::Muted),
        ],
    )
}

fn on_row(list: usize, index: usize) -> ViewHit {
    ViewHit::Node {
        node: list,
        act: NodeAct::Row(index),
    }
}

#[test]
fn a_lists_gap_stands_between_items_and_belongs_to_none() {
    let items = || {
        vec![
            two_lines(10, "one"),
            two_lines(20, "two"),
            two_lines(30, "six"),
        ]
    };
    let list = list_of(7, Some(1), 1, items());
    assert_eq!(tree_height(&list, 12), 8);
    assert_eq!(tree_height(&list_of(7, None, 0, items()), 12), 6);
    let held = TreeFrame {
        hovered: Some(on_row(7, 0)),
        ..at(0)
    };
    let drawn = draw(&list, 12, 10, 0, held);
    let (hover, selected) = (
        theme::color(Token::SurfaceHover),
        theme::color(Token::SurfaceSelected),
    );
    let expected = [
        Some((0, hover)),
        Some((0, hover)),
        None,
        Some((1, selected)),
        Some((1, selected)),
        None,
        Some((2, Color::Reset)),
        Some((2, Color::Reset)),
        None,
        None,
    ];
    for (y, expected) in (0u16..).zip(expected) {
        for x in 0..12 {
            assert_eq!(
                drawn.hit_at(x, y),
                expected.map(|(index, _)| on_row(7, index)),
                "({x}, {y})"
            );
            let ground = expected.map_or(Color::Reset, |(_, ground)| ground);
            assert_eq!(drawn.bg(x, y), ground, "({x}, {y})");
        }
    }
    let scrolled = draw(&list, 12, 3, 2, at(0));
    assert_eq!(scrolled.rows(), ["", " two title", " two"]);
}

#[test]
fn a_section_folds_a_list_counting_its_gaps() {
    let list = list_of(
        7,
        None,
        1,
        vec![
            two_lines(10, "one"),
            two_lines(20, "two"),
            two_lines(30, "six"),
        ],
    );
    let held = TreeFrame {
        fold: true,
        ..at(0)
    };
    let more = theme::glyph(Symbol::MarkMore);
    let folded = draw(&list, 12, 5, 0, held).rows();
    let mark = format!("{more} 2 more");
    assert_eq!(folded, [" one title", " one", &mark, "", ""]);
    assert_eq!(draw(&list, 12, 8, 0, held).rows()[7], " six");
}

#[test]
fn a_pointed_item_is_one_block_from_edge_to_edge() {
    let boxed_ground = |id| {
        let ground = NodeKind::Box(BoxLayout {
            ground: Some(Ground {
                role: Role::Success,
                soft: false,
            }),
            ..BoxLayout::default()
        });
        holding(node(id, ground), vec![words(id + 1, "ok", Role::Default)])
    };
    let tall = |id: usize| {
        stack(
            id,
            1,
            vec![
                words(id + 1, "a line long enough to be cut", Role::Default),
                words(id + 2, "short", Role::Default),
                boxed_ground(id + 3),
            ],
        )
    };
    let list = |selected| list_of(7, selected, 1, vec![tall(10), tall(20), tall(30)]);
    // Each item is five rows, two of them blank, and stands six apart.
    let block = 6..11u16;
    in_both(|theme| {
        let hover = theme::color(Token::SurfaceHover);
        let selected = theme::color(Token::SurfaceSelected);
        let success = color(Role::Success);
        let on_the_cut_line = ViewHit::Node {
            node: 21,
            act: NodeAct::Read,
        };
        let pointed = |hit| TreeFrame {
            hovered: Some(hit),
            rested: 20,
            ..at(0)
        };
        for (chosen, held, ground) in [
            (None, pointed(on_row(7, 1)), hover),
            (None, pointed(on_the_cut_line), hover),
            (Some(1), at(0), selected),
        ] {
            let whole = draw(&list(chosen), 16, 17, 0, held);
            for y in 0..17 {
                for x in 0..16 {
                    let in_box = (x, y % 6) == (x, 4) && (1..15).contains(&x);
                    let expected = match (block.contains(&y), in_box) {
                        (_, true) => success,
                        (true, false) => ground,
                        (false, false) => Color::Reset,
                    };
                    assert_eq!(whole.bg(x, y), expected, "{theme} ({x}, {y})");
                }
            }
            let cut_above = draw(&list(chosen), 16, 3, 9, held);
            let cut_below = draw(&list(chosen), 16, 3, 5, held);
            for x in [0, 15] {
                assert_eq!(cut_above.bg(x, 0), ground, "{theme}: its last two rows");
                assert_eq!(cut_above.bg(x, 1), ground, "{theme}");
                assert_eq!(cut_above.bg(x, 2), Color::Reset, "{theme}: the gap");
                assert_eq!(cut_below.bg(x, 0), Color::Reset, "{theme}: the gap");
                assert_eq!(cut_below.bg(x, 1), ground, "{theme}");
                assert_eq!(cut_below.bg(x, 2), ground, "{theme}");
            }
        }
    });
}

/// Two rows of a list, each two rows tall with a button on its first.
fn rows_with_buttons() -> Node {
    let button = |id| {
        node(
            id,
            NodeKind::Button {
                label: "go".to_owned(),
                primary: false,
                focused: false,
            },
        )
    };
    let tall = |id: usize, said: &str| {
        stack(
            id,
            0,
            vec![
                row(
                    id + 1,
                    1,
                    Align::Start,
                    vec![growing(words(id + 2, said, Role::Default)), button(id + 3)],
                ),
                words(id + 4, "under it", Role::Default),
            ],
        )
    };
    holding(
        node(
            99,
            NodeKind::List {
                selected: None,
                empty: None,
                gap: 0,
            },
        ),
        vec![tall(10, "alpha"), tall(20, "beta")],
    )
}

/// The button in the second of [`rows_with_buttons`], under the pointer.
const ON_THE_BUTTON: ViewHit = ViewHit::Node {
    node: 23,
    act: NodeAct::Press,
};

#[test]
fn a_row_is_hovered_whole_while_the_pointer_is_on_what_it_holds() {
    let held = TreeFrame {
        hovered: Some(ON_THE_BUTTON),
        ..at(0)
    };
    let drawn = draw(&rows_with_buttons(), 20, 4, 0, held);
    let hover = theme::color(Token::SurfaceHover);
    let button = drawn.column_of(2, "go").expect("the button is drawn") - 2;
    for y in 0..4 {
        for x in 0..20 {
            let on_the_button = y == 2 && (button..button + 6).contains(&x);
            let lit = drawn.bg(x, y) == hover;
            assert_eq!(lit, y >= 2 && !on_the_button, "({x}, {y})");
        }
    }
}

/// In a section the row's text lights, and the button under the pointer
/// keeps the hover it drew itself: lifted with the row, its dark ink went
/// toward its own fill.
#[test]
fn a_sections_row_lights_around_the_button_under_the_pointer() {
    let held = TreeFrame {
        fold: true,
        hovered: Some(ON_THE_BUTTON),
        ..at(0)
    };
    let drawn = draw(&rows_with_buttons(), 20, 4, 0, held);
    let bright = theme::color(Token::TextBright);
    assert_eq!(drawn.fg(2, 0), theme::color(Token::TextSecondary));
    assert_eq!(drawn.fg(2, 2), bright, "beside the button");
    assert_eq!(drawn.fg(2, 3), bright, "and under it");
    let label = drawn.column_of(2, "go").expect("the button is drawn");
    assert_eq!(drawn.bg(label, 2), theme::color(Token::TextSecondary));
    assert_eq!(drawn.fg(label, 2), theme::color(Token::SurfaceBackground));
}

#[test]
fn an_empty_list_or_table_says_so_quietly() {
    in_both(|theme| {
        let list = node(
            0,
            NodeKind::List {
                selected: None,
                empty: Some("no phases yet".into()),
                gap: 0,
            },
        );
        let drawn = draw(&list, 20, 2, 0, at(0));
        assert_eq!(drawn.rows()[0], "no phases yet", "{theme}");
        assert_eq!(drawn.fg(0, 0), theme::color(Token::TextMuted), "{theme}");
        let table = node(
            0,
            NodeKind::Table {
                columns: vec!["phase".into()],
                empty: Some("nothing planned".into()),
                choosable: false,
                selected: None,
            },
        );
        assert_eq!(
            draw(&table, 20, 2, 0, at(0)).rows()[0],
            "nothing planned",
            "{theme}"
        );
    });
}

#[test]
fn a_table_lines_its_cells_up_under_their_headings() {
    in_both(|theme| {
        let line = |id: usize, phase: &str, plans: &str, state: &str| {
            row(
                id,
                0,
                Align::Start,
                vec![
                    words(id + 1, phase, Role::Default),
                    words(id + 2, plans, Role::Muted),
                    words(id + 3, state, Role::Success),
                ],
            )
        };
        let table = holding(
            node(
                0,
                NodeKind::Table {
                    columns: vec!["phase".into(), "plans".into(), "state".into()],
                    empty: None,
                    choosable: false,
                    selected: None,
                },
            ),
            vec![
                line(10, "1 setup the long phase", "3", "done"),
                line(20, "2 build", "12", "running"),
            ],
        );
        let drawn = draw(&table, 50, 4, 0, at(0));
        let rows = drawn.rows();
        assert_eq!(rows[1], "", "{theme}: a blank row under the headings");
        let plans = drawn.column_of(0, "plans").unwrap();
        let state = drawn.column_of(0, "state").unwrap();
        assert_eq!(plans, 24, "{theme}: the widest phase and the gap");
        assert_eq!(drawn.column_of(2, "3"), Some(plans), "{theme}");
        assert_eq!(drawn.column_of(3, "12"), Some(plans), "{theme}");
        assert_eq!(drawn.column_of(2, "done"), Some(state), "{theme}");
        assert_eq!(drawn.column_of(3, "running"), Some(state), "{theme}");
        assert_eq!(drawn.fg(0, 0), theme::color(Token::TextMuted), "{theme}");
        assert_eq!(drawn.fg(state, 3), color(Role::Success), "{theme}");
    });
}

/// Two columns over two rows, the second row three lines tall with a button
/// in its second cell.
fn runs(choosable: bool, selected: Option<usize>) -> Node {
    let button = NodeKind::Button {
        label: "go".to_owned(),
        primary: false,
        focused: false,
    };
    let kind = NodeKind::Table {
        columns: vec!["branch".into(), "state".into()],
        empty: None,
        choosable,
        selected,
    };
    let cells = |id, first, second| row(id, 0, Align::Start, vec![first, second]);
    holding(
        node(50, kind),
        vec![
            cells(
                1,
                words(2, "main", Role::Default),
                words(3, "ok", Role::Default),
            ),
            cells(
                10,
                stack(
                    11,
                    0,
                    vec![
                        words(12, "feature", Role::Default),
                        words(13, "by ana", Role::Default),
                        words(14, "today", Role::Default),
                    ],
                ),
                node(15, button),
            ),
        ],
    )
}

#[test]
fn a_choosable_table_reads_as_a_list_under_its_headings() {
    let hover = theme::color(Token::SurfaceHover);
    let selected = theme::color(Token::SurfaceSelected);
    let pointed = |hit| TreeFrame {
        hovered: Some(hit),
        ..at(0)
    };
    let table = runs(true, Some(0));
    assert_eq!(tree_height(&table, 24), 6);
    assert_eq!(tree_width(&table), tree_width(&runs(false, None)) + 2);
    let drawn = draw(&table, 24, 6, 0, pointed(on_row(50, 1)));
    let rows = drawn.rows();
    assert_eq!(rows[0], " branch   state");
    assert_eq!(rows[2], " main     ok");
    assert!(rows[3].starts_with(" feature "), "{rows:#?}");
    let button = drawn.column_of(3, "go").expect("the button is drawn") - 2;
    for x in 0..24 {
        for y in [0, 1] {
            assert_eq!(drawn.hit_at(x, y), None, "the headings answer nothing");
            assert_eq!(drawn.bg(x, y), Color::Reset);
        }
        assert_eq!(drawn.hit_at(x, 2), Some(on_row(50, 0)), "{x}");
        assert_eq!(drawn.bg(x, 2), selected, "{x}");
        for y in 3..6 {
            let on_the_button = y == 3 && (button..button + 6).contains(&x);
            let press = ViewHit::Node {
                node: 15,
                act: NodeAct::Press,
            };
            let hit = if on_the_button { press } else { on_row(50, 1) };
            assert_eq!(drawn.hit_at(x, y), Some(hit), "({x}, {y})");
            assert_eq!(drawn.bg(x, y) == hover, !on_the_button, "({x}, {y})");
        }
    }

    let in_section = TreeFrame {
        fold: true,
        ..pointed(on_row(50, 1))
    };
    let lifted = draw(&table, 24, 6, 0, in_section);
    assert_eq!(lifted.fg(1, 4), theme::color(Token::TextBright));
    for x in 0..button {
        for y in 0..6 {
            assert_eq!(lifted.bg(x, y), Color::Reset, "no ground at ({x}, {y})");
        }
    }

    let inert = draw(&runs(false, None), 24, 6, 0, pointed(on_row(50, 1)));
    assert_eq!(inert.rows()[0], "branch   state");
    assert_eq!(inert.rows()[2], "main     ok");
    assert_eq!(inert.bg(0, 4), Color::Reset);
    assert!(
        inert.hits.iter().all(|(_, hit)| !matches!(
            hit,
            ViewHit::Node {
                act: NodeAct::Row(_),
                ..
            }
        )),
        "a table that names neither answers nothing"
    );
}

#[test]
fn a_table_too_wide_gives_up_cells_from_its_widest_column() {
    let table = holding(
        node(
            0,
            NodeKind::Table {
                columns: vec!["name".into(), "n".into()],
                empty: None,
                choosable: false,
                selected: None,
            },
        ),
        vec![row(
            1,
            0,
            Align::Start,
            vec![
                words(2, "a very long name indeed", Role::Default),
                words(3, "42", Role::Default),
            ],
        )],
    );
    let drawn = draw(&table, 16, 3, 0, at(0));
    assert!(drawn.rows()[2].ends_with("  42"), "{:?}", drawn.rows());
}

#[test]
fn tabs_are_the_house_chips_and_each_answers_with_its_index() {
    in_both(|theme| {
        let tabs = node(
            4,
            NodeKind::Tabs {
                tabs: vec![tab("phases", true), tab("log", false), tab("plans", false)],
            },
        );
        let drawn = draw(&tabs, 40, 1, 0, at(0));
        assert_eq!(drawn.rows()[0], " phases  log  plans", "{theme}");
        assert_eq!(
            drawn.bg(1, 0),
            theme::color(Token::SurfaceRaised),
            "{theme}"
        );
        assert_eq!(drawn.fg(1, 0), theme::color(Token::TextBright), "{theme}");
        assert_eq!(drawn.fg(9, 0), theme::color(Token::TextMuted), "{theme}");
        for (x, index) in [
            (0u16, 0usize),
            (3, 0),
            (7, 0),
            (8, 1),
            (12, 1),
            (13, 2),
            (19, 2),
        ] {
            assert_eq!(
                drawn.hit_at(x, 0),
                Some(ViewHit::Node {
                    node: 4,
                    act: NodeAct::Tab(index)
                }),
                "{theme}: at {x}"
            );
        }
        assert_eq!(drawn.hit_at(20, 0), None, "{theme}: past the last tab");
    });
}

#[test]
fn a_tab_at_rest_brightens_under_the_pointer_and_keeps_its_weight() {
    let tabs = node(
        4,
        NodeKind::Tabs {
            tabs: vec![tab("phases", true), tab("log", false)],
        },
    );
    let held = TreeFrame {
        hovered: Some(ViewHit::Node {
            node: 4,
            act: NodeAct::Tab(1),
        }),
        ..at(0)
    };
    let drawn = draw(&tabs, 40, 1, 0, held);
    assert_eq!(drawn.fg(9, 0), theme::color(Token::TextBright));
    assert!(!drawn.buffer[(9, 0)].modifier.contains(Modifier::BOLD));
}

#[test]
fn tabs_wider_than_the_room_draw_only_the_ones_that_fit_whole() {
    let tabs = node(
        4,
        NodeKind::Tabs {
            tabs: vec![tab("phases", true), tab("log", false), tab("plans", false)],
        },
    );
    let drawn = draw(&tabs, 14, 1, 0, at(0));
    assert_eq!(drawn.rows()[0], " phases  log");
    assert_eq!(drawn.hits.len(), 2);
}

#[test]
fn tabs_that_do_not_fit_keep_the_chosen_one() {
    let labels = ["open", "merged", "closed", "mine"];
    let strip = |chosen: usize| {
        let tabs = labels.iter().enumerate();
        node(
            4,
            NodeKind::Tabs {
                tabs: tabs
                    .map(|(index, label)| tab(label, index == chosen))
                    .collect(),
            },
        )
    };
    let hit = |index| ViewHit::Node {
        node: 4,
        act: NodeAct::Tab(index),
    };
    // Its right first, then its left.
    let drawn = draw(&strip(1), 18, 1, 0, at(0));
    assert_eq!(drawn.rows()[0], " merged  closed +2");
    assert_eq!(drawn.hit_at(1, 0), Some(hit(1)));
    assert_eq!(drawn.hit_at(9, 0), Some(hit(2)));
    assert_eq!(drawn.hit_at(17, 0), None, "the count is no target");
    assert_eq!(drawn.fg(16, 0), theme::color(Token::TextFaint));
    let drawn = draw(&strip(3), 14, 1, 0, at(0));
    assert_eq!(drawn.rows()[0], " closed  mine");

    for width in 0..=40u16 {
        for chosen in 0..labels.len() {
            let drawn = draw(&strip(chosen), width, 1, 0, at(0));
            let stands = drawn.hits.iter().any(|(_, own)| *own == hit(chosen));
            assert_eq!(stands, width > 2, "{width}, {chosen}: {:?}", drawn.rows());
            assert!(drawn.hits.iter().all(|(rect, _)| rect.right() <= width));

            // The header's strip, in the same room less what parts them,
            // keeps to the same rule.
            let widths: Vec<u16> = labels.iter().map(|label| label.len() as u16 + 2).collect();
            let range = strip::standing(widths.len(), chosen, 0, width, |index| widths[index]);
            let whole = drawn.hits.iter().filter(|(rect, _)| rect.width > 2).count();
            if width > 2 {
                assert_eq!(whole, range.len(), "{width}, {chosen}");
            }
        }
    }
}

#[test]
fn a_toggle_says_its_state_and_its_whole_width_flips_it() {
    in_both(|theme| {
        let on = node(
            5,
            NodeKind::Toggle {
                label: "auto".into(),
                on: true,
                focused: false,
            },
        );
        let drawn = draw(&on, 20, 1, 0, at(0));
        let mark = theme::glyph(Symbol::MarkToggleOn);
        assert_eq!(drawn.rows()[0], format!("{mark} auto"), "{theme}");
        assert_eq!(drawn.fg(0, 0), theme::color(Token::Accent), "{theme}");
        let flip = Some(ViewHit::Node {
            node: 5,
            act: NodeAct::Toggle,
        });
        assert_eq!(drawn.hit_at(0, 0), flip, "{theme}");
        assert_eq!(drawn.hit_at(5, 0), flip, "{theme}");
        assert_eq!(drawn.hit_at(6, 0), None, "{theme}");

        let off = node(
            5,
            NodeKind::Toggle {
                label: "auto".into(),
                on: false,
                focused: false,
            },
        );
        let mark = theme::glyph(Symbol::MarkToggleOff);
        assert_eq!(
            draw(&off, 20, 1, 0, at(0)).rows()[0],
            format!("{mark} auto"),
            "{theme}"
        );
    });
}

#[test]
fn a_button_is_the_house_button_and_a_click_anywhere_on_it_presses_it() {
    in_both(|theme| {
        let button = node(
            6,
            NodeKind::Button {
                label: "next".into(),
                primary: false,
                focused: false,
            },
        );
        let drawn = draw(&button, 20, 1, 0, at(0));
        assert_eq!(drawn.rows()[0], "  next", "{theme}");
        let press = Some(ViewHit::Node {
            node: 6,
            act: NodeAct::Press,
        });
        for x in 0..8 {
            assert_eq!(drawn.hit_at(x, 0), press, "{theme}: at {x}");
        }
        assert_eq!(drawn.hit_at(8, 0), None, "{theme}");
        assert_eq!(
            drawn.fg(2, 0),
            theme::color(Token::TextSecondary),
            "{theme}"
        );
    });
}

/// A button or a toggle with focus reads as such beside one at rest, one
/// under the pointer and the primary one, and takes no more room for it.
#[test]
fn a_focused_button_and_toggle_are_told_from_every_other() {
    in_both(|theme| {
        let button = |primary, focused| {
            node(
                6,
                NodeKind::Button {
                    label: "next".into(),
                    primary,
                    focused,
                },
            )
        };
        let toggle = |focused| {
            node(
                6,
                NodeKind::Toggle {
                    label: "auto".into(),
                    on: false,
                    focused,
                },
            )
        };
        let pointed = |act| TreeFrame {
            hovered: Some(ViewHit::Node { node: 6, act }),
            ..at(0)
        };
        let look = |node: &Node, held| {
            let drawn = draw(node, 20, 1, 0, held);
            (drawn.rows(), drawn.fg(2, 0), drawn.bg(2, 0))
        };
        let focused = look(&button(false, true), at(0));
        assert_eq!(focused.2, theme::color(Token::Accent), "{theme}");
        assert_eq!(look(&button(true, true), at(0)), focused, "{theme}");
        for other in [
            look(&button(false, false), at(0)),
            look(&button(true, false), at(0)),
            look(&button(false, false), pointed(NodeAct::Press)),
        ] {
            assert_eq!(other.0, focused.0, "{theme}");
            assert_ne!(other.2, focused.2, "{theme}");
        }
        let focused = look(&toggle(true), at(0));
        assert_eq!(focused.1, theme::color(Token::TextBright), "{theme}");
        assert_eq!(focused.2, theme::color(Token::SurfaceSelected), "{theme}");
        for other in [
            look(&toggle(false), at(0)),
            look(&toggle(false), pointed(NodeAct::Toggle)),
        ] {
            assert_eq!(other.0, focused.0, "{theme}");
            assert_ne!(other.2, focused.2, "{theme}");
        }
    });
}

#[test]
fn a_button_under_the_pointer_fills_the_way_a_hovered_offer_does() {
    let button = node(
        6,
        NodeKind::Button {
            label: "next".into(),
            primary: false,
            focused: false,
        },
    );
    let held = TreeFrame {
        hovered: Some(ViewHit::Node {
            node: 6,
            act: NodeAct::Press,
        }),
        ..at(0)
    };
    let drawn = draw(&button, 20, 1, 0, held);
    assert_eq!(drawn.bg(2, 0), theme::color(Token::TextSecondary));
}

#[test]
fn a_busy_activity_moves_with_the_clock_and_an_idle_one_does_not() {
    in_both(|theme| {
        let busy = node(0, NodeKind::Activity { busy: true });
        let first = draw(&busy, 4, 1, 0, at(0));
        let next = draw(&busy, 4, 1, 0, at(ACTIVITY_FRAME_MS));
        assert_eq!(
            first.rows()[0],
            theme::frame(Symbol::ActivityBusy, 0),
            "{theme}"
        );
        assert_ne!(first.rows()[0], next.rows()[0], "{theme}: the next frame");
        assert!(first.tree.animates, "{theme}");
        assert_eq!(
            first.fg(0, 0),
            theme::color(Token::StateInFlight),
            "{theme}"
        );

        let idle = node(0, NodeKind::Activity { busy: false });
        let still = draw(&idle, 4, 1, 0, at(0));
        assert_eq!(
            still.rows()[0],
            theme::glyph(Symbol::ActivityIdle),
            "{theme}"
        );
        assert_eq!(
            still.rows(),
            draw(&idle, 4, 1, 0, at(ACTIVITY_FRAME_MS)).rows(),
            "{theme}"
        );
        assert!(!still.tree.animates, "{theme}");
    });
}

#[test]
fn elapsed_is_said_in_the_fewest_characters_and_ticks() {
    assert_eq!(elapsed(0, 12_000), "12s");
    assert_eq!(elapsed(0, 252_000), "4m12s");
    assert_eq!(elapsed(0, 3_840_000), "1h04m");
    assert_eq!(elapsed(0, 2 * 86_400_000 + 3 * 3_600_000), "2d03h");
    assert_eq!(elapsed(10_000, 0), "0s", "a start in the future is now");

    in_both(|theme| {
        let since = node(
            0,
            NodeKind::Elapsed {
                since_ms: Some(1_000_000),
                until_ms: None,
                role: Role::Muted,
            },
        );
        let drawn = draw(&since, 10, 1, 0, at(1_252_000));
        assert_eq!(drawn.rows()[0], "4m12s", "{theme}");
        assert_eq!(drawn.fg(0, 0), color(Role::Muted), "{theme}");
        assert_eq!(
            draw(&since, 10, 1, 0, at(1_253_000)).rows()[0],
            "4m13s",
            "{theme}"
        );
        assert!(drawn.tree.animates, "{theme}");

        let never = node(
            0,
            NodeKind::Elapsed {
                since_ms: None,
                until_ms: None,
                role: Role::Muted,
            },
        );
        assert_eq!(draw(&never, 10, 1, 0, at(0)).rows()[0], "", "{theme}");
    });
}

#[test]
fn a_countdown_is_said_as_a_clock_and_stops_at_nought() {
    assert_eq!(countdown(1_500_000, 2_000), "24:58");
    assert_eq!(
        countdown(1_500_000, 1_499_500),
        "0:01",
        "a second begun is left"
    );
    assert_eq!(countdown(3_725_000, 0), "1:02:05");
    assert_eq!(countdown(0, 10_000), "0:00", "an end gone by is over");

    in_both(|theme| {
        let until = node(
            0,
            NodeKind::Elapsed {
                since_ms: Some(0),
                until_ms: Some(1_500_000),
                role: Role::Warning,
            },
        );
        let drawn = draw(&until, 10, 1, 0, at(2_000));
        assert_eq!(
            drawn.rows()[0],
            "24:58",
            "{theme}: `until` wins over `since`"
        );
        assert_eq!(drawn.fg(0, 0), color(Role::Warning), "{theme}");
        assert!(drawn.tree.animates, "{theme}");
    });
}

#[test]
fn digits_draw_their_figure_five_rows_tall_and_a_countdown_ticks() {
    in_both(|theme| {
        let figure = node(
            0,
            NodeKind::Digits {
                text: "25:00".into(),
                until_ms: None,
                role: Role::Info,
            },
        );
        assert_eq!((tree_width(&figure), tree_height(&figure, 40)), (17, 5));
        let drawn = draw(&figure, 20, 5, 0, at(0));
        assert_eq!(drawn.rows()[0].trim_end(), "███ ███   ███ ███", "{theme}");
        assert_eq!(drawn.rows()[4].trim_end(), "███ ███   ███ ███", "{theme}");
        assert_eq!(drawn.fg(0, 0), color(Role::Info), "{theme}");
        assert!(!drawn.tree.animates, "{theme}: a figure stands still");

        let left = node(
            0,
            NodeKind::Digits {
                text: String::new(),
                until_ms: Some(1_100_000),
                role: Role::Warning,
            },
        );
        assert_eq!(tree_height(&left, 40), 5);
        let drawn = draw(&left, 20, 5, 0, at(0));
        assert_eq!(
            drawn.rows()[0].trim_end(),
            " █  ███   ███ ███",
            "{theme}: 18:20"
        );
        assert_eq!(drawn.fg(1, 0), color(Role::Warning), "{theme}");
        assert!(drawn.tree.animates, "{theme}");
    });
}

#[test]
fn a_log_draws_a_line_a_row_and_a_notice_in_its_role() {
    in_both(|theme| {
        let log = node(
            0,
            NodeKind::Log {
                lines: vec![
                    Span::new("plan 1 written", Role::Muted),
                    Span::new("plan 2 failed", Role::Danger),
                ],
            },
        );
        let drawn = draw(&log, 20, 2, 0, at(0));
        assert_eq!(drawn.rows(), ["plan 1 written", "plan 2 failed"], "{theme}");
        assert_eq!(drawn.fg(0, 1), color(Role::Danger), "{theme}");

        let notice = node(
            0,
            NodeKind::Notice {
                text: "folded at 500 nodes".into(),
                role: Role::Warning,
            },
        );
        let drawn = draw(&notice, 30, 1, 0, at(0));
        assert_eq!(drawn.rows()[0], "folded at 500 nodes", "{theme}");
        assert_eq!(drawn.fg(0, 0), color(Role::Warning), "{theme}");
    });
}

#[test]
fn a_withheld_surface_says_why_inset_as_rows_are_and_answers_with_review() {
    let withheld = node(
        3,
        NodeKind::Withheld {
            text: "needs consent".into(),
        },
    );
    let drawn = draw(&withheld, 30, 1, 0, at(0));
    let row = &drawn.rows()[0];
    assert!(
        row.starts_with(" needs consent"),
        "inset as a list's rows: {row:?}"
    );
    assert!(row.trim_end().ends_with("review"), "{row:?}");
    assert_eq!(drawn.fg(1, 0), color(Role::Warning));
    assert_eq!(
        drawn.hit_at(5, 0),
        Some(ViewHit::Node {
            node: 3,
            act: NodeAct::Review,
        }),
        "the whole row answers"
    );
}

/// A section's list reads as the sidebar's own rows: no ground, its text
/// held back at rest, and the row under the pointer lit in its own hue.
#[test]
fn a_sections_list_rows_take_no_ground_and_light_under_the_pointer() {
    let list = holding(
        node(
            9,
            NodeKind::List {
                selected: None,
                empty: None,
                gap: 0,
            },
        ),
        vec![
            words(1, "extension view engine", Role::Default),
            words(2, "doctor delivery", Role::Default),
        ],
    );
    let second = ViewHit::Node {
        node: 9,
        act: NodeAct::Row(1),
    };
    let in_section = |hovered| TreeFrame {
        fold: true,
        ..TreeFrame::now(hovered)
    };
    let drawn = draw(&list, 30, 2, 0, in_section(Some(second)));
    assert_eq!(
        drawn.fg(2, 0),
        theme::color(Token::TextSecondary),
        "held back at rest"
    );
    assert_eq!(
        drawn.fg(2, 1),
        theme::color(Token::TextBright),
        "lit under the pointer"
    );
    for row in 0..2 {
        for x in 0..30 {
            assert_eq!(drawn.bg(x, row), Color::Reset, "no ground at ({x}, {row})");
        }
    }
}

#[test]
fn scrolling_skips_rows_from_the_top_and_hits_follow_what_is_drawn() {
    let list = holding(
        node(
            9,
            NodeKind::List {
                selected: None,
                empty: None,
                gap: 0,
            },
        ),
        (0..10)
            .map(|index| words(index + 1, &format!("row {index}"), Role::Default))
            .collect(),
    );
    let drawn = draw(&list, 12, 3, 4, at(0));
    assert_eq!(drawn.rows(), [" row 4", " row 5", " row 6"]);
    assert_eq!(drawn.hits.len(), 3, "no hit for a row out of sight");
    assert_eq!(
        drawn.hit_at(1, 0),
        Some(ViewHit::Node {
            node: 9,
            act: NodeAct::Row(4)
        })
    );
    assert!(!drawn.tree.at_end);

    // Scrolled past the end, the window settles on the last page.
    let past = draw(&list, 12, 3, 40, at(0));
    assert_eq!(past.rows(), [" row 7", " row 8", " row 9"]);
    assert!(past.tree.at_end);
}

#[test]
fn nothing_is_drawn_outside_the_area_it_was_given() {
    let root = stack(
        0,
        0,
        vec![
            words(1, "a line much wider than its area", Role::Default),
            node(
                2,
                NodeKind::Button {
                    label: "a wide button".into(),
                    primary: false,
                    focused: false,
                },
            ),
            words(3, "below", Role::Default),
        ],
    );
    let mut terminal = Terminal::new(TestBackend::new(20, 6)).unwrap();
    let mut hits = Vec::new();
    terminal
        .draw(|frame| {
            render_tree(frame, Rect::new(2, 1, 10, 2), 0, &root, at(0), &mut hits);
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    for y in 0..6u16 {
        for x in 0..20u16 {
            let inside = (2..12).contains(&x) && (1..3).contains(&y);
            if !inside {
                assert_eq!(buffer[(x, y)].symbol(), " ", "drawn at ({x}, {y})");
            }
        }
    }
    assert!(
        hits.iter()
            .all(|(rect, _)| rect.right() <= 12 && rect.bottom() <= 3)
    );
}

#[test]
fn a_folded_tree_draws_whole_nodes_and_says_how_many_more() {
    in_both(|theme| {
        let root = stack(
            0,
            0,
            (0..6)
                .map(|index| words(index + 1, &format!("item {index}"), Role::Default))
                .collect(),
        );
        let held = TreeFrame {
            fold: true,
            ..at(0)
        };
        let drawn = draw(&root, 20, 4, 0, held);
        let more = theme::glyph(Symbol::MarkMore);
        assert_eq!(
            drawn.rows(),
            ["item 0", "item 1", "item 2", &format!("{more} 3 more")],
            "{theme}"
        );
        assert_eq!(drawn.fg(0, 3), theme::color(Token::TextMuted), "{theme}");

        // A two-row child that does not fit whole is left out, not cut.
        let tall = stack(
            0,
            0,
            vec![
                words(1, "one", Role::Default),
                stack(
                    2,
                    0,
                    vec![
                        words(3, "two a", Role::Default),
                        words(4, "two b", Role::Default),
                    ],
                ),
                words(5, "three", Role::Default),
            ],
        );
        let drawn = draw(&tall, 20, 3, 0, held);
        assert_eq!(
            drawn.rows(),
            ["one", &format!("{more} 2 more"), ""],
            "{theme}"
        );
    });
}

#[test]
fn a_tree_section_folds_inside_its_rows_with_the_column_inset() {
    let section = Section {
        title: "gsd".into(),
        tree: Some(stack(
            0,
            0,
            (0..8)
                .map(|index| words(index + 1, &format!("phase {index}"), Role::Default))
                .collect(),
        )),
        ..Section::default()
    };
    let mut terminal = Terminal::new(TestBackend::new(24, 5)).unwrap();
    let mut hits = Vec::new();
    terminal
        .draw(|frame| {
            let mut rows = crate::ui::Rows::over(frame.area());
            render_section(
                frame,
                &section,
                &mut rows,
                SectionState::default(),
                &mut hits,
            );
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    let rows: Vec<String> = (0..5u16)
        .map(|y| {
            (0..24u16)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect();
    let more = theme::glyph(Symbol::MarkMore);
    assert!(rows[0].contains("gsd"), "{rows:?}");
    assert_eq!(
        rows[1..],
        [
            " phase 0",
            " phase 1",
            " phase 2",
            &format!(" {more} 5 more")
        ]
    );
    assert_eq!(
        crate::ui::extension_view::tree_section_height(section.tree.as_ref().unwrap(), 24),
        9
    );
}

#[test]
fn a_surface_is_headed_by_its_own_title_and_nothing_else() {
    in_both(|theme| {
        let mut terminal = Terminal::new(TestBackend::new(40, 3)).unwrap();
        let mut left = Rect::default();
        terminal
            .draw(|frame| {
                left = render_title(frame, frame.area(), "Contributions");
            })
            .unwrap();
        let buffer = terminal.backend().buffer();
        let row: String = (0..40u16).map(|x| buffer[(x, 0)].symbol()).collect();
        assert_eq!(
            row.trim_end(),
            " Contributions",
            "{theme}: no plugin, no marketplace"
        );
        assert_eq!(buffer[(1, 0)].fg, theme::color(Token::TextMuted), "{theme}");
        assert_ne!(
            buffer[(39, 0)].bg,
            theme::color(Token::SurfaceRaisedSubtle),
            "{theme}: no strip of its own"
        );
        assert_eq!(left, Rect::new(0, 1, 40, 2), "{theme}");
    });
}

/// The board the `gsd-band` plugin draws, built by hand: a header with
/// what is under way, a six-part bar, tabs, a table of phases with their
/// marks, pips and state, and the actions under it.
#[test]
fn a_gsd_band_board_draws_every_part_and_answers_every_control() {
    let phase = |id: usize, name: &str, marks: Vec<Role>, done: u16, state: (&str, Role)| {
        row(
            id,
            0,
            Align::Start,
            vec![
                words(id + 1, name, Role::Default),
                node(id + 2, NodeKind::Marks(marks)),
                node(id + 3, NodeKind::Pips { done, total: 4 }),
                node(
                    id + 4,
                    NodeKind::Badge {
                        text: state.0.into(),
                        role: state.1,
                    },
                ),
            ],
        )
    };
    let board = stack(
        0,
        1,
        vec![
            row(
                1,
                1,
                Align::Start,
                vec![
                    growing(words(2, "gsd-band · milestone 3", Role::Bright)),
                    node(3, NodeKind::Activity { busy: true }),
                    node(
                        4,
                        NodeKind::Elapsed {
                            since_ms: Some(0),
                            until_ms: None,
                            role: Role::Muted,
                        },
                    ),
                ],
            ),
            growing(node(
                5,
                NodeKind::Progress {
                    line: false,
                    segments: vec![
                        segment(19, 1000, Role::Success),
                        segment(12, 800, Role::Success),
                        segment(8, 400, Role::Warning),
                        segment(6, 0, Role::Muted),
                        segment(4, 0, Role::Muted),
                        segment(2, 0, Role::Muted),
                    ],
                },
            )),
            node(
                6,
                NodeKind::Tabs {
                    tabs: vec![tab("phases", true), tab("log", false)],
                },
            ),
            holding(
                node(
                    7,
                    NodeKind::Table {
                        columns: vec!["phase".into(), "dpe".into(), "plans".into(), "state".into()],
                        empty: None,
                        choosable: false,
                        selected: None,
                    },
                ),
                vec![
                    phase(
                        10,
                        "1 discovery",
                        vec![Role::Success; 3],
                        4,
                        ("done", Role::Success),
                    ),
                    phase(
                        20,
                        "2 engine",
                        vec![Role::Success, Role::Warning, Role::Muted],
                        2,
                        ("partial", Role::Warning),
                    ),
                ],
            ),
            row(
                30,
                2,
                Align::Start,
                vec![
                    node(
                        31,
                        NodeKind::Button {
                            label: "next".into(),
                            primary: false,
                            focused: false,
                        },
                    ),
                    node(
                        32,
                        NodeKind::Toggle {
                            label: "auto".into(),
                            on: false,
                            focused: false,
                        },
                    ),
                ],
            ),
        ],
    );
    in_both(|theme| {
        let drawn = draw(&board, 60, 14, 0, at(252_000));
        let rows = drawn.rows();
        assert!(
            rows[0].starts_with("gsd-band · milestone 3"),
            "{theme}: {rows:#?}"
        );
        assert!(rows[0].ends_with("4m12s"), "{theme}: {rows:#?}");
        let full = theme::frames(Symbol::ProgressFill).last().cloned().unwrap();
        assert!(rows[2].starts_with(&full), "{theme}: {rows:#?}");
        assert_eq!(drawn.fg(0, 2), color(Role::Success), "{theme}");
        assert_eq!(rows[4], " phases  log", "{theme}");
        assert!(rows[6].starts_with("phase"), "{theme}: {rows:#?}");
        assert_eq!(
            drawn.column_of(8, "done"),
            drawn.column_of(9, "partial"),
            "{theme}: {rows:#?}"
        );
        assert_eq!(
            drawn.column_of(6, "state"),
            drawn.column_of(8, "done").map(|x| x - 1)
        );
        assert!(
            rows[11].contains("next") && rows[11].contains("auto"),
            "{theme}: {rows:#?}"
        );
        let controls: Vec<ViewHit> = drawn.hits.iter().map(|(_, hit)| *hit).collect();
        for act in [
            ViewHit::Node {
                node: 6,
                act: NodeAct::Tab(0),
            },
            ViewHit::Node {
                node: 6,
                act: NodeAct::Tab(1),
            },
            ViewHit::Node {
                node: 31,
                act: NodeAct::Press,
            },
            ViewHit::Node {
                node: 32,
                act: NodeAct::Toggle,
            },
        ] {
            assert!(controls.contains(&act), "{theme}: {act:?} in {controls:?}");
        }
        assert!(drawn.tree.animates, "{theme}");
    });
}

/// The first row a ten-row room shows from `scroll` once the chosen row of
/// the list is brought into sight, and what it then draws. The list stands
/// under a line, in a bordered box; its rows are three tall, but `tall`.
fn sighted(chosen: Option<usize>, scroll: usize, tall: usize) -> (usize, Vec<String>) {
    let (drawn, rows) = seeking(chosen, scroll, tall, true);
    assert!(!drawn.chosen_hidden || chosen.is_none(), "{rows:#?}");
    (drawn.bar.expect("it overflows").1, rows)
}

fn seeking(
    chosen: Option<usize>,
    scroll: usize,
    tall: usize,
    bring: bool,
) -> (TreeDrawn, Vec<String>) {
    let row = |index: usize| {
        let first = 100 * (index + 1);
        let lines = if index == tall { 14 } else { 3 };
        stack(
            first,
            0,
            (0..lines)
                .map(|line| {
                    words(
                        first + line + 1,
                        &format!("row {index} line {line}"),
                        Role::Default,
                    )
                })
                .collect(),
        )
    };
    let mut list = node(
        2,
        NodeKind::List {
            selected: chosen,
            empty: None,
            gap: 0,
        },
    );
    list.children = (0..8).map(row).collect();
    let mut framed = node(
        3,
        NodeKind::Box(BoxLayout {
            border: Some(Border {
                style: BorderStyle::Line,
                role: Role::Muted,
            }),
            ..BoxLayout::default()
        }),
    );
    framed.children = vec![list];
    let root = stack(0, 0, vec![words(1, "above", Role::Default), framed]);
    let mut terminal = Terminal::new(TestBackend::new(30, 12)).unwrap();
    let mut drawn = TreeDrawn::default();
    terminal
        .draw(|frame| {
            drawn = render_tree_content(
                frame,
                Rect::new(0, 0, 29, 12),
                TreeContent {
                    heading: "",
                    scroll,
                    head: 0,
                    sight: Some(Sight {
                        of: Sought::ChosenRow(2),
                        bring,
                    }),
                    root: &root,
                },
                &[],
                TEXT_PADDING,
                at(0),
                &mut Vec::new(),
            );
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    let rows = (0..12)
        .map(|y| (0..29).map(|x| buffer[(x, y)].symbol()).collect())
        .collect();
    (drawn, rows)
}

/// Two rows stand over the list: the line, and the box's border.
#[test]
fn the_chosen_row_of_a_list_is_brought_into_sight_by_the_least_scroll() {
    const NONE: usize = usize::MAX;
    let (first, rows) = sighted(Some(5), 0, NONE);
    assert_eq!(first, 2 + 6 * 3 - 10, "its last line is the last shown");
    assert!(rows[10].contains("row 5 line 2"), "{rows:#?}");
    let (first, rows) = sighted(Some(1), 20, NONE);
    assert_eq!(first, 2 + 3, "its first line is the first shown");
    assert!(rows[1].contains("row 1 line 0"), "{rows:#?}");
    assert_eq!(sighted(Some(3), 7, NONE).0, 7, "in sight already");
    assert_eq!(sighted(None, 7, NONE).0, 7, "none chosen");
    let (first, rows) = sighted(Some(2), 0, 2);
    assert_eq!(first, 2 + 2 * 3, "taller than the room, from its top");
    assert!(rows[1].contains("row 2 line 0"), "{rows:#?}");
}

#[test]
fn a_chosen_row_cut_at_an_edge_or_past_it_is_hidden() {
    const NONE: usize = usize::MAX;
    let hidden = |chosen, scroll| seeking(chosen, scroll, NONE, false).0.chosen_hidden;
    // The third row stands on the tree's ninth to eleventh.
    assert!(hidden(Some(2), 0), "its last line under the edge");
    assert!(!hidden(Some(2), 1), "whole at the end");
    assert!(!hidden(Some(2), 8), "whole at the start");
    assert!(hidden(Some(2), 9), "its first line over the edge");
    assert!(hidden(Some(7), 0), "past the end");
}

#[test]
fn a_tree_view_wears_the_standard_scrollbar_when_it_overflows() {
    let root = stack(
        0,
        0,
        (0..30)
            .map(|index| words(index + 1, &format!("line {index}"), Role::Default))
            .collect(),
    );
    let mut terminal = Terminal::new(TestBackend::new(30, 10)).unwrap();
    let mut hits = Vec::new();
    let mut drawn = TreeDrawn::default();
    terminal
        .draw(|frame| {
            drawn = render_tree_content(
                frame,
                Rect::new(0, 0, 29, 10),
                TreeContent {
                    heading: "board",
                    scroll: 0,
                    head: 0,
                    sight: None,
                    root: &root,
                },
                &[],
                TEXT_PADDING,
                at(0),
                &mut hits,
            );
        })
        .unwrap();
    assert!(drawn.bar.is_some());
    assert!(
        hits.iter()
            .any(|(_, hit)| *hit == ViewHit::DragContentScrollbar)
    );
    let buffer = terminal.backend().buffer();
    let heading: String = (0..5u16).map(|x| buffer[(x, 0)].symbol()).collect();
    assert_eq!(heading, "board");
}

#[test]
fn a_text_a_row_squeezes_to_nothing_takes_no_rows_and_folds_nothing_away() {
    // The gsd band's header in a sidebar's width: its growing title is
    // left no cells by the controls beside it.
    let title = growing(node(
        1,
        NodeKind::Text {
            spans: vec![Span::new("GSD · v1.23 Assistente do lojista", Role::Muted)],
            truncate: false,
            still: false,
            link: None,
        },
    ));
    let header = row(
        0,
        0,
        Align::Center,
        vec![
            node(2, NodeKind::Activity { busy: false }),
            title,
            node(
                3,
                NodeKind::Tabs {
                    tabs: vec![tab("Phases", true), tab("Log", false)],
                },
            ),
            node(
                4,
                NodeKind::Button {
                    label: "clear".into(),
                    primary: false,
                    focused: false,
                },
            ),
            node(
                5,
                NodeKind::Button {
                    label: "▶ run phase 12".into(),
                    primary: false,
                    focused: false,
                },
            ),
        ],
    );
    assert_eq!(row_widths(&header.children, 0, Align::Center, 25).1[1], 0);
    assert_eq!(height(&header, 25), 1);

    let band = stack(
        6,
        0,
        vec![header, words(7, "Catálogo de ajuda", Role::Default)],
    );
    let folding = TreeFrame {
        fold: true,
        ..at(0)
    };
    let rows = draw(&band, 25, 4, 0, folding).rows();
    assert!(rows[1].contains("Catálogo de ajuda"), "{rows:#?}");
}

fn gauge_node(id: usize, label: &str, filled: u16, role: Role) -> Node {
    node(
        id,
        NodeKind::Gauge {
            label: label.into(),
            filled,
            role,
        },
    )
}

#[test]
fn gauges_in_a_stack_share_their_label_column_and_say_their_percent() {
    in_both(|theme| {
        let root = stack(
            0,
            0,
            vec![
                gauge_node(1, "Opus", 620, Role::Info),
                gauge_node(2, "Sonnet", 930, Role::Danger),
            ],
        );
        let drawn = draw(&root, 40, 2, 0, at(0));
        let rows = drawn.rows();
        assert!(
            rows[0].ends_with(" 62%") && rows[1].ends_with(" 93%"),
            "{theme}: {rows:#?}"
        );
        let bar_start = |row: &str| {
            row.char_indices()
                .find(|(_, ch)| !ch.is_alphanumeric() && *ch != ' ')
                .map(|(at, _)| row[..at].chars().count())
        };
        assert_eq!(
            bar_start(&rows[0]),
            bar_start(&rows[1]),
            "{theme}: {rows:#?}"
        );
        assert_eq!(drawn.fg(39, 1), color(Role::Danger), "{theme}");
    });
}

#[test]
fn a_sparkline_scales_to_its_largest_and_bars_stack_from_the_bottom() {
    in_both(|theme| {
        let levels = theme::frames(Symbol::ChartLevel);
        let spark = node(
            0,
            NodeKind::Chart {
                kind: uze_extensions::view::ChartKind::Sparkline,
                levels: vec![125, 500, 1000, 0],
                height: 1,
                role: Role::Accent,
            },
        );
        let row = draw(&spark, 4, 1, 0, at(0)).rows()[0].clone();
        let cells: Vec<String> = row.chars().map(String::from).collect();
        assert_eq!(cells[0], levels[0], "{theme}: the lowest level above empty");
        assert_eq!(cells[2], *levels.last().unwrap(), "{theme}: the tallest");
        let bars = node(
            0,
            NodeKind::Chart {
                kind: uze_extensions::view::ChartKind::Bar,
                levels: vec![1000, 500, 0],
                height: 2,
                role: Role::Info,
            },
        );
        let rows = draw(&bars, 3, 2, 0, at(0)).rows();
        let full = levels.last().unwrap();
        assert!(rows[0].starts_with(full.as_str()), "{theme}: {rows:#?}");
        assert!(
            rows[1].starts_with(&format!("{full}{full}")),
            "{theme}: {rows:#?}"
        );
        let zeros = node(
            0,
            NodeKind::Chart {
                kind: uze_extensions::view::ChartKind::Sparkline,
                levels: vec![0, 0],
                height: 1,
                role: Role::Info,
            },
        );
        assert_eq!(
            draw(&zeros, 4, 1, 0, at(0)).rows()[0],
            "",
            "{theme}: nothing to draw"
        );
    });
}

#[test]
fn a_grid_reflows_its_tiles_with_the_width() {
    let tile = |id: usize| words(id, &format!("tile {id}"), Role::Default);
    let mut grid = node(0, NodeKind::Grid { gap: 2 });
    grid.min_width = 20;
    grid.children = (1..=4).map(tile).collect();
    let narrow = draw(&grid, 44, 3, 0, at(0)).rows();
    assert!(
        narrow[0].contains("tile 1") && narrow[0].contains("tile 2"),
        "{narrow:#?}"
    );
    assert!(
        narrow[2].contains("tile 3"),
        "two rows with a gap: {narrow:#?}"
    );
    let wide = draw(&grid, 90, 1, 0, at(0)).rows();
    assert!(wide[0].contains("tile 4"), "one row of four: {wide:#?}");
}

#[test]
fn details_align_their_keys_and_code_is_cut_not_wrapped() {
    let entry = |id, key: &str, value: &str| {
        node(
            id,
            NodeKind::Entry {
                key: key.into(),
                value: value.into(),
                role: Role::Default,
            },
        )
    };
    let mut details = node(0, NodeKind::Details);
    details.children = vec![entry(1, "Plan", "Max 5x"), entry(2, "Resets in", "1h54m")];
    let rows = draw(&details, 30, 2, 0, at(0)).rows();
    assert_eq!(rows[0].find("Max"), rows[1].find("1h54m"), "{rows:#?}");

    let code = node(
        0,
        NodeKind::Code {
            text: "let base = Duration::from_millis(100); // a long line of code\n".into(),
            language: "rust".into(),
        },
    );
    assert_eq!(height(&code, 24), 1, "one line of code is one row, cut");
}

#[test]
fn markdown_wraps_and_stops_at_its_cap() {
    let long: String = (0..400).map(|line| format!("- item {line}\n")).collect();
    let markdown = node(0, NodeKind::Markdown { text: long });
    assert_eq!(height(&markdown, 40), super::display::BLOCK_ROWS_MAX);
    let prose = node(
        1,
        NodeKind::Markdown {
            text: "Make payment retries back off and stop after five attempts.".into(),
        },
    );
    assert!(height(&prose, 20) > 1, "wrapped to its width");
}

fn select(id: usize, chosen: usize, focused: bool) -> Node {
    node(
        id,
        NodeKind::Select {
            label: "Sort".into(),
            options: vec!["Newest".into(), "Oldest".into()],
            chosen,
            focused,
        },
    )
}

fn field(id: usize, value: &str, focused: bool, editing: bool) -> Node {
    node(
        id,
        NodeKind::Field {
            label: "Filter".into(),
            value: value.into(),
            placeholder: "name".into(),
            focused,
            editing,
        },
    )
}

#[test]
fn a_select_is_a_forms_choice_whose_options_are_chosen_with_a_press() {
    in_both(|theme| {
        let drawn = draw(&select(3, 1, false), 40, 1, 0, at(0));
        let row = &drawn.rows()[0];
        assert!(row.starts_with("  Sort"), "{theme}: {row}");
        let choose = |index| {
            Some(ViewHit::Node {
                node: 3,
                act: NodeAct::Choose(index),
            })
        };
        let newest = drawn.column_of(0, "Newest").unwrap();
        let oldest = drawn.column_of(0, "Oldest").unwrap();
        assert_eq!(drawn.hit_at(newest, 0), choose(0), "{theme}");
        assert_eq!(drawn.hit_at(oldest, 0), choose(1), "{theme}");
        assert_eq!(drawn.hit_at(0, 0), None, "{theme}: the label is no target");
        assert_eq!(
            drawn.bg(oldest, 0),
            theme::color(Token::Accent),
            "{theme}: the chosen option is the accent"
        );
        let focused = draw(&select(3, 1, true), 40, 1, 0, at(0));
        assert!(
            focused.rows()[0].contains(&theme::glyph(Symbol::Prompt)),
            "{theme}: focused, it wears the keys' mark"
        );
    });
}

#[test]
fn a_select_too_wide_for_its_room_is_a_box_a_press_steps_on() {
    let drawn = draw(&select(3, 1, false), 18, 1, 0, at(0));
    let oldest = drawn.column_of(0, "Old").unwrap();
    assert_eq!(
        drawn.hit_at(oldest, 0),
        Some(ViewHit::Node {
            node: 3,
            act: NodeAct::Step { forward: true },
        })
    );
    assert_eq!(drawn.bg(oldest, 0), theme::color(Token::SurfaceRecessed));
}

#[test]
fn a_select_option_under_the_pointer_lights_without_changing_weight() {
    let at_rest = draw(&select(3, 1, false), 40, 1, 0, at(0));
    let newest = at_rest.column_of(0, "Newest").unwrap();
    let held = TreeFrame {
        hovered: Some(ViewHit::Node {
            node: 3,
            act: NodeAct::Choose(0),
        }),
        ..at(0)
    };
    let hovered = draw(&select(3, 1, false), 40, 1, 0, held);
    assert_ne!(hovered.bg(newest, 0), at_rest.bg(newest, 0));
    assert_eq!(
        hovered.buffer[(newest, 0)].modifier,
        at_rest.buffer[(newest, 0)].modifier
    );
}

#[test]
fn a_field_is_a_forms_box_with_its_caret_only_while_typed_into() {
    in_both(|theme| {
        let caret = theme::glyph(Symbol::CursorText);
        let resting = draw(&field(4, "", false, false), 30, 2, 0, at(0));
        assert_eq!(resting.rows()[0].trim_end(), "  Filter   name", "{theme}");
        let name = resting.column_of(0, "name").unwrap();
        assert_eq!(
            resting.bg(name, 0),
            theme::color(Token::SurfaceRecessed),
            "{theme}: the box says it is an input"
        );
        assert_eq!(
            resting.fg(name, 0),
            theme::color(Token::TextDim),
            "{theme}: the placeholder is quiet"
        );
        let edit = Some(ViewHit::Node {
            node: 4,
            act: NodeAct::Edit,
        });
        for (x, y) in [(0, 0), (12, 0), (29, 1)] {
            assert_eq!(resting.hit_at(x, y), edit, "{theme}: at {x},{y}");
        }

        let typing = draw(&field(4, "bil", true, true), 30, 2, 0, at(0));
        assert!(
            typing.rows()[0].contains(&format!("bil{caret}")),
            "{theme}: {:?}",
            typing.rows()
        );
        assert!(
            typing.rows()[0].contains(&theme::glyph(Symbol::Prompt)),
            "{theme}"
        );
    });
}

#[test]
fn a_form_draws_its_fields_then_a_button_that_sends_it() {
    in_both(|theme| {
        let form = holding(
            node(
                9,
                NodeKind::Form {
                    submit: "Comment".into(),
                    focused: false,
                },
            ),
            vec![field(10, "ok", false, false), select(11, 0, false)],
        );
        let drawn = draw(&form, 40, 5, 0, at(0));
        let rows = drawn.rows();
        assert!(rows[0].starts_with("  Filter"), "{theme}: {rows:?}");
        assert!(rows[2].starts_with("  Sort"), "{theme}: {rows:?}");
        // One label column for the form's keys: the box and the first
        // option start together.
        let column = |y: u16| {
            (0..40)
                .find(|x| {
                    let ground = drawn.bg(*x, y);
                    ground == theme::color(Token::SurfaceRecessed)
                        || ground == theme::color(Token::Accent)
                })
                .unwrap()
        };
        assert_eq!(column(0), column(2), "{theme}: {rows:?}");
        assert_eq!(rows[3], "  Comment", "{theme}");
        let send = Some(ViewHit::Node {
            node: 9,
            act: NodeAct::Press,
        });
        assert_eq!(drawn.hit_at(2, 3), send, "{theme}");
        assert_eq!(drawn.hit_at(0, 3), send, "{theme}");
        assert_eq!(
            drawn.fg(2, 3),
            theme::color(Token::TextSecondary),
            "{theme}"
        );
        let focused = holding(
            node(
                9,
                NodeKind::Form {
                    submit: "Comment".into(),
                    focused: true,
                },
            ),
            vec![field(10, "ok", false, false)],
        );
        assert_eq!(
            draw(&focused, 30, 4, 0, at(0)).bg(2, 2),
            theme::color(Token::Accent),
            "{theme}: focused, the button is filled as any other is"
        );
    });
}

fn boxed(id: usize, layout: uze_extensions::view::BoxLayout) -> Node {
    node(id, NodeKind::Box(layout))
}

#[test]
fn a_row_box_of_percentages_wraps_five_to_a_line() {
    use uze_extensions::view::BoxLayout;
    let card = |id: usize| {
        holding(
            boxed(
                id,
                BoxLayout {
                    width: Some(uze_contract::catalog::Size::Percent(20)),
                    ..BoxLayout::default()
                },
            ),
            vec![words(id + 100, &format!("d{id}"), Role::Default)],
        )
    };
    let row = holding(
        boxed(
            0,
            BoxLayout {
                row: true,
                wrap: true,
                ..BoxLayout::default()
            },
        ),
        (1..=7).map(card).collect(),
    );
    let rows = draw(&row, 50, 3, 0, at(0)).rows();
    assert!(
        rows[0].contains("d1") && rows[0].contains("d5"),
        "{rows:#?}"
    );
    assert!(!rows[0].contains("d6"), "{rows:#?}");
    assert!(
        rows[1].contains("d6") && rows[1].contains("d7"),
        "{rows:#?}"
    );
    assert_eq!(
        rows[0].find("d2").unwrap() - rows[0].find("d1").unwrap(),
        10,
        "each a fifth of 50: {rows:#?}"
    );
}

#[test]
fn text_on_a_ground_takes_the_ink_that_reads_on_it() {
    use uze_extensions::view::{BoxLayout, Ground};
    let card = holding(
        boxed(
            0,
            BoxLayout {
                ground: Some(Ground {
                    role: Role::Info,
                    soft: false,
                }),
                pad_x: 1,
                ..BoxLayout::default()
            },
        ),
        vec![words(1, "13", Role::Faint)],
    );
    let drawn = draw(&card, 10, 1, 0, at(0));
    let cell = &drawn.buffer[(1, 0)];
    assert_eq!(cell.symbol(), "1");
    let ground = theme::color(Token::StateInfo);
    assert_eq!(cell.bg, ground, "the box's ground is the role's hue");
    assert_eq!(
        cell.fg,
        theme::ink_on(ground),
        "the faint role is not drawn on the ground"
    );
    assert_ne!(cell.fg, theme::color(Token::TextFaint));
    assert_eq!(drawn.buffer[(9, 0)].bg, ground, "the ground fills the box");
}

#[test]
fn a_full_line_progress_reads_as_a_line_not_a_slab() {
    let bar = node(
        0,
        NodeKind::Progress {
            line: true,
            segments: vec![segment(1, 1000, Role::Info)],
        },
    );
    let rows = draw(&bar, 8, 1, 0, at(0)).rows();
    let line = theme::glyph(Symbol::ProgressLine);
    assert_eq!(rows[0].trim_end(), line.repeat(8));
    let half = node(
        0,
        NodeKind::Progress {
            line: true,
            segments: vec![segment(1, 500, Role::Info)],
        },
    );
    let drawn = draw(&half, 8, 1, 0, at(0));
    assert_eq!(drawn.buffer[(0, 0)].fg, theme::color(Token::StateInfo));
    assert_eq!(
        drawn.buffer[(7, 0)].fg,
        theme::color(Token::TextFaint),
        "the track is quiet"
    );
}

/// The theme a glyph set makes of the default, the way `[appearance]
/// glyphs` puts it in force.
fn in_glyph_set(set: &str) -> uze_theme::Theme {
    let mut layers = vec![uze_theme::default_file()];
    layers.extend(uze_theme::glyph_set_file(set));
    uze_theme::resolve_stack(
        &uze_theme::Identity::from_file(set, uze_theme::default_file()),
        &layers,
    )
    .expect("the bundled set resolves")
    .theme
}

#[test]
fn an_icon_draws_in_the_glyph_set_the_operator_chose() {
    use uze_extensions::view::IconGlyph;
    let kennel = || IconGlyph::Declared {
        nerd: "\u{f0a43}".to_owned(),
        unicode: "⌂".to_owned(),
        ascii: "K".to_owned(),
    };
    let icons = || {
        row(
            0,
            1,
            Align::Start,
            vec![
                node(
                    1,
                    NodeKind::Icon {
                        glyph: IconGlyph::Host("clock".to_owned()),
                        role: Role::Info,
                    },
                ),
                node(
                    2,
                    NodeKind::Icon {
                        glyph: kennel(),
                        role: Role::Info,
                    },
                ),
                node(
                    3,
                    NodeKind::Icon {
                        glyph: IconGlyph::Unknown,
                        role: Role::Info,
                    },
                ),
                words(4, "end", Role::Muted),
            ],
        )
    };
    for (set, clock, declared) in [
        ("default", "◷", "⌂"),
        ("nerd", "\u{f017}", "\u{f0a43}"),
        ("ascii", "t", "K"),
    ] {
        uze_theme::with_active(in_glyph_set(set), || {
            let drawn = draw(&icons(), 20, 1, 0, at(0));
            // A name nothing knows draws no cell and takes no gap: the
            // label after it starts where it would without it.
            assert_eq!(
                drawn.rows()[0].trim_end(),
                format!("{clock} {declared} end"),
                "{set}"
            );
            assert_eq!(drawn.fg(0, 0), color(Role::Info), "{set}");
        });
    }
}

fn blank_icon(id: usize) -> Node {
    node(
        id,
        NodeKind::Icon {
            glyph: uze_extensions::view::IconGlyph::Unknown,
            role: Role::Info,
        },
    )
}

/// An icon the glyph set draws nothing for, but that was given room of its
/// own (`min-width`), keeps that room: the column it holds lines up in
/// every glyph set, and what follows it is drawn after it, not over it.
#[test]
fn a_blank_icon_with_room_of_its_own_keeps_it() {
    let mut icon = blank_icon(1);
    icon.min_width = 2;
    let line = row(0, 1, Align::Start, vec![icon, words(2, "x", Role::Default)]);
    assert_eq!(draw(&line, 10, 1, 0, at(0)).rows()[0].trim_end(), "   x");
}

/// A blank icon takes no cell and no gap in every container, not only in
/// a row: a row box starts its label at its edge, and a stack draws no
/// blank row above it.
#[test]
fn a_blank_icon_takes_no_gap_in_a_box_or_a_stack() {
    use uze_extensions::view::BoxLayout;
    let in_a_box = holding(
        boxed(
            0,
            BoxLayout {
                row: true,
                gap: 1,
                ..BoxLayout::default()
            },
        ),
        vec![blank_icon(1), words(2, "main", Role::Default)],
    );
    assert_eq!(
        draw(&in_a_box, 10, 1, 0, at(0)).rows()[0].trim_end(),
        "main"
    );

    let in_a_column = holding(
        boxed(
            0,
            BoxLayout {
                gap: 1,
                ..BoxLayout::default()
            },
        ),
        vec![blank_icon(1), words(2, "main", Role::Default)],
    );
    assert_eq!(
        draw(&in_a_column, 10, 3, 0, at(0)).rows()[0].trim_end(),
        "main"
    );

    let in_a_stack = stack(0, 1, vec![blank_icon(1), words(2, "x", Role::Default)]);
    assert_eq!(draw(&in_a_stack, 10, 3, 0, at(0)).rows()[0].trim_end(), "x");
}

/// What a blank icon leaves out is measured as it is drawn: a stack or a
/// column box of it and one line is one row tall, and a row box holding it
/// is as wide as its label.
#[test]
fn a_blank_icon_is_measured_as_it_is_drawn() {
    use uze_extensions::view::BoxLayout;
    let in_a_stack = stack(0, 1, vec![blank_icon(1), words(2, "x", Role::Default)]);
    assert_eq!(tree_height(&in_a_stack, 10), 1);
    let in_a_column = holding(
        boxed(
            0,
            BoxLayout {
                gap: 1,
                ..BoxLayout::default()
            },
        ),
        vec![blank_icon(1), words(2, "x", Role::Default)],
    );
    assert_eq!(tree_height(&in_a_column, 10), 1);
    let in_a_row_box = holding(
        boxed(
            0,
            BoxLayout {
                row: true,
                gap: 1,
                ..BoxLayout::default()
            },
        ),
        vec![blank_icon(1), words(2, "main", Role::Default)],
    );
    assert_eq!(tree_width(&in_a_row_box), 4);
}

/// A folded stack counts what it left out by what would have drawn: a
/// blank icon past the fold is not one more.
#[test]
fn a_folded_stack_does_not_count_a_blank_icon() {
    let root = stack(
        0,
        0,
        vec![
            words(1, "one", Role::Default),
            words(2, "two", Role::Default),
            blank_icon(3),
            words(4, "three", Role::Default),
        ],
    );
    let held = TreeFrame {
        fold: true,
        ..at(0)
    };
    let more = theme::glyph(Symbol::MarkMore);
    assert_eq!(
        draw(&root, 20, 2, 0, held).rows(),
        ["one", &format!("{more} 2 more")]
    );
}

/// A cut line answers the pointer: resting on it, it holds still, then
/// slides sideways to show all of itself; off it, it is cut with an
/// ellipsis; `marquee=#false` keeps it cut and gives it no target.
#[test]
fn a_cut_line_slides_under_the_pointer_after_a_pause_unless_it_is_still() {
    let line = |still: bool| {
        node(
            7,
            NodeKind::Text {
                spans: vec![Span::new(
                    "Tokenize the card with the payment provider",
                    Role::Default,
                )],
                truncate: true,
                still,
                link: None,
            },
        )
    };
    let read = ViewHit::Node {
        node: 7,
        act: NodeAct::Read,
    };
    let at_rest = draw(&line(false), 20, 1, 0, at(0));
    assert_eq!(at_rest.rows()[0].trim_end(), "Tokenize the card w…");
    assert!(
        at_rest.hits.iter().any(|(_, hit)| *hit == read),
        "a target for the pointer"
    );
    assert!(!at_rest.tree.animates, "nothing moves at rest");

    let hovered = |rested| TreeFrame {
        hovered: Some(read),
        rested,
        ..at(0)
    };
    let arrived = draw(&line(false), 20, 1, 0, hovered(0));
    assert_eq!(
        arrived.rows()[0].trim_end(),
        "Tokenize the card wi",
        "the start, held still"
    );
    assert!(arrived.tree.animates, "the clock turns for it");
    let later = draw(&line(false), 20, 1, 0, hovered(40));
    assert!(
        !later.rows()[0].starts_with("Tokenize"),
        "it slid: {:?}",
        later.rows()[0]
    );

    let still = draw(&line(true), 20, 1, 0, hovered(40));
    assert_eq!(still.rows()[0].trim_end(), "Tokenize the card w…");
    assert!(still.hits.is_empty(), "no target for a still line");
}

/// A cut line in a list's row slides only where nothing else answers the
/// pointer: the row is what a click on its text chooses, and its target
/// comes first.
#[test]
fn a_cut_line_in_a_row_leaves_the_click_to_the_row() {
    let list = holding(
        node(
            1,
            NodeKind::List {
                selected: None,
                empty: None,
                gap: 0,
            },
        ),
        vec![node(
            2,
            NodeKind::Text {
                spans: vec![Span::new(
                    "Tokenize the card with the payment provider",
                    Role::Default,
                )],
                truncate: true,
                still: false,
                link: None,
            },
        )],
    );
    let drawn = draw(&list, 20, 1, 0, at(0));
    let first = drawn
        .hits
        .iter()
        .find(|(rect, _)| rect.contains(ratatui::layout::Position::new(4, 0)))
        .map(|(_, hit)| *hit);
    assert_eq!(
        first,
        Some(ViewHit::Node {
            node: 1,
            act: NodeAct::Row(0),
        }),
        "{:?}",
        drawn.hits
    );
}

fn sticky(mut child: Node) -> Node {
    child.sticky = true;
    child
}

/// The list of [`headed`], by node id.
const UNDER: usize = 1000;

/// `head` sticky rows, then a list of `items` rows, `chosen` one of them.
fn headed(head: usize, items: usize, chosen: Option<usize>) -> Node {
    let row_of = |id, said: String| words(id, &said, Role::Default);
    let mut children: Vec<Node> = (0..head)
        .map(|nth| sticky(row_of(1 + nth, format!("head {nth}"))))
        .collect();
    let items = (0..items)
        .map(|nth| row_of(UNDER + 1 + nth, format!("item {nth}")))
        .collect();
    children.push(list_of(UNDER, chosen, 0, items));
    stack(0, 0, children)
}

/// A frame asked of `root`: from row `scroll`, after one that kept `head`
/// rows, bringing the chosen row of the list `bring` into sight.
#[derive(Clone, Copy, Default)]
struct Asked {
    scroll: usize,
    head: usize,
    bring: Option<usize>,
}

/// `root` as a drawer's content `rows` tall and 20 columns wide, inset by
/// one each side, its scrollbar in the column past it.
fn content(root: &Node, rows: u16, asked: Asked, held: TreeFrame) -> Drawn {
    let mut terminal = Terminal::new(TestBackend::new(21, rows + TEXT_PADDING)).unwrap();
    let mut hits = Vec::new();
    let mut tree = TreeDrawn::default();
    terminal
        .draw(|frame| {
            let area = Rect::new(0, 0, 20, rows + TEXT_PADDING);
            let asked = TreeContent {
                heading: "",
                scroll: asked.scroll,
                head: asked.head,
                sight: asked.bring.map(|list| Sight {
                    of: Sought::ChosenRow(list),
                    bring: true,
                }),
                root,
            };
            tree = render_tree_content(frame, area, asked, &[], 0, held, &mut hits);
        })
        .unwrap();
    Drawn {
        buffer: terminal.backend().buffer().clone(),
        hits,
        tree,
    }
}

/// What the content's rows say, its scrollbar left out.
fn said(drawn: &Drawn) -> Vec<String> {
    let mut rows: Vec<String> = drawn
        .rows()
        .iter()
        .map(|row| row.chars().take(20).collect::<String>().trim().to_owned())
        .collect();
    rows.truncate(rows.len() - usize::from(TEXT_PADDING));
    rows
}

fn from(scroll: usize) -> Asked {
    Asked {
        scroll,
        ..Asked::default()
    }
}

#[test]
fn a_head_is_kept_only_while_it_leaves_the_rest_room() {
    for (head, kept_at) in [
        (1, &[4, 5, 6, 10, 30][..]),
        (2, &[5, 6, 10, 30][..]),
        (6, &[30][..]),
    ] {
        for room in [4, 5, 6, 10, 30] {
            let drawn = content(&headed(head, 60, None), room, from(20), at(0));
            let kept = kept_at.contains(&room);
            assert_eq!(drawn.tree.head.rows, head);
            assert_eq!(drawn.tree.head.kept, kept, "{head} of {room}");
            assert_eq!(said(&drawn)[0] == "head 0", kept, "{head} of {room}");
        }
    }

    let mut parted = headed(2, 60, None);
    parted.kind = NodeKind::Stack { gap: 1 };
    let drawn = content(&parted, 10, from(5), at(0));
    assert_eq!(drawn.tree.head.rows, 4, "with the gap under each");
    assert_eq!(said(&drawn)[..5], ["head 0", "", "head 1", "", "item 5"]);

    // A sticky node anywhere but in the leading run is drawn as any other.
    let mut late = headed(1, 60, None);
    late.children.insert(1, words(90, "loose", Role::Default));
    late.children
        .insert(2, sticky(words(91, "late", Role::Default)));
    assert_eq!(content(&late, 10, from(5), at(0)).tree.head.rows, 1);
    let mut all = headed(4, 0, None);
    all.children.pop();
    assert_eq!(
        content(&all, 3, from(0), at(0)).tree.head,
        Head {
            room: 3,
            ..Head::default()
        }
    );
}

#[test]
fn what_is_under_a_head_scrolls_and_the_head_does_not() {
    let on = |drawn: &Drawn, y| drawn.hit_at(3, y);
    let item = |index| Some(on_row(UNDER, index));
    let list = |id, rows: usize| {
        let items = (0..rows).map(|nth| words(id + 1 + nth, "pick", Role::Default));
        list_of(id, None, 0, items.collect())
    };
    let mut root = headed(0, 40, None);
    root.children.insert(0, sticky(list(500, 2)));
    for scroll in [0, 7, 32] {
        let drawn = content(&root, 10, from(scroll), at(0));
        let mut expected = vec!["pick".to_owned(), "pick".to_owned()];
        expected.extend((scroll..scroll + 8).map(|nth| format!("item {nth}")));
        assert_eq!(said(&drawn), expected);
        assert_eq!(on(&drawn, 0), Some(on_row(500, 0)));
        assert_eq!(on(&drawn, 1), Some(on_row(500, 1)));
        for y in 2..10 {
            assert_eq!(on(&drawn, y), item(scroll + usize::from(y) - 2));
        }
        let over_the_head = drawn
            .hits
            .iter()
            .filter(|(rect, hit)| rect.y < 2 && !matches!(hit, ViewHit::Node { node: 500, .. }));
        assert_eq!(over_the_head.count(), 0, "nothing of the body, nor its bar");
        assert_eq!(drawn.tree.at_end, scroll == 32);
        let (bar, first) = drawn.tree.bar.expect("it overflows");
        assert_eq!((bar.visible, bar.total, first), (8, 40, scroll));
        assert_eq!(bar.track, Rect::new(20, 2, 1, 9), "beside the body alone");
    }
    let past = content(&root, 10, from(500), at(0));
    assert_eq!(past.tree.bar.expect("it overflows").1, 32);

    let busy = |id| node(id, NodeKind::Activity { busy: true });
    let still = content(&headed(1, 40, None), 10, from(0), at(0));
    assert!(!still.tree.animates);
    let mut in_the_head = headed(1, 40, None);
    in_the_head.children.insert(0, sticky(busy(90)));
    assert!(content(&in_the_head, 10, from(0), at(0)).tree.animates);
    let mut in_the_body = headed(1, 40, None);
    in_the_body.children.push(busy(90));
    assert!(content(&in_the_body, 10, from(0), at(0)).tree.animates);
    // A cut line slides in whichever window it stands.
    let sliding = |node| TreeFrame {
        hovered: Some(ViewHit::Node {
            node,
            act: NodeAct::Read,
        }),
        rested: 20,
        ..at(0)
    };
    let long = |id| words(id, "a line too long for the drawer it is in", Role::Default);
    let mut cut = headed(0, 40, None);
    cut.children.insert(0, sticky(long(90)));
    cut.children.insert(1, long(91));
    for line in [90, 91] {
        let drawn = content(&cut, 10, from(0), sliding(line));
        assert!(drawn.tree.animates, "{line}");
    }
}

/// `root` with nothing asked to stay.
fn loose(mut root: Node) -> Node {
    for child in &mut root.children {
        child.sticky = false;
    }
    root
}

#[test]
fn a_head_changes_no_cell_where_nothing_scrolls() {
    let root = headed(2, 5, Some(1));
    let same = |sticky: &Drawn, loose: &Drawn, what: &str| {
        assert_eq!(sticky.buffer, loose.buffer, "{what}");
        assert_eq!(sticky.hits, loose.hits, "{what}");
    };
    let fits = content(&root, 7, from(0), at(0));
    assert_eq!(fits.tree.head, Head::default());
    assert!(fits.tree.bar.is_none() && fits.tree.at_end);
    same(&fits, &content(&loose(root), 7, from(0), at(0)), "it fits");

    let fold = TreeFrame {
        fold: true,
        ..at(0)
    };
    let tall = headed(2, 40, None);
    same(
        &draw(&tall, 20, 10, 0, fold),
        &draw(&loose(tall.clone()), 20, 10, 0, fold),
        "a section folds",
    );
    for rows in [1, 2, 4] {
        same(
            &draw(&tall, 20, rows, 0, at(0)),
            &draw(&loose(tall.clone()), 20, rows, 0, at(0)),
            "a row of the header",
        );
    }
}

#[test]
fn a_chosen_row_is_brought_under_the_head_and_never_behind_it() {
    let bring = |chosen, scroll| {
        let asked = Asked {
            bring: Some(UNDER),
            ..from(scroll)
        };
        let drawn = content(&headed(2, 40, Some(chosen)), 10, asked, at(0));
        assert!(!drawn.tree.chosen_hidden, "{chosen} from {scroll}");
        (drawn.tree.bar.expect("it overflows").1, said(&drawn))
    };
    let (first, rows) = bring(9, 10);
    assert_eq!((first, rows[2].as_str()), (9, "item 9"), "right under it");
    let (first, rows) = bring(18, 10);
    assert_eq!((first, rows[9].as_str()), (11, "item 18"), "the last row");
    assert_eq!(bring(12, 10).0, 10, "in sight already");

    let hidden = |scroll| {
        let mut root = headed(2, 40, Some(9));
        let asked = |list, bring| Sight {
            of: Sought::ChosenRow(list),
            bring,
        };
        let mut terminal = Terminal::new(TestBackend::new(21, 11)).unwrap();
        let mut both = [false; 2];
        // The same choice in a list that stands in the head.
        root.children
            .insert(0, sticky(list_of(500, Some(0), 0, vec![blank_icon(501)])));
        for (list, hidden) in [UNDER, 500].into_iter().zip(&mut both) {
            terminal
                .draw(|frame| {
                    let tree = TreeContent {
                        heading: "",
                        scroll,
                        head: 0,
                        sight: Some(asked(list, false)),
                        root: &root,
                    };
                    let area = Rect::new(0, 0, 20, 11);
                    let drawn =
                        render_tree_content(frame, area, tree, &[], 0, at(0), &mut Vec::new());
                    *hidden = drawn.chosen_hidden;
                })
                .unwrap();
        }
        both
    };
    assert_eq!(hidden(9), [false, false]);
    assert_eq!(hidden(10), [true, false], "behind the head is hidden");
    assert_eq!(hidden(1), [true, false], "past the foot too");
}

#[test]
fn an_item_taller_than_the_room_under_a_head_shows_its_top_there() {
    let lines = |id: usize| {
        let lines = (0..12).map(|nth| words(id + 1 + nth, &format!("line {nth}"), Role::Default));
        stack(id, 0, lines.collect())
    };
    let mut root = headed(2, 0, None);
    root.children[2] = list_of(UNDER, Some(1), 0, vec![lines(100), lines(200), lines(300)]);
    let asked = Asked {
        bring: Some(UNDER),
        ..Asked::default()
    };
    let drawn = content(&root, 10, asked, at(0));
    assert_eq!(said(&drawn)[..3], ["head 0", "head 1", "line 0"]);
    assert_eq!(drawn.tree.bar.expect("it overflows").1, 12);
    assert!(!drawn.tree.chosen_hidden, "so Enter acts on it");
}

#[test]
fn a_resize_past_the_heads_threshold_keeps_the_last_row_shown() {
    let root = headed(2, 40, None);
    let shown = |rows, asked| {
        let drawn = content(&root, rows, asked, at(0));
        let first = drawn.tree.bar.expect("it overflows").1;
        (drawn.tree.head.kept, first, said(&drawn).pop().unwrap())
    };
    let kept_before = |scroll| Asked {
        head: 2,
        ..from(scroll)
    };
    // The same first row, one row shorter: the row at the foot gives way,
    // and nothing else moves.
    assert_eq!(shown(5, from(10)), (true, 10, "item 12".to_owned()));
    assert_eq!(shown(4, kept_before(10)), (false, 10, "item 11".to_owned()));
    assert_eq!(shown(5, from(37)), (true, 37, "item 39".to_owned()));
    assert_eq!(shown(4, kept_before(38)), (false, 38, "item 39".to_owned()));
}

/// Past the threshold because the head grew, the view is shown from its top.
#[test]
fn a_head_that_grew_out_of_the_room_is_shown_whole() {
    let grown = headed(6, 40, None);
    let after = |head| {
        let asked = Asked { head, ..from(20) };
        content(&grown, 10, asked, at(0))
    };
    let shown = after(2);
    assert!(shown.tree.head.outgrew && !shown.tree.head.kept);
    assert_eq!(said(&shown)[0], "head 0");
    assert_eq!(shown.tree.bar.expect("it overflows").1, 0);
    let was_not_kept = after(0);
    assert!(!was_not_kept.tree.head.outgrew);
    assert_eq!(said(&was_not_kept)[0], "item 14");
}

thread_local! {
    /// The nodes measured on this thread: what a frame costs, as a number
    /// no machine changes.
    pub(super) static MEASURED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The nodes measured to draw `root` as content `rows` tall.
fn measured(root: &Node, rows: u16, asked: Asked) -> usize {
    MEASURED.set(0);
    content(root, rows, asked, at(0));
    MEASURED.get()
}

/// `rows` rows of three cells each, in a table whose rows are chosen.
fn rows_of_three(rows: usize) -> Node {
    let cells = |id| (1..4).map(move |nth| words(id + nth, "cell", Role::Default));
    let kind = NodeKind::Table {
        columns: vec!["a".into(), "b".into(), "c".into()],
        empty: None,
        choosable: true,
        selected: None,
    };
    let rows = (0..rows).map(|nth| {
        row(2_000 + nth * 4, 0, Align::Start, {
            cells(2_000 + nth * 4).collect()
        })
    });
    holding(node(UNDER, kind), rows.collect())
}

/// As many nodes as a view may hold, near enough, under a head of two rows:
/// loose in the stack, in a list, in a list parted as far as a gap goes, and
/// in a table. Each with the nodes one of its rows is measured by.
fn as_much_as_a_view_holds() -> [(&'static str, Node, usize); 4] {
    let mut loose = headed(2, 0, None);
    loose.children.pop();
    loose
        .children
        .extend((0..1_990).map(|nth| words(UNDER + nth, "line", Role::Default)));
    let mut parted = headed(2, 1_990, None);
    parted.children[2].kind = NodeKind::List {
        selected: None,
        empty: None,
        gap: u16::MAX,
    };
    let mut table = headed(2, 0, None);
    table.children[2] = rows_of_three(495);
    [
        ("loose", loose, 1),
        ("a list", headed(2, 1_990, None), 1),
        ("a parted list", parted, 1),
        ("a table", table, 3),
    ]
}

#[test]
fn a_frame_measures_the_tree_once_and_then_only_down_to_its_last_row() {
    for (what, root, each) in as_much_as_a_view_holds() {
        MEASURED.set(0);
        height(&root, 18);
        let once = MEASURED.get();
        for scroll in [0, 100] {
            let taken = measured(&root, 40, from(scroll));
            // Every row over the window's foot, twice where a stack places
            // the next by it, the three children, and a handful of slack.
            let down_to_the_foot = (scroll + 40) * each + 20;
            assert!(
                taken <= once + down_to_the_foot,
                "{what} from {scroll}: {taken} measured, {once} to measure it all"
            );
        }
    }
}

#[test]
fn a_head_costs_its_own_rows() {
    for (what, root, _) in as_much_as_a_view_holds() {
        for scroll in [0, 100] {
            let headed = measured(&root, 40, from(scroll));
            let without = measured(&loose(root.clone()), 40, from(scroll));
            assert!(
                headed <= without + 20,
                "{what} from {scroll}: {headed} with a head, {without} without"
            );
        }
    }
}

/// A box of a fixed height does not cut what it holds, so a list in a head
/// can have a row that starts there and ends under it.
#[test]
fn a_chosen_row_that_starts_in_the_head_neither_scrolls_nor_is_hidden() {
    let layout = BoxLayout {
        height: Some(2),
        ..BoxLayout::default()
    };
    let lines = |id: usize, rows: usize| {
        let lines = (0..rows).map(|nth| words(id + 1 + nth, "line", Role::Default));
        stack(id, 0, lines.collect())
    };
    for (what, items) in [
        ("across its edge", vec![lines(510, 3)]),
        ("wholly in it", vec![lines(510, 1), lines(520, 1)]),
        ("wholly under it", vec![lines(510, 2), lines(520, 2)]),
    ] {
        let chosen = items.len() - 1;
        let top = list_of(500, Some(chosen), 0, items);
        let mut root = headed(0, 40, None);
        let held = holding(node(499, NodeKind::Box(layout)), vec![top]);
        root.children.insert(0, sticky(held));
        for scroll in [0, 7] {
            let asked = Asked {
                bring: Some(500),
                ..from(scroll)
            };
            let drawn = content(&root, 10, asked, at(0));
            assert!(drawn.tree.head.kept, "{what}");
            let first = drawn.tree.bar.expect("it overflows").1;
            match what {
                "wholly under it" => assert_eq!(first, 0, "{what}"),
                _ => assert_eq!(first, scroll, "{what}: it is in sight"),
            }
            assert!(!drawn.tree.chosen_hidden, "{what} from {scroll}");
        }
    }
}

/// Measured at the width its cells are drawn at: a row counted short would
/// leave the last ones past the end of the scroll.
#[test]
fn a_choosable_tables_last_row_is_reached_where_its_cells_wrap() {
    // The content's columns hold it on one line, and what is left of them
    // once the rows are inset does not.
    let cell = |nth: usize| {
        let mut cell = words(2_000 + nth * 2, "nine cell eight", Role::Default);
        cell.kind = NodeKind::Text {
            spans: vec![Span::new(format!("row {nth:02} wraps on"), Role::Default)],
            truncate: false,
            still: false,
            link: None,
        };
        cell
    };
    let kind = NodeKind::Table {
        columns: vec!["said".into()],
        empty: None,
        choosable: true,
        selected: None,
    };
    let rows = (0..30).map(|nth| row(2_001 + nth * 2, 0, Align::Start, vec![cell(nth)]));
    let table = holding(node(UNDER, kind), rows.collect());
    let columns = 20 - 2 * PROSE_INSET;
    assert_eq!(tree_height(&table, columns), 2 + 30 * 2);
    let drawn = content(&table, 10, from(usize::MAX), at(0));
    let rows = said(&drawn);
    assert_eq!(rows[8..], ["row 29 wraps", "on"], "{rows:#?}");
    assert_eq!(drawn.hit_at(3, 9), Some(on_row(UNDER, 29)));
}

fn a_button(id: usize, label: &str) -> Node {
    node(
        id,
        NodeKind::Button {
            label: label.to_owned(),
            primary: false,
            focused: false,
        },
    )
}

fn at_least(min_width: u16, mut node: Node) -> Node {
    node.min_width = min_width;
    node
}

/// Every kind of control, in rows that run out of columns one after the
/// other as the tree narrows.
fn every_control() -> Node {
    let choice = node(
        4,
        NodeKind::Select {
            label: "Sort".to_owned(),
            options: vec!["newest".to_owned(), "oldest".to_owned()],
            chosen: 0,
            focused: false,
        },
    );
    let toggle = node(
        7,
        NodeKind::Toggle {
            label: "regions".to_owned(),
            on: false,
            focused: false,
        },
    );
    let mut labelled = field(6, "", false, false);
    if let NodeKind::Field { label, .. } = &mut labelled.kind {
        "a long label".clone_into(label);
    }
    let form = node(
        10,
        NodeKind::Form {
            submit: "send".to_owned(),
            focused: false,
        },
    );
    stack(
        0,
        0,
        vec![
            row(
                1,
                1,
                Align::Start,
                vec![
                    at_least(14, words(2, "a name", Role::Default)),
                    a_button(3, "keep"),
                    a_button(5, "delete forever"),
                ],
            ),
            row(
                8,
                1,
                Align::Start,
                vec![at_least(20, words(9, "other", Role::Default)), toggle],
            ),
            choice,
            labelled,
            holding(form, vec![field(11, "", false, false)]),
        ],
    )
}

/// The frame of `root` in `width` by `height` cells, from row `scroll`.
fn framed(root: &Node, (width, height): (u16, u16), scroll: usize) -> (TreeDrawn, Vec<ViewHit>) {
    let mut terminal = Terminal::new(TestBackend::new(width + 1, height)).unwrap();
    let mut hits = Vec::new();
    let mut drawn = TreeDrawn::default();
    terminal
        .draw(|frame| {
            let tree = TreeContent {
                heading: "",
                scroll,
                head: 0,
                sight: None,
                root,
            };
            let area = Rect::new(0, 0, width, height);
            drawn = render_tree_content(frame, area, tree, &[], 0, at(0), &mut hits);
        })
        .unwrap();
    (drawn, hits.into_iter().map(|(_, hit)| hit).collect())
}

/// Where the keys may go and where a press lands are one answer: a control
/// is told of exactly when some scroll puts a target for it on screen, and
/// as in sight exactly when this one does.
#[test]
fn the_controls_told_of_are_the_ones_a_press_reaches() {
    let root = every_control();
    let mut counts = std::collections::BTreeSet::new();
    for width in 1..60 {
        let mut reached = std::collections::BTreeSet::new();
        let mut told = None;
        for scroll in 0..12 {
            let (drawn, hits) = framed(&root, (width, 4), scroll);
            let on_screen: std::collections::BTreeSet<usize> = hits
                .iter()
                .filter_map(|hit| match hit {
                    ViewHit::Node {
                        act: NodeAct::Read, ..
                    } => None,
                    ViewHit::Node { node, .. } => Some(*node),
                    _ => None,
                })
                .collect();
            let all: Vec<usize> = drawn.controls.iter().map(|drawn| drawn.node).collect();
            for control in &drawn.controls {
                // A field's second row is air under it, a target with no
                // caret on it.
                let has_air = [6, 11].contains(&control.node);
                let seen = on_screen.contains(&control.node);
                assert!(seen || !control.in_sight, "{width} {scroll} {control:?}");
                assert!(!seen || control.in_sight || has_air, "{width} {scroll}");
            }
            reached.extend(on_screen);
            assert_eq!(*told.get_or_insert(all.clone()), all, "whatever the scroll");
        }
        let told: std::collections::BTreeSet<usize> = told.unwrap().into_iter().collect();
        assert_eq!(told, reached, "{width}");
        counts.insert(told.len());
    }
    assert!(counts.contains(&7) && counts.len() > 3, "{counts:?}");
}

/// A field's box and the row of air under it are its target; its caret is
/// on the first.
#[test]
fn a_field_is_in_sight_while_the_row_of_its_caret_is() {
    let mut children: Vec<Node> = (1..9)
        .map(|id| words(id, &format!("line {id}"), Role::Default))
        .collect();
    children.insert(4, field(20, "", true, true));
    let root = stack(0, 0, children);
    let in_sight = |scroll| framed(&root, (20, 4), scroll).0.controls[0].in_sight;
    let seen: Vec<bool> = (0..7).map(in_sight).collect();
    // Rows 4 and 5 of ten, one of the four rows drawn being the tree's foot.
    assert_eq!(seen, [false, false, true, true, true, false, false]);

    let whole = |scroll| {
        let mut terminal = Terminal::new(TestBackend::new(21, 4)).unwrap();
        let mut drawn = TreeDrawn::default();
        terminal
            .draw(|frame| {
                let tree = TreeContent {
                    heading: "",
                    scroll,
                    head: 0,
                    sight: Some(Sight {
                        of: Sought::Control(20),
                        bring: false,
                    }),
                    root: &root,
                };
                let area = Rect::new(0, 0, 20, 4);
                drawn = render_tree_content(frame, area, tree, &[], 0, at(0), &mut Vec::new());
            })
            .unwrap();
        !drawn.chosen_hidden
    };
    let wholes: Vec<bool> = (0..7).map(whole).collect();
    assert_eq!(wholes, [false, false, false, true, true, false, false]);
}

/// What is typed is read at its end, where the caret is.
#[test]
fn a_value_longer_than_its_box_shows_its_end_and_the_caret() {
    let long = "the start of it and then the end";
    let mut typed = field(1, long, true, true);
    if let NodeKind::Field { label, .. } = &mut typed.kind {
        label.clear();
    }
    let drawn = draw(&typed, 12, 2, 0, at(0));
    let caret = crate::ui::theme::glyph(Symbol::CursorText);
    let row = drawn.rows()[0].trim_end().to_owned();
    assert_eq!(row, format!(" {}{caret}", &long[long.len() - 10..]));
}

/// A box too narrow for its caret would take letters and show none.
#[test]
fn a_field_is_a_stop_only_where_its_caret_has_room() {
    let caret = crate::ui::theme::glyph(Symbol::CursorText);
    let mut stops = Vec::new();
    for width in 1..24 {
        let drawn = draw(&field(1, "typed", true, true), width, 2, 0, at(0));
        let shows = drawn.rows()[0].contains(caret.as_str());
        let answers = drawn.hits.iter().any(|(_, hit)| {
            matches!(
                hit,
                ViewHit::Node {
                    act: NodeAct::Edit,
                    ..
                }
            )
        });
        assert_eq!(answers, shows, "{width}: {:?}", drawn.rows());
        stops.push(shows);
    }
    assert!(stops.contains(&true) && stops.contains(&false));
}

/// A control behind the head is out of sight, and one the head holds never
/// is.
#[test]
fn a_control_behind_the_head_is_out_of_sight() {
    let mut root = headed(1, 0, None);
    let item = |nth: usize| a_button(200 + nth, &format!("press {nth}"));
    root.children.insert(1, sticky(a_button(100, "kept")));
    root.children.truncate(2);
    root.children.extend((0..30).map(item));
    let drawn = content(&root, 10, from(6), at(0));
    assert_eq!(drawn.tree.head.rows, 2, "{:?}", said(&drawn));
    let pressed = |id: usize| {
        drawn
            .hits
            .iter()
            .any(|(_, hit)| matches!(hit, ViewHit::Node { node, .. } if *node == id))
    };
    for control in &drawn.tree.controls {
        assert_eq!(control.in_sight, pressed(control.node), "{control:?}");
    }
    assert!(pressed(100) && !pressed(200));
}

fn linked(mut text: Node, focused: bool) -> Node {
    if let NodeKind::Text { link, .. } = &mut text.kind {
        *link = Some(Box::new(Link {
            address: uze_contract::WebAddress::read(
                "https://gitlab.com/a",
                &["gitlab.com".to_owned()].into(),
            )
            .unwrap(),
            known_by: 1,
            focused,
        }));
    }
    text
}

/// A link is its text, in the ink it was given, and answers as the design
/// system says a link does: bright and underlined, pointed at or focused,
/// with nothing else of it moving.
#[test]
fn a_link_is_drawn_as_the_design_system_says() {
    let pressed = ViewHit::Node {
        node: 1,
        act: NodeAct::Press,
    };
    let text = |said: &str, role, truncate| {
        node(
            1,
            NodeKind::Text {
                spans: vec![Span::new(said, role)],
                truncate,
                still: false,
                link: None,
            },
        )
    };
    let read = |root: &Node, width, held| {
        let mut drawn = draw(root, width, 6, 0, held);
        crate::ui::hyperlink::leave_out(&mut drawn.buffer);
        drawn
    };
    let lit = |drawn: &Drawn, x, y| {
        drawn.fg(x, y) == theme::color(Token::TextBright)
            && drawn.buffer[(x, y)].modifier.contains(Modifier::UNDERLINED)
    };
    let plain = |drawn: &Drawn, x, y| !drawn.buffer[(x, y)].modifier.contains(Modifier::UNDERLINED);
    in_both(|theme| {
        for (said, role, width, truncate) in [
            ("!1887", Role::Secondary, 30, false),
            ("!1887", Role::Danger, 30, true),
            ("a link of three rows of words", Role::Secondary, 12, false),
            ("a link cut where its room ends", Role::Secondary, 12, true),
            ("日本語 e\u{301}a 👩‍💻 fim", Role::Secondary, 9, false),
        ] {
            let bare = read(&text(said, role, truncate), width, at(0));
            let at_rest = read(&linked(text(said, role, truncate), false), width, at(0));
            assert_eq!(at_rest.rows(), bare.rows(), "{theme}: {said}");
            assert_eq!(at_rest.fg(0, 0), bare.fg(0, 0), "{theme}: {said}");
            assert!(plain(&at_rest, 0, 0), "{theme}: {said}");

            let rows = bare.rows();
            let targets: Vec<Rect> = at_rest
                .hits
                .iter()
                .filter(|(_, hit)| *hit == pressed)
                .map(|(rect, _)| *rect)
                .collect();
            let wide: Vec<(u16, u16)> = (0..6)
                .filter_map(|y| {
                    let drawn = |x: &u16| !bare.buffer[(*x, y)].symbol().trim().is_empty();
                    let last = (0..width).rev().find(drawn)?;
                    let glyph = Line::from(bare.buffer[(last, y)].symbol()).width();
                    Some((y, last + glyph as u16))
                })
                .collect();
            let hit: Vec<(u16, u16)> = targets.iter().map(|at| (at.y, at.width)).collect();
            assert_eq!(hit, wide, "{theme}: {said}: a target a row, as wide as it");

            let mut pointed = at(0);
            pointed.hovered = Some(pressed);
            let pointed = read(&linked(text(said, role, truncate), false), width, pointed);
            let focused = read(&linked(text(said, role, truncate), true), width, at(0));
            // A cut line slides under the pointer, a link's as any other.
            let mut over = at(0);
            over.hovered = Some(ViewHit::Node {
                node: 1,
                act: NodeAct::Read,
            });
            let slid = read(&text(said, role, truncate), width, over).rows();
            for (drawn, rows) in [(&pointed, &slid), (&focused, &rows)] {
                assert_eq!(drawn.rows(), *rows, "{theme}: {said}");
                assert_eq!(drawn.bg(0, 0), bare.bg(0, 0), "{theme}: {said}");
                for (y, width) in &wide {
                    assert!(lit(drawn, 0, *y), "{theme}: {said}: row {y}");
                    let after = *width;
                    if after < drawn.buffer.area.width {
                        assert!(plain(drawn, after, *y), "{theme}: {said}: past row {y}");
                    }
                }
            }
        }
    });
}
