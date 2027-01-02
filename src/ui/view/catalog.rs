//! TUI view — the catalog of cards Integrations and the Marketplace share,
//! so the screens that list what UZE works with cannot drift apart in how
//! they list it.

use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::ui::theme::{self, Token};
use crate::ui::widget::{
    RowState,
    grid::{Grid, Shape},
    text,
};

const CARD_HEIGHT: u16 = 7;

/// The narrowest a card shares its row: what its longest state, "Enabled
/// everywhere", takes with the card's own air.
const LEAST_SHARED: u16 = 22;

/// How cards fall over `width` columns.
pub(crate) fn shape(width: u16) -> Shape {
    let most = if width >= 110 { 3 } else { 2 };
    Shape::fitting(width, LEAST_SHARED, most, CARD_HEIGHT)
}

/// `count` cards laid out over `area` a row at a time, from the row
/// `scroll` settles at: wherever the wheel left it, until the `selected`
/// card moves, which brings its row into view. Only whole cards: a row is
/// drawn when all of it fits.
pub(crate) fn cards(
    area: Rect,
    count: usize,
    selected: usize,
    scroll: &std::cell::Cell<crate::ui::extension_view::NavigatorScroll>,
) -> Grid {
    let shape = shape(area.width);
    let row = shape.row_of(selected);
    let first = super::settle(
        scroll,
        (count > 0).then_some((row, row)),
        shape.rows(count),
        shape.visible(area.height),
    );
    shape.lay(area, count, first)
}

/// What sits right of a card's name: the word with its mark where the
/// card is wide enough, the mark alone where it is not.
pub(crate) struct Badge {
    pub(crate) mark: String,
    pub(crate) label: &'static str,
    pub(crate) color: Color,
}

pub(crate) struct Card<'a> {
    pub(crate) name: &'a str,
    pub(crate) badge: Option<Badge>,
    pub(crate) description: &'a str,
    pub(crate) caption: Span<'a>,
    /// Whether the thing is in use here, said after the caption at the
    /// card's foot.
    pub(crate) state: Option<Span<'a>>,
}

pub(crate) fn render_card(
    frame: &mut ratatui::Frame<'_>,
    rect: Rect,
    card: Card<'_>,
    state: RowState,
) {
    let selected = state == RowState::Selected;
    let background = theme::color(state.ground().unwrap_or(Token::SurfaceRecessed));
    frame.render_widget(
        Paragraph::new("").style(Style::default().bg(background)),
        rect,
    );
    let inner = Rect::new(
        rect.x.saturating_add(2),
        rect.y.saturating_add(1),
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    let name = Span::styled(
        card.name,
        Style::default()
            .fg(if selected {
                theme::color(Token::TextBright)
            } else {
                theme::color(Token::TextSecondary)
            })
            .add_modifier(Modifier::BOLD),
    );
    frame.render_widget(
        Paragraph::new(title(name, card.badge, inner.width)),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    frame.render_widget(
        Paragraph::new(
            description_rows(card.description, inner.width)
                .into_iter()
                .map(|row| Line::from(Span::styled(row, theme::fg(Token::TextDim))))
                .collect::<Vec<_>>(),
        ),
        Rect::new(inner.x, inner.y + 1, inner.width, DESCRIPTION_ROWS),
    );
    frame.render_widget(
        Paragraph::new(foot(card.caption, card.state, inner.width)),
        Rect::new(inner.x, inner.y + 4, inner.width, 1),
    );
}

/// Rows a card gives its description.
const DESCRIPTION_ROWS: u16 = 2;

/// The description folded to the card's width, and ended with an ellipsis
/// where it runs past the rows a card has — cut mid-sentence with nothing
/// to say so, it read as the whole of what the thing does. The drawer
/// beside the catalog carries all of it.
fn description_rows(description: &str, width: u16) -> Vec<String> {
    let width = usize::from(width.max(1));
    let mut rows = text::fold(description, width);
    let rows_shown = usize::from(DESCRIPTION_ROWS);
    if rows.len() > rows_shown {
        let rest = rows[rows_shown - 1..].join(" ");
        rows.truncate(rows_shown - 1);
        rows.push(text::elide(&rest, width));
    }
    rows
}

/// The caption on the left and the state pinned to the right edge, the
/// caption elided where both do not fit: the state is what a person scans
/// the catalog for, and a word clipped to "Ena" says nothing. Pinned so every
/// card in a row says it in the same column, whatever its caption's
/// length.
fn foot<'a>(mut caption: Span<'a>, state: Option<Span<'a>>, width: u16) -> Line<'a> {
    let Some(mut state) = state else {
        return Line::from(caption);
    };
    const GAP: usize = 2;
    let width = usize::from(width);
    state.content = text::elide(&state.content, width).into();
    let room = width.saturating_sub(GAP + state.width());
    caption.content = text::elide(&caption.content, room).into();
    let gap = width.saturating_sub(caption.width() + state.width());
    Line::from(vec![caption, Span::raw(" ".repeat(gap)), state])
}

/// The name, and right-aligned beside it only what fits with a gap
/// between the two: a card the drawer has narrowed wears the mark alone,
/// because a word clipped mid-way and glued to the name
/// ("Claude Code✓ Configur") says less than the mark on its own does.
fn title<'a>(name: Span<'a>, badge: Option<Badge>, width: u16) -> Line<'a> {
    let Some(badge) = badge else {
        return Line::from(name);
    };
    let fits = |text: &str| name.width() + 1 + Span::raw(text).width() <= usize::from(width);
    let full = format!("{} {}", badge.mark, badge.label);
    let worn = if fits(&full) {
        full
    } else if fits(&badge.mark) {
        badge.mark
    } else {
        return Line::from(name);
    };
    let worn = Span::styled(worn, Style::default().fg(badge.color));
    let gap = usize::from(width).saturating_sub(name.width() + worn.width());
    Line::from(vec![name, Span::raw(" ".repeat(gap)), worn])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A description that fits is drawn whole; one that does not ends in an
    /// ellipsis on its last row instead of stopping mid-word.
    #[test]
    fn a_long_description_ends_in_an_ellipsis() {
        assert_eq!(description_rows("Short.", 30), vec!["Short."]);
        let rows = description_rows(
            "What a checkout intends: the proposals, designs, tasks and specs a change carries",
            40,
        );
        assert_eq!(rows.len(), usize::from(DESCRIPTION_ROWS));
        let ellipsis = crate::ui::theme::glyph(crate::ui::theme::Symbol::Ellipsis);
        assert!(rows[1].ends_with(&ellipsis), "{rows:?}");
        assert!(rows.iter().all(|row| text::columns(row) <= 40), "{rows:?}");
    }

    /// The state keeps its edge and the caption what is left, ended with an
    /// ellipsis: dropped whole, it read as a thing that stands nowhere.
    #[test]
    fn a_caption_gives_way_to_the_state_a_letter_at_a_time() {
        let said = |width| {
            foot("view · sidebar".into(), Some("Needs consent".into()), width)
                .spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect::<String>()
        };
        assert_eq!(said(30), "view · sidebar   Needs consent");
        let ellipsis = crate::ui::theme::glyph(crate::ui::theme::Symbol::Ellipsis);
        assert_eq!(said(24), format!("view · s{ellipsis}  Needs consent"));
        assert_eq!(said(14), " Needs consent");
        assert_eq!(said(8), format!("Needs c{ellipsis}"));
    }

    /// A card grid longer than its area scrolls to the selected card instead
    /// of drawing what fits and leaving the selection off the bottom.
    #[test]
    fn a_card_grid_brings_the_selected_card_into_view() {
        let scroll = std::cell::Cell::new(Default::default());
        let area = Rect::new(0, 0, 80, 16);
        let grid = crate::ui::view::catalog::cards(area, 10, 9, &scroll);
        assert!(
            grid.cards.iter().any(|(position, _)| *position == 9),
            "the selected card is not drawn: {:?}",
            grid.cards
        );
        assert!(grid.first > 0 && grid.rows == 5);
    }
}
