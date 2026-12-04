//! A tip: a small raised card standing beside the thing the pointer is on,
//! over whatever is behind it, and gone when the pointer leaves. It says a
//! name, and under it two short words, one at each end.
//!
//! It names what a control or a row cannot hold: a rail of initials has
//! room for one letter an agent, and the name is the tip's. It answers no
//! click and is no hit, so the pointer passes through it to what it hangs
//! beside; where it stands is the caller's decision, and what it says too.

use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Clear, Paragraph},
};
use unicode_width::UnicodeWidthStr;

use crate::ui::theme::{self, Token};
use crate::ui::widget::{Surface, text};

/// The air kept on each side of the words, inside the border.
const AIR: u16 = 1;
/// What a tip adds around its words: border and air on both sides.
const FRAME_COLUMNS: u16 = 2 + 2 * AIR;
/// The rows a tip takes: its border above and below, a name and its aside.
pub(crate) const TIP_ROWS: u16 = 4;
/// The least that parts the two words of the aside.
const GAP: u16 = 2;

pub(crate) struct Tip<'a> {
    name: &'a str,
    left: &'a str,
    right: &'a str,
}

impl<'a> Tip<'a> {
    pub(crate) fn new(name: &'a str, left: &'a str, right: &'a str) -> Self {
        Self { name, left, right }
    }

    /// The columns the tip takes to say its words whole.
    pub(crate) fn width(&self) -> u16 {
        let aside = self.left.width() + self.right.width() + usize::from(GAP);
        let words = self.name.width().max(aside) as u16;
        words.saturating_add(FRAME_COLUMNS)
    }

    /// Draws the tip into `rect`, cutting the words where they would run
    /// past it.
    pub(crate) fn render(&self, frame: &mut Frame<'_>, rect: Rect) {
        if rect.width <= FRAME_COLUMNS || rect.height < TIP_ROWS {
            return;
        }
        let rect = Rect::new(rect.x, rect.y, rect.width, TIP_ROWS);
        frame.render_widget(Clear, rect);
        let inner = Surface::raised().render(frame, rect);
        let room = usize::from(inner.width.saturating_sub(2 * AIR));
        let at = |row: u16| Rect::new(inner.x + AIR, inner.y + row, room as u16, 1);
        frame.render_widget(
            Paragraph::new(Span::styled(
                text::elide(self.name, room),
                theme::fg_bold(Token::TextBright).bg(theme::color(Token::SurfaceRaised)),
            )),
            at(0),
        );
        let ground = theme::color(Token::SurfaceRaised);
        let right = text::elide(self.right, room.saturating_sub(self.left.width() + 1));
        let gap = room
            .saturating_sub(self.left.width().min(room) + right.width())
            .max(1);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    text::elide(self.left, room),
                    theme::fg(Token::TextMuted).bg(ground),
                ),
                Span::styled(" ".repeat(gap), Style::default().bg(ground)),
                Span::styled(right, theme::fg(Token::TextPrimary).bg(ground)),
            ])),
            at(1),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn drawn(tip: &Tip<'_>, rect: Rect) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(40, 6)).unwrap();
        terminal.draw(|frame| tip.render(frame, rect)).unwrap();
        let buffer = terminal.backend().buffer().clone();
        (0..6)
            .map(|y| {
                (0..40)
                    .map(|x| buffer[(x, y)].symbol().to_owned())
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_tip_names_the_thing_and_parts_its_two_words() {
        let tip = Tip::new("Second", "uze", "claude");
        let rows = drawn(&tip, Rect::new(2, 0, tip.width(), TIP_ROWS));
        assert!(rows[1].contains("Second"), "the name: {rows:?}");
        let aside = rows[2].trim();
        assert!(
            aside.contains("uze") && aside.contains("claude"),
            "{aside:?}"
        );
        assert!(
            aside.find("uze").unwrap() < aside.find("claude").unwrap(),
            "space first, agent last: {aside:?}"
        );
    }

    #[test]
    fn a_tip_that_does_not_fit_is_cut_not_run_over() {
        let tip = Tip::new("a very long agent name", "space", "harness");
        let rows = drawn(&tip, Rect::new(0, 0, 12, TIP_ROWS));
        assert!(rows[1].contains('…'), "cut with an ellipsis: {rows:?}");
        for row in &rows[..4] {
            assert!(
                row.chars().skip(12).all(|c| c == ' '),
                "nothing past the rect: {row:?}"
            );
        }
    }
}
