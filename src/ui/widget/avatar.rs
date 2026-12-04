//! An agent's face: a small coloured creature, five columns by two rows.
//!
//! A cell of the terminal is about twice as tall as it is wide, so the
//! upper half block gives a square pixel: one per column, two per row. The
//! two-row item the sidebar gives an agent is then a picture four pixels
//! tall, and a creature five pixels wide by three tall stands in it with a
//! pixel of air under its feet — wider than tall, and never touching the
//! agent below. Each agent is one creature for good: its id picks the hue
//! and the shape, so the same agent is always recognised, and what it is
//! doing is said by its eyes.

use ratatui::style::{Color, Style};
use ratatui::text::Span;
use uze_theme::Token;

use crate::ui::theme;

const WIDTH: usize = 5;
/// Pixel rows a cell pair holds; the last is left empty, as air.
const HEIGHT: usize = 4;
/// Pixel rows the creature itself takes.
const BODY: usize = 3;

/// Terminal columns a creature takes.
pub(crate) const COLUMNS: u16 = WIDTH as u16;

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
    /// Rounded top.
    Bot,
    /// An antenna on top.
    Antenna,
    /// Two ears.
    Ears,
    /// Rounded bottom.
    Chunk,
    /// Two feet.
    Feet,
}

impl Shape {
    const ALL: [Shape; 5] = [
        Shape::Bot,
        Shape::Antenna,
        Shape::Ears,
        Shape::Chunk,
        Shape::Feet,
    ];

    fn rows(self) -> [&'static str; BODY] {
        match self {
            Shape::Bot => [".XXX.", "XXXXX", "XXXXX"],
            Shape::Antenna => ["..X..", "XXXXX", "XXXXX"],
            Shape::Ears => ["X...X", "XXXXX", "XXXXX"],
            Shape::Chunk => ["XXXXX", "XXXXX", ".XXX."],
            Shape::Feet => ["XXXXX", "XXXXX", "X.X.X"],
        }
    }
}

/// What the creature is doing, which is what its agent is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mood {
    /// Awake with nothing in flight: eyes ahead, a blink now and then.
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

/// Which two columns the eyes stand in, or none while they are closed.
fn gaze(mood: Mood, phase: usize) -> Option<[usize; 2]> {
    const AHEAD: [usize; 2] = [1, 3];
    const LEFT: [usize; 2] = [0, 2];
    const RIGHT: [usize; 2] = [2, 4];
    match mood {
        Mood::Working => Some([LEFT, AHEAD, RIGHT, AHEAD][(phase / 3) % 4]),
        Mood::Resting => (phase % 40 >= 2).then_some(AHEAD),
        Mood::Glad => (phase % 8 < 5).then_some(AHEAD),
        Mood::Asleep => Some(AHEAD),
    }
}

/// How far an asleep creature is held back toward the ground, in percent.
const ASLEEP: u16 = 45;

/// The pixel row the eyes sit on, whatever the shape.
const EYE_ROW: usize = 1;

/// One creature, and the two rows it is drawn in.
pub(crate) struct Avatar {
    shape: Shape,
    hue: Token,
    mood: Mood,
    /// Where in its own cycle the creature is, so that a column of them
    /// does not blink in step.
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
    /// Each cell's ground is its lower pixel, so the row these are laid in
    /// must keep a span's own ground rather than impose its own
    /// (`row::pad_under`, never `row::pad_to`).
    pub(crate) fn rows(&self, ground: Color) -> [Vec<Span<'static>>; 2] {
        let (body, eyes) = self.inks();
        let pixels = self.pixels();
        let ink = |pixel: Pixel| match pixel {
            Pixel::Ground => ground,
            Pixel::Body => body,
            Pixel::Eye => eyes,
        };
        let line = |cell_row: usize| {
            (0..WIDTH)
                .map(|column| {
                    let upper = pixels[cell_row * 2][column];
                    let lower = pixels[cell_row * 2 + 1][column];
                    Span::styled("\u{2580}", Style::default().fg(ink(upper)).bg(ink(lower)))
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
                grid[EYE_ROW][column] = Pixel::Eye;
            }
        }
        grid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(avatar: &Avatar) -> String {
        avatar
            .rows(Color::Reset)
            .iter()
            .flat_map(|row| {
                row.iter()
                    .map(|span| format!("{:?}{:?}", span.style.fg, span.style.bg))
            })
            .collect()
    }

    #[test]
    fn a_creature_is_two_rows_of_five_cells() {
        for seed in 0..40 {
            let rows = Avatar::of(seed, Mood::Resting, 5).rows(Color::Reset);
            assert!(
                rows.iter().all(|row| row.len() == COLUMNS as usize),
                "seed {seed}"
            );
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
        assert!(
            looks.len() >= 5,
            "six agents in a row looked alike: {looks:?}"
        );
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
                    assert!(
                        pixels[BODY].iter().all(|pixel| *pixel == Pixel::Ground),
                        "{shape:?} leaves no air under its feet"
                    );
                }
            }
        }
    }

    #[test]
    fn a_creature_is_wider_than_it_is_tall() {
        const { assert!(WIDTH > BODY) };
    }

    #[test]
    fn a_resting_creature_blinks_only_briefly() {
        let closed = (0..400)
            .filter(|phase| gaze(Mood::Resting, *phase).is_none())
            .count();
        assert!(closed > 0 && closed < 40, "{closed} of 400 ticks shut");
    }
}
