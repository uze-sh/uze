//! An agent's face: a small coloured creature, five columns by two rows.
//!
//! A cell of the terminal holds a two-by-two block of quadrant glyphs, so
//! the five columns by two rows the sidebar gives an agent are a ten-by-four
//! picture. Its pixels are half a column wide and half a row tall, which is
//! what lets a creature have rounded corners, arms, legs and ears finer than
//! a whole cell: the silhouette is composed from the block glyphs rather than
//! cut from the cells. Each agent is one creature for good: its id picks the
//! hue and the shape, so the same agent is always recognised, and what it is
//! doing is said by its face and what it gets up to: the pose the `dots`
//! extension answers for the beat (`uze_extensions::dots::story`). This
//! module is the host's renderer of that pose, and draws only while the
//! extension is switched on.
//!
//! A cell can hold only two colours, and a creature has three kinds of
//! pixel. Every [`Shape`] therefore keeps its silhouette cuts out of the
//! cells its eyes stand in; [`cell`] still falls back to the body rather
//! than ever drawing a third colour.
//!
//! Now and then an expressive beat draws the face in braille instead:
//! the three middle cells of the top row, whole body in every shape, keep
//! the body as their ground and carry the face as dots in the eyes' ink, two across
//! and four down to a cell, fine enough for a mouth and slanted brows.

use ratatui::style::{Color, Style};
use ratatui::text::Span;
use uze_theme::Token;

use crate::ui::theme;

use uze_extensions::dots::{Eye, Face, Gaze, Mouth, Pose, pose_at};
pub(crate) use uze_extensions::dots::{Greeted, Mood};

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

/// The silhouette, drawn in the top three pixel rows: the fourth is always
/// air, so a creature never touches the agent below it, whose own top row
/// may be ears or claws.
///
/// The eyes stand on pixel row 1, and the cells they move through (pixel
/// columns 2 to 7 of rows 0 and 1) are whole body in every shape, since a
/// cell holds only two colours. What tells the shapes apart is the rest:
/// the four corner columns of the top cell row and the whole of row 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    /// A round blob.
    Blob,
    /// Two pointed ears.
    Cat,
    /// Two legs under a wide body.
    Walker,
    /// A wavy hem.
    Ghost,
    /// Claws up and little legs.
    Crab,
    /// Narrow on top and wide below.
    Bell,
    /// Arms raised beside a square body.
    Cheer,
    /// Arms hanging from the shoulders.
    Robot,
}

impl Shape {
    const ALL: [Shape; 8] = [
        Shape::Blob,
        Shape::Cat,
        Shape::Walker,
        Shape::Ghost,
        Shape::Crab,
        Shape::Bell,
        Shape::Cheer,
        Shape::Robot,
    ];

    /// `X` is body, `.` is the ground showing through.
    fn rows(self) -> [&'static str; HEIGHT - 1] {
        match self {
            Shape::Blob => [".XXXXXXXX.", "XXXXXXXXXX", ".XXXXXXXX."],
            Shape::Cat => ["X.XXXXXX.X", "XXXXXXXXXX", ".XXXXXXXX."],
            Shape::Walker => [".XXXXXXXX.", "XXXXXXXXXX", ".XX....XX."],
            Shape::Ghost => [".XXXXXXXX.", "XXXXXXXXXX", "X.XX..XX.X"],
            Shape::Crab => ["X.XXXXXX.X", ".XXXXXXXX.", "X.X....X.X"],
            Shape::Bell => ["..XXXXXX..", ".XXXXXXXX.", "XXXXXXXXXX"],
            Shape::Cheer => ["X.XXXXXX.X", "X.XXXXXX.X", "..XXXXXX.."],
            Shape::Robot => ["..XXXXXX..", "XXXXXXXXXX", "X.XXXXXX.X"],
        }
    }
}

/// The pixel row the eyes sit on.
const EYE_ROW: usize = 1;

/// The top row's cells the braille face is drawn over: pixel columns 2 to
/// 7, whole body in every shape.
const FACE_CELLS: std::ops::Range<usize> = 1..4;
/// Braille dots across the face, two to a cell.
const FACE_DOT_COLUMNS: usize = 2 * (FACE_CELLS.end - FACE_CELLS.start);
/// Braille dots down the face: four to the cell row.
const FACE_DOT_ROWS: usize = 4;

/// The braille face as dots, by row and column.
type FaceDots = [[bool; FACE_DOT_COLUMNS]; FACE_DOT_ROWS];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pixel {
    Ground,
    Body,
    Eye,
}

/// How far an asleep creature is held back toward the ground, in percent.
const ASLEEP: u16 = 45;

/// How far a light body is darkened for its eyes, in percent: dark enough
/// to show, tinted so it is still the creature's own.
const DARK_EYES: u16 = 78;
/// How much of a sleeper's closed lid is the body's own colour: a faint
/// line, not the bar an awake blink draws.
const LID: u16 = 55;

/// How far a blushing body flushes toward its pink, in percent.
const BLUSH: u16 = 55;

/// One creature, and the two rows it is drawn in.
pub(crate) struct Avatar {
    shape: Shape,
    hue: Token,
    mood: Mood,
    pose: Pose,
}

impl Avatar {
    /// The creature `seed` names, caught at `tick` of the activity clock,
    /// having become the selected agent `greeted` ticks ago, if it did.
    pub(crate) fn of(seed: u64, mood: Mood, tick: usize, greeted: Option<Greeted>) -> Self {
        let spread = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
        let hue = HUES[(spread % HUES.len() as u64) as usize];
        let shape = Shape::ALL[((spread / HUES.len() as u64) % Shape::ALL.len() as u64) as usize];
        Self {
            shape,
            hue,
            mood,
            pose: pose_at(seed, mood, tick, greeted),
        }
    }

    /// The creature as two lines of cells, on `ground`.
    ///
    /// A cell's ground is one of its own pixels, so the row these are laid
    /// in must keep a span's own ground rather than impose its own
    /// (`row::pad_under`, never `row::pad_to`).
    pub(crate) fn rows(&self, ground: Color) -> [Vec<Span<'static>>; 2] {
        let (body, eyes) = self.inks();
        let dots = self.face_dots();
        let pixels = self.pixels(dots.is_some());
        let line = |cell_row: usize| {
            (0..WIDTH / 2)
                .map(|cell_column| {
                    if let Some(dots) = &dots
                        && cell_row == 0
                        && FACE_CELLS.contains(&cell_column)
                    {
                        return braille_cell(dots, cell_column - FACE_CELLS.start, body, eyes);
                    }
                    let at = |row: usize, column: usize| {
                        pixels[cell_row * 2 + row][cell_column * 2 + column]
                    };
                    cell([at(0, 0), at(0, 1), at(1, 0), at(1, 1)], body, eyes, ground)
                })
                .collect()
        };
        [line(0), line(1)]
    }

    /// The body, and the eyes in the ink that shows on it: cream on a dark
    /// body, and a dark shade of the body's own hue on a light one (cream
    /// all but vanished on the mint and the pastels), never a flat black.
    /// A sleeping creature is held back toward the ground, eyes chosen
    /// after that so they stay on it, then faded into the body: a closed
    /// eye is a faint lid. A blush flushes the whole body
    /// toward a pink the body is not already.
    fn inks(&self) -> (Color, Color) {
        let mut body = theme::color(self.hue);
        if self.pose.blush {
            let pink = if self.hue == Token::Ansi13 {
                Token::Ansi9
            } else {
                Token::Ansi13
            };
            body = theme::leaned(body, pink, BLUSH);
        }
        if self.mood == Mood::Asleep {
            body = theme::scrimmed_by(body, self.hue, ASLEEP);
        }
        // `ink_on` answers a dark body with the sidebar's one bright ink,
        // which is never a creature's.
        let light = theme::ink_on(body) != theme::color(Token::TextBright);
        let eyes = if light {
            theme::scrimmed_by(body, self.hue, DARK_EYES)
        } else {
            theme::color(Token::TextPrimary)
        };
        let eyes = if self.mood == Mood::Asleep {
            faded_into(eyes, body, LID)
        } else {
            eyes
        };
        (body, eyes)
    }

    /// The braille face, when the pose asks for it and can have it: not
    /// while crouched, the eyes squeezed out of sight, and only where the
    /// face's cells are whole body, since each keeps the body as ground.
    fn face_dots(&self) -> Option<FaceDots> {
        let Face::Dots(mouth) = self.pose.face else {
            return None;
        };
        let body = self.pixels(true);
        let whole = body[..2].iter().all(|row| {
            row[FACE_CELLS.start * 2..FACE_CELLS.end * 2]
                .iter()
                .all(|pixel| *pixel == Pixel::Body)
        });
        if self.pose.crouch || !whole {
            return None;
        }
        let mut dots = [[false; FACE_DOT_COLUMNS]; FACE_DOT_ROWS];
        for (row, column) in face_points(self.pose, mouth) {
            if let (Ok(row), Ok(column)) = (usize::try_from(row), usize::try_from(column))
                && row < FACE_DOT_ROWS
                && column < FACE_DOT_COLUMNS
            {
                dots[row][column] = true;
            }
        }
        Some(dots)
    }

    /// The picture, its eyes and brows left out when the braille face
    /// draws them.
    fn pixels(&self, dotted: bool) -> [[Pixel; WIDTH]; HEIGHT] {
        let pose = self.pose;
        let lift = usize::from(pose.crouch);
        let mut grid = [[Pixel::Ground; WIDTH]; HEIGHT];
        let mut put = |row: usize, column: isize, pixel: Pixel| {
            let column = column + isize::from(pose.shift);
            if let (Some(line), Ok(column)) = (grid.get_mut(row + lift), usize::try_from(column))
                && column < WIDTH
            {
                line[column] = pixel;
            }
        };
        for (row, drawn) in self.shape.rows().iter().enumerate() {
            for (column, mark) in drawn.chars().enumerate() {
                if mark == 'X' {
                    put(row, column as isize, Pixel::Body);
                }
            }
        }
        if dotted {
            return grid;
        }
        let (dx, row) = match pose.gaze {
            Gaze::Ahead => (0, EYE_ROW),
            Gaze::Left => (-1, EYE_ROW),
            Gaze::Right => (1, EYE_ROW),
            Gaze::Up => (0, EYE_ROW - 1),
        };
        // The left eye stands in pixel column 3 and the right in 6; a shut
        // eye's lid reaches outward from there.
        for (eye, column, outward) in [(pose.left, 3, -1), (pose.right, 6, 1)] {
            match eye {
                Eye::Open => put(row, column + dx, Pixel::Eye),
                Eye::Wide => {
                    put(EYE_ROW - 1, column + dx, Pixel::Eye);
                    put(EYE_ROW, column + dx, Pixel::Eye);
                }
                Eye::Shut => {
                    put(EYE_ROW, column, Pixel::Eye);
                    put(EYE_ROW, column + outward, Pixel::Eye);
                }
                Eye::Hidden => {}
            }
        }
        // A brow is a pixel above each eye and outward of it, so each eye
        // slants down toward the middle: a scowl.
        if pose.brows {
            put(EYE_ROW - 1, 3 + dx - 1, Pixel::Eye);
            put(EYE_ROW - 1, 6 + dx + 1, Pixel::Eye);
        }
        grid
    }
}

/// `color` with `share` percent of `into` mixed in. Both are the theme's
/// own colours, always RGB; anything else is left as it was.
fn faded_into(color: Color, into: Color, share: u16) -> Color {
    let (Color::Rgb(r, g, b), Color::Rgb(tr, tg, tb)) = (color, into) else {
        return color;
    };
    let mix =
        |from: u8, to: u8| ((u16::from(from) * (100 - share) + u16::from(to) * share) / 100) as u8;
    Color::Rgb(mix(r, tr), mix(g, tg), mix(b, tb))
}

/// The braille face's dots for `pose`, by dot row and column, before
/// anything is clipped: a test holds every one inside the face.
///
/// Few dots on purpose: at a cell's size a crowd of them stops reading as
/// a face. Only the faces that stay legible are drawn in braille (a
/// grin, a smile behind shut eyes, a shy mouth, a stare); a scowl and a
/// surprise stay in quadrants, where their brows and wide eyes read.
///
/// ```text
///  neutral   grin     smile    shy
///  ......   ......   oo..oo   ......
///  .o..o.   .o..o.   ......   .o..o.
///  ......   ......   .o..o.   ......
///  ..oo..   .oooo.   ..oo..   ...oo.
/// ```
///
/// (rows 0 to 3 top to bottom; the eyes stand on row 1, and look up to
/// row 0.)
fn face_points(pose: Pose, mouth: Mouth) -> Vec<(isize, isize)> {
    let mut points = Vec::new();
    let dx = match pose.gaze {
        Gaze::Left => -1,
        Gaze::Right => 1,
        Gaze::Ahead | Gaze::Up => 0,
    };
    let eye_row = if pose.gaze == Gaze::Up { 0 } else { 1 };
    // Shut eyes over a smile are lifted by the cheeks, clear of it.
    let lid_row = if mouth == Mouth::Smile { 0 } else { 1 };
    // A smile behind shut eyes curves up under the lids; with an eye open
    // its corners would touch the eye above them, so it is a flat grin.
    let both_shut = pose.left == Eye::Shut && pose.right == Eye::Shut;
    for (eye, column, outward) in [(pose.left, 1, -1), (pose.right, 4, 1)] {
        match eye {
            Eye::Open => points.push((eye_row, column + dx)),
            Eye::Wide => points.extend([(0, column + dx), (1, column + dx)]),
            Eye::Shut => points.extend([(lid_row, column), (lid_row, column + outward)]),
            Eye::Hidden => {}
        }
    }
    if pose.brows {
        points.extend([(0, dx), (0, 5 + dx)]);
    }
    points.extend(match mouth {
        Mouth::Neutral => vec![(3, 2), (3, 3)],
        Mouth::Smile if both_shut => vec![(2, 1), (3, 2), (3, 3), (2, 4)],
        Mouth::Smile => vec![(3, 1), (3, 2), (3, 3), (3, 4)],
        Mouth::Shy => vec![(3, 2 + dx), (3, 3 + dx)],
    });
    let shift = isize::from(pose.shift);
    points
        .into_iter()
        .map(|(row, column)| (row, column + shift))
        .collect()
}

/// The braille glyph's bit for the dot at `row` of a cell's `left` or
/// right column, in Unicode's own order.
const BRAILLE_BITS: [[u32; 2]; FACE_DOT_ROWS] =
    [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

/// The face's `index`th cell: its dots in the eyes' ink over the body, or
/// the body alone when it has none, as any whole-body cell is drawn.
fn braille_cell(dots: &FaceDots, index: usize, body: Color, eyes: Color) -> Span<'static> {
    let mut bits = 0;
    for (row, line) in dots.iter().enumerate() {
        for side in 0..2 {
            if line[index * 2 + side] {
                bits |= BRAILLE_BITS[row][side];
            }
        }
    }
    match char::from_u32(0x2800 + bits) {
        Some(glyph) if bits != 0 => {
            Span::styled(glyph.to_string(), Style::default().fg(eyes).bg(body))
        }
        _ => Span::styled("█", Style::default().fg(body).bg(body)),
    }
}

/// The quadrant glyph for the pixels in `mask`, in reading order:
/// top-left, top-right, bottom-left, bottom-right.
const QUADRANTS: [char; 16] = [
    ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
];

/// One cell: its four pixels drawn with two colours. The ground, when the
/// cell shows any, is always the cell's own background, so the glyph draws
/// the creature and the row's ground is never repainted; an eye is drawn
/// over the body. A cell no shape should produce, with all three kinds,
/// gives its eye to the body rather than draw a third colour.
fn cell(block: [Pixel; 4], body: Color, eyes: Color, ground: Color) -> Span<'static> {
    let mask_of = |drawn: fn(Pixel) -> bool| {
        (0..4)
            .filter(|index| drawn(block[*index]))
            .fold(0, |mask, index| mask | (1 << index))
    };
    if block.contains(&Pixel::Ground) {
        let ink = if block.contains(&Pixel::Body) {
            body
        } else {
            eyes
        };
        let mask = mask_of(|pixel| pixel != Pixel::Ground);
        return Span::styled(
            QUADRANTS[mask].to_string(),
            Style::default().fg(ink).bg(ground),
        );
    }
    match mask_of(|pixel| pixel == Pixel::Eye) {
        // Body alone: the glyph that fills the cell, so no terminal leaves
        // a seam where a background shows between cells.
        0 => Span::styled("█", Style::default().fg(body).bg(body)),
        mask => Span::styled(
            QUADRANTS[mask].to_string(),
            Style::default().fg(eyes).bg(body),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uze_extensions::dots::greeting_ticks;

    fn drawn(avatar: &Avatar) -> String {
        avatar
            .rows(Color::Reset)
            .iter()
            .flat_map(|row| {
                row.iter()
                    .map(|span| format!("{}{:?}{:?}", span.content, span.style.fg, span.style.bg))
            })
            .collect()
    }

    #[test]
    fn a_creature_is_two_rows_of_five_cells() {
        for seed in 0..40 {
            let rows = Avatar::of(seed, Mood::Resting, 5, None).rows(Color::Reset);
            assert!(
                rows.iter().all(|row| row.len() == COLUMNS as usize),
                "seed {seed}"
            );
        }
    }

    #[test]
    fn the_same_agent_is_always_the_same_creature() {
        let first = Avatar::of(7, Mood::Resting, 0, None);
        let later = Avatar::of(7, Mood::Working, 50, None);
        assert_eq!((first.shape, first.hue), (later.shape, later.hue));
    }

    #[test]
    fn consecutive_agents_are_told_apart() {
        let looks: std::collections::BTreeSet<_> = (0..6)
            .map(|seed| {
                let avatar = Avatar::of(seed, Mood::Resting, 0, None);
                (avatar.shape as u8, avatar.hue as u8)
            })
            .collect();
        assert!(
            looks.len() >= 5,
            "six agents in a row looked alike: {looks:?}"
        );
    }

    #[test]
    fn a_working_creature_gets_up_to_things() {
        let poses: std::collections::BTreeSet<String> = (0..600)
            .map(|tick| drawn(&Avatar::of(3, Mood::Working, tick, None)))
            .collect();
        assert!(poses.len() >= 4, "it kept a straight face: {poses:?}");
    }

    /// Every pose, on every shape, in every mood's inks: no cell needs a
    /// third colour, and every eye, lid and brow pixel the pose asks for
    /// is drawn, none falling off the grid or into ground.
    #[test]
    fn every_shape_keeps_its_eyes_in_every_pose() {
        for shape in Shape::ALL {
            for pose in uze_extensions::dots::every_pose() {
                let mut avatar = Avatar::of(0, Mood::Working, 0, None);
                avatar.shape = shape;
                avatar.pose = pose;
                let dotted = avatar.face_dots().is_some();
                let pixels = avatar.pixels(dotted);
                let asked: usize = if dotted {
                    0
                } else {
                    [pose.left, pose.right]
                        .iter()
                        .map(|eye| match eye {
                            Eye::Open => 1,
                            Eye::Shut | Eye::Wide => 2,
                            Eye::Hidden => 0,
                        })
                        .sum::<usize>()
                        + if pose.brows { 2 } else { 0 }
                };
                let eyes = pixels
                    .iter()
                    .flatten()
                    .filter(|pixel| **pixel == Pixel::Eye)
                    .count();
                assert_eq!(eyes, asked, "{shape:?} {pose:?}");
                for cell_row in 0..HEIGHT / 2 {
                    for cell_column in 0..WIDTH / 2 {
                        let mut kinds = Vec::new();
                        for (row, column) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                            let pixel = pixels[cell_row * 2 + row][cell_column * 2 + column];
                            if !kinds.contains(&(pixel as u8)) {
                                kinds.push(pixel as u8);
                            }
                        }
                        assert!(
                            kinds.len() <= 2,
                            "{shape:?} {pose:?}: cell ({cell_row},{cell_column}) needs three colours"
                        );
                    }
                }
            }
        }
    }

    /// Every braille pose is granted its face on every shape, unless it
    /// crouches, and every dot it asks for lies inside the face block.
    #[test]
    fn every_braille_pose_fits_its_face() {
        for pose in uze_extensions::dots::every_pose() {
            let Face::Dots(mouth) = pose.face else {
                continue;
            };
            for (row, column) in face_points(pose, mouth) {
                assert!(
                    (0..FACE_DOT_ROWS as isize).contains(&row)
                        && (0..FACE_DOT_COLUMNS as isize).contains(&column),
                    "{pose:?}: dot ({row},{column}) falls off the face"
                );
            }
            for shape in Shape::ALL {
                let mut avatar = Avatar::of(0, Mood::Working, 0, None);
                avatar.shape = shape;
                avatar.pose = pose;
                assert_eq!(
                    avatar.face_dots().is_some(),
                    !pose.crouch,
                    "{shape:?} {pose:?}"
                );
            }
        }
    }

    /// Braille is drawn in the face's three cells of the top row and
    /// nowhere else, each on the body's own colour.
    #[test]
    fn braille_is_drawn_only_over_the_face() {
        for shape in Shape::ALL {
            for pose in uze_extensions::dots::every_pose() {
                let mut avatar = Avatar::of(0, Mood::Working, 0, None);
                avatar.shape = shape;
                avatar.pose = pose;
                let (body, _) = avatar.inks();
                for (row, cells) in avatar.rows(Color::Reset).iter().enumerate() {
                    for (column, span) in cells.iter().enumerate() {
                        if span
                            .content
                            .chars()
                            .any(|c| ('\u{2800}'..='\u{28FF}').contains(&c))
                        {
                            assert!(
                                row == 0 && FACE_CELLS.contains(&column),
                                "{shape:?} {pose:?}: braille at ({row},{column})"
                            );
                            assert_eq!(span.style.bg, Some(body));
                        }
                    }
                }
            }
        }
    }

    /// The dots land where Unicode's bit order puts them.
    #[test]
    fn the_neutral_braille_face_reads_as_two_eyes_and_a_mouth() {
        let mut avatar = Avatar::of(0, Mood::Working, 0, None);
        avatar.shape = Shape::Blob;
        avatar.pose = Pose {
            face: Face::Dots(Mouth::Neutral),
            ..Pose::NEUTRAL
        };
        let [top, _] = avatar.rows(Color::Reset);
        let face: String = top[FACE_CELLS]
            .iter()
            .map(|span| span.content.to_string())
            .collect();
        assert_eq!(face, "\u{2810}\u{28C0}\u{2802}");
    }

    /// The creature takes all five of its columns, and where it starts and
    /// ends can be read from its top row alone: neither end cell of that
    /// row is bare ground.
    #[test]
    fn every_shape_fills_both_ends_of_its_top_row() {
        for shape in Shape::ALL {
            let mut avatar = Avatar::of(0, Mood::Resting, 0, None);
            avatar.shape = shape;
            let [top, _] = avatar.rows(Color::Reset);
            for end in [top.first(), top.last()] {
                let glyph = end.expect("five cells").content.to_string();
                assert_ne!(glyph, " ", "{shape:?}");
            }
        }
    }

    #[test]
    fn a_resting_creature_holds_still_with_its_eyes_open() {
        let still = drawn(&Avatar::of(9, Mood::Resting, 0, None));
        assert!((0..400).all(|tick| drawn(&Avatar::of(9, Mood::Resting, tick, None)) == still));
        let open = Avatar::of(9, Mood::Resting, 0, None);
        assert_eq!(open.pose, Pose::NEUTRAL);
        for serial in 0..20 {
            let age = greeting_ticks(9, serial) - 1;
            let after = Avatar::of(9, Mood::Resting, 50, Some(Greeted { age, serial }));
            assert_eq!(drawn(&after), still);
        }
    }

    /// The eyes show on every body: cream on a dark one, a dark shade of
    /// the body on a light one.
    #[test]
    fn the_eyes_show_on_every_body() {
        let luma = |color: Color| match color {
            Color::Rgb(r, g, b) => {
                (299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)) / 1000
            }
            _ => 0,
        };
        for seed in 0..40 {
            for mood in [Mood::Resting, Mood::Working, Mood::Glad, Mood::Asleep] {
                let (body, eyes) = Avatar::of(seed, mood, 0, None).inks();
                let needed = if mood == Mood::Asleep { 25 } else { 60 };
                assert!(
                    luma(body).abs_diff(luma(eyes)) >= needed,
                    "seed {seed} {mood:?}: eyes {eyes:?} on {body:?}"
                );
                assert_ne!(eyes, theme::color(Token::TextBright));
            }
        }
    }
}
