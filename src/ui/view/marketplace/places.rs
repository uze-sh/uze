//! Where in the workspace an extension stands, in words on its card and as a
//! small map in its drawer.

use ratatui::{
    style::Style,
    text::{Line, Span},
};
use uze_application::ExtensionSlot as Slot;

use super::drawer::Body;
use crate::ui::theme::{self, Token};
use crate::ui::widget::text;

/// A place as a card names it.
fn word(slot: Slot) -> &'static str {
    match slot {
        Slot::View => "view",
        Slot::Section => "sidebar",
        Slot::Drawer => "drawer",
        Slot::Status => "header",
        Slot::Band => "band",
        Slot::Overlay => "overlay",
        Slot::Bar => "bar",
    }
}

/// `view · sidebar`: each place once, in the order they are declared.
pub(super) fn named(slots: &[Slot]) -> String {
    let mut words: Vec<&str> = Vec::new();
    for slot in slots {
        if !words.contains(&word(*slot)) {
            words.push(word(*slot));
        }
    }
    words.join(" · ")
}

/// The workspace by rows, each its sidebar's place, its middle's and its
/// right edge's: the sidebar under its header, the agent's pane with the
/// band over it, a view and an overlay where they cover it, the bar under
/// it, and the drawer beside it.
const MAP: [[Slot; 3]; 5] = [
    [Slot::Status, Slot::Band, Slot::Drawer],
    [Slot::Section, Slot::View, Slot::Drawer],
    [Slot::Section, Slot::View, Slot::Drawer],
    [Slot::Section, Slot::Overlay, Slot::Drawer],
    [Slot::Section, Slot::Bar, Slot::Drawer],
];
/// The widths of the map's outer columns; its middle takes the rest.
const SIDEBAR: usize = 10;
const DRAWER: usize = 9;
/// The narrowest middle that still names what stands in it.
const MIDDLE_MIN: usize = 9;
/// The widest the map is drawn: a wider one says no more.
const WIDEST: usize = 44;

/// The map with the places of `slots` lit. Nothing in a drawer too narrow
/// for it, whose rows name them anyway.
pub(super) fn draw(body: &mut Body, slots: &[Slot]) {
    let width = body.width.min(WIDEST);
    let Some(middle) = width
        .checked_sub(SIDEBAR + DRAWER + 2)
        .filter(|middle| *middle >= MIDDLE_MIN)
    else {
        return;
    };
    for (row, places) in MAP.iter().enumerate() {
        let mut spans = Vec::new();
        for (column, (slot, width)) in places.iter().zip([SIDEBAR, middle, DRAWER]).enumerate() {
            if column > 0 {
                spans.push(Span::raw(" "));
            }
            let lit = slots.contains(slot);
            // A place several rows tall is named on its first.
            let first = row == 0 || MAP[row - 1][column] != *slot;
            let label = if first { word(*slot) } else { "" };
            let (ink, ground) = if lit {
                (Token::Accent, Token::SurfaceSelected)
            } else {
                (Token::TextFaint, Token::SurfaceRecessed)
            };
            let label = text::elide(label, width - 1);
            spans.push(Span::styled(
                format!(" {label:<fill$}", fill = width - 1),
                Style::default()
                    .fg(theme::color(ink))
                    .bg(theme::color(ground)),
            ));
        }
        body.lines.push(Line::from(spans));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_taken_twice_is_named_once() {
        assert_eq!(
            named(&[Slot::View, Slot::Section, Slot::Section]),
            "view · sidebar"
        );
    }

    #[test]
    fn every_place_stands_on_the_map() {
        for name in Slot::NAMES {
            let slot = Slot::parse(name).unwrap();
            assert!(MAP.iter().flatten().any(|place| *place == slot), "{name}");
        }
    }

    /// Only the places taken are lit, and a drawer dragged narrow keeps its
    /// room for words.
    #[test]
    fn the_map_lights_the_places_taken() {
        let mut body = Body::headed("extension", "Board", 40);
        draw(&mut body, &[Slot::Section]);
        let lit = theme::color(Token::SurfaceSelected);
        let lit: Vec<usize> = body.lines[2..]
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .filter(|span| span.style.bg == Some(lit))
                    .count()
            })
            .collect();
        assert_eq!(lit, [0, 1, 1, 1, 1]);

        let mut narrow = Body::headed("extension", "Board", 20);
        draw(&mut narrow, &[Slot::Section]);
        assert_eq!(narrow.lines.len(), 2);
    }
}
