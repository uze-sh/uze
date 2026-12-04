//! An agent's face: a small coloured creature, five columns by two rows.
//!
//! A cell of the terminal holds a two-by-two block of quadrant glyphs, so
//! the five columns by two rows the sidebar gives an agent are a ten-by-four
//! picture. Its pixels are half a column wide and half a row tall, which is
//! what lets a creature have rounded corners, arms, legs and ears finer than
//! a whole cell: the silhouette is composed from the block glyphs rather than
//! cut from the cells. Each agent is one creature for good: its id picks the
//! hue and the shape, so the same agent is always recognised, and what it is
//! doing is said by its eyes.
//!
//! A cell can hold only two colours, and a creature has three kinds of
//! pixel. Every [`Shape`] therefore keeps its silhouette cuts out of the
//! cells its eyes stand in; [`cell`] still falls back to the body rather
//! than ever drawing a third colour.

use ratatui::style::{Color, Style};
use ratatui::text::Span;
use uze_theme::Token;

use crate::ui::theme;

/// Pixels across, two to a terminal column.
const WIDTH: usize = 10;
/// Pixels down, two to a terminal row.
const HEIGHT: usize = 4;

/// Terminal columns a creature takes.
pub(crate) const COLUMNS: u16 = (WIDTH / 2) as u16;

/// The hues an agent can be born in: the theme's own bright ANSI colours,
/// so the creatures follow the theme the way every other colour does.
const HUES: [Token; 6] = [
    Token::Ansi11,
    Token::Ansi10,
    Token::Ansi13,
    Token::Ansi12,
    Token::Ansi14,
    Token::Ansi9,
];

/// The silhouette. `X` is body, `.` is the ground showing through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    /// Arms at its sides and two legs.
    Walker,
    /// Arms hanging from the shoulders.
    Arms,
    /// Two ears.
    Ears,
    /// An antenna.
    Antenna,
    /// A rounded dome.
    Dome,
    /// A crown of points.
    Crown,
}

impl Shape {
    const ALL: [Shape; 6] = [
        Shape::Walker,
        Shape::Arms,
        Shape::Ears,
        Shape::Antenna,
        Shape::Dome,
        Shape::Crown,
    ];

    fn rows(self) -> [&'static str; HEIGHT] {
        match self {
            Shape::Walker => [".XXXXXXXX.", "XXXXXXXXXX", "XXXXXXXXXX", "..XX..XX.."],
            Shape::Arms => [".XXXXXXXX.", "XXXXXXXXXX", "X.XXXXXX.X", "..XX..XX.."],
            Shape::Ears => ["X.XXXXXX.X", "XXXXXXXXXX", "XXXXXXXXXX", ".XXXXXXXX."],
            Shape::Antenna => ["....XX....", ".XXXXXXXX.", "XXXXXXXXXX", "XXXXXXXXXX"],
            Shape::Dome => [".XXXXXXXX.", "XXXXXXXXXX", ".XXXXXXXX.", "..XXXXXX.."],
            Shape::Crown => ["X.X.XX.X.X", "XXXXXXXXXX", "XXXXXXXXXX", ".XXXXXXXX."],
        }
    }

    /// The pixel row the eyes sit on. The two cells that carry them are
    /// never cut, so the row beside it in those cells is body: the eyes
    /// stand in the top cell row when the shape cuts its feet and in the
    /// bottom one when it cuts its head.
    fn eye_row(self) -> usize {
        match self {
            Shape::Walker | Shape::Arms | Shape::Ears => 1,
            Shape::Antenna | Shape::Dome | Shape::Crown => 2,
        }
    }
}

/// What the creature is doing, which is what its agent is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mood {
    /// Awake with nothing in flight: eyes ahead and still. Nothing turns
    /// the clock for an agent at rest, so a blink would be a frame that
    /// could be left shut.
    Resting,
    /// Working: the eyes go from side to side.
    Working,
    /// Finished while nobody looked: eyes opening and closing until
    /// somebody does.
    Glad,
    /// A quiet agent the operator is not on: the colour held back.
    Asleep,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pixel {
    Ground,
    Body,
    Eye,
}

/// Which two pixel columns the eyes stand in, or none while they are
/// closed. Always inside the four middle cells' columns 2 to 7, where no
/// shape is cut on its eye row.
fn gaze(mood: Mood, phase: usize) -> Option<[usize; 2]> {
    const AHEAD: [usize; 2] = [3, 6];
    const LEFT: [usize; 2] = [2, 5];
    const RIGHT: [usize; 2] = [4, 7];
    match mood {
        Mood::Working => Some([LEFT, AHEAD, RIGHT, AHEAD][(phase / 3) % 4]),
        Mood::Resting => Some(AHEAD),
        Mood::Glad => (phase % 8 < 5).then_some(AHEAD),
        Mood::Asleep => Some(AHEAD),
    }
}

/// How far an asleep creature is held back toward the ground, in percent.
const ASLEEP: u16 = 45;

/// One creature, and the two rows it is drawn in.
pub(crate) struct Avatar {
    shape: Shape,
    hue: Token,
    mood: Mood,
    /// Where in its own cycle the creature is, so that a column of them
    /// does not move in step.
    phase: usize,
}

impl Avatar {
    /// The creature `seed` names, caught at `tick`.
    pub(crate) fn of(seed: u64, mood: Mood, tick: usize) -> Self {
        let spread = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
        let hue = HUES[(spread % HUES.len() as u64) as usize];
        let shape = Shape::ALL[((spread / HUES.len() as u64) % Shape::ALL.len() as u64) as usize];
        Self {
            shape,
            hue,
            mood,
            phase: tick.wrapping_add((spread % 97) as usize),
        }
    }

    /// The creature as two lines of cells, on `ground`.
    ///
    /// A cell's ground is one of its own pixels, so the row these are laid
    /// in must keep a span's own ground rather than impose its own
    /// (`row::pad_under`, never `row::pad_to`).
    pub(crate) fn rows(&self, ground: Color) -> [Vec<Span<'static>>; 2] {
        let (body, eyes) = self.inks();
        let pixels = self.pixels();
        let line = |cell_row: usize| {
            (0..WIDTH / 2)
                .map(|cell_column| {
                    let at = |row: usize, column: usize| pixels[cell_row * 2 + row][cell_column * 2 + column];
                    cell([at(0, 0), at(0, 1), at(1, 0), at(1, 1)], body, eyes, ground)
                })
                .collect()
        };
        [line(0), line(1)]
    }

    /// The body, and the eyes in the ink that reads on it: a pastel body
    /// swallows a cream eye, and the selected agent wears the brightest
    /// body there is.
    fn inks(&self) -> (Color, Color) {
        let body = match self.mood {
            Mood::Asleep => theme::scrimmed_by(theme::color(self.hue), Token::TextPrimary, ASLEEP),
            Mood::Glad | Mood::Resting | Mood::Working => theme::color(self.hue),
        };
        // `ink_on` answers a dark body with the brightest text, which is
        // the sidebar's one bright ink and never a creature's.
        let ink = theme::ink_on(body);
        let eyes = if ink == theme::color(Token::TextBright) {
            theme::color(Token::TextPrimary)
        } else {
            ink
        };
        (body, eyes)
    }

    fn pixels(&self) -> [[Pixel; WIDTH]; HEIGHT] {
        let mut grid = [[Pixel::Ground; WIDTH]; HEIGHT];
        for (row, drawn) in self.shape.rows().iter().enumerate() {
            for (column, mark) in drawn.chars().enumerate() {
                if mark == 'X' {
                    grid[row][column] = Pixel::Body;
                }
            }
        }
        if let Some(columns) = gaze(self.mood, self.phase) {
            for column in columns {
                grid[self.shape.eye_row()][column] = Pixel::Eye;
            }
        }
        grid
    }
}

/// The quadrant glyph for the pixels in `mask`, in reading order:
/// top-left, top-right, bottom-left, bottom-right.
const QUADRANTS: [char; 16] = [
    ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
];

/// One cell: its four pixels drawn with two colours. The pixel kind that
/// is not the cell's most common one is the foreground; a third kind has
/// nowhere to go and becomes body.
fn cell(block: [Pixel; 4], body: Color, eyes: Color, ground: Color) -> Span<'static> {
    let ink = |pixel: Pixel| match pixel {
        Pixel::Ground => ground,
        Pixel::Body => body,
        Pixel::Eye => eyes,
    };
    let mut kinds: Vec<Pixel> = Vec::new();
    for pixel in block {
        if !kinds.contains(&pixel) {
            kinds.push(pixel);
        }
    }
    if kinds.len() > 2 {
        kinds.retain(|kind| *kind != Pixel::Eye);
    }
    let (front, back) = match kinds.as_slice() {
        [only] => (*only, *only),
        [first, second] => (*first, *second),
        _ => (Pixel::Body, Pixel::Ground),
    };
    let mask = block
        .iter()
        .enumerate()
        .filter(|(_, pixel)| **pixel == front || (**pixel != back && front == Pixel::Body))
        .fold(0usize, |mask, (index, _)| mask | (1 << index));
    Span::styled(
        QUADRANTS[mask].to_string(),
        Style::default().fg(ink(front)).bg(ink(back)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(avatar: &Avatar) -> String {
        avatar
            .rows(Color::Reset)
            .iter()
            .flat_map(|row| {
                row.iter().map(|span| {
                    format!(
                        "{}{:?}{:?}",
                        span.content, span.style.fg, span.style.bg
                    )
                })
            })
            .collect()
    }

    #[test]
    fn a_creature_is_two_rows_of_five_cells() {
        for seed in 0..40 {
            let rows = Avatar::of(seed, Mood::Resting, 5).rows(Color::Reset);
            assert!(rows.iter().all(|row| row.len() == COLUMNS as usize), "seed {seed}");
        }
    }

    #[test]
    fn the_same_agent_is_always_the_same_creature() {
        let first = Avatar::of(7, Mood::Resting, 0);
        let later = Avatar::of(7, Mood::Working, 50);
        assert_eq!((first.shape, first.hue), (later.shape, later.hue));
    }

    #[test]
    fn consecutive_agents_are_told_apart() {
        let looks: std::collections::BTreeSet<_> = (0..6)
            .map(|seed| {
                let avatar = Avatar::of(seed, Mood::Resting, 0);
                (avatar.shape as u8, avatar.hue as u8)
            })
            .collect();
        assert!(looks.len() >= 5, "six agents in a row looked alike: {looks:?}");
    }

    #[test]
    fn a_working_creature_looks_around() {
        let poses: std::collections::BTreeSet<String> = (0..12)
            .map(|tick| {
                let mut avatar = Avatar::of(3, Mood::Working, 0);
                avatar.phase = tick;
                drawn(&avatar)
            })
            .collect();
        assert!(poses.len() >= 3, "it kept its eyes still: {poses:?}");
    }

    #[test]
    fn every_shape_keeps_its_eyes_in_every_pose() {
        for shape in Shape::ALL {
            for mood in [Mood::Resting, Mood::Working, Mood::Glad, Mood::Asleep] {
                for phase in 0..40 {
                    let mut avatar = Avatar::of(0, mood, 0);
                    avatar.shape = shape;
                    avatar.phase = phase;
                    let pixels = avatar.pixels();
                    let eyes = pixels
                        .iter()
                        .flatten()
                        .filter(|pixel| **pixel == Pixel::Eye)
                        .count();
                    let open = gaze(mood, phase).is_some();
                    assert_eq!(eyes, if open { 2 } else { 0 }, "{shape:?} {mood:?} {phase}");
                    for cell_row in 0..HEIGHT / 2 {
                        for cell_column in 0..WIDTH / 2 {
                            let mut kinds = Vec::new();
                            for (row, column) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                                let pixel =
                                    pixels[cell_row * 2 + row][cell_column * 2 + column];
                                if !kinds.contains(&(pixel as u8)) {
                                    kinds.push(pixel as u8);
                                }
                            }
                            assert!(
                                kinds.len() <= 2,
                                "{shape:?} {mood:?} {phase}: cell ({cell_row},{cell_column}) needs three colours"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_creature_is_wider_than_it_is_tall() {
        // A pixel is as tall as two are wide, so the picture is as wide as
        // it is tall once the height is doubled.
        const { assert!(WIDTH > HEIGHT * 2) };
    }

    #[test]
    fn a_resting_creature_never_shuts_its_eyes() {
        assert!((0..400).all(|phase| gaze(Mood::Resting, phase).is_some()));
    }
}
