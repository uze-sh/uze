//! Drawing an extension's [`View`].
//!
//! Everything geometric about an extension overlay lives here: the split
//! between navigator and content, how a row scrolls into sight, how wide a
//! wrapped diff line ends up, and which rectangle a click belongs to. An
//! extension answers with content and never sees a coordinate, so this is
//! the only side that can be wrong about layout — which is the point, since
//! it used to be two sides deriving the same rectangles independently.
//!
//! Colour resolution lives here too: [`Role`] is the extension's
//! vocabulary, and mapping it onto the palette below is what keeps an
//! overlay looking like the rest of the TUI without an extension holding a
//! copy of the colour table.

use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span as TextSpan},
    widgets::{Clear, Padding, Paragraph},
};
use uze_extensions::view::{
    COMMENT_MARK, Caret, Choosing, Command, Content, ContentLine, ContentRows, ControlDrawn,
    Layout as ViewLayout, LineTone, MarkerSide, Medium, Mode, Navigator, NavigatorRow, PROSE_INSET,
    PanDirection, Role, RowIcon, RowMark, ScrollTarget, Section, Size, Span, TAB_WIDTH,
    TEXT_PADDING, TrailStep, View, ViewHit,
};

use crate::ui::selection::{Glyph, TextRow, TextSelection};
use crate::ui::theme::{self, Symbol, Token};
use crate::ui::widget::{
    self, Edge, Rule, Scrollbar, Surface, TRAILING_PAD, hint::Hints, mark, row, text,
};

mod file_tabs;
mod footer;
mod geometry;
mod header;
mod lines;
mod navigator;
pub(crate) mod page;
mod picture;
mod prose;
mod section;
mod strip;
pub(crate) mod tree;

pub(crate) use footer::*;
pub(crate) use geometry::*;
pub(crate) use header::*;
pub(crate) use lines::*;
use navigator::*;
pub(crate) use prose::*;
pub(crate) use section::*;

/// Narrowest/widest the navigator can be dragged, and the floor left for
/// the content column — the same shape as the host TUI's own
/// `clamp_sidebar_width`, scoped to an extension overlay.
const MIN_NAVIGATOR_WIDTH: u16 = 20;
const MAX_NAVIGATOR_WIDTH: u16 = 50;
const MIN_EXTENSION_CONTENT_WIDTH: u16 = 40;

/// The gutter of lines that carry a marker and up to three digits: the
/// marker and its space, the number, and the space before the text.
#[cfg(test)]
const GUTTER_WIDTH: u16 = 6;

/// Columns of padding on each side of a mode segment's label. The padding
/// is part of the button — it is filled, and clicked, like the label is.
const MODE_PAD: u16 = 1;
/// The gap between the hints on a footer's left and the caption on its
/// right, so the two never meet at the width where both are widest.
const FOOTER_GAP: u16 = 2;

/// What one frame of an extension surface left behind for the next event
/// to read: where its list settled, the two scrollbars it drew, and where
/// its text landed.
#[derive(Clone, Debug, Default)]
pub(crate) struct Rendered {
    pub(crate) navigator_scroll: NavigatorScroll,
    /// Whether a row's name was drawn sliding, which is what keeps the
    /// host's clock turning for the next frame of it.
    pub(crate) marquee: bool,
    pub(crate) navigator_bar: Option<Scrollbar>,
    /// The content's, with the first row it was shown from.
    pub(crate) content_bar: Option<(Scrollbar, usize)>,
    /// Whether the chosen row of the list the keys act on is not on screen.
    pub(crate) chosen_hidden: bool,
    /// What the frame did with the head the content asks to keep.
    pub(crate) head: tree::Head,
    /// The controls of the content's tree it has a target for.
    pub(crate) controls: Vec<ControlDrawn>,
    /// How many columns of the content row the gutter took, so a click
    /// on it can be turned into a position in the text.
    ///
    /// Reported rather than assumed: it is nothing at all for content
    /// that is not numbered, and a click resolved as though it were
    /// seven landed seven cells to the left of the pointer — which on
    /// the map is a tile or two over, and near an edge is nothing at
    /// all.
    pub(crate) content_gutter: u16,
    /// Whether a line of the content is marked by its number, and so by a
    /// press on its text with a key held: numbered text nobody types
    /// into, a diff's. In a file typed into, a press is the caret's.
    pub(crate) content_marks_lines: bool,
    /// Whether the content's last line is on screen, so the wheel knows
    /// to stop. Only the drawing can say: lines wrap, and how many rows
    /// the last ones took is settled here and nowhere else.
    pub(crate) content_at_end: bool,
    /// The room the extension was given to lay this frame out in, so a
    /// click resolves against the geometry that produced what is on
    /// screen.
    ///
    /// Recorded for the same reason as `content_gutter`, and against a
    /// worse failure. The click path used to recompute it from the
    /// *pane's* size — the rect a tab's PTY is sized by, which is the
    /// frame less the sidebar and the tab strip — while this drew in the
    /// whole frame. A surface that lays itself out in the room it is
    /// given, as the map and the architect's diagrams do, was then laid
    /// out twice in two different spaces: everything to the right of the
    /// pane's width and below its height belonged to no tile at all, and
    /// everything else belonged to the wrong one.
    pub(crate) content_space: uze_extensions::view::Size,
    /// Where that room is on the frame: what the pointer is told relative
    /// to on a surface that reads it raw.
    pub(crate) content_area: Rect,
    /// Every row of text drawn, with the character in each of its cells:
    /// what a press is resolved against to start a selection, and a drag
    /// to extend one. Empty for a [`Medium::Drawing`], which is pointed
    /// at, never marked.
    pub(crate) text_rows: Vec<TextRow>,
    /// The heading of the content drawn, which names what a selection
    /// started on it was made in.
    pub(crate) heading: String,
    /// Where each key the footer names landed, for the host to perform as
    /// that key is. Apart from the view's own hits because an action is
    /// the host's vocabulary, never the extension's.
    pub(crate) hints: Vec<(Rect, uze_keys::Action)>,
}

impl Rendered {
    pub(crate) fn told_rows(&self) -> ContentRows {
        told_rows(self.content_bar, self.chosen_hidden, self.head)
    }
}

/// The keys a surface's footer names: read from the scope the surface is
/// open in, the one under the pointer drawn lit.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FooterKeys<'a> {
    pub(crate) scope: uze_keys::Scope,
    pub(crate) hovered: Option<uze_keys::Action>,
    /// Keys the host offers on this surface beyond the ones its commands
    /// name, after them: a declared view's own actions and its inspector,
    /// which no engine draws.
    pub(crate) host: &'a [uze_keys::Action],
    /// The page what is pointed at or focused here opens, said at the
    /// footer's far end in place of anything else.
    pub(crate) page: Option<&'a page::NamedPage>,
}

/// Where the host holds the navigator this frame: the width it was
/// dragged to, where its list is scrolled, and whether its edge is being
/// dragged right now.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NavigatorFrame {
    pub(crate) width: Option<u16>,
    pub(crate) scroll: NavigatorScroll,
    pub(crate) resizing: bool,
    /// The row under the pointer and the clock its name slides by when it
    /// is too long for the column.
    pub(crate) sliding: Option<(ViewHit, usize)>,
}

pub(crate) fn render(
    frame: &mut ratatui::Frame<'_>,
    view: &View,
    area: Rect,
    held: NavigatorFrame,
    keys: FooterKeys<'_>,
    selection: Option<&TextSelection>,
    hits: &mut Vec<(Rect, ViewHit)>,
) -> Rendered {
    let mut rendered = render_surface(frame, view, area, held, keys, selection, hits);
    // A question is drawn over the content by the caller, with a scrim
    // and nothing else to point at: what lies under it is not text a
    // press can start marking, nor a key a click can press, until it is
    // answered.
    if view.confirm.is_some() {
        rendered.text_rows.clear();
        rendered.hints.clear();
    }
    rendered
}

/// What an extension is told of the rows its content was drawn in, read
/// from the scrollbar drawn beside it: none when everything fits.
fn told_rows(
    bar: Option<(Scrollbar, usize)>,
    chosen_hidden: bool,
    head: tree::Head,
) -> ContentRows {
    bar.map_or_else(ContentRows::default, |(bar, first)| ContentRows {
        first,
        visible: bar.visible,
        total: bar.total,
        chosen_hidden,
        head: if head.kept { head.rows } else { 0 },
        from_top: head.outgrew,
    })
}

/// What a docked view drew that its host needs after the frame.
#[derive(Clone, Debug, Default)]
pub(crate) struct Docked {
    /// Whether anything on it moves with the clock.
    pub(crate) animates: bool,
    /// Its scrollbar, and the first row it showed, when it scrolls.
    pub(crate) bar: Option<(Scrollbar, usize)>,
    /// Whether the chosen row of the list the keys act on is not on screen.
    pub(crate) chosen_hidden: bool,
    /// What the frame did with the head the view asks to keep.
    pub(crate) head: tree::Head,
    /// The controls it has a target for.
    pub(crate) controls: Vec<ControlDrawn>,
}

impl Docked {
    pub(crate) fn told_rows(&self) -> ContentRows {
        told_rows(self.bar, self.chosen_hidden, self.head)
    }
}

/// A view drawn in a drawer docked beside the pane rather than in the
/// pane's place: its content alone, since a drawer has no navigator, no
/// footer and no bar of its own. A tree scrolls as it does full-frame,
/// its groove on the right edge `area` leaves past itself, with `air` rows
/// kept blank over it.
pub(crate) fn render_docked(
    frame: &mut ratatui::Frame<'_>,
    view: &View,
    area: Rect,
    air: u16,
    hovered: Option<(ViewHit, usize)>,
    hits: &mut Vec<(Rect, ViewHit)>,
) -> Docked {
    match &view.content {
        Content::Tree {
            heading,
            scroll,
            head,
            sight,
            root,
            header: _,
        } => {
            let drawn = tree::render_tree_content(
                frame,
                area,
                tree::TreeContent {
                    heading,
                    scroll: *scroll,
                    head: *head,
                    sight: *sight,
                    root,
                },
                &view.modes,
                air,
                tree::TreeFrame::resting(hovered),
                hits,
            );
            Docked {
                animates: drawn.animates,
                bar: drawn.bar,
                chosen_hidden: drawn.chosen_hidden,
                head: drawn.head,
                controls: drawn.controls,
            }
        }
        Content::Message { text, hint, role } => {
            render_message(frame, area, text, hint.as_deref(), color(*role));
            Docked::default()
        }
        _ => Docked::default(),
    }
}

/// The rows [`render_docked`] needs to draw all of `view` at `width`;
/// `None` for a view that is not a tree, which takes what it is given.
pub(crate) fn docked_rows(view: &View, width: u16, air: u16) -> Option<u16> {
    match &view.content {
        Content::Tree { heading, root, .. } => {
            Some(tree::content_rows(heading, &view.modes, root, width, air))
        }
        _ => None,
    }
}

fn render_surface(
    frame: &mut ratatui::Frame<'_>,
    view: &View,
    area: Rect,
    held: NavigatorFrame,
    keys: FooterKeys<'_>,
    selection: Option<&TextSelection>,
    hits: &mut Vec<(Rect, ViewHit)>,
) -> Rendered {
    // The pane's own ground, and nothing drawn around it: the surface
    // stands where a shell would, and is put away the way one is left —
    // its button in the strip, `Esc`, or another tab — so it carries no
    // frame, no name and no close mark of its own.
    frame.render_widget(Clear, area);
    widget::fill(frame, area, Token::SurfaceBackground);
    if view.layout == ViewLayout::Board {
        let mut rendered = render_board(frame, view, area, keys, held.sliding, selection, hits);
        lines::lift_pointed_chip(frame, hits, held.sliding.map(|(hit, _)| hit));
        rendered.content_space = board_space(area);
        rendered.content_area = geometry::board_rows(area).1;
        return rendered;
    }
    // A view with no list — nothing found, or nothing to find — is one
    // column: a navigator's column left empty reads as a list that failed
    // to draw, and pushes the message and the keys off to one side.
    let (navigator_area, content_area, footer) = match view.navigator {
        Some(_) => content_columns(area, held.width),
        None => whole_width(area),
    };
    let content_area = file_tabs::render_file_tabs(
        frame,
        content_area,
        &view.tabs,
        held.sliding.map(|(hit, _)| hit),
        hits,
    );
    // What the surface is about is the workspace bar's to show (see
    // [`render_navigation`]); inside, only the ways of drawing what is on
    // show remain, at the end of the content's own heading row.
    let column_modes = &view.modes[..];

    let mut rendered = Rendered {
        navigator_scroll: held.scroll,
        ..Rendered::default()
    };
    if let Some(navigator) = view.navigator.as_ref() {
        let (settled, bar, slid) =
            render_navigator(frame, navigator_area, navigator, &view.subjects, held, hits);
        rendered.navigator_scroll = settled;
        rendered.navigator_bar = bar;
        rendered.marquee = slid;
    }
    // One target for the whole edge, because the edge is one line doing
    // two jobs: the split moves sideways, the list scrolls down. Which a
    // press meant is the first movement's to say — see
    // [`ViewHit::GrabNavigatorEdge`].
    if view.navigator.is_some() {
        hits.push((
            Rect::new(
                navigator_area.right().saturating_sub(1),
                navigator_area.y,
                1,
                navigator_area.height,
            ),
            ViewHit::GrabNavigatorEdge,
        ));
    }
    match &view.content {
        Content::Message { text, hint, role } => {
            render_message(frame, content_area, text, hint.as_deref(), color(*role))
        }
        Content::Tree {
            heading,
            scroll,
            head,
            sight,
            root,
            header: _,
        } => {
            rendered.heading = heading.clone();
            let drawn = tree::render_tree_content(
                frame,
                content_area,
                tree::TreeContent {
                    heading,
                    scroll: *scroll,
                    head: *head,
                    sight: *sight,
                    root,
                },
                column_modes,
                TEXT_PADDING,
                tree::TreeFrame::resting(held.sliding),
                hits,
            );
            rendered.content_bar = drawn.bar;
            rendered.chosen_hidden = drawn.chosen_hidden;
            rendered.head = drawn.head;
            rendered.controls = drawn.controls;
            rendered.content_at_end = drawn.at_end;
            rendered.marquee |= drawn.animates;
        }
        Content::Picture { heading, picture } => {
            rendered.heading = heading.clone();
            picture::render_picture(
                frame,
                content_area,
                heading,
                picture,
                crate::ui::graphics::cell_pixels(),
                column_modes,
                hits,
            );
        }
        Content::Lines {
            heading,
            scroll,
            first,
            lines,
            total,
            caret,
            editable,
            medium,
        } => {
            rendered.content_gutter = gutter_width(lines);
            rendered.content_marks_lines =
                *medium == Medium::Text && !*editable && rendered.content_gutter > 0;
            rendered.heading = heading.clone();
            (
                rendered.content_bar,
                rendered.content_at_end,
                rendered.text_rows,
            ) = render_lines(
                frame,
                content_area,
                Lines {
                    heading,
                    scroll: *scroll,
                    first: *first,
                    lines,
                    total: *total,
                    caret: *caret,
                    pointed: match held.sliding {
                        Some((ViewHit::PlaceCaret { line, .. }, _)) if *editable => Some(line),
                        _ => None,
                    },
                    pressing: match held.sliding {
                        Some((ViewHit::Press { line, span }, _)) => Some((line, span)),
                        _ => None,
                    },
                    medium: *medium,
                    selection,
                    modes: column_modes,
                },
                hits,
            );
        }
    }
    rendered.hints = render_footer_row(
        frame,
        footer,
        &view.footer,
        keys,
        view.notice.as_ref().map(styled),
    );
    lines::lift_pointed_chip(frame, hits, held.sliding.map(|(hit, _)| hit));
    rendered.content_space = uze_extensions::view::Size {
        width: content_area.width,
        height: content_area.height,
    };
    rendered.content_area = content_area;
    rendered
}

/// A [`uze_extensions::view::RowMenu`], drawn after the view so it lies over whatever it
/// overlaps: where the pointer asked for it (`at`), or under the row it
/// was opened on when the keyboard did — and not at all while that row is
/// scrolled out of sight, since a menu pointing at nothing is a menu
/// about nothing.
///
/// Its entries go to the front of `hits`, because the first rect holding
/// a point is the one a click lands on, and under the menu there are rows
/// the click was not meant for.
pub(crate) fn render_row_menu(
    frame: &mut ratatui::Frame<'_>,
    view: &View,
    area: Rect,
    at: Option<Rect>,
    hits: &mut Vec<(Rect, ViewHit)>,
) {
    let Some(menu) = view
        .navigator
        .as_ref()
        .and_then(|navigator| navigator.menu.as_ref())
    else {
        return;
    };
    let Some(row) = hits
        .iter()
        .find(|(_, hit)| {
            *hit == ViewHit::SelectItem(menu.row) || *hit == ViewHit::ToggleGroup(menu.row)
        })
        .map(|(rect, _)| *rect)
    else {
        return;
    };
    // Under the name rather than at the row's edge, where the accent bar
    // and the indent are: the menu belongs to the file, not to the column.
    let anchor = at.unwrap_or(Rect::new(row.x.saturating_add(2), row.y, 1, 1));
    let entries: Vec<widget::menu::Entry<'_>> = menu
        .entries
        .iter()
        .map(|entry| widget::menu::Entry::action(entry))
        .collect();
    let rows = widget::menu::render(frame, area, anchor, &entries, menu.highlighted);
    for (index, rect) in rows.into_iter().enumerate().rev() {
        hits.insert(0, (rect, ViewHit::MenuEntry(index)));
    }
}

/// A [`uze_extensions::view::Confirm`], as the same dialog every other
/// question in the product is asked in, centred in `area`, with the keys
/// that answer it where the surface is open: `scope`. The caller puts the
/// scrim behind it and its answers ahead of everything it covers.
/// `attribution` names a third party's extension (`id@marketplace`)
/// beside what it asks about: a question that may close a pane or delete
/// a file says whose question it is. One about opening `page` whose address
/// does not fit `area` whole asks whether to copy it instead; answers whether
/// it was drawn whole.
pub(crate) fn render_confirm(
    frame: &mut ratatui::Frame<'_>,
    confirm: &uze_extensions::view::Confirm,
    attribution: Option<&str>,
    page: Option<&uze_contract::WebAddress>,
    area: Rect,
    scope: uze_keys::Scope,
    hits: &mut Vec<(Rect, ViewHit)>,
) -> bool {
    let subject = match attribution {
        // A declared action's question is about the extension itself, so
        // its subject already is the attribution.
        Some(by) if confirm.subject.is_empty() || confirm.subject == by => {
            Line::from(TextSpan::styled(by.to_owned(), theme::fg(Token::TextMuted)))
        }
        Some(by) => Line::from(vec![
            TextSpan::raw(confirm.subject.clone()),
            TextSpan::styled(format!("  {by}"), theme::fg(Token::TextMuted)),
        ]),
        None => Line::from(confirm.subject.clone()),
    };
    let dialog = widget::dialog::Dialog {
        // A yes-or-no is asked only before what cannot be undone; a
        // question that takes text is asking for a name.
        tone: match confirm.field {
            Some(_) => widget::dialog::Tone::Neutral,
            None => widget::dialog::Tone::Danger,
        },
        title: confirm.title.as_str().into(),
        subject: Some(subject),
        body: vec![confirm.body.clone()],
        confirm: Some(&confirm.confirm),
        focus: Some(match confirm.on_confirm {
            true => 1,
            false => widget::dialog::CANCEL,
        }),
        field: confirm
            .field
            .as_deref()
            .map(|text| widget::field::Field::new(text, "")),
        ..Default::default()
    };
    let cut = page.filter(|_| !widget::dialog::fits(area, &dialog));
    let dialog = match cut {
        Some(address) => widget::dialog::Dialog {
            tone: widget::dialog::Tone::Caution,
            title: "Too long to show here".into(),
            subject: dialog.subject,
            body: vec![format!(
                "It opens a page of {}, and the address is too long to show whole. Copy it to read it.",
                address.host()
            )],
            confirm: Some("Copy"),
            focus: dialog.focus,
            ..Default::default()
        },
        None => dialog,
    };
    let answers = widget::dialog::render(
        frame,
        area,
        &dialog,
        &[uze_keys::Scope::Global, uze_keys::Scope::Workspace, scope],
        ViewHit::Answer(false),
        ViewHit::Answer(true),
    );
    hits.splice(0..0, answers.buttons);
    cut.is_none()
}

/// A [`ViewLayout::Board`]: the list as a row of tabs, and under it the
/// drawing, given every cell that is left and cut at the edge.
fn render_board(
    frame: &mut ratatui::Frame<'_>,
    view: &View,
    area: Rect,
    keys: FooterKeys<'_>,
    sliding: Option<(ViewHit, usize)>,
    selection: Option<&TextSelection>,
    hits: &mut Vec<(Rect, ViewHit)>,
) -> Rendered {
    let (menu, board, footer) = board_rows(area);
    let mut rendered = Rendered::default();
    // Where the board is and how to walk it are the workspace bar's (see
    // [`render_navigation`]); its own first row keeps only the ways of
    // drawing it.
    render_modes(frame, menu, &view.modes, hits);
    // What the board shows, on the row of the ways it can be drawn: the
    // trail above names only its level.
    if !view.label.is_empty() {
        let room = menu
            .width
            .saturating_sub(lines::modes_width(&view.modes))
            .saturating_sub(2);
        let mut label = ratatui::text::Line::from(TextSpan::styled(
            view.label.clone(),
            theme::fg(Token::TextDim),
        ));
        widget::text::clip(&mut label, usize::from(room));
        frame.render_widget(
            Paragraph::new(label),
            Rect::new(menu.x + 1, menu.y, room, 1),
        );
    }
    match &view.content {
        Content::Message { text, hint, role } => {
            render_message(frame, board, text, hint.as_deref(), color(*role));
        }
        Content::Tree {
            heading,
            scroll,
            head,
            sight,
            root,
            header: _,
        } => {
            rendered.heading = heading.clone();
            let drawn = tree::render_tree_content(
                frame,
                board,
                tree::TreeContent {
                    heading: "",
                    scroll: *scroll,
                    head: *head,
                    sight: *sight,
                    root,
                },
                &[],
                TEXT_PADDING,
                tree::TreeFrame::resting(sliding),
                hits,
            );
            rendered.content_bar = drawn.bar;
            rendered.chosen_hidden = drawn.chosen_hidden;
            rendered.head = drawn.head;
            rendered.controls = drawn.controls;
            rendered.content_at_end = drawn.at_end;
            rendered.marquee = drawn.animates;
        }
        Content::Picture { heading, picture } => {
            rendered.heading = heading.clone();
            picture::render_picture(
                frame,
                board,
                heading,
                picture,
                crate::ui::graphics::cell_pixels(),
                &[],
                hits,
            );
        }
        Content::Lines {
            heading,
            scroll,
            first,
            lines,
            total,
            medium,
            ..
        } => {
            let gutter = gutter_width(lines);
            rendered.content_gutter = gutter;
            rendered.heading = heading.clone();
            let marked = selection.and_then(|selection| selection.marked_in(heading));
            for (row, (offset, line)) in lines
                .iter()
                .enumerate()
                .map(|(offset, line)| (offset + first, line))
                .skip(scroll.saturating_sub(*first))
                .take(usize::from(board.height))
                .enumerate()
            {
                let rect = Rect::new(board.x, board.y + row as u16, board.width, 1);
                render_line(frame, rect, line, gutter, false, lines::LineLight::Rest);
                // Cut at the edge rather than folded: the whole line is
                // one row, however far past the edge it runs.
                if *medium == Medium::Text {
                    let rows = text_rows(line, offset, rect, gutter, usize::MAX, Breaks::Cells);
                    if let Some(marked) = &marked {
                        crate::ui::selection::invert(frame, &rows, marked);
                    }
                    rendered.text_rows.extend(rows);
                }
                // The whole row, gutter included: where in it the pointer
                // landed is settled once, by `caret_cell_at`, against the
                // gutter this frame actually drew.
                hits.push((
                    rect,
                    ViewHit::PlaceCaret {
                        line: offset,
                        cell: 0,
                    },
                ));
            }
            let bar = Scrollbar::measure(
                Rect::new(board.right(), board.y, Scrollbar::width(), board.height),
                usize::from(board.height),
                *total,
            );
            // A drawing hands over only its screen, so it is always "all on
            // show"; where its edge lies is the extension's to say.
            rendered.content_at_end = *medium != Medium::Drawing
                && scroll.saturating_add(usize::from(board.height)) >= *total;
            rendered.content_bar =
                render_scrollbar(frame, bar, *scroll, hits, ViewHit::DragContentScrollbar);
        }
    }
    // A notice is about what was just done and the caption is there all
    // along, so while there is one it has the caption's place.
    let trailing = match (&view.notice, &view.content) {
        (Some(notice), _) => Some(styled(notice)),
        (None, Content::Lines { heading, .. }) if !heading.is_empty() => Some(TextSpan::styled(
            heading.clone(),
            theme::fg(Token::TextMuted),
        )),
        _ => None,
    };
    rendered.hints = render_footer_row(frame, footer, &view.footer, keys, trailing);
    rendered
}

/// What the surface is about and how to move through it, drawn in the
/// workspace bar's leading slot rather than inside the surface: the
/// subjects, and on a board the selector and the descent it walks.
///
/// Called after the surface is drawn, because a selector's list opens
/// over it; the caller puts these hits ahead of the surface's for the same
/// reason, so a click on that list never reaches the surface under it.
pub(crate) fn render_navigation(
    frame: &mut ratatui::Frame<'_>,
    view: &View,
    slot: Rect,
    surface: Rect,
    pointed: Option<ViewHit>,
    hits: &mut Vec<(Rect, ViewHit)>,
) {
    render_subjects(frame, slot, &view.subjects, hits);
    lines::lift_pointed_chip(frame, hits, pointed);
    if view.layout == ViewLayout::Board
        && let Some(navigator) = view.navigator.as_ref()
    {
        let after_subjects = match view.subjects.is_empty() {
            true => slot.x,
            false => slot.x.saturating_add(modes_width(&view.subjects) + 2),
        };
        let (_, board, _) = board_rows(surface);
        render_menu(
            frame,
            Rect::new(
                after_subjects,
                slot.y,
                slot.right().saturating_sub(after_subjects),
                1,
            ),
            board,
            navigator,
            &view.trail,
            hits,
        );
    }
}

#[cfg(test)]
mod tests;
