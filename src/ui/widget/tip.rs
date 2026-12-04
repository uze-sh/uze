//! A tip: a line of words standing beside the thing the pointer is on,
//! over whatever is behind it, and gone when the pointer leaves.
//!
//! It names what a control or a row cannot hold: a rail of initials has
//! room for one letter an agent, and the name is the tip's. It answers no
//! click and is no hit, so the pointer passes through it to what it hangs
//! beside; where it stands is the caller's decision, and what it says too.

use ratatui::{Frame, layout::Rect, text::Span, widgets::Clear, widgets::Paragraph};
use unicode_width::UnicodeWidthStr;

use crate::ui::theme::{self, Token};
use crate::ui::widget::text;

/// The air kept on each side of the words.
const AIR: u16 = 1;

pub(crate) struct Tip<'a> {
    text: &'a str,
}

impl<'a> Tip<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self { text }
    }

    /// The columns the tip takes to say its words whole.
    pub(crate) fn width(&self) -> u16 {
        (self.text.width() as u16).saturating_add(2 * AIR)
    }

    /// Draws the tip into `rect`, cutting the words where they would run
    /// past it.
    pub(crate) fn render(&self, frame: &mut Frame<'_>, rect: Rect) {
        if rect.width <= 2 * AIR || rect.height == 0 {
            return;
        }
        let words = text::elide(self.text, usize::from(rect.width - 2 * AIR));
        frame.render_widget(Clear, rect);
        frame.render_widget(
            Paragraph::new(Span::styled(
                format!(
                    "{}{words}{}",
                    " ".repeat(AIR.into()),
                    " ".repeat(AIR.into())
                ),
                theme::fg(Token::TextPrimary).bg(theme::color(Token::SurfaceRaised)),
            )),
            rect,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn drawn(tip: &Tip<'_>, rect: Rect) -> String {
        let mut terminal = Terminal::new(TestBackend::new(30, 2)).unwrap();
        terminal.draw(|frame| tip.render(frame, rect)).unwrap();
        let buffer = terminal.backend().buffer().clone();
        (0..30)
            .map(|x| buffer[(x, rect.y)].symbol().to_owned())
            .collect()
    }

    #[test]
    fn a_tip_says_its_words_inside_its_air() {
        let tip = Tip::new("claude · uze");
        assert_eq!(tip.width(), 14);
        let row = drawn(&tip, Rect::new(2, 0, tip.width(), 1));
        assert_eq!(row.trim(), "claude · uze");
        assert!(
            row.starts_with("   claude"),
            "two of margin, one of air: {row:?}"
        );
    }

    #[test]
    fn a_tip_that_does_not_fit_is_cut_not_run_over() {
        let tip = Tip::new("a very long agent name");
        let row: Vec<char> = drawn(&tip, Rect::new(0, 0, 10, 1)).chars().collect();
        assert!(row[..10].contains(&'…'), "cut with an ellipsis: {row:?}");
        assert!(
            row[10..].iter().all(|c| *c == ' '),
            "nothing past the rect: {row:?}"
        );
    }
}
