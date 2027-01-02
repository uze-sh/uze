//! A notice laid over a surface's content: something is wrong with what is
//! drawn, said where it is drawn, without taking it away.
//!
//! A toast says what happened and leaves; a message stands in for content
//! there is none of. This is the third case: content that is still worth
//! reading — the last good draw of an extension's view — and a problem with
//! the newer version of it the author has to see while they fix it. It
//! sits along the bottom of the content, on a raised ground so it reads as
//! over it rather than part of it, and it is as tall as its lines and no
//! taller than half the room.

use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::{Clear, Paragraph},
};
use uze_theme::{Symbol, Token};

use super::{Edge, Rule, fill, text};
use crate::ui::theme;

/// Draws `title` and `lines` over the bottom of `area`, each line cut at
/// its end to fit; answers the rect it took.
pub(crate) fn render(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    title: &str,
    lines: &[String],
) -> Rect {
    draw(frame, area, title, lines, false)
}

/// [`render`], each line folded across rows rather than cut, and as tall
/// as all of `area` when it needs it: for a surface whose purpose is to say
/// what is wrong, handed the room its other content leaves, where the end
/// of a line is the part that says how to fix it.
pub(crate) fn render_folded(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    title: &str,
    lines: &[String],
) -> Rect {
    draw(frame, area, title, lines, true)
}

fn draw(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    title: &str,
    lines: &[String],
    folded: bool,
) -> Rect {
    if area.height < 2 || area.width < 4 {
        return Rect::new(area.x, area.y, 0, 0);
    }
    // The rule and the space after it, then a space before the text.
    let measure = usize::from(area.width.saturating_sub(3));
    let owned: Vec<String>;
    let lines = if folded {
        owned = lines
            .iter()
            .flat_map(|line| text::fold(line, measure))
            .collect();
        &owned[..]
    } else {
        lines
    };
    let wanted = u16::try_from(lines.len() + 1).unwrap_or(u16::MAX);
    let room = if folded {
        area.height
    } else {
        (area.height / 2).max(2)
    };
    let height = wanted.min(room);
    let rect = Rect::new(area.x, area.bottom() - height, area.width, height);
    frame.render_widget(Clear, rect);
    fill(frame, rect, Token::SurfaceRaised);
    let inner = Rule::new(Edge::Left)
        .tone(Token::StateDanger)
        .ground(Token::SurfaceRaised)
        .render(frame, rect);
    let measure = usize::from(inner.width.saturating_sub(2));
    let mut drawn = vec![Line::from(vec![
        Span::raw(" "),
        Span::styled(
            text::elide(
                &format!("{} {title}", theme::glyph(Symbol::MarkAttention)),
                measure,
            ),
            theme::fg(Token::StateDanger),
        ),
    ])];
    let room = usize::from(inner.height.saturating_sub(1));
    let shown = if lines.len() > room {
        room.saturating_sub(1)
    } else {
        lines.len()
    };
    drawn.extend(lines.iter().take(shown).map(|line| {
        Line::from(vec![
            Span::raw(" "),
            Span::styled(text::elide(line, measure), theme::fg(Token::TextSecondary)),
        ])
    }));
    if shown < lines.len() {
        drawn.push(Line::from(vec![
            Span::raw(" "),
            Span::styled(
                format!("{} more", lines.len() - shown),
                theme::fg(Token::TextMuted),
            ),
        ]));
    }
    frame.render_widget(Paragraph::new(drawn), inner);
    rect
}
