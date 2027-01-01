//! A segmented control: a few views of one place side by side, choosing
//! which the place below shows, said in colour alone and parted as a hint
//! bar's keys are.
//!
//! Not a [`tabs`](super::tabs) strip: a tab is a screen reached by its
//! number, while a segment is a view of the same thing, two or three of
//! them, named and nothing else. It is drawn as spans rather than into a
//! rect so it can share a row with what stands beside it.

use ratatui::text::{Line, Span};
use uze_theme::Token;

use super::text;
use crate::ui::theme::{self, Symbol};

/// One segment: its name, what a click on it answers (`None` for the one
/// in front, which a click leaves where it is), and whether the pointer
/// is on it.
pub(crate) struct Segment<'a, T> {
    pub(crate) label: &'a str,
    pub(crate) target: Option<T>,
    pub(crate) hovered: bool,
}

/// `segments` as one line, with a space of air at each end, parted by the
/// hint bar's separator: the one at `open` in the accent, the rest held
/// back and lit under the pointer. No ground and no weight tell them
/// apart, only the ink. Answers with the line and, for each segment with a
/// target, its column from the line's start and its width.
pub(crate) fn segmented<T: Clone>(
    segments: &[Segment<'_, T>],
    open: usize,
) -> (Line<'static>, Vec<(u16, u16, T)>) {
    let mut spans = vec![Span::raw(" ")];
    let mut at = 1u16;
    let mut placed = Vec::new();
    for (index, segment) in segments.iter().enumerate() {
        if index > 0 {
            // The separator alone, its own air and no more: a hint bar's
            // keys are spread wider, views on a border sit close.
            let gap = theme::glyph(Symbol::HintSeparator);
            at += text::laid_out(&gap) as u16;
            spans.push(Span::styled(gap, theme::fg(Token::TextFaint)));
        }
        let tone = match () {
            _ if index == open => Token::Accent,
            _ if segment.hovered => Token::TextBright,
            _ => Token::TextMuted,
        };
        let width = text::laid_out(segment.label) as u16;
        spans.push(Span::styled(segment.label.to_owned(), theme::fg(tone)));
        if let Some(target) = &segment.target {
            placed.push((at, width, target.clone()));
        }
        at += width;
    }
    spans.push(Span::raw(" "));
    (Line::from(spans), placed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(label: &str) -> Segment<'_, ()> {
        Segment {
            label,
            target: Some(()),
            hovered: false,
        }
    }

    #[test]
    fn a_wide_label_is_placed_by_cells() {
        let gap = text::laid_out(&theme::glyph(Symbol::HintSeparator)) as u16;
        // Two wide characters, one a selector widens, one with a mark over it.
        let labels = ["日本", "\u{2699}\u{fe0f}", "e\u{301}t", "end"];
        let (line, placed) = segmented(&labels.map(segment), 0);
        let mut at = 1;
        for ((from, width, ()), cells) in placed.into_iter().zip([4, 2, 2, 3]) {
            assert_eq!((from, width), (at, cells));
            at += cells + gap;
        }
        let drawn: usize = line
            .spans
            .iter()
            .map(|span| text::laid_out(&span.content))
            .sum();
        assert_eq!(drawn, usize::from(at - gap) + 1);
    }
}
