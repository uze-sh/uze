use super::*;
use crate::ui::widget::message::{MESSAGE_MEASURE, hint_line, hint_rows};
use ratatui::{Terminal, backend::TestBackend};
use uze_extensions::view::{ContentLine, LineTone, Rgb, RowMenu};

/// Rendered Markdown as the rows `prose_rows` folds it to, in plain
/// text.
fn prose_at(markdown: &str, width: usize) -> Vec<String> {
    uze_extensions::shared::markdown::render(markdown, "base16-ocean.dark", width)
        .iter()
        .flat_map(|line| prose_rows(line, width))
        .map(|row| row.spans.iter().map(|span| span.content.as_ref()).collect())
        .collect()
}

/// Prose breaks between words, never inside one, and a list item's
/// continuation sits under the item's text rather than under its
/// bullet.
#[test]
fn prose_breaks_between_words_and_hangs_under_the_item() {
    let rows = prose_at(
        "A test skill for checking how the drawer renders.\n\n\
             - You are validating the preview with a bullet that wraps.\n",
        24,
    );
    assert_eq!(
        rows,
        vec![
            "A test skill for",
            "checking how the drawer",
            "renders.",
            "",
            "• You are validating the",
            "  preview with a bullet",
            "  that wraps.",
            "",
        ]
    );
}

/// A span boundary is a change of style, not a place to break: the full
/// stop after a bold word stays on the word's row.
#[test]
fn prose_never_breaks_where_markup_meets_punctuation() {
    let rows = prose_at("Every file is one **artifact**. The rest wraps.\n", 25);
    assert!(
        rows.iter().any(|row| row.contains("artifact.")),
        "{rows:#?}"
    );
    assert!(!rows.iter().any(|row| row.starts_with('.')), "{rows:#?}");
}

/// A quote stays quoted on every row it takes, and a code line carries
/// on clear of its own indentation.
#[test]
fn a_quote_keeps_its_bar_and_code_hangs_past_its_indent() {
    let quote = prose_at("> Never commit without reading the diff.\n", 20);
    assert!(
        quote
            .iter()
            .filter(|row| !row.is_empty())
            .all(|row| row.starts_with("│ ")),
        "{quote:#?}"
    );

    let code = prose_at("```bash\ngit commit -m feat-preview-resources\n```\n", 20);
    assert_eq!(code[0], "  git commit -m");
    assert_eq!(code[1], "    feat-preview-");
    assert_eq!(code[2], "    resources");
}

/// A word longer than a whole row is broken where the row ends, since
/// no row would ever hold it.
#[test]
fn a_word_longer_than_a_row_is_broken_at_the_cell() {
    let rows = prose_at("See https://example.com/a/very/long/path now.\n", 16);
    assert!(
        rows.iter().all(|row| row.chars().count() <= 16),
        "{rows:#?}"
    );
    assert_eq!(rows[0], "See");
    assert!(rows[1].starts_with("https://"));
}

/// A long identifier breaks where it is joined, so no row ends mid-name
/// when the word offers a `/`, `_`, `.` or `-` to break after.
#[test]
fn a_long_word_breaks_after_a_joint_rather_than_mid_name() {
    let rows = prose_at(
        "CashierExportController/Service cash_session_integration_status\n",
        26,
    );
    assert!(
        rows.iter().all(|row| row.chars().count() <= 26),
        "{rows:#?}"
    );
    assert_eq!(rows[0], "CashierExportController/");
    assert_eq!(rows[1], "Service");
    assert_eq!(rows[2], "cash_session_integration_");
    assert_eq!(rows[3], "status");
}

#[test]
fn a_choice_list_on_a_board_too_narrow_for_it_draws_without_panicking() {
    let mut terminal = Terminal::new(TestBackend::new(8, 8)).unwrap();
    let rows = [ChoiceRow {
        hit: ViewHit::GrabNavigatorEdge,
        name: "overview",
        trailing: String::new(),
        highlighted: true,
    }];
    for width in [0, 1, 2] {
        let mut hits = Vec::new();
        terminal
            .draw(|frame| {
                render_choice_list(
                    frame,
                    Rect::new(0, 0, width, 1),
                    Rect::new(0, 0, width, 6),
                    &rows,
                    ViewHit::GrabNavigatorEdge,
                    &mut hits,
                );
            })
            .unwrap();
    }
}

/// A caption that fits is drawn where it always was; one that does
/// not passes through the room it has, a column at a time, and comes
/// round again — and says so, which is what keeps the clock turning
/// for it.
///
/// A branch name is the caption with no natural length, and it is
/// read from both ends: the end is exactly the half an "…" eats.
#[test]
fn a_caption_too_long_for_its_room_passes_through_it() {
    let header = |caption: &str, tick: Option<usize>| {
        let section = Section {
            title: "timeline".to_owned(),
            caption: Span::new(caption, Role::Muted),
            collapsed: true,
            scroll: 0,
            tree: None,
            lit: Vec::new(),
            rows: Vec::new(),
        };
        let mut terminal = Terminal::new(TestBackend::new(40, 4)).unwrap();
        let mut hits = Vec::new();
        let mut slid = false;
        terminal
            .draw(|frame| {
                let mut rows = crate::ui::Rows::over(frame.area());
                let sliding = tick.map(|tick| (ViewHit::ToggleSection, tick));
                slid = render_section(
                    frame,
                    &section,
                    &mut rows,
                    SectionState {
                        sliding,
                        ..SectionState::default()
                    },
                    &mut hits,
                );
            })
            .unwrap();
        let row: String = (0..40)
            .map(|column| terminal.backend().buffer()[(column, 0)].symbol())
            .collect();
        (slid, row)
    };

    let short = "main";
    let (slid, row) = header(short, Some(0));
    assert!(!slid, "a caption that fits does not move: {row:?}");
    assert!(row.contains(short), "{row:?}");

    // Longer than the room the title leaves it.
    let long = "refactor/a-branch-nobody-shortened";
    let (slid, at_rest) = header(long, None);
    assert!(!slid, "and nothing moves unasked: {at_rest:?}");

    let (slid, first) = header(long, Some(0));
    assert!(slid, "asked, it slides: {first:?}");
    // It holds its start for a rest of ten beats, so a pointer crossing
    // the header on its way elsewhere sees nothing move.
    let (_, resting) = header(long, Some(9));
    assert_eq!(first, resting, "still resting: {resting:?}");
    // Then two beats a column, so the clock the spinners turn on does not
    // read as a flicker here.
    let (_, same) = header(long, Some(11));
    assert_eq!(first, same, "a column every other beat: {same:?}");
    let (_, moved) = header(long, Some(12));
    assert_ne!(first, moved, "and then it has moved: {moved:?}");

    // It comes round rather than jumping back: one full cycle of the
    // run, its rest included, lands on what it started from.
    let cycle = long.chars().count() + 3;
    let (_, round) = header(long, Some(10 + cycle * 2));
    assert_eq!(first, round, "one cycle returns it: {round:?}");
}

/// A section's row slides its name under the pointer the way its header
/// slides the caption: a commit's subject is whatever somebody wrote, and
/// the timeline cut every long one at an "…" with no way to read the rest.
#[test]
fn a_rows_name_too_long_for_its_room_slides_under_the_pointer() {
    let long = "feat(workspace): a subject nobody kept under the column's width";
    let section = Section {
        title: "timeline".to_owned(),
        caption: Span::new("main", Role::Muted),
        collapsed: false,
        scroll: 0,
        tree: None,
        lit: Vec::new(),
        rows: vec![uze_extensions::view::SectionRow {
            mark: uze_extensions::view::RowMark::Commit,
            mark_role: Role::Muted,
            name: Span::new(long, Role::Dim),
            trailing: Span::new("8m", Role::Muted),
        }],
    };
    let draw = |sliding: Option<(ViewHit, usize)>| {
        let mut terminal = Terminal::new(TestBackend::new(32, 3)).unwrap();
        let mut slid = false;
        terminal
            .draw(|frame| {
                let mut rows = crate::ui::Rows::over(frame.area());
                slid = render_section(
                    frame,
                    &section,
                    &mut rows,
                    SectionState {
                        sliding,
                        ..SectionState::default()
                    },
                    &mut Vec::new(),
                );
            })
            .unwrap();
        let row: String = (0..32)
            .map(|column| terminal.backend().buffer()[(column, 1)].symbol())
            .collect();
        (slid, row)
    };

    let (slid, resting) = draw(None);
    assert!(!slid && resting.contains('…'), "{resting:?}");
    let (slid, header) = draw(Some((ViewHit::ToggleSection, 30)));
    assert!(!slid, "a header that fits moves nothing: {header:?}");
    assert_eq!(header, resting, "and the row stays cut");

    let (slid, first) = draw(Some((ViewHit::SelectItem(0), 0)));
    let (_, later) = draw(Some((ViewHit::SelectItem(0), 20)));
    assert!(slid, "a sliding row keeps the clock turning");
    assert!(!first.contains('…'), "{first:?}");
    assert_ne!(first, later, "and it moves with the clock");
    assert!(later.contains("8m"), "the trailing value holds: {later:?}");
}

/// The row under the pointer has its name lifted to the bright text,
/// on the ground it already had, and no other row does.
#[test]
fn the_row_under_the_pointer_lifts_its_name() {
    let commit = |name: &str| uze_extensions::view::SectionRow {
        mark: uze_extensions::view::RowMark::Commit,
        mark_role: Role::Muted,
        name: Span::new(name, Role::Dim),
        trailing: Span::new("8m", Role::Muted),
    };
    let section = Section {
        title: "timeline".to_owned(),
        caption: Span::new("main", Role::Muted),
        collapsed: false,
        scroll: 0,
        tree: None,
        lit: Vec::new(),
        rows: vec![commit("fix(ui): one"), commit("feat(cli): two")],
    };
    let mut terminal = Terminal::new(TestBackend::new(40, 6)).unwrap();
    terminal
        .draw(|frame| {
            let mut rows = crate::ui::Rows::over(frame.area());
            render_section(
                frame,
                &section,
                &mut rows,
                SectionState {
                    lit_rows: &[1],
                    ..SectionState::default()
                },
                &mut Vec::new(),
            );
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    let bright = theme::color(Token::TextBright);
    // The header, then one row per commit; the name starts past the lead,
    // the mark and its gap.
    let name = TRAILING_PAD + 2;
    assert_ne!(buffer[(name, 1)].fg, bright, "the resting row's name");
    assert_eq!(buffer[(name, 2)].fg, bright, "the hovered row's name");
    assert_eq!(
        buffer[(name, 2)].bg,
        buffer[(name, 1)].bg,
        "on the same ground as its neighbour"
    );
}

/// The header is the handle the foot is pulled by, and nothing marks it
/// at rest: while it is pulled, its title goes to the accent, the one sign
/// the drag took before the rows move.
#[test]
fn a_pulled_header_lights_its_title() {
    let section = Section {
        title: "timeline".to_owned(),
        caption: Span::new("main", Role::Muted),
        collapsed: false,
        scroll: 0,
        tree: None,
        lit: Vec::new(),
        rows: Vec::new(),
    };
    let title_fg = |dragging: bool| {
        let mut terminal = Terminal::new(TestBackend::new(40, 1)).unwrap();
        terminal
            .draw(|frame| {
                let mut rows = crate::ui::Rows::over(frame.area());
                render_section(
                    frame,
                    &section,
                    &mut rows,
                    SectionState {
                        dragging,
                        ..SectionState::default()
                    },
                    &mut Vec::new(),
                );
            })
            .unwrap();
        // Past the lead and the chevron, on the title's first letter.
        terminal.backend().buffer()[(TRAILING_PAD + 2, 0)].fg
    };
    let accent = theme::color(Token::Accent);
    assert_ne!(title_fg(false), accent, "at rest");
    assert_eq!(title_fg(true), accent, "pulled");
}

/// Which drawn row a board's menu lands on: the first, with no frame
/// above it.
const MENU_ROW: usize = 0;

fn sample() -> View {
    View {
        tabs: Vec::new(),
        title: vec![Span::new("demo", Role::Bright)],
        caption: Vec::new(),
        navigator: Some(Navigator {
            field: None,
            heading: "CHANGES".to_owned(),
            badge: "2".to_owned(),
            focused: true,
            anchor: Some(1),
            choosing: None,
            menu: None,
            rows: vec![
                NavigatorRow::Group {
                    id: 0,
                    name: "src/".to_owned(),
                    depth: 0,
                    collapsed: false,
                    icon: RowIcon::Directory,
                },
                NavigatorRow::Item {
                    id: 7,
                    name: "ui.rs".to_owned(),
                    depth: 1,
                    marker: Span::new("M", Role::Warning),
                    marker_side: MarkerSide::Leading,
                    detail: String::new(),
                    selected: true,
                    icon: RowIcon::Code,
                },
            ],
        }),
        content: Content::Lines {
            first: 0,
            caret: None,
            editable: false,
            medium: Medium::Text,
            total: 1,
            heading: "DIFF · src/ui.rs".to_owned(),
            scroll: 0,
            lines: vec![ContentLine {
                gutter: "+".to_owned(),
                number: "12".to_owned(),
                tone: LineTone::Added,
                spans: vec![Span {
                    text: "let x = 1;".to_owned(),
                    role: Role::Default,
                    color: Some(Rgb(1, 2, 3)),
                    ground: None,
                    bold: false,
                    italic: false,
                    pressable: false,
                }],
                marked: false,
            }],
        },
        footer: vec![Command::Close],
        notice: None,
        confirm: None,
        modes: Vec::new(),
        subjects: Vec::new(),
        layout: ViewLayout::Sidebar,
        trail: Vec::new(),
        label: String::new(),
    }
}

/// A band is told apart from the tree by form — its name in capitals
/// with its count beside it, in glyphs every font has — and the air
/// before the next one is drawn blank and answers nothing.
#[test]
fn a_band_heading_is_set_apart_and_the_gap_before_it_is_air() {
    let mut view = sample();
    let navigator = view.navigator.as_mut().expect("the sample has a navigator");
    navigator.anchor = None;
    navigator.rows = vec![
        NavigatorRow::Band {
            id: 0,
            name: "in progress".to_owned(),
            count: 2,
            collapsed: false,
        },
        NavigatorRow::Item {
            id: 1,
            name: "a-change".to_owned(),
            depth: 1,
            marker: Span::new("1/2", Role::Muted),
            marker_side: MarkerSide::Trailing,
            detail: String::new(),
            selected: false,
            icon: RowIcon::None,
        },
        NavigatorRow::Gap,
        NavigatorRow::Band {
            id: 3,
            name: "ready to archive".to_owned(),
            count: 1,
            collapsed: true,
        },
    ];
    let (rows, hits) = draw(&view);

    let band = rows
        .iter()
        .position(|row| row.contains("IN PROGRESS 2"))
        .expect("the band's name is drawn in capitals, with its count");
    let gap = band + 2;
    assert!(
        rows[gap].chars().take(20).all(|glyph| glyph == ' '),
        "the gap is blank: {:?}",
        rows[gap]
    );
    assert!(rows[gap + 1].contains("READY TO ARCHIVE 1"));

    let answering: Vec<ViewHit> = hits
        .iter()
        .filter(|(rect, _)| usize::from(rect.y) == gap && rect.x < 20)
        .map(|(_, hit)| *hit)
        .collect();
    assert!(
        answering.is_empty(),
        "the gap answers nothing: {answering:?}"
    );
    assert!(
        hits.iter()
            .any(|(rect, hit)| usize::from(rect.y) == band && *hit == ViewHit::ToggleGroup(0)),
        "a band folds from its heading"
    );
}

fn draw(view: &View) -> (Vec<String>, Vec<(Rect, ViewHit)>) {
    framed(view, 90, 14, uze_keys::Scope::Code)
}

/// The surface the way the workspace draws it: the bar's leading slot on
/// the first row, holding the surface's navigation, and the surface under
/// it — drawn first, so a selector's list opens over it.
fn framed(
    view: &View,
    width: u16,
    height: u16,
    scope: uze_keys::Scope,
) -> (Vec<String>, Vec<(Rect, ViewHit)>) {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let mut hits = Vec::new();
    terminal
        .draw(|frame| {
            let area = frame.area();
            let slot = Rect::new(area.x, area.y, area.width, 1);
            let surface = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
            render(
                frame,
                view,
                surface,
                NavigatorFrame {
                    width: Some(24),
                    scroll: NavigatorScroll::default(),
                    resizing: false,
                    sliding: None,
                },
                FooterKeys {
                    scope,
                    hovered: None,
                    host: &[],
                    page: None,
                },
                None,
                &mut hits,
            );
            let mut navigation = Vec::new();
            render_navigation(frame, view, slot, surface, None, &mut navigation);
            hits.splice(0..0, navigation);
        })
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let rows = (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol())
                .collect()
        })
        .collect();
    (rows, hits)
}

/// With no list there is no list's column: the message is centred on
/// the whole width, the keys start at its left edge, and there is no
/// edge to drag.
#[test]
fn a_view_with_no_navigator_takes_the_whole_width() {
    let view = View {
        navigator: None,
        content: Content::Message {
            text: "Nothing here".to_owned(),
            hint: None,
            role: Role::Muted,
        },
        ..sample()
    };
    let (rows, hits) = draw(&view);

    let message = rows
        .iter()
        .find(|row: &&String| row.contains("Nothing here"))
        .expect("the message is drawn");
    let left = message.find("Nothing here").unwrap();
    let right = message.len() - left - "Nothing here".len();
    assert!(
        left.abs_diff(right) <= 1,
        "centred on 90 columns: {message:?}"
    );
    assert!(
        rows.last().unwrap().starts_with("esc"),
        "the keys start at the frame's edge: {:?}",
        rows.last()
    );
    assert!(
        !hits
            .iter()
            .any(|(_, hit)| matches!(hit, ViewHit::GrabNavigatorEdge)),
        "no column, no edge"
    );
}

/// What a hint quotes is drawn apart, without its backticks — and stays
/// apart on the next row when a fold split the quote.
#[test]
fn a_hint_draws_what_it_quotes_apart() {
    let mut quoted = false;
    let first = hint_line("Run `uze agent", &mut quoted);
    let second = hint_line("artifacts check` now", &mut quoted);
    let text = |line: &Line<'_>| {
        line.spans
            .iter()
            .map(|s| s.content.to_string())
            .collect::<String>()
    };
    assert_eq!(text(&first), "Run uze agent");
    assert_eq!(text(&second), "artifacts check now");
    assert_eq!(first.spans[1].style, theme::fg(Token::TextPrimary));
    assert_eq!(second.spans[0].style, theme::fg(Token::TextPrimary));
    assert_eq!(second.spans[1].style, theme::fg(Token::TextMuted));
    assert!(!quoted, "a closed quote leaves nothing open");
}

/// A hint's own lines are kept, and kept as written where they fit:
/// a list lined up in columns stays lined up.
#[test]
fn a_hint_keeps_its_lines_and_their_spacing() {
    let rows = hint_rows(
        "Pick one:\n\nOpenSpec   openspec/\nSpec Kit   .specify/",
        48,
    );
    assert_eq!(
        rows,
        [
            "Pick one:",
            "",
            "OpenSpec   openspec/",
            "Spec Kit   .specify/"
        ]
    );
    assert_eq!(
        hint_rows("one two three", 7),
        ["one two", "three"],
        "a line wider than the measure still folds"
    );
}

/// A refused gesture says so on the footer's row, in the ink its role
/// names, beside the keys rather than over them: otherwise a key that
/// was refused is a key that seemed to do nothing.
#[test]
fn a_notice_is_said_at_the_end_of_the_footer() {
    let view = View {
        notice: Some(Span::new("a.txt has unsaved changes", Role::Warning)),
        ..sample()
    };
    let mut terminal = Terminal::new(TestBackend::new(90, 14)).unwrap();
    terminal
        .draw(|frame| {
            render(
                frame,
                &view,
                frame.area(),
                NavigatorFrame {
                    width: Some(24),
                    scroll: NavigatorScroll::default(),
                    resizing: false,
                    sliding: None,
                },
                FooterKeys {
                    scope: uze_keys::Scope::Code,
                    hovered: None,
                    host: &[],
                    page: None,
                },
                None,
                &mut Vec::new(),
            );
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    let footer = buffer.area.height - 1;
    let row: String = (0..buffer.area.width)
        .map(|column| buffer[(column, footer)].symbol())
        .collect();
    assert!(
        row.trim_end().ends_with("a.txt has unsaved changes"),
        "{row:?}"
    );
    let at = row.find("a.txt").expect("the notice is on the row") as u16;
    assert_eq!(buffer[(at, footer)].fg, theme::color(Token::StateWarning));
    let (without, _) = draw(&sample());
    let hints = without[usize::from(footer)].trim_end();
    assert!(
        row.starts_with(hints),
        "the keys stay where they were: {row:?} against {hints:?}"
    );
}

/// The control that says where you are wears the same neutral lift
/// the board's own selector does — never the accent tint, which is
/// what a *list* marks its selection with. One extension, two
/// surfaces, one vocabulary.
#[test]
fn the_control_wears_the_lift_and_the_list_wears_the_tint() {
    let mut terminal = Terminal::new(TestBackend::new(40, 4)).unwrap();
    terminal
        .draw(|frame| {
            render_chips(
                frame,
                0,
                0,
                &[
                    Mode {
                        label: "Files".to_owned(),
                        active: true,
                        icon: RowIcon::None,
                    },
                    Mode {
                        label: "Map".to_owned(),
                        active: false,
                        icon: RowIcon::None,
                    },
                ],
                &mut Vec::new(),
                ViewHit::SelectSubject,
            );
        })
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    assert_eq!(
        buffer[(1, 0)].bg,
        theme::color(Token::SurfaceRaised),
        "the member you are on is lifted, not tinted"
    );
    assert_ne!(
        theme::color(Token::SurfaceRaised),
        theme::color(Token::SurfaceSelected),
        "and the two are genuinely different grounds"
    );
    assert_eq!(
        buffer[(9, 0)].bg,
        theme::color(Token::SurfaceBackground),
        "a member you are not on has no ground at all"
    );
}

/// A flat row reads name, then where it sits, quieter, then its status
/// at the right edge — and in a narrow column the place gives way
/// before the name does.
#[test]
fn a_flat_row_pins_its_marker_right_and_gives_up_the_detail_first() {
    let marker = Span::new("M", Role::Warning);
    let drawn = |width: u16| {
        let mut spans = vec![TextSpan::raw(" ")];
        push_flat_label(
            &mut spans,
            width,
            "ui.rs",
            "src/components/network",
            Style::default(),
            &marker,
        );
        spans
    };

    let wide = drawn(40);
    let text: String = wide.iter().map(|span| span.content.as_ref()).collect();
    assert!(
        text.starts_with(" ui.rs src/components/network"),
        "{text:?}"
    );
    assert!(text.ends_with(&format!("M{}", " ".repeat(TRAILING_PAD.into()))));
    assert_eq!(spans_width(&wide), 40, "the marker is pinned to the edge");
    let detail = wide
        .iter()
        .find(|span| span.content.contains("src/"))
        .expect("the place is drawn");
    assert_eq!(detail.style.fg, Some(theme::color(Token::TextMuted)));

    let narrow = drawn(12);
    let text: String = narrow.iter().map(|span| span.content.as_ref()).collect();
    assert!(text.contains("ui.rs") && !text.contains("src"), "{text:?}");
    assert_eq!(spans_width(&narrow), 12);
}

/// The header is one row with a question at each end: which half you
/// are in, and how the half you are in is drawn.
///
/// The row is the surface's own — it starts at the pane's edge and
/// spans both columns — so switching halves, which
/// switches the layout under it, leaves every control on it exactly
/// where it was.
#[test]
fn the_navigation_is_the_bars_and_does_not_move_with_the_layout() {
    let sidebar = View {
        tabs: Vec::new(),
        title: vec![Span::new("code", Role::Muted)],
        caption: Vec::new(),
        navigator: Some(Navigator {
            field: None,
            heading: "FILES".to_owned(),
            badge: "7".to_owned(),
            focused: true,
            rows: vec![NavigatorRow::Item {
                id: 0,
                name: "main.rs".to_owned(),
                depth: 0,
                marker: Span::new("", Role::Muted),
                marker_side: MarkerSide::Leading,
                detail: String::new(),
                selected: true,
                icon: RowIcon::None,
            }],
            anchor: None,
            choosing: None,
            menu: None,
        }),
        content: Content::Lines {
            heading: "main.rs".to_owned(),
            scroll: 0,
            first: 0,
            total: 1,
            lines: vec![ContentLine {
                gutter: " ".to_owned(),
                number: "1".to_owned(),
                tone: LineTone::Neutral,
                spans: vec![Span::new("fn main() {}", Role::Default)],
                marked: false,
            }],
            caret: None,
            editable: false,
            medium: Medium::Text,
        },
        footer: Vec::new(),
        notice: None,
        confirm: None,
        modes: vec![
            Mode {
                label: "Preview".to_owned(),
                active: true,
                icon: RowIcon::None,
            },
            Mode {
                label: "Source".to_owned(),
                active: false,
                icon: RowIcon::None,
            },
        ],
        subjects: vec![
            Mode {
                label: "Files".to_owned(),
                active: true,
                icon: RowIcon::None,
            },
            Mode {
                label: "Map".to_owned(),
                active: false,
                icon: RowIcon::None,
            },
            Mode {
                label: "Changes".to_owned(),
                active: false,
                icon: RowIcon::None,
            },
        ],
        layout: ViewLayout::Sidebar,
        trail: Vec::new(),
        label: String::new(),
    };
    let (rows, hits) = draw_sized(&sidebar, 80, 12);
    assert!(
        rows[0].contains("files") && rows[0].contains("changes"),
        "the halves are the bar's, in its lower case: {:?}",
        rows[0]
    );
    assert!(
        !rows[0].contains("Preview"),
        "and only the halves: how to draw one stays in the surface: {:?}",
        rows[0]
    );
    assert!(
        rows[1].contains("main.rs") && rows[1].contains("Preview"),
        "the modes ride the content's own heading row: {:?}",
        rows[1]
    );
    let nav_at = |hits: &[(Rect, ViewHit)]| {
        hits.iter()
            .find(|(_, hit)| matches!(hit, ViewHit::SelectSubject(0)))
            .map(|(rect, _)| (rect.x, rect.y))
            .expect("the halves can be pointed at")
    };
    let sidebar_at = nav_at(&hits);
    assert_eq!(sidebar_at, (0, 0), "flush with the slot's corner");

    // The map takes the frame, which is the switch that used to move
    // the control a column sideways.
    let board = View {
        navigator: None,
        layout: ViewLayout::Board,
        modes: vec![Mode {
            label: "Map".to_owned(),
            active: true,
            icon: RowIcon::None,
        }],
        ..sidebar
    };
    let (rows, hits) = draw_sized(&board, 80, 12);
    assert!(rows[0].contains("files"), "the same row: {:?}", rows[0]);
    assert_eq!(nav_at(&hits), sidebar_at, "at the same cell");
}

/// A row's menu is drawn under that row, over whatever it covers, and
/// its entries are the first thing a click there lands on.
#[test]
fn a_row_menu_lies_under_its_row_and_takes_the_click() {
    let row = |id: usize, name: &str| NavigatorRow::Item {
        id,
        name: name.to_owned(),
        depth: 0,
        marker: Span::new("M", Role::Warning),
        marker_side: MarkerSide::Trailing,
        detail: String::new(),
        selected: id == 1,
        icon: RowIcon::None,
    };
    let view = View {
        tabs: Vec::new(),
        title: vec![Span::new("code", Role::Muted)],
        caption: Vec::new(),
        navigator: Some(Navigator {
            field: None,
            heading: "CHANGES".to_owned(),
            badge: "3".to_owned(),
            focused: true,
            rows: vec![row(0, "a.rs"), row(1, "b.rs"), row(2, "c.rs")],
            anchor: None,
            choosing: None,
            menu: Some(RowMenu {
                row: 1,
                entries: vec!["Open file".to_owned(), "Copy path".to_owned()],
                highlighted: 0,
            }),
        }),
        content: Content::Message {
            text: String::new(),
            hint: None,
            role: Role::Muted,
        },
        footer: Vec::new(),
        notice: None,
        confirm: None,
        modes: Vec::new(),
        subjects: Vec::new(),
        layout: ViewLayout::Sidebar,
        trail: Vec::new(),
        label: String::new(),
    };
    let (rows, hits) = draw_with_menu(&view, None);

    let at = |wanted: ViewHit| {
        hits.iter()
            .find(|(_, hit)| *hit == wanted)
            .map(|(rect, _)| *rect)
            .expect("drawn")
    };
    let (opened_on, first) = (at(ViewHit::SelectItem(1)), at(ViewHit::MenuEntry(0)));
    assert!(first.y > opened_on.y, "under the row it was opened on");
    assert!(rows[first.y as usize].contains("Open file"), "{rows:?}");
    let over = hits
        .iter()
        .find(|(rect, _)| rect.contains(ratatui::layout::Position::new(first.x, first.y)))
        .map(|(_, hit)| *hit);
    assert_eq!(
        over,
        Some(ViewHit::MenuEntry(0)),
        "the entry, not the row under it"
    );

    // Asked for by the pointer, it opens where the pointer is.
    let pointer = Rect::new(30, 4, 1, 1);
    let (_, hits) = draw_with_menu(&view, Some(pointer));
    let first = hits
        .iter()
        .find(|(_, hit)| *hit == ViewHit::MenuEntry(0))
        .map(|(rect, _)| *rect)
        .expect("drawn");
    assert!(
        first.y > pointer.y && first.x.abs_diff(pointer.x) <= 2,
        "at the pointer: {first:?}"
    );
}

/// A surface's question is the product's dialog: its title, subject,
/// what agreeing does, and the two answers as buttons.
#[test]
fn a_surfaces_question_is_drawn_as_the_products_dialog() {
    let view = View {
        tabs: Vec::new(),
        title: Vec::new(),
        caption: Vec::new(),
        navigator: None,
        content: Content::Message {
            text: String::new(),
            hint: None,
            role: Role::Muted,
        },
        footer: Vec::new(),
        notice: None,
        confirm: Some(uze_extensions::view::Confirm {
            title: "Discard changes".to_owned(),
            subject: "src/ui.rs".to_owned(),
            body: "Puts the file back.".to_owned(),
            confirm: "Discard".to_owned(),
            on_confirm: false,
            field: None,
        }),
        modes: Vec::new(),
        subjects: Vec::new(),
        layout: ViewLayout::Sidebar,
        trail: Vec::new(),
        label: String::new(),
    };
    let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
    let mut answers = Vec::new();
    terminal
        .draw(|frame| {
            render_confirm(
                frame,
                view.confirm.as_ref().expect("asked"),
                None,
                None,
                frame.area(),
                uze_keys::Scope::Code,
                &mut answers,
            );
        })
        .unwrap();
    let screen: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect();
    for words in [
        "Discard changes",
        "src/ui.rs",
        "Puts the file back.",
        "Cancel",
        "Discard",
    ] {
        assert!(screen.contains(words), "{words:?} is on the dialog");
    }
    assert_eq!(
        answers.iter().map(|(_, hit)| *hit).collect::<Vec<_>>(),
        [ViewHit::Answer(false), ViewHit::Answer(true)],
        "the way out before the affirmative"
    );
}

/// A third party's question says whose it is beside what it asks about.
#[test]
fn a_declared_extensions_question_is_attributed() {
    let confirm = uze_extensions::view::Confirm {
        title: "Archive the phase".to_owned(),
        subject: "phase 12".to_owned(),
        body: "Moves it out of the milestone.".to_owned(),
        confirm: "Archive".to_owned(),
        on_confirm: false,
        field: None,
    };
    let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
    terminal
        .draw(|frame| {
            render_confirm(
                frame,
                &confirm,
                Some("gsd-band@studio"),
                None,
                frame.area(),
                uze_keys::Scope::Declared,
                &mut Vec::new(),
            );
        })
        .unwrap();
    let screen: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect();
    assert!(screen.contains("phase 12  gsd-band@studio"), "{screen}");
}

fn draw_with_menu(view: &View, at: Option<Rect>) -> (Vec<String>, Vec<(Rect, ViewHit)>) {
    let mut terminal = Terminal::new(TestBackend::new(80, 16)).unwrap();
    let mut hits = Vec::new();
    terminal
        .draw(|frame| {
            render(
                frame,
                view,
                frame.area(),
                NavigatorFrame {
                    width: Some(24),
                    scroll: NavigatorScroll::default(),
                    resizing: false,
                    sliding: None,
                },
                FooterKeys {
                    scope: uze_keys::Scope::Code,
                    hovered: None,
                    host: &[],
                    page: None,
                },
                None,
                &mut hits,
            );
            render_row_menu(frame, view, frame.area(), at, &mut hits);
        })
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let rows = (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol())
                .collect()
        })
        .collect();
    (rows, hits)
}

/// A board's footer carries two things — the keys on its left and
/// what is drawn on its right — and they are written into one row.
/// Narrow enough and they used to meet in the middle, which reads as
/// neither: `g ren3 boxes · 2 edges`.
#[test]
fn a_boards_hints_stop_before_its_caption() {
    let view = View {
        tabs: Vec::new(),
        title: vec![Span::new("architect", Role::Muted)],
        caption: Vec::new(),
        navigator: None,
        content: Content::Lines {
            first: 0,
            caret: None,
            editable: false,
            medium: Medium::Text,
            total: 1,
            heading: "3 boxes · 2 edges · containers.mmd".to_owned(),
            scroll: 0,
            lines: Vec::new(),
        },
        footer: vec![
            Command::Close,
            Command::ChooseItem,
            Command::NextView,
            Command::NextMode,
        ],
        notice: None,
        confirm: None,
        modes: Vec::new(),
        subjects: Vec::new(),
        layout: ViewLayout::Board,
        trail: Vec::new(),
        label: String::new(),
    };

    for width in [70, 90, 118] {
        let (rows, _) = draw_sized(&view, width, 12);
        let footer = rows
            .iter()
            .find(|row| row.contains("3 boxes"))
            .cloned()
            .unwrap_or_else(|| panic!("the caption is drawn at {width} columns: {rows:?}"));
        // Whatever room is left, the two never touch: the hints end,
        // then blank cells, then the caption.
        let caption = footer
            .find("3 boxes")
            .expect("the caption starts where it starts");
        assert!(
            footer[..caption].ends_with("  "),
            "hints ran into the caption at {width} columns: {footer:?}"
        );
        // And what is kept is whole: a list cut at the edge ends in
        // half a word, which reads as a key nobody can press.
        let hints = footer[..caption].trim_end();
        assert!(
            hints.is_empty() || KEPT_WHOLE.iter().any(|label| hints.ends_with(label)),
            "a hint was cut mid-word at {width} columns: {footer:?}"
        );
    }
}

/// Every label this view's own footer can end on. Ending on anything
/// else is a word the edge took half of.
const KEPT_WHOLE: [&str; 4] = ["close", "artifacts", "artifact", "rendering"];

fn draw_sized(view: &View, width: u16, height: u16) -> (Vec<String>, Vec<(Rect, ViewHit)>) {
    framed(view, width, height, uze_keys::Scope::Architect)
}

/// A click anywhere on a board's drawing resolves to the cell that was
/// drawn there, in the space the frame reports having drawn in.
///
/// Both halves matter, and the second is the one that was wrong. A
/// surface that places things in the room it is given — the map's
/// tiles, the architect's diagrams — answers a click by laying itself
/// out again, so it has to be told the same room twice. The click path
/// used to recompute that from the pane's size instead of the frame's,
/// which is smaller by the sidebar and the tab strip: the right and
/// bottom bands of the drawing belonged to no tile at all, and
/// everything else belonged to the wrong one.
#[test]
fn a_board_click_resolves_in_the_space_the_frame_drew_in() {
    for (width, height) in [(90u16, 24u16), (120, 36), (70, 20)] {
        let area = Rect::new(0, 0, width, height);
        let (_, board_rect, _) = board_rows(area);
        let space = board_space(area);
        let lines: Vec<ContentLine> = (0..space.height)
            .map(|_| ContentLine {
                gutter: String::new(),
                number: String::new(),
                tone: LineTone::Neutral,
                spans: vec![Span::new("x".repeat(space.width as usize), Role::Default)],
                marked: false,
            })
            .collect();
        let view = View {
            tabs: Vec::new(),
            title: vec![Span::new("Map", Role::Bright)],
            caption: Vec::new(),
            navigator: None,
            content: Content::Lines {
                first: 0,
                heading: String::new(),
                scroll: 0,
                total: lines.len(),
                lines,
                caret: None,
                editable: false,
                medium: Medium::Text,
            },
            footer: vec![Command::Close],
            notice: None,
            confirm: None,
            modes: Vec::new(),
            subjects: Vec::new(),
            layout: ViewLayout::Board,
            trail: Vec::new(),
            label: String::new(),
        };

        let mut hits = Vec::new();
        let mut reported = uze_extensions::view::Size::default();
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| {
                reported = render(
                    frame,
                    &view,
                    frame.area(),
                    NavigatorFrame {
                        width: Some(24),
                        scroll: NavigatorScroll::default(),
                        resizing: false,
                        sliding: None,
                    },
                    FooterKeys {
                        scope: uze_keys::Scope::Architect,
                        hovered: None,
                        host: &[],
                        page: None,
                    },
                    None,
                    &mut hits,
                )
                .content_space;
            })
            .unwrap();

        assert_eq!(
            reported, space,
            "{width}x{height}: the frame must report the board it drew in"
        );

        for row in board_rect.y..board_rect.bottom() {
            for column in board_rect.x..board_rect.right() {
                let (rect, hit) = hits
                    .iter()
                    .find(|(rect, hit)| {
                        matches!(hit, ViewHit::PlaceCaret { .. })
                            && rect.x <= column
                            && column < rect.right()
                            && rect.y <= row
                            && row < rect.bottom()
                    })
                    .expect("every drawn cell of a board is clickable");
                let ViewHit::PlaceCaret { line, cell } = hit else {
                    unreachable!("filtered to PlaceCaret");
                };
                let resolved = caret_cell_at(*rect, *cell, column, 0);
                assert_eq!(
                    (*line, resolved),
                    (
                        usize::from(row - board_rect.y),
                        usize::from(column - board_rect.x)
                    ),
                    "{width}x{height}: cell ({column}, {row})"
                );
                assert!(
                    *line < usize::from(reported.height) && resolved < usize::from(reported.width),
                    "{width}x{height}: ({column}, {row}) resolved outside the \
                         space the surface was laid out in"
                );
            }
        }
    }
}

/// A board menu of `groups` areas, each holding `items` artifacts,
/// offered as `trail` — empty for a list to pick from, or a step per
/// level with the one being looked at marked.
fn board(groups: usize, items: usize, trail: &[(&str, bool)]) -> View {
    let mut rows = Vec::new();
    for group in 0..groups {
        rows.push(NavigatorRow::Group {
            id: group * items,
            name: format!("Area {group}"),
            depth: 0,
            collapsed: false,
            icon: RowIcon::None,
        });
        rows.extend((0..items).map(|item| NavigatorRow::Item {
            id: group * items + item,
            name: format!("Artifact {group}{item}"),
            depth: 1,
            marker: Span::default(),
            marker_side: MarkerSide::Leading,
            detail: String::new(),
            selected: group == 0 && item == 0,
            icon: RowIcon::None,
        }));
    }
    View {
        tabs: Vec::new(),
        title: vec![Span::new("Board", Role::Bright)],
        caption: Vec::new(),
        navigator: Some(Navigator {
            field: None,
            heading: String::new(),
            badge: String::new(),
            focused: false,
            anchor: None,
            choosing: None,
            menu: None,
            rows,
        }),
        content: Content::Lines {
            first: 0,
            heading: String::new(),
            scroll: 0,
            lines: Vec::new(),
            total: 0,
            caret: None,
            editable: false,
            medium: Medium::Text,
        },
        footer: vec![Command::Close],
        notice: None,
        confirm: None,
        modes: Vec::new(),
        subjects: Vec::new(),
        layout: ViewLayout::Board,
        trail: trail
            .iter()
            .map(|&(name, current)| TrailStep::new(name, current))
            .collect(),
        label: String::new(),
    }
}

/// A selector that opens onto nothing but what is already on show is
/// not a control: no mark that says it opens, and no press that does.
#[test]
fn a_selector_with_one_choice_neither_opens_nor_says_it_does() {
    let chevron = theme::glyph(Symbol::ChevronExpanded);
    let (drawn, hits) = draw_sized(&board(1, 1, &[]), 80, 20);
    let menu = drawn[MENU_ROW].clone();
    assert!(!menu.contains(&chevron), "no mark on either: {menu}");
    assert!(!menu.contains(" 1 "), "nor a count of one: {menu}");
    assert!(
        !hits
            .iter()
            .any(|(_, hit)| matches!(hit, ViewHit::ChooseGroup | ViewHit::ChooseItem)),
        "and neither can be pressed"
    );

    let (drawn, hits) = draw_sized(&board(2, 3, &[]), 80, 20);
    assert_eq!(
        drawn[MENU_ROW].matches(chevron.as_str()).count(),
        2,
        "both open where there is a choice: {}",
        drawn[MENU_ROW]
    );
    assert!(
        hits.iter().any(|(_, h)| *h == ViewHit::ChooseGroup)
            && hits.iter().any(|(_, h)| *h == ViewHit::ChooseItem)
    );
}

/// The second half of the menu is one control or the other, never
/// both: an area that descends is walked, and one that does not is
/// picked from. Which it is, is the view's answer, not the host's.
#[test]
fn an_area_that_descends_is_walked_and_one_that_does_not_is_picked_from() {
    let chevron = theme::glyph(Symbol::ChevronExpanded);
    let (drawn, hits) = draw_sized(&board(2, 3, &[]), 100, 20);
    assert_eq!(
        drawn[MENU_ROW].matches(chevron.as_str()).count(),
        2,
        "a set is two lists: {}",
        drawn[MENU_ROW]
    );
    assert!(hits.iter().any(|(_, h)| *h == ViewHit::ChooseItem));

    // Standing on the middle level of three: the one behind is the
    // way back, the one ahead is a level this descent reaches.
    let ladder = board(
        2,
        3,
        &[
            ("Context", false),
            ("Containers", true),
            ("Components", false),
        ],
    );
    let (drawn, hits) = draw_sized(&ladder, 100, 20);
    let menu = drawn[MENU_ROW].clone();
    assert!(
        menu.contains("Context") && menu.contains("Containers") && menu.contains("Components"),
        "every level is on show at once: {menu}"
    );
    assert_eq!(
        menu.matches(chevron.as_str()).count(),
        1,
        "and only the area is still a list: {menu}"
    );
    assert!(
        !hits.iter().any(|(_, h)| *h == ViewHit::ChooseItem),
        "a descent is walked, not opened"
    );
    assert!(
        hits.iter().any(|(_, h)| *h == ViewHit::SelectTrail(0))
            && hits.iter().any(|(_, h)| *h == ViewHit::SelectTrail(2)),
        "both directions are a place to go: {hits:?}"
    );
    assert!(
        !hits.iter().any(|(_, h)| *h == ViewHit::SelectTrail(1)),
        "except where the viewer already is"
    );
}

/// A descent too long for the row is cut around the step the viewer
/// is on — the one step that must never be the one cut off.
#[test]
fn a_descent_wider_than_the_row_keeps_the_step_it_is_standing_on() {
    let steps: Vec<(String, bool)> = (0..12)
        .map(|level| (format!("Level number {level}"), level == 7))
        .collect();
    let borrowed: Vec<(&str, bool)> = steps
        .iter()
        .map(|(name, current)| (name.as_str(), *current))
        .collect();
    let (drawn, _) = draw_sized(&board(2, 3, &borrowed), 70, 20);
    let menu = drawn[MENU_ROW].clone();
    assert!(menu.contains("Level number 7"), "{menu}");
    assert!(
        menu.contains(&theme::glyph(Symbol::Ellipsis)),
        "cut: {menu}"
    );
}

/// A group with more items than the board has rows: the list shows the
/// rows around the highlighted one and says where in the list that is,
/// so its last row is not mistaken for the last there is.
#[test]
fn a_list_longer_than_the_board_keeps_the_highlight_in_view_and_says_where_it_is() {
    let mut rows = vec![NavigatorRow::Group {
        id: 0,
        name: "Flowchart".to_owned(),
        depth: 0,
        collapsed: false,
        icon: RowIcon::None,
    }];
    rows.extend((0..30).map(|id| NavigatorRow::Item {
        id,
        name: format!("Flow {id:02}"),
        depth: 1,
        marker: Span::default(),
        marker_side: MarkerSide::Leading,
        detail: String::new(),
        selected: id == 0,
        icon: RowIcon::None,
    }));
    let view = View {
        tabs: Vec::new(),
        title: vec![Span::new("Board", Role::Bright)],
        caption: Vec::new(),
        navigator: Some(Navigator {
            field: None,
            heading: String::new(),
            badge: String::new(),
            focused: false,
            anchor: None,
            choosing: Some(Choosing::Item(20)),
            menu: None,
            rows,
        }),
        content: Content::Lines {
            first: 0,
            heading: String::new(),
            scroll: 0,
            lines: Vec::new(),
            total: 0,
            caret: None,
            editable: false,
            medium: Medium::Text,
        },
        footer: vec![Command::Close],
        notice: None,
        confirm: None,
        modes: Vec::new(),
        subjects: Vec::new(),
        layout: ViewLayout::Board,
        trail: Vec::new(),
        label: String::new(),
    };
    let (drawn, hits) = draw_sized(&view, 80, 20);
    let text = drawn.join("\n");
    assert!(text.contains("Flowchart 30"), "{text}");
    assert!(
        text.contains("Flow 20") && !text.contains("Flow 02"),
        "{text}"
    );
    assert!(text.contains("21/30"), "{text}");
    let first_hit = hits
        .iter()
        .find(|(_, hit)| matches!(hit, ViewHit::SelectItem(_)))
        .map(|(_, hit)| *hit);
    assert_ne!(
        first_hit,
        Some(ViewHit::SelectItem(0)),
        "the rows cut off are not clickable"
    );
}

/// A board is drawn as the extension cut it: the screen it was told
/// about is the screen it gets, so no row is folded and the last
/// column is still the drawing's. Then the click: the row and column
/// the host resolves must land in the box drawn there.
#[test]
fn a_board_is_drawn_as_it_was_cut_and_a_click_lands_in_the_box_under_it() {
    use uze_extensions::architect;
    let (width, height) = (150, 45);
    let space = board_space(Rect::new(0, 0, width, height));
    let mut state = architect::ArchitectView::opening("~/project".to_owned());
    let artifacts: Vec<architect::Artifact> = [
        (
            "containers.mmd",
            include_str!("../../../docs/architecture/containers.mmd"),
        ),
        (
            "system-context.mmd",
            include_str!("../../../docs/architecture/system-context.mmd"),
        ),
        (
            "install-sequence.mmd",
            include_str!("../../../docs/architecture/install-sequence.mmd"),
        ),
        (
            "crate-layering.mmd",
            include_str!("../../../docs/architecture/crate-layering.mmd"),
        ),
        (
            "install-pipeline.mmd",
            include_str!("../../../docs/architecture/install-pipeline.mmd"),
        ),
    ]
    .map(|(origin, source)| architect::Artifact::read(origin, source))
    .into();
    state.absorb(architect::ArtifactsAnswer {
        branch: "main".to_owned(),
        artifacts: architect::Artifacts::Found {
            artifacts,
            project: std::path::PathBuf::from("/project"),
        },
    });
    // The catalog opens on the outermost view; the box this clicks is a
    // container, one level in.
    architect::handle_mouse(&mut state, Some(ViewHit::SelectItem(1)), space);
    let (rows, hits) = draw_sized(&architect::view(&state, space), width, height);
    if std::env::var_os("UZE_SHOW_BOARD").is_some() {
        println!("{}", rows.join("\n"));
    }
    assert!(
        rows[MENU_ROW].contains("C4")
            && !rows[MENU_ROW].contains("C4 2")
            && rows[MENU_ROW].contains("Context")
            && rows[MENU_ROW].contains("Containers"),
        "one row: the area on show, then the way down to the view on show: {}",
        rows[MENU_ROW]
    );
    let modes_row = rows
        .iter()
        .find(|row| row.contains("Unicode"))
        .expect("the modes are drawn");
    assert!(
        modes_row.trim_start().starts_with("uze ") && rows[MENU_ROW].contains("Containers"),
        "the title is on the row of the modes, not on the way down: {modes_row}"
    );
    assert!(
        !rows[MENU_ROW].contains("Sequence") && !rows[MENU_ROW].contains("Install"),
        "and nothing of any other area: {}",
        rows[MENU_ROW]
    );
    let footer = rows[usize::from(height) - 1].as_str();
    assert!(
        footer.contains("o artifacts")
            && footer.contains("tab next artifact")
            && footer.contains("containers.mmd"),
        "the footer names the board's own keys: {footer}"
    );

    let title_row = rows
        .iter()
        .position(|row| row.contains("uze CLI"))
        .expect("the box is drawn") as u16;
    let drawn = &rows[usize::from(title_row)];
    let title_column = drawn[..drawn.find("uze CLI").unwrap()].chars().count() as u16;
    let (rect, hit) = hits
        .iter()
        .find(|(rect, hit)| {
            matches!(hit, ViewHit::PlaceCaret { .. })
                && rect.y == title_row
                && rect.x <= title_column
                && title_column < rect.x + rect.width
        })
        .expect("the row is a click target");
    let ViewHit::PlaceCaret { line, cell } = *hit else {
        unreachable!()
    };
    architect::handle_mouse(
        &mut state,
        Some(ViewHit::PlaceCaret {
            line,
            cell: cell + usize::from(title_column - rect.x),
        }),
        space,
    );
    let Content::Lines { heading, .. } = architect::view(&state, space).content else {
        panic!("a diagram is lines");
    };
    assert!(heading.starts_with("uze CLI"), "{heading}");
}

/// The whole point of the contract: an extension names a row, the host
/// decides where it went, so the host is the only side that can answer
/// a click.
#[test]
fn a_click_target_comes_from_what_the_host_drew() {
    let (rows, hits) = draw(&sample());
    // Not just any row mentioning the file: the content heading names
    // it too.
    let item_row = rows
        .iter()
        .position(|row: &String| row.contains("ui.rs") && !row.contains("DIFF"))
        .expect("the item is drawn") as u16;
    let hit = hits
        .iter()
        .find(|(_, hit)| matches!(hit, ViewHit::SelectItem(7)))
        .expect("the item is clickable by the id the extension gave it");
    assert_eq!(
        hit.0.y, item_row,
        "the hit must sit on the row the host actually drew"
    );
    assert!(
        hits.iter()
            .any(|(_, hit)| *hit == ViewHit::GrabNavigatorEdge),
        "the edge is one target for both of its jobs"
    );
}

/// An extension says what a row *is*; the vocabulary says what that
/// looks like. So the icon appears only where the active set draws
/// one, and takes no column where it does not — which is every
/// built-in set but `nerd`, because plain Unicode has no folder mark
/// that is not an emoji.
///
/// Asserted at the seam rather than on a frame drawn under a swapped
/// theme: the active theme is process-wide, and a test that put `nerd`
/// in force to photograph a row would change the glyphs — and with the
/// declared widths, the column positions — under every other test
/// drawing at that moment. Which set declares which glyph is
/// `uze-theme`'s own question, and it answers it in
/// `every_nerd_glyph_is_an_icon_a_patched_font_supplies`.
#[test]
fn a_rows_icon_comes_from_the_set_and_takes_no_column_when_there_is_none() {
    // Every kind names a symbol, so a kind added later cannot quietly
    // draw nothing by falling through.
    for icon in [
        RowIcon::Directory,
        RowIcon::DirectoryOpen,
        RowIcon::File,
        RowIcon::Code,
        RowIcon::Markup,
        RowIcon::Config,
        RowIcon::Lock,
        RowIcon::Data,
        RowIcon::Image,
        RowIcon::Archive,
        RowIcon::Git,
        RowIcon::Legal,
    ] {
        let symbol = icon_symbol(icon).unwrap_or_else(|| panic!("{icon:?} names no symbol"));
        // And the set that has icons draws every one of them, in one
        // cell — resolved here rather than put in force.
        let mut layers = vec![uze_theme::default_file()];
        layers.extend(uze_theme::glyph_set_file("nerd"));
        let nerd = uze_theme::resolve_stack(
            &uze_theme::Identity::from_file("nerd", uze_theme::default_file()),
            &layers,
        )
        .expect("the bundled nerd set resolves")
        .theme;
        let drawn = nerd.symbol(symbol);
        assert!(
            !drawn.glyph().trim().is_empty(),
            "the nerd set draws nothing for {icon:?}"
        );
        assert_eq!(drawn.width(), 1, "{icon:?} is not one cell wide");

        // The default draws none of them, and the row holds no column
        // open for what is not there.
        assert!(
            uze_theme::default_theme().glyph(symbol).trim().is_empty(),
            "the default set grew a {icon:?} glyph — it has no column for one"
        );
    }
    assert!(row_icon(RowIcon::None).is_none());
    assert!(
        row_icon(RowIcon::Code).is_none(),
        "a blank glyph must take no column at all"
    );
}

/// A rendered document is the one content with no gutter, and the
/// gutter is where every other mode's left margin quietly came from.
/// Without a margin of its own, a wrapped paragraph runs into both
/// borders.
#[test]
fn unnumbered_content_is_inset_where_numbered_content_leans_on_its_gutter() {
    let prose = |text: &str| ContentLine {
        gutter: String::new(),
        number: String::new(),
        tone: LineTone::Neutral,
        spans: vec![Span {
            text: text.to_owned(),
            role: Role::Default,
            color: None,
            ground: None,
            bold: false,
            italic: false,
            pressable: false,
        }],
        marked: false,
    };

    let mut view = sample();
    let Content::Lines { lines, heading, .. } = &mut view.content else {
        unreachable!("the sample is Lines")
    };
    *lines = vec![prose("PROSE")];
    *heading = "HEADING".to_owned();
    let (rows, _) = draw(&view);

    // Measured against the heading rather than the frame: the heading
    // stands [`HEADING_INSET`] in from the content area's edge, so the
    // difference is the margin less that, and nothing else. In *columns*: the
    // frame's own rules are multi-byte, so a byte offset is not where
    // the terminal put anything.
    let column_of = |needle: &str| -> usize {
        rows.iter()
            .find_map(|row: &String| row.find(needle).map(|byte| row[..byte].chars().count()))
            .unwrap_or_else(|| panic!("`{needle}` is drawn"))
    };
    assert_eq!(
        column_of("PROSE") - column_of("HEADING"),
        usize::from(PROSE_INSET - HEADING_INSET),
        "prose must be inset from the edge its own heading sits on"
    );

    // And the numbered case is untouched — its gutter is the margin.
    let (numbered, _) = draw(&sample());
    let row = numbered
        .iter()
        .find(|row: &&String| row.contains("let x = 1;"))
        .expect("the code line is drawn");
    assert!(
        row.contains("12"),
        "the gutter still carries the number: {row:?}"
    );
}

/// A scrollbar is drawn only when there is something to scroll, and
/// the column it takes comes out of the content rather than sitting
/// on top of it.
#[test]
fn a_scrollbar_appears_only_when_the_content_outgrows_the_frame() {
    let mut view = sample();
    let Content::Lines { lines, total, .. } = &mut view.content else {
        unreachable!("the sample shows lines");
    };
    *total = lines.len();

    let (_rows, hits) = draw(&view);
    assert!(
        !hits
            .iter()
            .any(|(_, hit)| *hit == ViewHit::DragContentScrollbar),
        "one line in a tall frame has nowhere to scroll to"
    );

    let Content::Lines { total, .. } = &mut view.content else {
        unreachable!("the sample shows lines");
    };
    *total = 500;
    let (_rows, hits) = draw(&view);
    let track = hits
        .iter()
        .find(|(_, hit)| *hit == ViewHit::DragContentScrollbar)
        .expect("five hundred lines in a short frame is a scrollbar")
        .0;
    assert_eq!(track.width, crate::ui::widget::Scrollbar::width());
    assert!(
        track.height > 1,
        "the whole groove is the target, not just the handle"
    );
    // The complaint this answers: a groove a column short of the edge
    // and a divider beside it read as two controls arguing.
    let (_navigator, content, _footer) = content_columns(Rect::new(0, 0, 90, 14), Some(24));
    assert_eq!(
        track.x,
        content.right(),
        "the groove hugs the edge rather than leaving a gap beside it"
    );
}

/// A mode the keyboard can reach has to be one a pointer can reach,
/// drawn where the thing it changes is.
#[test]
fn the_modes_a_surface_offers_are_a_control_on_its_heading_row() {
    let mut view = sample();
    view.modes = vec![
        Mode {
            label: "Preview".to_owned(),
            active: false,
            icon: RowIcon::None,
        },
        Mode {
            label: "Source".to_owned(),
            active: true,
            icon: RowIcon::None,
        },
    ];
    let (rows, hits) = draw(&view);

    let segments: Vec<(Rect, usize)> = hits
        .iter()
        .filter_map(|(rect, hit)| match hit {
            ViewHit::SelectMode(index) => Some((*rect, *index)),
            _ => None,
        })
        .collect();
    assert_eq!(
        segments.len(),
        2,
        "both are offered, not just the other one"
    );
    assert_eq!(segments[0].1, 0);
    assert!(
        segments[0].0.x < segments[1].0.x,
        "in the order the extension gave them"
    );

    let heading_row = rows
        .iter()
        .position(|row: &String| row.contains("DIFF"))
        .expect("the heading is drawn") as u16;
    assert_eq!(
        segments[0].0.y, heading_row,
        "beside the heading of what they change, not in the footer"
    );
    assert!(
        rows[heading_row as usize].contains("Preview")
            && rows[heading_row as usize].contains("Source"),
        "and both labels are legible: {}",
        rows[heading_row as usize]
    );
}

/// A surface with one way of showing itself offers no choice, and the
/// heading gets the whole row back.
#[test]
fn a_surface_with_one_mode_draws_no_control() {
    let (_rows, hits) = draw(&sample());
    assert!(
        !hits
            .iter()
            .any(|(_, hit)| matches!(hit, ViewHit::SelectMode(_)))
    );
}

/// A rendered document has no line numbers, so it gets its left
/// margin back rather than being indented by a column reserved for
/// nothing.
#[test]
fn unnumbered_lines_are_not_indented_by_an_empty_gutter() {
    let numbered = [ContentLine {
        gutter: "+".to_owned(),
        number: "12".to_owned(),
        tone: LineTone::Added,
        spans: vec![Span::new("code", Role::Default)],
        marked: false,
    }];
    let prose = [ContentLine {
        gutter: " ".to_owned(),
        number: String::new(),
        tone: LineTone::Neutral,
        spans: vec![Span::new("a paragraph", Role::Default)],
        marked: false,
    }];

    assert_eq!(gutter_width(&numbered), GUTTER_WIDTH);
    assert_eq!(gutter_width(&prose), 0);
}

/// The caret marks the character it is on; it never replaces it.
///
/// Drawing a mark into the cell is the obvious implementation and the
/// wrong one: the letter being edited becomes the one letter the
/// person cannot see. This is the test that says so.
/// Marked text is inverted where each of its characters was drawn,
/// and nothing either side of it is.
#[test]
fn marked_text_is_inverted_where_it_was_drawn() {
    let view = sample();
    let Content::Lines { heading, .. } = &view.content else {
        unreachable!("the sample shows lines");
    };
    let mut selection = TextSelection::pressed(Caret { line: 0, column: 3 }, heading.clone());
    selection.carry(Caret { line: 0, column: 6 });

    let mut terminal = Terminal::new(TestBackend::new(90, 14)).unwrap();
    let mut hits = Vec::new();
    terminal
        .draw(|frame| {
            render(
                frame,
                &view,
                frame.area(),
                NavigatorFrame {
                    width: Some(24),
                    scroll: NavigatorScroll::default(),
                    resizing: false,
                    sliding: None,
                },
                FooterKeys {
                    scope: uze_keys::Scope::Code,
                    hovered: None,
                    host: &[],
                    page: None,
                },
                Some(&selection),
                &mut hits,
            );
        })
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let row = hits
        .iter()
        .find(|(_, hit)| matches!(hit, ViewHit::PlaceCaret { line: 0, .. }))
        .expect("the first line is drawn")
        .0;

    let inverted: Vec<u16> = (0..12)
        .filter(|cell| {
            buffer[(row.x + GUTTER_WIDTH + cell, row.y)]
                .modifier
                .contains(Modifier::REVERSED)
        })
        .collect();
    assert_eq!(inverted, [3, 4, 5, 6]);
}

/// Draws `view` and answers the screen and what the frame recorded.
fn drawn_rows(view: &View) -> (ratatui::buffer::Buffer, Rendered) {
    let mut terminal = Terminal::new(TestBackend::new(60, 14)).unwrap();
    let mut rendered = Rendered::default();
    terminal
        .draw(|frame| {
            rendered = render(
                frame,
                view,
                frame.area(),
                NavigatorFrame {
                    width: Some(24),
                    scroll: NavigatorScroll::default(),
                    resizing: false,
                    sliding: None,
                },
                FooterKeys {
                    scope: uze_keys::Scope::Code,
                    hovered: None,
                    host: &[],
                    page: None,
                },
                None,
                &mut Vec::new(),
            );
        })
        .unwrap();
    (terminal.backend().buffer().clone(), rendered)
}

/// Prose breaks between its words, and every character recorded is
/// the one drawn in that cell — so a pointer over a letter names that
/// letter, on whichever row the fold put it.
#[test]
fn prose_breaks_at_words_and_each_character_is_recorded_where_it_was_drawn() {
    let text = "the quick brown fox jumps over the lazy dog again and again";
    let mut view = sample();
    let Content::Lines { lines, .. } = &mut view.content else {
        unreachable!("the sample shows lines");
    };
    *lines = vec![ContentLine {
        gutter: String::new(),
        number: String::new(),
        tone: LineTone::Neutral,
        spans: vec![Span::new(text, Role::Default)],
        marked: false,
    }];

    let (buffer, rendered) = drawn_rows(&view);

    assert!(rendered.text_rows.len() > 1, "the line is folded");
    let characters: Vec<char> = text.chars().collect();
    for row in &rendered.text_rows {
        for glyph in &row.glyphs {
            assert_eq!(
                buffer[(glyph.x, row.area.y)].symbol(),
                characters[glyph.index].to_string()
            );
        }
        let first = row.glyphs.first().expect("no row is empty").index;
        assert!(
            first == 0 || characters[first - 1] == ' ',
            "a row starts at a word"
        );
    }
}

fn prose(text: &str) -> ContentLine {
    ContentLine {
        gutter: String::new(),
        number: String::new(),
        tone: LineTone::Neutral,
        spans: vec![Span::new(text, Role::Default)],
        marked: false,
    }
}

/// Where [`fold`] puts each character, as `(row, cell, character)`.
fn folded(text: &str, width: usize, breaks: Breaks) -> Vec<(usize, usize, char)> {
    let mut placed = Vec::new();
    fold(&prose(text), width, breaks, |row, cell, _, character| {
        placed.push((row, cell, character));
    });
    placed
}

/// The row each character of `text` lands on, as a string per row.
fn rows_of(text: &str, width: usize, breaks: Breaks) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for (row, _, character) in folded(text, width, breaks) {
        if rows.len() <= row {
            rows.push(String::new());
        }
        rows[row].push(character);
    }
    rows
}

#[test]
fn prose_folds_before_a_word_and_a_space_hangs_past_the_edge() {
    assert_eq!(rows_of("ab cd ef", 4, Breaks::Words), ["ab ", "cd ", "ef"]);
    // The space after "abcde" does not open a row of its own.
    assert_eq!(rows_of("abcde fg", 5, Breaks::Words), ["abcde ", "fg"]);
}

/// A word wider than the whole row starts a row of its own, then
/// breaks at the cell, since there is no word boundary left to use.
#[test]
fn a_word_wider_than_the_row_breaks_at_the_cell() {
    assert_eq!(
        rows_of("ab cdefghij", 4, Breaks::Words),
        ["ab ", "cdef", "ghij"]
    );
}

#[test]
fn a_tab_and_a_wide_glyph_take_the_cells_they_are_drawn_in() {
    assert_eq!(
        folded("a\tb", 80, Breaks::Cells),
        [(0, 0, 'a'), (0, 1, '\t'), (0, 1 + TAB_WIDTH, 'b')]
    );
    // Two cells left on the row is room for a wide glyph; one is not.
    assert_eq!(rows_of("abc世", 4, Breaks::Cells), ["abc", "世"]);
    assert_eq!(rows_of("ab世", 4, Breaks::Cells), ["ab世"]);
}

/// Past the last glyph of a folded row is that glyph; past the last
/// glyph of the row the line ends on is the line's end.
#[test]
fn beyond_a_folded_row_is_its_last_character_and_beyond_the_line_its_end() {
    let rows = text_rows(
        &prose("ab cd"),
        7,
        Rect::new(0, 0, 3, 4),
        0,
        3,
        Breaks::Words,
    );
    let beyond: Vec<usize> = rows.iter().map(|row| row.beyond).collect();
    assert_eq!(beyond, [2, 5]);
    assert!(rows.iter().all(|row| row.line == 7));
}

/// A line cut at the edge is walked to its end, however far past the
/// row it runs, without a cell past the row being taken for one in it.
#[test]
fn a_line_far_wider_than_the_row_records_only_what_fits() {
    let long = "x".repeat(70_000);
    let rows = text_rows(
        &prose(&long),
        0,
        Rect::new(2, 0, 10, 1),
        0,
        usize::MAX,
        Breaks::Cells,
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].glyphs.len(), 10);
    assert_eq!(rows[0].beyond, 70_000);
}

/// Under a question there is nothing to mark: the press belongs to the
/// question, which the caller draws over the content.
#[test]
fn a_question_over_the_content_leaves_no_text_to_mark() {
    let view = View {
        confirm: Some(uze_extensions::view::Confirm {
            title: "Discard changes?".to_owned(),
            subject: "a.txt".to_owned(),
            body: "The edits are lost.".to_owned(),
            confirm: "Discard".to_owned(),
            on_confirm: false,
            field: None,
        }),
        ..sample()
    };

    assert!(!drawn_rows(&sample()).1.text_rows.is_empty());
    assert!(drawn_rows(&view).1.text_rows.is_empty());
}

/// A drawing is pointed at, never marked: the frame records no text.
#[test]
fn a_drawing_records_no_text() {
    let mut view = sample();
    let Content::Lines { medium, .. } = &mut view.content else {
        unreachable!("the sample shows lines");
    };
    *medium = Medium::Drawing;

    let (_, rendered) = drawn_rows(&view);

    assert!(rendered.text_rows.is_empty());
}

#[test]
fn the_caret_marks_the_character_it_sits_on_without_hiding_it() {
    let mut view = sample();
    let Content::Lines { caret, lines, .. } = &mut view.content else {
        unreachable!("the sample shows lines");
    };
    *caret = Some(Caret { line: 0, column: 4 });
    let text = lines[0].spans[0].text.clone();
    let under_caret = text.chars().nth(4).expect("a character to sit on");

    let mut terminal = Terminal::new(TestBackend::new(90, 14)).unwrap();
    let mut hits = Vec::new();
    terminal
        .draw(|frame| {
            render(
                frame,
                &view,
                frame.area(),
                NavigatorFrame {
                    width: Some(24),
                    scroll: NavigatorScroll::default(),
                    resizing: false,
                    sliding: None,
                },
                FooterKeys {
                    scope: uze_keys::Scope::Code,
                    hovered: None,
                    host: &[],
                    page: None,
                },
                None,
                &mut hits,
            );
        })
        .unwrap();
    let buffer = terminal.backend().buffer().clone();

    let hit = hits
        .iter()
        .find(|(_, hit)| matches!(hit, ViewHit::PlaceCaret { line: 0, .. }))
        .expect("a drawn content row can be clicked to place the caret");
    let (x, y) = (hit.0.x + GUTTER_WIDTH + 4, hit.0.y);

    assert_eq!(
        buffer[(x, y)].symbol(),
        under_caret.to_string(),
        "the character under the caret is still on screen"
    );
    assert_eq!(
        buffer[(x, y)].bg,
        theme::color(Token::Accent),
        "and it is marked by inverting its cell"
    );
}

fn code_line(text: &str) -> ContentLine {
    ContentLine {
        gutter: " ".to_owned(),
        number: "1".to_owned(),
        tone: LineTone::Neutral,
        spans: vec![Span::new(text, Role::Default)],
        marked: false,
    }
}

/// Draws `line` with the caret at `column` into a text column
/// `width` cells wide, and answers what landed where.
fn drawn_with_caret(line: &ContentLine, width: u16, column: usize) -> ratatui::buffer::Buffer {
    let area = Rect::new(0, 0, GUTTER_WIDTH + width, 4);
    let mut terminal = Terminal::new(TestBackend::new(area.width, area.height)).unwrap();
    terminal
        .draw(|frame| {
            render_line(
                frame,
                area,
                line,
                GUTTER_WIDTH,
                true,
                lines::LineLight::Rest,
            );
            render_caret(frame, area, line, column, GUTTER_WIDTH);
        })
        .unwrap();
    terminal.backend().buffer().clone()
}

/// ratatui drops a tab as a control character, which drew every
/// tab-indented file flush left and put the caret a tab short.
#[test]
fn a_tab_is_drawn_as_the_indentation_it_is() {
    let buffer = drawn_with_caret(&code_line("\tx"), 10, 1);
    let x = GUTTER_WIDTH + TAB_WIDTH as u16;
    assert_eq!(buffer[(x, 0)].symbol(), "x");
    assert_eq!(buffer[(x, 0)].bg, theme::color(Token::Accent));
}

/// Folded code breaks at the cell, not the word, and the caret is
/// placed by the same walk: under word wrap the caret on a long
/// line drifted off the character it named.
#[test]
fn the_caret_on_a_folded_line_sits_on_its_own_character() {
    let line = code_line("abcd efghijkl");
    assert_eq!(line_height(&line, GUTTER_WIDTH + 6, GUTTER_WIDTH), 3);
    let buffer = drawn_with_caret(&line, 6, 9);
    let (x, y) = (GUTTER_WIDTH + 3, 1);
    assert_eq!(buffer[(x, y)].symbol(), "i");
    assert_eq!(buffer[(x, y)].bg, theme::color(Token::Accent));
}

/// A click resolves to a text position through two halves that each
/// know only their own side: the host counts cells from the row it
/// drew, and the extension turns cells into characters.
#[test]
fn a_click_resolves_to_the_cell_it_landed_on() {
    let view = sample();
    let (_rows, hits) = draw(&view);
    let (rect, hit) = hits
        .iter()
        .find(|(_, hit)| matches!(hit, ViewHit::PlaceCaret { line: 0, .. }))
        .expect("the first content line is clickable");
    let ViewHit::PlaceCaret { cell, .. } = hit else {
        unreachable!("matched above");
    };

    assert_eq!(
        caret_cell_at(*rect, *cell, rect.x + GUTTER_WIDTH + 6, GUTTER_WIDTH),
        6,
        "six cells past the start of the text is six cells into the line"
    );
    assert_eq!(
        caret_cell_at(*rect, *cell, rect.x, GUTTER_WIDTH),
        0,
        "a click on the gutter belongs to the start of the line, not past it"
    );
    // Content that is not numbered has no gutter, and a click on it
    // resolved as though it had one landed seven cells to the left of
    // the pointer — on the map, a tile or two over.
    assert_eq!(
        caret_cell_at(*rect, *cell, rect.x + 6, 0),
        6,
        "with no gutter, the text starts where the row does"
    );
}

/// Chrome resolves through the palette; content keeps the colour it
/// brought. An extension that could paint its own chrome is an
/// extension that drifts from the design system.
#[test]
fn chrome_uses_the_hosts_palette_and_content_keeps_its_own() {
    // Reads the active theme, so it takes its turn with the test that
    // swaps it.
    let mut terminal = Terminal::new(TestBackend::new(90, 14)).unwrap();
    terminal
        .draw(|frame| {
            render(
                frame,
                &sample(),
                frame.area(),
                NavigatorFrame {
                    width: Some(24),
                    scroll: NavigatorScroll::default(),
                    resizing: false,
                    sliding: None,
                },
                FooterKeys {
                    scope: uze_keys::Scope::Code,
                    hovered: None,
                    host: &[],
                    page: None,
                },
                None,
                &mut Vec::new(),
            );
        })
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    // By cell, never by byte offset: the border glyphs are multi-byte,
    // so a byte index into the joined row is not a column.
    let cell_at = |needle: &str| {
        (0..buffer.area.height).find_map(|row| {
            let cells: Vec<String> = (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol().to_owned())
                .collect();
            let wanted: Vec<String> = needle
                .chars()
                .map(|character| character.to_string())
                .collect();
            cells
                .windows(wanted.len())
                .position(|window| window == wanted.as_slice())
                .map(|column| buffer[(column as u16, row)].clone())
        })
    };
    assert_eq!(
        cell_at("let x = 1;").unwrap().fg,
        Color::Rgb(1, 2, 3),
        "syntax colour is the extension's own data"
    );
    assert_eq!(
        cell_at("CHANGES").unwrap().fg,
        theme::color(Token::TextSecondary),
        "a heading is chrome, so it resolves through the palette"
    );
    assert_eq!(
        cell_at("M ui.rs").unwrap().bg,
        theme::color(Token::SurfaceSelected),
        "the selected row carries the surface every other list marks its selection with"
    );
    assert_eq!(
        cell_at("M ").unwrap().fg,
        theme::color(Token::StateWarning),
        "Role::Warning"
    );
}

/// Wrapping is the host's, so the row a long line occupies is too —
/// this used to be asserted inside the extension, which could only
/// guess at the column width.
#[test]
fn a_line_too_long_for_the_column_occupies_more_than_one_row() {
    let line = ContentLine {
        gutter: " ".to_owned(),
        number: "1".to_owned(),
        tone: LineTone::Neutral,
        spans: vec![Span::new("abcdefgh", Role::Default)],
        marked: false,
    };
    assert_eq!(line_height(&line, GUTTER_WIDTH + 4, GUTTER_WIDTH), 2);
    assert_eq!(line_height(&line, GUTTER_WIDTH + 8, GUTTER_WIDTH), 1);
}

/// A group folds from its own row, and says so with the same mark the
/// sidebar's sections use.
#[test]
fn a_group_row_is_a_fold_target() {
    let mut view = sample();
    if let Some(navigator) = view.navigator.as_mut()
        && let NavigatorRow::Group { collapsed, .. } = &mut navigator.rows[0]
    {
        *collapsed = true;
    }
    let (rows, hits) = draw(&view);
    let group_row = rows
        .iter()
        .position(|row: &String| row.contains("src/") && !row.contains("DIFF"))
        .expect("the group is drawn") as u16;
    let hit = hits
        .iter()
        .find(|(_, hit)| matches!(hit, ViewHit::ToggleGroup(0)))
        .expect("the group folds by the id the extension gave it");
    assert_eq!(hit.0.y, group_row);
    assert!(
        rows[group_row as usize].contains(&theme::glyph(Symbol::ChevronCollapsed)),
        "{:?}",
        rows[group_row as usize]
    );
}

fn tall_navigator(anchor: Option<usize>) -> View {
    View {
        navigator: Some(Navigator {
            anchor,
            rows: (0..40)
                .map(|index| NavigatorRow::Item {
                    icon: RowIcon::None,
                    id: index,
                    name: format!("file-{index}.rs"),
                    depth: 0,
                    marker: Span::new("M", Role::Warning),
                    marker_side: MarkerSide::Leading,
                    detail: String::new(),
                    selected: Some(index) == anchor,
                })
                .collect(),
            ..sample().navigator.unwrap()
        }),
        ..sample()
    }
}

fn drawn_with(view: &View, scroll: NavigatorScroll) -> (Vec<String>, NavigatorScroll) {
    let mut terminal = Terminal::new(TestBackend::new(90, 14)).unwrap();
    let mut settled = NavigatorScroll::default();
    terminal
        .draw(|frame| {
            settled = render(
                frame,
                view,
                frame.area(),
                NavigatorFrame {
                    width: Some(24),
                    scroll,
                    resizing: false,
                    sliding: None,
                },
                FooterKeys {
                    scope: uze_keys::Scope::Code,
                    hovered: None,
                    host: &[],
                    page: None,
                },
                None,
                &mut Vec::new(),
            )
            .navigator_scroll;
        })
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let rows = (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol())
                .collect()
        })
        .collect();
    (rows, settled)
}

/// The list scrolls where the wheel put it, and comes back to the
/// selection only when the selection moves — a wheel looking at rows
/// far from it is not pulled back every frame.
#[test]
fn the_list_follows_the_anchor_only_when_it_changes() {
    let view = tall_navigator(Some(30));

    let (rows, settled) = drawn_with(&view, NavigatorScroll::default());
    assert!(
        rows.iter().any(|row| row.contains("file-30.rs")),
        "a new anchor is brought on screen: {rows:?}"
    );
    assert!(settled.first > 0);
    assert_eq!(settled.revealed.map(|(anchor, _)| anchor), Some(30));

    let scrolled_away = NavigatorScroll {
        first: 0,
        ..settled
    };
    let (rows, settled) = drawn_with(&view, scrolled_away);
    assert!(
        rows.iter().any(|row| row.contains("file-0.rs")),
        "the same anchor does not pull the list back: {rows:?}"
    );
    assert_eq!(settled.first, 0);

    let (_, settled) = drawn_with(
        &view,
        NavigatorScroll {
            first: 500,
            ..settled
        },
    );
    assert!(
        settled.first < 40,
        "held to the rows that exist, so the wheel back is not a long way: {settled:?}"
    );
}

#[test]
fn a_view_without_a_navigator_leaves_the_column_empty() {
    let view = View {
        navigator: None,
        content: Content::Message {
            text: "not a git repository".to_owned(),
            hint: None,
            role: Role::Danger,
        },
        ..sample()
    };
    let (rows, _) = draw(&view);
    assert!(rows.iter().any(|row| row.contains("not a git repository")));
    assert!(
        !rows.iter().any(|row| row.contains("CHANGES")),
        "nothing to navigate means no list, not an empty one: {rows:?}"
    );
}

fn draw_message(text: &str, hint: Option<&str>, width: u16, height: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| {
            render_message(
                frame,
                frame.area(),
                text,
                hint,
                theme::color(Token::TextMuted),
            );
        })
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol().to_owned())
                .collect::<String>()
        })
        .collect()
}

/// An empty state sits in the middle of its pane, however many lines
/// its hint wraps onto.
#[test]
fn a_message_is_centred_on_its_own_height() {
    let rows = draw_message(
        "No file selected",
        Some("Pick one on the left to read it, or press e to edit it in place."),
        100,
        21,
    );
    let drawn: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| !row.trim().is_empty())
        .map(|(index, _)| index)
        .collect();
    let above = drawn[0];
    let below = rows.len() - 1 - drawn[drawn.len() - 1];
    assert!(
        above.abs_diff(below) <= 1,
        "{above} above, {below} below: {rows:#?}"
    );
}

#[test]
fn a_hint_wraps_to_a_reading_measure_under_a_capitalised_heading() {
    let rows = draw_message(
        "No file selected",
        Some("Pick one on the left to read it, or press e to edit it in place."),
        120,
        12,
    );
    assert!(
        rows.iter().any(|row| row.contains("NO FILE SELECTED")),
        "{rows:#?}"
    );
    let hint: Vec<&String> = rows
        .iter()
        .filter(|row| {
            let row = row.trim();
            !row.is_empty() && row != "NO FILE SELECTED"
        })
        .collect();
    assert!(hint.len() >= 2, "the hint breaks into lines: {rows:#?}");
    assert!(
        hint.iter()
            .all(|row| row.trim().chars().count() <= usize::from(MESSAGE_MEASURE)),
        "{hint:#?}"
    );
}

#[test]
fn a_message_without_a_hint_keeps_its_case() {
    let rows = draw_message("not a git repository", None, 60, 5);
    assert!(rows.iter().any(|row| row.contains("not a git repository")));
}

/// A file with nothing to report sits beside folders at its depth, and
/// its name starts where theirs do — its empty marker keeps the column
/// the folders' fold mark takes.
#[test]
fn an_item_without_a_marker_lines_up_with_the_groups_beside_it() {
    let view = View {
        navigator: Some(Navigator {
            field: None,
            heading: "FILES".to_owned(),
            badge: String::new(),
            focused: true,
            anchor: None,
            choosing: None,
            menu: None,
            rows: vec![
                NavigatorRow::Group {
                    id: 0,
                    name: "src".to_owned(),
                    depth: 0,
                    collapsed: true,
                    icon: RowIcon::Directory,
                },
                NavigatorRow::Item {
                    id: 1,
                    name: "Cargo.toml".to_owned(),
                    depth: 0,
                    marker: Span::new(String::new(), Role::Muted),
                    marker_side: MarkerSide::Leading,
                    detail: String::new(),
                    selected: false,
                    icon: RowIcon::Config,
                },
                NavigatorRow::Item {
                    id: 2,
                    name: "main.rs".to_owned(),
                    depth: 0,
                    marker: Span::new("M", Role::Warning),
                    marker_side: MarkerSide::Leading,
                    detail: String::new(),
                    selected: false,
                    icon: RowIcon::Code,
                },
            ],
        }),
        ..sample()
    };
    let (rows, _) = draw(&view);
    let column = |name: &str| {
        rows.iter()
            .find_map(|row| {
                // The navigator column only: the content beside it
                // names files too.
                let cells: Vec<char> = row.chars().take(24).collect();
                let first = name.chars().next().unwrap();
                (0..cells.len()).find(|&start| {
                    cells[start] == first
                        && cells[start..]
                            .iter()
                            .take(name.chars().count())
                            .copied()
                            .eq(name.chars())
                })
            })
            .unwrap_or_else(|| panic!("{name} is drawn: {rows:#?}"))
    };
    assert_eq!(column("Cargo.toml"), column("src"), "{rows:#?}");
    assert_eq!(column("main.rs"), column("src"), "{rows:#?}");
}

/// A name too long for the list's column slides while the pointer is on
/// its row, and stops at an "…" otherwise; only a frame that slid one asks
/// the host for the next.
#[test]
fn a_long_name_slides_under_the_pointer_and_is_cut_elsewhere() {
    let long = "0042-adopt-a-much-longer-name-than-the-column-holds.md";
    let view = View {
        navigator: Some(Navigator {
            field: None,
            heading: "DECISIONS".to_owned(),
            badge: "1".to_owned(),
            focused: true,
            rows: vec![NavigatorRow::Item {
                id: 0,
                name: long.to_owned(),
                depth: 0,
                marker: Span::new("", Role::Muted),
                marker_side: MarkerSide::Leading,
                detail: String::new(),
                selected: false,
                icon: RowIcon::None,
            }],
            anchor: None,
            choosing: None,
            menu: None,
        }),
        ..sample()
    };
    let draw = |sliding: Option<(ViewHit, usize)>| {
        let mut terminal = Terminal::new(TestBackend::new(90, 8)).unwrap();
        let mut rendered = None;
        terminal
            .draw(|frame| {
                rendered = Some(render(
                    frame,
                    &view,
                    frame.area(),
                    NavigatorFrame {
                        width: Some(24),
                        scroll: NavigatorScroll::default(),
                        resizing: false,
                        sliding,
                    },
                    FooterKeys {
                        scope: uze_keys::Scope::Spec,
                        hovered: None,
                        host: &[],
                        page: None,
                    },
                    None,
                    &mut Vec::new(),
                ));
            })
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        let row: String = (0..24).map(|column| buffer[(column, 1)].symbol()).collect();
        (row, rendered.unwrap().marquee)
    };

    let (resting, slid) = draw(None);
    assert!(
        resting.contains('…'),
        "cut where nothing points: {resting:?}"
    );
    assert!(!slid, "and nothing asks for another frame");

    let (first, slid) = draw(Some((ViewHit::SelectItem(0), 0)));
    let (held, _) = draw(Some((ViewHit::SelectItem(0), 9)));
    let (later, _) = draw(Some((ViewHit::SelectItem(0), 20)));
    assert_eq!(first, held, "holding its start before it moves");
    assert!(slid, "a sliding name keeps the clock turning");
    assert!(
        !first.contains('…'),
        "under the pointer it passes through: {first:?}"
    );
    assert_ne!(first, later, "and then moving with the clock");

    let (elsewhere, slid) = draw(Some((ViewHit::SelectItem(7), 5)));
    assert_eq!(
        elsewhere, resting,
        "another row under the pointer moves nothing here"
    );
    assert!(!slid);
}

/// A flat row whose name fits but whose detail does not slides the two as
/// one under the pointer: the directory a change is in is the half the
/// row cut, and the name alone had nothing to slide.
#[test]
fn a_flat_rows_detail_slides_with_its_name() {
    let view = View {
        navigator: Some(Navigator {
            field: None,
            heading: "CHANGES".to_owned(),
            badge: "1".to_owned(),
            focused: true,
            rows: vec![NavigatorRow::Item {
                id: 0,
                name: "mod.rs".to_owned(),
                depth: 0,
                marker: Span::new("M", Role::Warning),
                marker_side: MarkerSide::Trailing,
                detail: "crates/uze-extensions/src/code/deeply/nested".to_owned(),
                selected: false,
                icon: RowIcon::None,
            }],
            anchor: None,
            choosing: None,
            menu: None,
        }),
        ..sample()
    };
    let draw = |sliding: Option<(ViewHit, usize)>| {
        let mut terminal = Terminal::new(TestBackend::new(90, 8)).unwrap();
        let mut rendered = None;
        terminal
            .draw(|frame| {
                rendered = Some(render(
                    frame,
                    &view,
                    frame.area(),
                    NavigatorFrame {
                        width: Some(28),
                        scroll: NavigatorScroll::default(),
                        resizing: false,
                        sliding,
                    },
                    FooterKeys {
                        scope: uze_keys::Scope::Code,
                        hovered: None,
                        host: &[],
                        page: None,
                    },
                    None,
                    &mut Vec::new(),
                ));
            })
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        let row: String = (0..28).map(|column| buffer[(column, 1)].symbol()).collect();
        (row, rendered.unwrap().marquee)
    };

    let (resting, slid) = draw(None);
    assert!(!slid && resting.contains('…'), "{resting:?}");
    let (first, slid) = draw(Some((ViewHit::SelectItem(0), 0)));
    let (later, _) = draw(Some((ViewHit::SelectItem(0), 30)));
    assert!(slid, "a sliding row keeps the clock turning");
    assert!(
        !first.contains('…') && first.contains("mod.rs"),
        "{first:?}"
    );
    assert_ne!(first, later, "and it moves with the clock");
    assert!(
        first.find(" M ") == later.find(" M ") && first.contains(" M "),
        "the marker stays pinned: {first:?} {later:?}"
    );
}

/// A cut line in a sidebar section slides by the beats the host says the
/// pointer has rested on it: held at its start when the pointer arrives,
/// moved on once it has rested a while.
#[test]
fn a_sections_cut_line_slides_by_the_hosts_hover_beat() {
    let line = |beats: usize| {
        let mut root =
            uze_extensions::view::Node::new(0, uze_extensions::view::NodeKind::Stack { gap: 0 });
        root.children = vec![uze_extensions::view::Node::new(
            7,
            uze_extensions::view::NodeKind::Text {
                spans: vec![Span::new(
                    "Tokenize the card with the payment provider",
                    Role::Default,
                )],
                truncate: true,
                still: false,
                link: None,
            },
        )];
        let section = Section {
            title: "plans".to_owned(),
            caption: Span::new("", Role::Muted),
            collapsed: false,
            scroll: 0,
            tree: Some(root),
            lit: Vec::new(),
            rows: Vec::new(),
        };
        let mut terminal = Terminal::new(TestBackend::new(24, 4)).unwrap();
        let read = ViewHit::Node {
            node: 7,
            act: uze_extensions::view::NodeAct::Read,
        };
        terminal
            .draw(|frame| {
                let mut rows = crate::ui::Rows::over(frame.area());
                render_section(
                    frame,
                    &section,
                    &mut rows,
                    SectionState {
                        sliding: Some((read, beats)),
                        ..SectionState::default()
                    },
                    &mut Vec::new(),
                );
            })
            .unwrap();
        (0..24)
            .map(|column| terminal.backend().buffer()[(column, 1)].symbol())
            .collect::<String>()
    };
    assert!(
        line(0).contains("Tokenize"),
        "held at its start: {:?}",
        line(0)
    );
    assert!(!line(40).contains("Tokenize"), "moved on: {:?}", line(40));
}

/// A line a click types on lifts, the whole row, under the pointer, and
/// the line the caret is on reads as the active one; lines a click only marks
/// stay as they rest, since nothing that is not clickable looks it.
#[test]
fn an_editable_line_is_banded_under_the_pointer_and_at_the_caret() {
    let numbers = |editable: bool| {
        let mut view = sample();
        view.navigator = None;
        let line = |number: &str, text: &str| ContentLine {
            gutter: " ".to_owned(),
            number: number.to_owned(),
            tone: LineTone::Neutral,
            spans: vec![Span::new(text, Role::Default)],
            marked: false,
        };
        view.content = Content::Lines {
            first: 0,
            caret: editable.then_some(Caret { line: 2, column: 0 }),
            editable,
            medium: Medium::Text,
            total: 3,
            heading: "notes.txt".to_owned(),
            scroll: 0,
            lines: vec![line("1", "alpha"), line("2", "bravo"), line("3", "charlie")],
        };
        let mut terminal = Terminal::new(TestBackend::new(60, 12)).unwrap();
        terminal
            .draw(|frame| {
                render(
                    frame,
                    &view,
                    frame.area(),
                    NavigatorFrame {
                        width: None,
                        scroll: NavigatorScroll::default(),
                        resizing: false,
                        sliding: Some((ViewHit::PlaceCaret { line: 1, cell: 0 }, 0)),
                    },
                    FooterKeys {
                        scope: uze_keys::Scope::Code,
                        hovered: None,
                        host: &[],
                        page: None,
                    },
                    None,
                    &mut Vec::new(),
                );
            })
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        ["alpha", "bravo", "charlie"].map(|text| {
            let row = (0..buffer.area.height)
                .find(|&row| {
                    (0..buffer.area.width)
                        .map(|column| buffer[(column, row)].symbol())
                        .collect::<String>()
                        .contains(text)
                })
                .expect("the line is drawn");
            let digit = (0..buffer.area.width)
                .find(|&column| buffer[(column, row)].symbol().trim().parse::<u8>().is_ok())
                .expect("its number is drawn");
            // Past the text, where only the row's ground is drawn: the
            // band runs the whole line, not just under its characters.
            let past = buffer.area.width - 4;
            (buffer[(digit, row)].fg, buffer[(past, row)].bg)
        })
    };
    let [rest, pointed, caret] = numbers(true);
    assert_eq!(
        rest,
        (
            theme::color(Token::TextDim),
            theme::color(Token::SurfaceBackground)
        ),
        "a line at rest"
    );
    assert_eq!(
        pointed,
        (
            theme::color(Token::TextSecondary),
            theme::color(Token::SurfaceHover)
        ),
        "under the pointer, the whole line lifts"
    );
    assert_eq!(
        caret,
        (
            theme::color(Token::TextBright),
            theme::color(Token::SurfaceSelected)
        ),
        "the caret's line is banded as the active one"
    );

    let [_, pointed, _] = numbers(false);
    assert_eq!(
        pointed,
        (
            theme::color(Token::TextDim),
            theme::color(Token::SurfaceBackground)
        ),
        "a line a click does not type on does not lift"
    );
}

/// The files open stand as tabs over the content: each answers a click
/// on itself and on its close mark, and one with unsaved changes shows
/// the editor's dot where the close mark stands.
#[test]
fn open_files_are_tabs_over_the_content_and_close_from_their_mark() {
    let mut view = sample();
    view.tabs = vec![
        uze_extensions::view::FileTab {
            name: "main.rs".to_owned(),
            active: true,
            ..Default::default()
        },
        uze_extensions::view::FileTab {
            name: "lib.rs".to_owned(),
            unsaved: true,
            ..Default::default()
        },
    ];
    let (rows, hits) = draw(&view);
    let strip = rows
        .iter()
        .position(|row| row.contains("main.rs") && row.contains("lib.rs"))
        .expect("one strip with both tabs");
    let drawn = &rows[strip];
    assert!(
        drawn.contains(&theme::glyph(Symbol::MarkUnsaved)),
        "the changed file's tab says so: {drawn:?}"
    );
    assert!(
        drawn.contains(&theme::glyph(Symbol::MarkClose)),
        "{drawn:?}"
    );
    assert!(
        rows[strip + 1].contains("DIFF"),
        "the content's own heading sits under the strip: {:?}",
        rows[strip + 1]
    );
    for wanted in [
        ViewHit::SelectTab(0),
        ViewHit::SelectTab(1),
        ViewHit::CloseTab(0),
        ViewHit::CloseTab(1),
    ] {
        let (rect, _) = hits
            .iter()
            .find(|(_, hit)| *hit == wanted)
            .unwrap_or_else(|| panic!("{wanted:?} is somewhere"));
        assert_eq!(rect.y as usize, strip);
    }
    let close = hits
        .iter()
        .position(|(_, hit)| *hit == ViewHit::CloseTab(0))
        .unwrap();
    let select = hits
        .iter()
        .position(|(_, hit)| *hit == ViewHit::SelectTab(0))
        .unwrap();
    assert!(
        close < select,
        "the mark is found before the tab it lies on"
    );
}

/// A search's field stands over its list, says what it found under it,
/// and takes the keys when pointed at; a found line sets its match apart
/// and answers a click as a row does.
#[test]
fn a_navigators_field_stands_over_what_it_found() {
    let mut view = sample();
    let navigator = view.navigator.as_mut().unwrap();
    navigator.field = Some(uze_extensions::view::Field {
        text: "fog".to_owned(),
        placeholder: "Search".to_owned(),
        focused: true,
        summary: Span::new("1 result in 1 file", Role::Muted),
    });
    let mut found = Span::new("fog", Role::Default);
    found.ground = Some(Role::Warning);
    navigator.rows = vec![
        NavigatorRow::Found {
            id: 0,
            name: "a.rs".to_owned(),
            detail: "src".to_owned(),
            count: 1,
            collapsed: false,
            icon: RowIcon::Code,
        },
        NavigatorRow::Match {
            id: 0,
            spans: vec![Span::new("let ", Role::Default), found],
            selected: false,
        },
    ];
    let (rows, hits) = draw(&view);
    let at = |text: &str| {
        rows.iter()
            .position(|row| row.contains(text))
            .unwrap_or_else(|| panic!("{text} is drawn: {rows:#?}"))
    };
    assert!(at("fog") < at("1 result in 1 file"));
    assert!(at("1 result in 1 file") < at("a.rs src"));
    assert!(at("a.rs src") < at("let fog"));
    assert!(
        rows[at("let fog")].contains(&theme::glyph(Symbol::TreeVertical)),
        "a found line hangs from its file's guide: {:?}",
        rows[at("let fog")]
    );
    let row_of = |wanted: ViewHit| {
        hits.iter()
            .find(|(_, hit)| *hit == wanted)
            .map(|(rect, _)| rect.y as usize)
    };
    assert_eq!(row_of(ViewHit::FocusField), Some(at("fog")));
    let clear = hits
        .iter()
        .position(|(_, hit)| *hit == ViewHit::ClearField)
        .expect("a field holding text can be emptied");
    let focus = hits
        .iter()
        .position(|(_, hit)| *hit == ViewHit::FocusField)
        .unwrap();
    assert!(
        clear < focus,
        "the mark is found before the field it lies on"
    );
    assert!(rows[at("fog")].contains(&theme::glyph(Symbol::MarkClose)));
    assert_eq!(row_of(ViewHit::ToggleGroup(0)), Some(at("a.rs src")));
    assert_eq!(row_of(ViewHit::SelectItem(0)), Some(at("let fog")));
}

/// A file's lines carry no marker, so their gutter is their numbers alone
/// and sits close to the edge; a diff's keeps the marker's column. Either
/// is as wide as its widest number, never under three digits.
#[test]
fn a_gutter_is_as_wide_as_its_numbers_and_marks() {
    let line = |gutter: &str, number: &str| ContentLine {
        gutter: gutter.to_owned(),
        number: number.to_owned(),
        tone: LineTone::Neutral,
        spans: Vec::new(),
        marked: false,
    };
    assert_eq!(gutter_width(&[line("", "1"), line("", "26")]), 5);
    assert_eq!(
        gutter_width(&[line("+", "1"), line(" ", "2")]),
        GUTTER_WIDTH
    );
    assert_eq!(gutter_width(&[line("", "12345")]), 7);
}

/// Every key the review's foot can name is one a hint can carry, so a
/// click on the hint is pressing it.
#[test]
fn every_review_command_is_named_by_a_key_its_hint_carries() {
    use uze_extensions::view::{Command, ScrollDirection};
    for command in [
        Command::Comment,
        Command::AddComment,
        Command::MarkViewed,
        Command::OpenInCode,
        Command::Resolve,
        Command::NextThread,
        Command::PreviousThread,
        Command::ExtendMark(ScrollDirection::Down),
        Command::ExtendMark(ScrollDirection::Up),
    ] {
        let action = action_of(command).unwrap_or_else(|| panic!("{command:?} has no key"));
        assert_eq!(
            command_for(action),
            Some(command),
            "{command:?} round-trips"
        );
        assert!(
            [uze_keys::Scope::Review, uze_keys::Scope::ReviewComposing]
                .iter()
                .any(|scope| uze_keys::default_keymap()
                    .chord_for(
                        action,
                        &[uze_keys::Scope::Global, uze_keys::Scope::Workspace, *scope]
                    )
                    .is_some()),
            "{command:?} is bound in the review"
        );
    }
}

/// A run marked to comment on wears a draft comment's gold over the
/// diff's own wash, so it reads as the reader's and never as a change.
#[test]
fn a_marked_line_wears_the_comment_gold_over_the_diffs_wash() {
    let mut line = code_line("fn a() {}");
    line.tone = LineTone::Added;
    let at = (GUTTER_WIDTH, 0);
    assert_eq!(
        drawn_with_caret(&line, 20, 99)[at].bg,
        theme::color(Token::StateDiffAdded)
    );
    line.marked = true;
    let marked = drawn_with_caret(&line, 20, 99);
    assert_eq!(marked[at].bg, theme::color(Token::StateDiffMarked));
    assert_eq!(
        marked[(0, 0)].bg,
        theme::color(Token::StateDiffMarked),
        "the sign and the number marked with it"
    );
}

/// Words a line declares pressable are a target of their own, ahead of
/// the text's, and lift under the pointer in their own hue, as a button
/// does; the words beside them stay as they were.
#[test]
fn a_pressable_span_is_its_own_target_and_lifts_under_the_pointer() {
    let mut view = sample();
    let Content::Lines { lines, .. } = &mut view.content else {
        unreachable!("the sample is lines")
    };
    lines.push(ContentLine {
        gutter: String::new(),
        number: String::new(),
        tone: LineTone::Neutral,
        spans: vec![
            Span::new("draft  ", Role::Muted),
            Span::new("delete", Role::Faint).pressable(),
        ],
        marked: false,
    });
    let draw = |sliding: Option<(ViewHit, usize)>| {
        let mut terminal = Terminal::new(TestBackend::new(80, 16)).unwrap();
        let mut hits = Vec::new();
        terminal
            .draw(|frame| {
                render(
                    frame,
                    &view,
                    frame.area(),
                    NavigatorFrame {
                        width: Some(24),
                        scroll: NavigatorScroll::default(),
                        resizing: false,
                        sliding,
                    },
                    FooterKeys {
                        scope: uze_keys::Scope::Review,
                        hovered: None,
                        host: &[],
                        page: None,
                    },
                    None,
                    &mut hits,
                );
            })
            .unwrap();
        (terminal.backend().buffer().clone(), hits)
    };
    let pressed = ViewHit::Press { line: 1, span: 1 };
    let (rest, hits) = draw(None);
    let (rect, _) = *hits
        .iter()
        .find(|(_, hit)| *hit == pressed)
        .expect("the pressable words are a target");
    let first_match = hits
        .iter()
        .find(|(area, _)| area.contains((rect.x, rect.y).into()))
        .map(|(_, hit)| *hit);
    assert_eq!(first_match, Some(pressed), "ahead of the line's text");
    let (hovered, _) = draw(Some((pressed, 0)));
    let at = (rect.x, rect.y);
    assert_eq!(hovered[at].symbol(), "d");
    assert_eq!(
        hovered[at].fg,
        theme::lifted_ink(rest[at].fg),
        "lifted in its own hue"
    );
    assert_eq!(hovered[at].modifier, rest[at].modifier, "the weight kept");
    let before = (rect.x - 2, rect.y);
    assert_eq!(
        hovered[before].fg, rest[before].fg,
        "the words beside it stay"
    );
}

/// A card's line stands on the raised ground in the text's column, a
/// rule down its left in its hue, and the numbers beside it stay on the
/// content's ground.
#[test]
fn a_card_line_is_raised_in_the_text_column_only() {
    let mut line = code_line(" what should change");
    line.tone = LineTone::Card(Role::Warning);
    let drawn = drawn_with_caret(&line, 20, 99);
    let rule = drawn[(GUTTER_WIDTH, 0)].clone();
    assert_eq!(rule.symbol(), theme::glyph(Symbol::BarMedium));
    assert_eq!(
        rule.fg,
        theme::color(Token::StateWarning),
        "in the card's hue"
    );
    assert_eq!(
        drawn[(GUTTER_WIDTH, 0)].bg,
        theme::color(Token::SurfaceRaised)
    );
    assert_eq!(
        drawn[(GUTTER_WIDTH + 19, 0)].bg,
        theme::color(Token::SurfaceRaised),
        "to its end"
    );
    assert_eq!(drawn[(0, 0)].bg, theme::color(Token::SurfaceBackground));
}

/// A diff's lines are marked by their numbers, and so by a press on their
/// text with a key held; a file typed into keeps every press for its
/// caret.
#[test]
fn only_numbered_text_nobody_types_into_marks_lines_from_its_text() {
    let marks = |editable: bool| {
        let mut view = sample();
        if let Content::Lines { editable: e, .. } = &mut view.content {
            *e = editable;
        }
        let mut terminal = Terminal::new(TestBackend::new(80, 16)).unwrap();
        let mut hits = Vec::new();
        let mut rendered = None;
        terminal
            .draw(|frame| {
                rendered = Some(render(
                    frame,
                    &view,
                    frame.area(),
                    NavigatorFrame {
                        width: Some(24),
                        scroll: NavigatorScroll::default(),
                        resizing: false,
                        sliding: None,
                    },
                    FooterKeys {
                        scope: uze_keys::Scope::Review,
                        hovered: None,
                        host: &[],
                        page: None,
                    },
                    None,
                    &mut hits,
                ));
            })
            .unwrap();
        rendered.unwrap().content_marks_lines
    };
    assert!(marks(false), "a diff");
    assert!(!marks(true), "a file typed into");
}

/// A chip over the content answers the pointer as every control does:
/// the one under it is lifted in its own ink, the one beside it is not.
#[test]
fn a_chip_lifts_under_the_pointer() {
    let mut view = sample();
    view.modes = vec![
        Mode {
            label: "viewed".to_owned(),
            active: false,
            icon: RowIcon::None,
        },
        Mode {
            label: "other".to_owned(),
            active: false,
            icon: RowIcon::None,
        },
    ];
    let draw = |sliding: Option<(ViewHit, usize)>| {
        let mut terminal = Terminal::new(TestBackend::new(80, 16)).unwrap();
        let mut hits = Vec::new();
        terminal
            .draw(|frame| {
                render(
                    frame,
                    &view,
                    frame.area(),
                    NavigatorFrame {
                        width: Some(24),
                        scroll: NavigatorScroll::default(),
                        resizing: false,
                        sliding,
                    },
                    FooterKeys {
                        scope: uze_keys::Scope::Review,
                        hovered: None,
                        host: &[],
                        page: None,
                    },
                    None,
                    &mut hits,
                );
            })
            .unwrap();
        (terminal.backend().buffer().clone(), hits)
    };
    let (rest, hits) = draw(None);
    let at = |mode: usize| {
        let (rect, _) = hits
            .iter()
            .find(|(_, hit)| *hit == ViewHit::SelectMode(mode))
            .expect("each chip is a target");
        (rect.x + 1, rect.y)
    };
    let (pointed, _) = draw(Some((ViewHit::SelectMode(0), 0)));
    assert_eq!(
        pointed[at(0)].fg,
        theme::lifted_ink(rest[at(0)].fg),
        "lifted"
    );
    assert_eq!(
        pointed[at(0)].modifier,
        rest[at(0)].modifier,
        "its weight kept"
    );
    assert_eq!(pointed[at(1)].fg, rest[at(1)].fg, "the other stays");
}

fn card_line(text: &str) -> ContentLine {
    ContentLine {
        tone: LineTone::Card(Role::Success),
        ..code_line(text)
    }
}

fn row_text(buffer: &ratatui::buffer::Buffer, x: u16, y: u16, width: u16) -> String {
    (x..x + width)
        .map(|x| buffer[(x, y)].symbol().to_owned())
        .collect()
}

/// The card's rule stands on each row's first cell, so a folded row starting
/// there lost a character to it: `config::` read as `onfig::`.
#[test]
fn a_cards_folded_row_hangs_clear_of_its_rule() {
    let line = card_line("    abcdefghijkl mnop");
    let drawn = drawn_with_caret(&line, 12, 99);
    assert_eq!(row_text(&drawn, GUTTER_WIDTH + 1, 0, 11), "   abcdefgh");
    assert_eq!(row_text(&drawn, GUTTER_WIDTH + 1, 1, 11), "   ijkl    ");
    assert_eq!(row_text(&drawn, GUTTER_WIDTH + 1, 2, 11), "   mnop    ");
    for y in 0..3 {
        assert_eq!(
            drawn[(GUTTER_WIDTH, y)].symbol(),
            theme::glyph(Symbol::BarMedium)
        );
    }
    assert_eq!(
        lines::line_height(&line, GUTTER_WIDTH + 12, GUTTER_WIDTH),
        3
    );
}

/// Prose folds at words, which a window with no numbers on show asks for.
#[test]
fn a_cards_prose_folds_at_words_and_keeps_every_character() {
    let line = card_line("    Renamed with config");
    let rows: Vec<String> = folded_rows(&line, 14, Breaks::Words)
        .iter()
        .map(|row| row.iter().map(|span| span.content.as_ref()).collect())
        .collect();
    assert_eq!(rows, ["    Renamed ", "    with ", "    config"]);
}

/// A word as wide as the row breaks at the cell without a row left empty.
#[test]
fn a_word_wider_than_a_cards_row_never_leaves_an_empty_row() {
    let line = card_line("    abcdefghijklmnop");
    let rows: Vec<String> = folded_rows(&line, 10, Breaks::Words)
        .iter()
        .map(|row| row.iter().map(|span| span.content.as_ref()).collect())
        .collect();
    assert_eq!(rows, ["    abcdef", "    ghijkl", "    mnop"]);
}

/// The caret walks the same rows the text is drawn on, its end included.
#[test]
fn the_caret_on_a_cards_folded_row_stands_on_its_character() {
    let line = card_line("    abcdefghij");
    let drawn = drawn_with_caret(&line, 12, 13);
    let caret = (GUTTER_WIDTH + 5, 1);
    assert_eq!(drawn[caret].symbol(), "j");
    assert_eq!(drawn[caret].bg, theme::color(Token::Accent));
}

/// A press on a folded row counts the cells the rows above really hold,
/// words broken early included, or the caret lands past what was pressed.
#[test]
fn a_cards_rows_say_how_much_text_comes_before_them() {
    let line = card_line("    Renamed with config");
    assert_eq!(row_starts(&line, 14, Breaks::Words), [0, 12, 17]);
    let row = Rect::new(0, 1, GUTTER_WIDTH + 14, 1);
    let first_on_row = GUTTER_WIDTH + 4;
    assert_eq!(
        lines::caret_cell_at(row, 12 - 4, first_on_row, GUTTER_WIDTH),
        12,
        "the first cell of the second row is that far into the text"
    );
}

/// A comment breaks between its words whether or not a numbered line is on
/// screen beside it.
#[test]
fn a_card_folds_at_words_beside_numbered_lines() {
    let line = card_line("    Renamed with config");
    let drawn = drawn_with_caret(&line, 14, 99);
    assert_eq!(row_text(&drawn, GUTTER_WIDTH + 1, 0, 13), "   Renamed   ");
    assert_eq!(row_text(&drawn, GUTTER_WIDTH + 1, 1, 13), "   with      ");
    assert_eq!(row_text(&drawn, GUTTER_WIDTH + 1, 2, 13), "   config    ");
}

/// Only a card's rows hang: a file's code wraps to the edge it starts from.
#[test]
fn a_neutral_line_folds_from_the_edge() {
    let rows: Vec<String> = folded_rows(&code_line("    abcdefghij"), 10, Breaks::Cells)
        .iter()
        .map(|row| row.iter().map(|span| span.content.as_ref()).collect())
        .collect();
    assert_eq!(rows, ["    abcdef", "ghij"]);
}

/// A view of one card line, and what its frame recorded about it.
fn drawn_card(spans: Vec<Span>) -> (Rendered, Vec<(Rect, ViewHit)>) {
    let mut view = sample();
    let Content::Lines { lines, total, .. } = &mut view.content else {
        unreachable!("the sample is lines")
    };
    *lines = vec![ContentLine {
        gutter: String::new(),
        number: String::new(),
        tone: LineTone::Card(Role::Warning),
        spans,
        marked: false,
    }];
    *total = 1;
    let mut terminal = Terminal::new(TestBackend::new(80, 16)).unwrap();
    let mut hits = Vec::new();
    let mut rendered = None;
    terminal
        .draw(|frame| {
            rendered = Some(render(
                frame,
                &view,
                frame.area(),
                NavigatorFrame {
                    width: Some(24),
                    scroll: NavigatorScroll::default(),
                    resizing: false,
                    sliding: None,
                },
                FooterKeys {
                    scope: uze_keys::Scope::Review,
                    hovered: None,
                    host: &[],
                    page: None,
                },
                None,
                &mut hits,
            ));
        })
        .unwrap();
    (rendered.expect("drawn"), hits)
}

/// A card's first line with `words` filling its first row, so the action
/// after them folds to the second.
fn a_header_whose_action_folds() -> (Rendered, Vec<(Rect, ViewHit)>) {
    let (rendered, _) = drawn_card(vec![Span::new("  measure", Role::Muted)]);
    let room = usize::from(rendered.text_rows[0].area.width - rendered.content_gutter);
    let words = format!("  {} ", "x".repeat(room - 6));
    drawn_card(vec![
        Span::new(words, Role::Muted),
        Span::new("delete", Role::Faint).pressable(),
    ])
}

/// What the workspace does with a press at `column` on `row` of the card.
fn pressed_on(
    rendered: &Rendered,
    hits: &[(Rect, ViewHit)],
    row: usize,
    column: impl Fn(Rect) -> u16,
) -> usize {
    let area = rendered.text_rows[row].area;
    let (rect, cell) = hits
        .iter()
        .find_map(|(rect, hit)| match hit {
            ViewHit::PlaceCaret { line: 0, cell } if rect.y == area.y => Some((*rect, *cell)),
            _ => None,
        })
        .expect("every row of the card takes a press");
    pressed_cell(
        &rendered.text_rows,
        rect,
        0,
        cell,
        column(rect),
        rendered.content_gutter,
    )
}

/// The word that acts stands on the row below. A press on the empty end of
/// the row above is not a press on it: it deleted the draft unasked.
#[test]
fn a_press_past_a_cards_row_never_reaches_the_action_folded_below_it() {
    let (rendered, hits) = a_header_whose_action_folds();
    let on_action = rendered.text_rows[1].glyphs[0].index;
    let cell = pressed_on(&rendered, &hits, 0, |rect| rect.right() - 1);
    assert!(
        cell < on_action,
        "cell {cell} reaches the word at {on_action}"
    );
}

/// The hang is not the row above: the press belongs to the row it is on.
#[test]
fn a_press_in_a_cards_hang_lands_at_its_rows_start() {
    let (rendered, hits) = a_header_whose_action_folds();
    let on_action = rendered.text_rows[1].glyphs[0].index;
    let cell = pressed_on(&rendered, &hits, 1, |rect| rect.x);
    assert_eq!(cell, on_action);
}

/// A word that acts is a target wherever it folded to, lifting under the
/// pointer as it does on the first row.
#[test]
fn a_cards_action_is_a_target_on_the_row_it_folded_to() {
    let (rendered, hits) = a_header_whose_action_folds();
    let second = &rendered.text_rows[1];
    let (rect, _) = hits
        .iter()
        .find(|(_, hit)| matches!(hit, ViewHit::Press { .. }))
        .expect("the action is offered");
    assert_eq!(rect.y, second.area.y);
    assert_eq!(rect.x, second.glyphs[0].x);
    assert_eq!(rect.width, 6);
}

/// The line in the height it really takes, as `render_lines` hands it over,
/// with the caret at `column`.
fn drawn_at_its_height(line: &ContentLine, width: u16, column: usize) -> ratatui::buffer::Buffer {
    let total = GUTTER_WIDTH + width;
    let area = Rect::new(0, 0, total, lines::line_height(line, total, GUTTER_WIDTH));
    let mut terminal = Terminal::new(TestBackend::new(total, 4)).unwrap();
    terminal
        .draw(|frame| {
            render_line(
                frame,
                area,
                line,
                GUTTER_WIDTH,
                true,
                lines::LineLight::Rest,
            );
            render_caret(frame, area, line, column, GUTTER_WIDTH);
        })
        .unwrap();
    terminal.backend().buffer().clone()
}

/// At the end of a full row the next character's cell is on a row the line
/// does not have yet: the caret stands on the row's last cell until it does.
#[test]
fn the_caret_past_a_full_cards_row_stays_on_screen() {
    let line = card_line("    abcdefghij");
    let drawn = drawn_at_its_height(&line, 14, 14);
    assert_eq!(
        drawn[(GUTTER_WIDTH + 13, 0)].bg,
        theme::color(Token::Accent)
    );
}

/// A space that does not fit hangs past the edge, and the caret after it
/// stays where it can be seen.
#[test]
fn the_caret_on_a_space_hung_past_a_cards_row_stays_on_screen() {
    let line = card_line("    abcdefghij  ");
    let drawn = drawn_at_its_height(&line, 14, 15);
    assert_eq!(
        drawn[(GUTTER_WIDTH + 13, 0)].bg,
        theme::color(Token::Accent)
    );
}

/// A line that folds past the content's foot is drawn as far as it fits, or
/// the text being typed goes from the screen with its caret.
#[test]
fn a_line_folding_past_the_foot_draws_the_rows_that_fit() {
    let (rendered, _) = drawn_card(vec![Span::new(
        format!("    {}", "word ".repeat(400)),
        Role::Default,
    )]);
    assert!(rendered.text_rows.len() > 1, "the rows that fit are drawn");
    assert!(!rendered.content_at_end);
}

/// What is cut stays cut: nothing is drawn or pressed past the foot.
#[test]
fn a_line_folding_past_the_foot_stops_at_it() {
    let (rendered, hits) = drawn_card(vec![Span::new(
        format!("    {}", "word ".repeat(400)),
        Role::Default,
    )]);
    let foot = rendered.text_rows.iter().map(|row| row.area.bottom()).max();
    let pressed = hits
        .iter()
        .filter(|(_, hit)| matches!(hit, ViewHit::PlaceCaret { .. }))
        .map(|(rect, _)| rect.bottom())
        .max();
    assert_eq!(
        pressed, foot,
        "a press answers only on rows that were drawn"
    );
    assert!(
        foot.is_some_and(|foot| foot < 16),
        "the footer keeps its row"
    );
}

/// A line that only just fits has reached the end, and scrolling knows it.
#[test]
fn a_line_that_fits_reaches_the_end() {
    let (rendered, _) = drawn_card(vec![Span::new("    a short comment", Role::Default)]);
    assert!(rendered.content_at_end);
}

/// A minified file's only line is not folded whole on every frame just to
/// show its first rows.
#[test]
fn a_line_many_screens_tall_is_not_drawn() {
    let (rendered, _) = drawn_card(vec![Span::new(
        format!("    {}", "word ".repeat(5000)),
        Role::Default,
    )]);
    assert!(rendered.text_rows.is_empty());
    assert!(!rendered.content_at_end);
}

/// Words that act move to the next row as one, so a press on the empty end
/// of the row above lands on nothing of theirs.
#[test]
fn words_that_act_fold_as_one() {
    let line = ContentLine {
        spans: vec![
            Span::new("    abcdef ", Role::Muted),
            Span::new("{ } code block", Role::Muted).pressable(),
        ],
        ..card_line("")
    };
    let rows: Vec<String> = folded_rows(&line, 20, Breaks::Words)
        .iter()
        .map(|row| row.iter().map(|span| span.content.as_ref()).collect())
        .collect();
    assert_eq!(rows, ["    abcdef ", "    { } code block"]);
}

/// A caret on a row the foot cut stands on the last cell drawn.
#[test]
fn the_caret_on_a_row_cut_by_the_foot_stays_on_screen() {
    let line = card_line("    abcdefghijklmnopqrstuvwxyz");
    let total = GUTTER_WIDTH + 14;
    let area = Rect::new(0, 0, total, 1);
    let mut terminal = Terminal::new(TestBackend::new(total, 4)).unwrap();
    terminal
        .draw(|frame| render_caret(frame, area, &line, 28, GUTTER_WIDTH))
        .unwrap();
    let drawn = terminal.backend().buffer();
    assert_eq!(drawn[(total - 1, 0)].bg, theme::color(Token::Accent));
}

/// On a row too narrow for the lead, the line's first word still starts on
/// its first row.
#[test]
fn a_cards_first_row_is_never_left_blank_on_a_narrow_row() {
    let line = card_line("    abcdefghijklmnop");
    let rows: Vec<String> = folded_rows(&line, 7, Breaks::Words)
        .iter()
        .map(|row| row.iter().map(|span| span.content.as_ref()).collect())
        .collect();
    assert_eq!(rows[0], "    abc");
}

/// Numbered lines drawn as a surface hands them over, with what the frame
/// recorded and the screen it left.
fn drawn_numbered(
    lines: Vec<ContentLine>,
    scroll: usize,
    caret: Option<(usize, usize)>,
) -> (Rendered, Vec<(Rect, ViewHit)>, ratatui::buffer::Buffer) {
    let mut view = sample();
    let Content::Lines {
        lines: drawn,
        total,
        scroll: at,
        first,
        caret: placed,
        editable,
        ..
    } = &mut view.content
    else {
        unreachable!("the sample is lines")
    };
    *total = lines.len();
    *drawn = lines;
    *at = scroll;
    *first = 0;
    *placed = caret.map(|(line, column)| Caret { line, column });
    *editable = caret.is_some();
    let mut terminal = Terminal::new(TestBackend::new(80, 16)).unwrap();
    let mut hits = Vec::new();
    let mut rendered = None;
    terminal
        .draw(|frame| {
            rendered = Some(render(
                frame,
                &view,
                frame.area(),
                NavigatorFrame {
                    width: Some(24),
                    scroll: NavigatorScroll::default(),
                    resizing: false,
                    sliding: None,
                },
                FooterKeys {
                    scope: uze_keys::Scope::Code,
                    hovered: None,
                    host: &[],
                    page: None,
                },
                None,
                &mut hits,
            ));
        })
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    (rendered.expect("drawn"), hits, buffer)
}

fn caret_on_screen(buffer: &ratatui::buffer::Buffer) -> Option<(u16, u16)> {
    let area = *buffer.area();
    (area.y..area.bottom())
        .flat_map(|y| (area.x..area.right()).map(move |x| (x, y)))
        .find(|&(x, y)| {
            buffer[(x, y)].bg == theme::color(Token::Accent) && buffer[(x, y)].symbol() != " "
        })
}

/// Lines that fold push the one being typed on under the foot while the
/// surface, counting lines, is sure it is in view.
#[test]
fn the_caret_under_folded_lines_brings_its_row_on_screen() {
    let long = "word ".repeat(30);
    let mut lines: Vec<ContentLine> = (0..8).map(|_| code_line(&long)).collect();
    lines.push(code_line("typed here"));
    let (rendered, _, buffer) = drawn_numbered(lines, 0, Some((8, 3)));
    assert!(rendered.text_rows.iter().any(|row| row.line == 8));
    let (_, y) = caret_on_screen(&buffer).expect("the caret is drawn");
    let row = rendered.text_rows.iter().find(|row| row.line == 8).unwrap();
    assert_eq!(y, row.area.y, "on the row of its own line");
    assert_eq!(buffer[caret_on_screen(&buffer).unwrap()].symbol(), "e");
}

/// The caret's row of a line that folds is on screen, not only the line's
/// first row: this is the row cut by the foot.
#[test]
fn the_caret_on_a_later_row_of_a_folded_line_is_on_screen() {
    let long = "word ".repeat(30);
    let mut lines: Vec<ContentLine> = (0..6).map(|_| code_line(&long)).collect();
    lines.push(code_line(&format!("{long}{long}END")));
    let column = long.len() * 2 + 1;
    let (_, _, buffer) = drawn_numbered(lines, 0, Some((6, column)));
    let caret = caret_on_screen(&buffer).expect("the caret is drawn");
    assert_eq!(buffer[caret].symbol(), "N");
}

/// The wheel scrolled up from the caret: the view stays where the wheel put
/// it, and the caret is not dragged back into it.
#[test]
fn a_caret_scrolled_away_from_does_not_move_the_view() {
    let lines: Vec<ContentLine> = (0..80).map(|_| code_line("short")).collect();
    let (rendered, _, _) = drawn_numbered(lines, 2, Some((70, 0)));
    assert_eq!(rendered.text_rows[0].line, 2);
}

/// No caret, nothing moves: folded lines read from where they were scrolled.
#[test]
fn without_a_caret_lines_start_at_the_scroll() {
    let long = "word ".repeat(30);
    let lines: Vec<ContentLine> = (0..8).map(|_| code_line(&long)).collect();
    let (rendered, _, _) = drawn_numbered(lines, 0, None);
    assert_eq!(rendered.text_rows[0].line, 0);
}

/// What the workspace does with a press at `column` on a numbered line, the
/// path the code editor and the architect's source take.
fn pressed_on_numbered(
    rendered: &Rendered,
    hits: &[(Rect, ViewHit)],
    line: usize,
    column: impl Fn(Rect) -> u16,
) -> usize {
    let (rect, cell) = hits
        .iter()
        .find_map(|(rect, hit)| match hit {
            ViewHit::PlaceCaret { line: at, cell } if *at == line => Some((*rect, *cell)),
            _ => None,
        })
        .expect("the line takes a press");
    pressed_cell(
        &rendered.text_rows,
        rect,
        line,
        cell,
        column(rect),
        rendered.content_gutter,
    )
}

/// In an editor a press past a line's end means its end, on the cell the
/// next character would take.
#[test]
fn a_press_past_a_files_line_lands_at_its_end() {
    let (rendered, hits, _) = drawn_numbered(vec![code_line("abcd")], 0, None);
    let cell = pressed_on_numbered(&rendered, &hits, 0, |rect| rect.right() - 1);
    assert_eq!(cell, 4);
}

#[test]
fn a_press_on_a_files_gutter_lands_at_its_start() {
    let (rendered, hits, _) = drawn_numbered(vec![code_line("abcd")], 0, None);
    let cell = pressed_on_numbered(&rendered, &hits, 0, |rect| rect.x);
    assert_eq!(cell, 0);
}

#[test]
fn a_press_on_a_files_text_lands_on_its_character() {
    let (rendered, hits, _) = drawn_numbered(vec![code_line("abcd")], 0, None);
    let gutter = rendered.content_gutter;
    let cell = pressed_on_numbered(&rendered, &hits, 0, |rect| rect.x + gutter + 2);
    assert_eq!(cell, 2);
}

/// An empty line has no glyphs to bound a press by: it means its start.
#[test]
fn a_press_on_an_empty_line_lands_at_its_start() {
    let (rendered, hits, _) = drawn_numbered(vec![code_line("")], 0, None);
    let gutter = rendered.content_gutter;
    let cell = pressed_on_numbered(&rendered, &hits, 0, |rect| rect.x + gutter);
    assert_eq!(cell, 0);
}
