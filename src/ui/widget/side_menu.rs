//! The menu a screen stands beside its list: what the list can show, one
//! choice a row, the chosen one grounded and the keyboard's marked. Not
//! [`menu`](super::menu), which opens on a thing to act on it.
//!
//! Two screens draw one, and the Marketplace lays its choices across a row
//! where a column does not fit, in the same [`tone`] and [`ground`].

use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
};
use uze_theme::{Symbol, Token};

use super::{row, text};
use crate::ui::theme;

/// The width of a screen's menu, and the air between it and what it
/// chooses. Wide enough for the block under the Overview's to say
/// `tokens/session ~12.4k` on one row.
pub(crate) const WIDTH: u16 = 24;
pub(crate) const GAP: u16 = 3;

/// One row of a screen's menu: a choice, and at its end how much it holds.
pub(crate) struct Choice<'a> {
    pub(crate) label: &'a str,
    pub(crate) chosen: bool,
    /// It holds nothing, so its name steps back.
    pub(crate) empty: bool,
    /// The keyboard is on it.
    pub(crate) keys: bool,
    pub(crate) hovered: bool,
    pub(crate) trailing: Vec<Span<'static>>,
}

pub(crate) fn render(frame: &mut ratatui::Frame<'_>, rect: Rect, line: Choice<'_>) {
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
        Span::styled(label, theme::fg(tone(line.chosen, line.empty))),
        Span::raw(" ".repeat(air)),
    ];
    spans.extend(line.trailing);
    spans.push(Span::raw(" "));
    if let Some(ground) = ground(line.chosen, line.keys, line.hovered) {
        row::pad_to(&mut spans, rect.width, theme::color(ground));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), rect);
}

pub(crate) fn tone(chosen: bool, empty: bool) -> Token {
    match (chosen, empty) {
        (true, _) => Token::TextBright,
        (false, true) => Token::TextDim,
        (false, false) => Token::TextSecondary,
    }
}

pub(crate) fn ground(chosen: bool, keys: bool, hovered: bool) -> Option<Token> {
    match (keys, chosen, hovered) {
        (true, ..) => Some(Token::SurfaceSelected),
        (false, true, _) => Some(Token::SurfaceRecessed),
        (false, false, true) => Some(Token::SurfaceHover),
        (false, false, false) => None,
    }
}
