//! TUI view — shared helpers used by every route's render function.

use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::ui::hit::Hit;
use crate::ui::model::{ResizablePanel, TuiModel};
use crate::ui::side_panel_area;
use crate::ui::theme::{self, Symbol, Token};
use crate::ui::widget::{Button, Field, drawer, row, text};
use uze_application::application::offers::ActionOffer;

pub mod bands;
pub mod catalog;
pub mod harnesses;
pub mod health;
pub mod keys;
pub mod marketplace;
pub mod overview;
pub mod settings;

/// How wide `panel`'s drawer is drawn over `content`: where it was dragged
/// to, or its width at rest, within what [`drawer::width`] allows.
pub(crate) fn drawer_width(panel: ResizablePanel, model: &TuiModel, content: Rect) -> u16 {
    drawer::width(panel.width(model), content.width)
}

/// The first line a list of `total` lines shows in `visible`, settled in
/// `scroll`: wherever the wheel left it, until the selection — the lines
/// `selected` spans — moves, which pulls the window just far enough to
/// show all of it. The keys move the selection and the page follows; the
/// wheel moves the page and the selection stays.
pub(crate) fn settle(
    scroll: &std::cell::Cell<crate::ui::extension_view::NavigatorScroll>,
    selected: Option<(usize, usize)>,
    total: usize,
    visible: usize,
) -> usize {
    let previous = scroll.get();
    let mut settled = previous.settled(selected.map(|(_, last)| last), total, visible);
    if let Some((first, _)) = selected
        && settled.revealed != previous.revealed
        && first < settled.first
    {
        settled.first = first;
    }
    scroll.set(settled);
    settled.first
}

/// A list's scrollbar on the rule of the detail drawer over `content`, the
/// line the list already ends at, rather than a second line beside it.
/// Drawn after the drawer, which paints its rule. A list that can be
/// dragged registers only the handle, as `grab`, ahead of the rule's
/// resize handle, so grabbing it scrolls and the rest of the rule still
/// moves the drawer.
pub(crate) fn scrollbar_on_drawer_rule(
    frame: &mut ratatui::Frame<'_>,
    content: Rect,
    model: &TuiModel,
    rows: Rect,
    (visible, total, first): (usize, usize, usize),
    hits: &mut Vec<(Rect, Hit)>,
    grab: Option<fn(Rect) -> Hit>,
) {
    let panel = ResizablePanel::Drawer;
    let column = content
        .right()
        .saturating_sub(drawer_width(panel, model, content));
    let track = Rect::new(column, rows.y, 1, rows.height);
    let Some(bar) = crate::ui::widget::Scrollbar::measure(track, visible, total) else {
        return;
    };
    bar.render_on_draggable(frame, first, model.dragging_panel == Some(panel));
    if let Some(grab) = grab {
        hits.insert(0, (bar.thumb(first), grab(track)));
    }
}

/// `panel`'s detail drawer off the right of `content`, its rule lit while
/// it is dragged and registered first as `panel`'s resize handle. Returns
/// the padded rectangle its content goes in.
pub(crate) fn drawer(
    frame: &mut ratatui::Frame<'_>,
    content: Rect,
    panel: ResizablePanel,
    model: &TuiModel,
    hits: &mut Vec<(Rect, Hit)>,
) -> Rect {
    let area = side_panel_area(content, drawer_width(panel, model, content));
    let (inner, handle) = drawer::render(frame, area, model.dragging_panel == Some(panel));
    hits.insert(0, (handle, Hit::ResizePanel(panel)));
    inner
}

/// A drawer's content split into its body and the footer
/// [`render_drawer_footer`] draws beneath it.
pub(crate) fn drawer_body_and_footer(inner: Rect, offers: &[ActionOffer]) -> (Rect, Rect) {
    drawer::split(inner, !drawer_buttons(offers).is_empty())
}

/// A list's search row: what has been typed, or `placeholder` when
/// nothing has, with the caret while it is `active`. One row; the screens
/// leave one blank row under it.
pub(crate) fn filter_box(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    text: &str,
    placeholder: &str,
    active: bool,
) {
    Field::new(text, placeholder).focused(active).render_search(
        frame,
        Rect {
            height: 1.min(area.height),
            ..area
        },
    );
}

/// A label over a block — a drawer's or a list's section — in the
/// same lowercase on every screen.
pub(crate) fn section_label(text: &str) -> Line<'static> {
    Line::from(Span::styled(text.to_lowercase(), theme::fg(Token::TextDim)))
}

/// The key column of a drawer's key/value grid, the same on every
/// manage screen so their values line up when one replaces another.
pub(crate) const FIELD_KEY_WIDTH: usize = 12;

/// The width of a screen's menu, and the air between it and what it
/// chooses. Wide enough for the block under the Overview's to say
/// `tokens/session ~12.4k` on one row.
pub(crate) const MENU_WIDTH: u16 = 24;
pub(crate) const MENU_GAP: u16 = 3;

/// One row of a screen's menu: a choice, and at its end how much it holds.
pub(crate) struct MenuLine<'a> {
    pub(crate) label: &'a str,
    pub(crate) chosen: bool,
    /// It holds nothing, so its name steps back.
    pub(crate) empty: bool,
    /// The keyboard is on it.
    pub(crate) keys: bool,
    pub(crate) hovered: bool,
    pub(crate) trailing: Vec<Span<'static>>,
}

pub(crate) fn render_menu_line(frame: &mut ratatui::Frame<'_>, rect: Rect, line: MenuLine<'_>) {
    let cursor = if line.keys {
        Span::styled(
            format!("{} ", theme::glyph(Symbol::Prompt)),
            theme::fg_bold(Token::Accent),
        )
    } else {
        Span::raw("  ")
    };
    let trailing: usize = line.trailing.iter().map(Span::width).sum();
    // The cursor's column before the label, a space at least before the
    // trailing and one after it.
    let room = usize::from(rect.width).saturating_sub(cursor.width() + trailing + 2);
    let label = text::elide(line.label, room);
    let air = room + 1 - text::columns(&label).min(room);
    let mut spans = vec![
        cursor,
        Span::styled(label, theme::fg(menu_tone(line.chosen, line.empty))),
        Span::raw(" ".repeat(air)),
    ];
    spans.extend(line.trailing);
    spans.push(Span::raw(" "));
    if let Some(ground) = menu_ground(line.chosen, line.keys, line.hovered) {
        row::pad_to(&mut spans, rect.width, theme::color(ground));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), rect);
}

fn menu_tone(chosen: bool, empty: bool) -> Token {
    match (chosen, empty) {
        (true, _) => Token::TextBright,
        (false, true) => Token::TextDim,
        (false, false) => Token::TextSecondary,
    }
}

fn menu_ground(chosen: bool, keys: bool, hovered: bool) -> Option<Token> {
    match (keys, chosen, hovered) {
        (true, ..) => Some(Token::SurfaceSelected),
        (false, true, _) => Some(Token::SurfaceRecessed),
        (false, false, true) => Some(Token::SurfaceHover),
        (false, false, false) => None,
    }
}

/// Rows a screen gives its search row: the row and the blank one under it.
pub(crate) const FILTER_ROWS: u16 = 2;

pub(crate) use drawer::Status as DrawerStatus;

/// The offers a drawer draws as buttons: the available ones, what builds
/// before what destroys. `Activate` is left out — it is what opened the
/// drawer, and a button that opens what is already open does nothing.
pub(crate) fn drawer_buttons(offers: &[ActionOffer]) -> Vec<uze_keys::Action> {
    let mut buttons: Vec<uze_keys::Action> = offers
        .iter()
        .filter(|offer| offer.is_available() && offer.action != uze_keys::Action::Activate)
        .map(|offer| offer.action)
        .collect();
    buttons.sort_by_key(|action| action.destructive());
    buttons
}

/// Every detail drawer ends the same way: where the thing stands, then
/// what can be done about it, as buttons.
///
/// The drawer is the one place a row's actions are performed with the
/// pointer, so its buttons are the selected thing's offers — the available
/// ones only: a button that cannot run is a caption pretending to be a
/// control. The first thing that builds wears the accent, anything else
/// is neutral, and what destroys comes last in the danger colour, so the
/// weight of each is seen before it is clicked. `engaged` is an action
/// already under way (a key being captured), drawn in the warning colour.
pub(crate) fn render_drawer_footer(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    status: DrawerStatus<'_>,
    offers: &[ActionOffer],
    hovered: Option<uze_keys::Action>,
    engaged: Option<uze_keys::Action>,
    hits: &mut Vec<(Rect, Hit)>,
) {
    let buttons: Vec<_> = drawer_buttons(offers)
        .into_iter()
        .enumerate()
        .map(|(index, action)| {
            let hue = if engaged == Some(action) {
                Token::StateWarning
            } else if action.destructive() {
                Token::StateDanger
            } else if index == 0 {
                Token::Accent
            } else {
                Token::TextSecondary
            };
            (
                Button::new(action.label(), hue)
                    .strong(hovered == Some(action) || engaged == Some(action))
                    .ground(Token::SurfaceBackground),
                Hit::OfferedAction(action),
            )
        })
        .collect();
    hits.extend(drawer::foot(frame, area, status, &buttons));
}

/// The plural suffix a count takes in a screen's English: `""` for one.
fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

#[cfg(test)]
mod drawer_tests {
    use super::*;

    /// A drawer never takes more than half of what there is, whatever it
    /// was dragged to or defaults to.
    ///
    /// Leaving the list its minimum is a floor, not a share: on a narrow
    /// screen the default took two thirds of the content and the list it
    /// is a detail *of* got the remainder. The default itself is the
    /// width a paragraph reads at, not the width there is.
    #[test]
    fn a_drawer_never_takes_more_than_half_the_content() {
        let model = TuiModel::default();
        let panel = ResizablePanel::Drawer;
        for width in [60u16, 80, 100, 140, 200] {
            let content = Rect::new(0, 0, width, 40);
            let drawn = drawer_width(panel, &model, content);
            assert!(
                drawn <= (width / 2).max(drawer::MIN_WIDTH),
                "{width} wide: {drawn}"
            );
            assert!(
                content.width.saturating_sub(drawn) >= drawer::MIN_WIDTH,
                "and the list keeps its own minimum at {width}: {drawn}"
            );
        }
        // Wide enough for both, it is a width at rest and not a share of
        // the screen: a detail panel does not get better by getting wider.
        assert_eq!(
            drawer_width(panel, &model, Rect::new(0, 0, 120, 40)),
            drawer::DEFAULT_WIDTH
        );
        assert_eq!(
            drawer_width(panel, &model, Rect::new(0, 0, 200, 40)),
            drawer::WIDE_WIDTH
        );
    }
}
