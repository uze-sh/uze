//! The terminal's own link (OSC 8) over a link UZE drew, so that the
//! terminal's gesture, preview and "copy link" work on it too. UZE's own
//! click and key do not depend on it.
//!
//! The one writer of the sequence. A painter [`stamp`]s the cells of a link
//! as it draws them, and [`settle`], the last thing done to a frame, gives
//! the sequence to those still standing as they were stamped. Whatever is
//! drawn over a link writes its cells again and so takes the stamp away:
//! nothing that covers one has to know about links.
//!
//! Each cell carries the whole sequence, opened and closed, because ratatui
//! writes only the cells that changed and in any order; the identifier is
//! what tells the terminal that they are one link.

use std::cell::RefCell;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::num::NonZeroU16;

use ratatui::buffer::{Buffer, CellDiffOption};
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;
use uze_contract::WebAddress;

/// The longest address a sequence carries. Each cell repeats it, so it is
/// less than what may open.
const ADDRESS_MAX: usize = 512;

/// The most one frame writes of sequences, over every link it draws and not
/// only those that changed: which links have one is then the same from one
/// frame to the next.
const FRAME_MAX: usize = 128 * 1024;

/// Zero-width, after the glyph of a stamped cell. No text of an extension
/// keeps it (`Clean`), and a pane's cell holds a single character.
const STAMP: char = '\u{2064}';

const CLOSE: &str = "\u{1b}]8;;\u{1b}\\";

/// An address a sequence can carry: printable ASCII, as every [`WebAddress`]
/// is, with no `;`, which the sequence puts between its own parts.
#[derive(Clone, Debug, Eq, PartialEq)]
struct LinkAddress(String);

impl LinkAddress {
    fn of(address: &WebAddress) -> Option<Self> {
        let text = address.as_str();
        (text.len() <= ADDRESS_MAX && !text.contains(';')).then(|| Self(text.to_owned()))
    }
}

/// A link stamped in the frame being drawn.
struct Stamped {
    opening: String,
    cells: Vec<StampedCell>,
}

/// A cell as the painter left it.
struct StampedCell {
    at: Position,
    symbol: String,
    style: Style,
}

thread_local! {
    /// The links of the frame this thread is drawing, in the order drawn.
    /// The painter is many calls beneath the frame and hands nothing back
    /// through them; both are the drawing thread's.
    static STAMPED: RefCell<Vec<Stamped>> = const { RefCell::new(Vec::new()) };
}

/// Notes the glyphs `areas` hold as those of a link to `address`.
/// `known_by` is what the link is known by from one frame to the next beside
/// its address: two links to one address are two.
pub(crate) fn stamp(
    buffer: &mut Buffer,
    areas: &[Rect],
    known_by: impl Hash,
    address: &WebAddress,
) {
    let Some(address) = LinkAddress::of(address) else {
        return;
    };
    let mut digest = DefaultHasher::new();
    known_by.hash(&mut digest);
    address.0.hash(&mut digest);
    let opening = format!("\u{1b}]8;id={:016x};{}\u{1b}\\", digest.finish(), address.0);
    let mut cells = Vec::new();
    for area in areas {
        let area = area.intersection(buffer.area);
        for y in area.top()..area.bottom() {
            let mut x = area.left();
            while x < area.right() {
                let at = Position::new(x, y);
                let cell = &mut buffer[at];
                x += width_of(cell.symbol());
                let symbol = format!("{}{STAMP}", cell.symbol().replace(STAMP, ""));
                cell.set_symbol(&symbol);
                cells.push(StampedCell {
                    at,
                    symbol,
                    style: cell.style(),
                });
            }
        }
    }
    STAMPED.with_borrow_mut(|stamped| stamped.push(Stamped { opening, cells }));
}

/// The links as they stand once all were drawn: a cell stamped for two is
/// the last one's, which was drawn over the other.
fn owners(mut links: Vec<Stamped>) -> Vec<Stamped> {
    let mut taken = HashSet::new();
    for link in links.iter_mut().rev() {
        link.cells.retain(|cell| taken.insert(cell.at));
    }
    links
}

/// Takes every stamp out of `buffer` with no sequence in its place: for a
/// frame that is read and never written to a terminal.
pub(crate) fn leave_out(buffer: &mut Buffer) {
    for link in STAMPED.take() {
        for stamped in link.cells {
            let Some(cell) = buffer.cell_mut(stamped.at) else {
                continue;
            };
            let glyph = cell.symbol().strip_suffix(STAMP).map(str::to_owned);
            if let Some(glyph) = glyph {
                cell.set_symbol(&glyph);
            }
        }
    }
}

/// Gives each stamped cell nothing was drawn over its link's sequence, and
/// takes every stamp out of `buffer`. Runs after everything that reads or
/// writes the frame, the pass that takes controls out of it included.
pub(crate) fn settle(buffer: &mut Buffer) {
    let mut left = FRAME_MAX;
    for link in owners(STAMPED.take()) {
        let spent: usize = link
            .cells
            .iter()
            .map(|cell| link.opening.len() + cell.symbol.len() + CLOSE.len())
            .sum();
        let fits = spent <= left;
        left -= if fits { spent } else { 0 };
        for stamped in link.cells {
            let Some(cell) = buffer.cell_mut(stamped.at) else {
                continue;
            };
            let Some(glyph) = cell.symbol().strip_suffix(STAMP).map(str::to_owned) else {
                continue;
            };
            let untouched = cell.symbol() == stamped.symbol && cell.style() == stamped.style;
            if fits && untouched {
                let width = NonZeroU16::new(width_of(&glyph)).unwrap_or(NonZeroU16::MIN);
                cell.set_symbol(&format!("{}{glyph}{CLOSE}", link.opening))
                    .set_diff_option(CellDiffOption::ForcedWidth(width));
            } else {
                cell.set_symbol(&glyph);
            }
        }
    }
}

fn width_of(symbol: &str) -> u16 {
    u16::try_from(symbol.width()).unwrap_or(1).max(1)
}

#[cfg(test)]
pub(crate) mod tests;
