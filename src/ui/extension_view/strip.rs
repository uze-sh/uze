//! Which of a `Tabs`' tabs stand when they do not all fit: the chosen one
//! and its neighbours, whole, and how many are left out. One rule, for the
//! chips of a body and the segmented control of a header.

use std::ops::Range;

use uze_extensions::view::Tab;

/// The place of the chosen tab: the first, when none says it is.
pub(super) fn chosen(tabs: &[Tab]) -> usize {
    tabs.iter().position(|tab| tab.active).unwrap_or(0)
}

/// The tabs of `count` around `chosen` that fit `room` cells whole, filled
/// to its right and then to its left, each as wide as `wide` says and
/// `between` cells apart. Always holds the chosen one, which the caller cuts
/// when it does not fit by itself. Measures no tab past the first on each
/// side that does not fit.
pub(super) fn standing(
    count: usize,
    chosen: usize,
    between: u16,
    room: u16,
    wide: impl Fn(usize) -> u16,
) -> Range<usize> {
    let mut range = chosen..chosen + 1;
    let mut used = wide(chosen);
    let mut takes = |index: usize| {
        let with = used.saturating_add(between).saturating_add(wide(index));
        let fits = with <= room;
        if fits {
            used = with;
        }
        fits
    };
    while range.end < count && takes(range.end) {
        range.end += 1;
    }
    while range.start > 0 && takes(range.start - 1) {
        range.start -= 1;
    }
    range
}

/// The cells `widths` take, `between` cells apart.
pub(super) fn width(widths: &[u16], between: u16) -> u16 {
    let gaps = u16::try_from(widths.len().saturating_sub(1)).unwrap_or(u16::MAX);
    widths
        .iter()
        .fold(between.saturating_mul(gaps), |sum, width| {
            sum.saturating_add(*width)
        })
}

/// What says that `left` tabs are not drawn.
pub(super) fn more(left: usize) -> Option<String> {
    (left > 0).then(|| format!("+{left}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_one_stands_first_then_its_right_and_then_its_left() {
        let standing = |widths: &[u16], chosen, between, room| {
            standing(widths.len(), chosen, between, room, |index| widths[index])
        };
        let widths = [4, 4, 4, 4];
        assert_eq!(standing(&widths, 1, 0, 16), 0..4);
        assert_eq!(standing(&widths, 1, 0, 15), 1..4);
        assert_eq!(standing(&widths, 1, 0, 11), 1..3);
        assert_eq!(standing(&widths, 1, 0, 7), 1..2);
        assert_eq!(standing(&widths, 1, 0, 0), 1..2, "never without it");
        assert_eq!(standing(&widths, 3, 3, 11), 2..4, "its left, at the end");
        assert_eq!(standing(&widths, 3, 3, 10), 3..4, "gaps count");
        // A wide one to the right leaves room for the one to the left.
        assert_eq!(standing(&[2, 4, 9], 1, 0, 8), 0..2);
    }

    #[test]
    fn no_tab_past_what_stands_is_measured() {
        let measured = std::cell::Cell::new(0);
        let wide = |_| {
            measured.set(measured.get() + 1);
            4
        };
        assert_eq!(standing(500, 250, 3, 40, wide), 250..256);
        assert_eq!(measured.get(), 8, "the six, and one on each side");
    }
}
