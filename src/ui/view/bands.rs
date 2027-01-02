//! A catalogue of cards under headings, windowed in whole bands.
//!
//! A card is several rows tall, and a window free to stop between them would
//! clip one, or drop it and leave the gap where it stood. So what scrolls is
//! a band: a heading, a blank, or a line of cards.

use std::cell::Cell;

use ratatui::layout::Rect;

use crate::ui::extension_view::NavigatorScroll;

/// One stretch of the catalogue that moves as a unit.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Band<H> {
    Heading(H),
    Gap,
    /// A line of cards, each by its index.
    Cards(Vec<usize>),
}

/// A catalogue laid out for a column: its bands, and how tall a card is.
pub(crate) struct Bands<H> {
    all: Vec<Band<H>>,
    card: u16,
}

/// The part of a catalogue on screen: its first band, and, in rows, all of
/// it and what is above that band.
pub(crate) struct Window {
    pub(crate) first: usize,
    pub(crate) rows: usize,
    pub(crate) above: usize,
}

impl<H> Bands<H> {
    /// `sections`, each a heading (or none) over the indices of its cards,
    /// `columns` cards a line. `airy` leaves a blank row under a heading and
    /// between two lines of cards, for cards no frame tells apart.
    pub(crate) fn of(
        sections: impl IntoIterator<Item = (Option<H>, Vec<usize>)>,
        columns: u16,
        card: u16,
        airy: bool,
    ) -> Self {
        let mut all = Vec::new();
        for (heading, cards) in sections {
            if !all.is_empty() {
                all.push(Band::Gap);
            }
            let mut apart = false;
            if let Some(heading) = heading {
                all.push(Band::Heading(heading));
                apart = airy;
            }
            for line in cards.chunks(usize::from(columns.max(1))) {
                if apart {
                    all.push(Band::Gap);
                }
                all.push(Band::Cards(line.to_vec()));
                apart = airy;
            }
        }
        Self { all, card }
    }

    fn height(&self, band: &Band<H>) -> u16 {
        match band {
            Band::Heading(_) | Band::Gap => 1,
            Band::Cards(_) => self.card,
        }
    }

    /// The bands `window` shows over `area`, each with the row it starts at:
    /// only whole ones.
    pub(crate) fn shown(&self, window: &Window, area: Rect) -> Vec<(u16, &Band<H>)> {
        let mut y = area.y;
        self.all[window.first..]
            .iter()
            .map_while(|band| {
                let at = y;
                y += self.height(band);
                (y <= area.bottom()).then_some((at, band))
            })
            .collect()
    }

    fn rows(&self, bands: &[Band<H>]) -> usize {
        bands
            .iter()
            .map(|band| usize::from(self.height(band)))
            .sum()
    }

    /// Where the window over `height` rows starts: wherever the wheel left
    /// `scroll`, until the `selected` card moves or the height changes,
    /// which pulls it just far enough to show that card whole. Never
    /// further than the last band ending at the foot.
    pub(crate) fn window(
        &self,
        scroll: &Cell<NavigatorScroll>,
        selected: usize,
        height: u16,
    ) -> Window {
        let height = usize::from(height);
        let fits = |from: usize, to: usize| self.rows(&self.all[from..to]) <= height;
        let last_start = (0..self.all.len())
            .find(|from| fits(*from, self.all.len()))
            .unwrap_or(self.all.len());
        let selected = self
            .all
            .iter()
            .position(|band| matches!(band, Band::Cards(cards) if cards.contains(&selected)));
        let previous = scroll.get();
        let mut first = previous.first.min(last_start);
        let revealed = selected.map(|selected| (selected, height));
        if revealed != previous.revealed
            && let Some(selected) = selected
        {
            first = first.min(selected);
            while first < selected && !fits(first, selected + 1) {
                first += 1;
            }
            // The first line of a section brings its heading with it.
            let heading = self.all[..first]
                .iter()
                .rposition(|band| matches!(band, Band::Heading(_)))
                .filter(|heading| {
                    self.all[*heading + 1..selected]
                        .iter()
                        .all(|band| matches!(band, Band::Gap))
                        && fits(*heading, selected + 1)
                });
            first = heading.unwrap_or(first);
        }
        scroll.set(NavigatorScroll { first, revealed });
        Window {
            first,
            rows: self.rows(&self.all),
            above: self.rows(&self.all[..first]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bands() -> Bands<&'static str> {
        let sections = [(Some("a"), vec![0, 1, 2]), (Some("b"), vec![3])];
        Bands::of(sections, 2, 4, true)
    }

    #[test]
    fn a_section_is_its_heading_over_its_lines_of_cards() {
        assert_eq!(
            bands().all,
            [
                Band::Heading("a"),
                Band::Gap,
                Band::Cards(vec![0, 1]),
                Band::Gap,
                Band::Cards(vec![2]),
                Band::Gap,
                Band::Heading("b"),
                Band::Gap,
                Band::Cards(vec![3]),
            ]
        );
        let framed = Bands::of([(Some("a"), vec![0, 1, 2])], 2, 4, false);
        assert_eq!(framed.all.len(), 3, "a card with a frame needs no air");
    }

    /// The selected card comes whole into view, and the wheel then moves the
    /// window without the selection pulling it back.
    #[test]
    fn the_window_follows_the_selection_and_then_the_wheel() {
        let scroll = Cell::new(NavigatorScroll::default());
        let bands = bands();
        assert_eq!(bands.window(&scroll, 0, 10).first, 0);
        let window = bands.window(&scroll, 3, 10);
        assert!(window.first > 0);
        assert!(bands.rows(&bands.all[window.first..]) <= 10);
        scroll.set(NavigatorScroll {
            first: 0,
            ..scroll.get()
        });
        assert_eq!(bands.window(&scroll, 3, 10).first, 0);
    }

    /// Walking back up to a section's first line shows whose it is.
    #[test]
    fn a_sections_first_line_brings_its_heading() {
        let scroll = Cell::new(NavigatorScroll::default());
        let bands = bands();
        bands.window(&scroll, 3, 10);
        assert_eq!(bands.window(&scroll, 0, 10).first, 0);
    }

    /// A height the last frame did not have brings the selection back; one
    /// with no room for a heading and a card shows the card.
    #[test]
    fn a_window_resized_shows_the_selected_card() {
        let scroll = Cell::new(NavigatorScroll::default());
        let bands = bands();
        assert_eq!(bands.window(&scroll, 3, 40).first, 0);
        let whole = |height| {
            let window = bands.window(&scroll, 3, height);
            bands
                .shown(&window, Rect::new(0, 0, 10, height))
                .iter()
                .any(|(_, band)| **band == Band::Cards(vec![3]))
        };
        assert!(whole(10));
        assert!(whole(5));
    }
}
