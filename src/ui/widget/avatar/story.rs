//! What a creature does from one beat of the activity clock to the next.
//!
//! A creature's pose is a pure function of its seed and the clock: no
//! state is kept between frames, so the same frame always draws the same
//! face and a test can ask for any moment directly. Only a creature whose
//! clock turns can move, which is why the comedy is the working agent's
//! (and the one that finished unseen): nothing redraws an agent at rest,
//! and a resting face that could blink was once left frozen shut. A
//! resting creature moves only for the few beats after it is selected,
//! while its greeting keeps the clock turning, and always ends open-eyed.
//!
//! The gags are short micro-stories of a few beats, each beat a handful of
//! ticks (one tick is the clock's 120 ms), separated by long neutral
//! stretches so they stay rare enough to stay funny. Time is cut into
//! windows; each window, at a seed-shifted phase, holds at most one story
//! at a random offset, with beat lengths drawn per window, so two
//! creatures never move in step and the gaps between gags never repeat.
//! The stories are dealt like a shuffled deck, so the same one never runs
//! twice in a row and none goes missing for long.
//!
//! The face is the quadrant pixels' almost always. A story's expressive
//! beat can show the finer braille face instead ([`Face::Dots`]), and
//! does so only now and then ([`DOTS_ONE_IN`]), never in two stories
//! running: the surprise of the finer face is what makes it expressive.

use super::Mood;

/// One eye.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Eye {
    /// One pixel, looking where the gaze says.
    Open,
    /// A lid: a flat line two pixels wide.
    Shut,
    /// Two pixels tall: surprise.
    Wide,
    /// Squeezed out of sight, as the body squashes down.
    Hidden,
}

/// Where the open eyes look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gaze {
    Ahead,
    Left,
    Right,
    Up,
}

/// The mouth the braille face draws; the quadrant face has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mouth {
    Neutral,
    Smile,
    /// Clenched: the scowl's.
    Frown,
    /// The round 'o' of surprise.
    Oh,
    /// A small wavering mouth, leaning the way the eyes look.
    Shy,
}

/// How the face is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Face {
    /// The quadrant pixels the body is drawn in: the creature's own look.
    Blocks,
    /// Braille dots over the face's three cells, two by four to a cell,
    /// fine enough for a mouth and slanted brows. Only an expressive beat
    /// asks for it, and the window decides whether it is granted.
    Dots(Mouth),
}

/// Everything a beat changes about the creature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pose {
    pub(super) left: Eye,
    pub(super) right: Eye,
    pub(super) gaze: Gaze,
    /// A scowl: a pixel above each eye and outward of it.
    pub(super) brows: bool,
    /// The whole body flushes pink.
    pub(super) blush: bool,
    /// The body squashed one pixel down into the air under it.
    pub(super) crouch: bool,
    /// The body moved a pixel sideways, for a shake or a wobble.
    pub(super) shift: i8,
    pub(super) face: Face,
}

impl Pose {
    pub(super) const NEUTRAL: Pose = Pose {
        left: Eye::Open,
        right: Eye::Open,
        gaze: Gaze::Ahead,
        brows: false,
        blush: false,
        crouch: false,
        shift: 0,
        face: Face::Blocks,
    };
    const fn eyes(left: Eye, right: Eye) -> Pose {
        Pose {
            left,
            right,
            ..Pose::NEUTRAL
        }
    }
    const fn looking(gaze: Gaze) -> Pose {
        Pose {
            gaze,
            ..Pose::NEUTRAL
        }
    }
    const SHUT: Pose = Pose::eyes(Eye::Shut, Eye::Shut);
    const WIDE: Pose = Pose::eyes(Eye::Wide, Eye::Wide);
    const ASIDE: Pose = Pose::looking(Gaze::Left);
    const OTHER_SIDE: Pose = Pose::looking(Gaze::Right);
    const UP: Pose = Pose::looking(Gaze::Up);
    const WINK: Pose = Pose::eyes(Eye::Open, Eye::Shut);
    const CROUCH: Pose = Pose {
        crouch: true,
        ..Pose::eyes(Eye::Hidden, Eye::Hidden)
    };
    const FROWN: Pose = Pose {
        brows: true,
        ..Pose::NEUTRAL
    };
    const fn wobble(shift: i8) -> Pose {
        Pose {
            shift,
            ..Pose::NEUTRAL
        }
    }
    const BASHFUL: Pose = Pose {
        blush: true,
        ..Pose::ASIDE
    };
    const PEEK: Pose = Pose {
        blush: true,
        ..Pose::NEUTRAL
    };
    const BEAMING: Pose = Pose {
        blush: true,
        ..Pose::SHUT
    };

    /// The same pose, asking for the braille face with `mouth` when the
    /// window grants it.
    const fn dots(self, mouth: Mouth) -> Pose {
        Pose {
            face: Face::Dots(mouth),
            ..self
        }
    }

    /// The pose in the quadrant face, whatever it asked for.
    fn in_blocks(self) -> Pose {
        Pose {
            face: Face::Blocks,
            ..self
        }
    }

    fn is_expressive(self) -> bool {
        matches!(self.face, Face::Dots(_))
    }

    /// The same pose seen in a mirror, so a story can happen to either
    /// side.
    fn mirrored(self) -> Pose {
        Pose {
            left: self.right,
            right: self.left,
            gaze: match self.gaze {
                Gaze::Left => Gaze::Right,
                Gaze::Right => Gaze::Left,
                gaze => gaze,
            },
            shift: -self.shift,
            ..self
        }
    }
}

/// One beat: a pose held for between `shortest` and `longest` ticks.
#[derive(Clone, Copy)]
pub(super) struct Beat {
    pub(super) pose: Pose,
    pub(super) shortest: u8,
    pub(super) longest: u8,
}

const fn beat(pose: Pose, shortest: u8, longest: u8) -> Beat {
    Beat {
        pose,
        shortest,
        longest,
    }
}

/// A named gag: a few beats, after which the creature is neutral again.
pub(super) struct Story {
    /// Who it is, so the deck can tell a story listed twice is the same.
    pub(super) name: &'static str,
    pub(super) beats: &'static [Beat],
}

impl Story {
    fn is_expressive(&self) -> bool {
        self.beats.iter().any(|beat| beat.pose.is_expressive())
    }

    /// Each beat's length, drawn from `roll`.
    fn lengths(&self, roll: u64) -> Vec<usize> {
        self.beats
            .iter()
            .enumerate()
            .map(|(index, beat)| {
                let spread = u64::from(beat.longest - beat.shortest) + 1;
                usize::from(beat.shortest) + (mix(roll, 5 + index as u64) % spread) as usize
            })
            .collect()
    }
}

/// The pose `beats` holds `into` ticks in, at `lengths`.
fn beat_at(beats: &[Beat], lengths: &[usize], mut into: usize) -> Option<Pose> {
    for (beat, ticks) in beats.iter().zip(lengths) {
        if into < *ticks {
            return Some(beat.pose);
        }
        into -= ticks;
    }
    None
}

/// The eyes dart aside for a beat, the face giving nothing away, then
/// back as if nothing happened.
const SNEAKY_GLANCE: Story = Story {
    name: "sneaky glance",
    beats: &[beat(Pose::ASIDE, 1, 2)],
};
const LOOK_AROUND: Story = Story {
    name: "look around",
    beats: &[
        beat(Pose::ASIDE, 3, 5),
        beat(Pose::NEUTRAL, 2, 3),
        beat(Pose::OTHER_SIDE, 3, 5),
    ],
};
const THINKING: Story = Story {
    name: "thinking",
    beats: &[beat(Pose::UP, 6, 12), beat(Pose::SHUT, 1, 1)],
};
/// Looks away, looks back, and a beat later it registers: 'oh!'.
const DOUBLE_TAKE: Story = Story {
    name: "double take",
    beats: &[
        beat(Pose::ASIDE, 3, 5),
        beat(Pose::NEUTRAL, 2, 3),
        beat(Pose::WIDE.dots(Mouth::Oh), 3, 5),
    ],
};
const BLINK: Story = Story {
    name: "blink",
    beats: &[beat(Pose::SHUT, 1, 1)],
};
/// A slow blink with one eye lagging behind the other.
const LAGGING_BLINK: Story = Story {
    name: "lagging blink",
    beats: &[beat(Pose::SHUT, 2, 3), beat(Pose::WINK, 2, 3)],
};
/// Eyes locked ahead for a suspiciously long time, mouth flat, then a
/// very quick blink.
const AWKWARD_STARE: Story = Story {
    name: "awkward stare",
    beats: &[
        beat(Pose::WIDE.dots(Mouth::Neutral), 8, 14),
        beat(Pose::SHUT, 1, 1),
    ],
};
/// Brows slam on, it trembles with rage, then it deflates, embarrassed
/// it got angry: blushing, it looks away, peeks back, and looks away
/// again. The trembling beats drop the scowl: a slanted brow moved a
/// pixel sideways would cut a cell on most shapes.
const TANTRUM: Story = Story {
    name: "tantrum",
    beats: &[
        beat(Pose::FROWN.dots(Mouth::Frown), 2, 3),
        beat(Pose::wobble(-1), 1, 1),
        beat(Pose::wobble(1), 1, 1),
        beat(Pose::wobble(-1), 1, 1),
        beat(Pose::FROWN.dots(Mouth::Frown), 2, 4),
        beat(Pose::BASHFUL.dots(Mouth::Shy), 4, 7),
        beat(Pose::PEEK.dots(Mouth::Shy), 1, 2),
        beat(Pose::BASHFUL.dots(Mouth::Shy), 2, 4),
    ],
};
/// A wink at the operator with a sly smile, then it pretends it never
/// happened.
const WINK: Story = Story {
    name: "wink",
    beats: &[
        beat(Pose::WINK.dots(Mouth::Smile), 3, 5),
        beat(Pose::OTHER_SIDE, 3, 4),
    ],
};
/// Squashes down with the effort, and pops back up wide-eyed.
const EFFORT: Story = Story {
    name: "effort",
    beats: &[beat(Pose::CROUCH, 2, 3), beat(Pose::WIDE, 2, 3)],
};
/// Down, up with the eyes wide, a late landing and a wobble, then
/// beaming.
const HAPPY_HOP: Story = Story {
    name: "happy hop",
    beats: &[
        beat(Pose::CROUCH, 1, 2),
        beat(Pose::WIDE, 2, 3),
        beat(Pose::CROUCH, 1, 1),
        beat(Pose::wobble(1), 1, 1),
        beat(Pose::wobble(-1), 1, 1),
        beat(Pose::BEAMING.dots(Mouth::Smile), 3, 5),
    ],
};
const SURPRISE: Story = Story {
    name: "surprise",
    beats: &[beat(Pose::WIDE.dots(Mouth::Oh), 4, 8)],
};
/// Eyes opening and closing, calling for attention.
const FLUTTER: Story = Story {
    name: "flutter",
    beats: &[
        beat(Pose::SHUT, 1, 1),
        beat(Pose::NEUTRAL, 1, 1),
        beat(Pose::SHUT, 1, 1),
        beat(Pose::NEUTRAL, 1, 1),
        beat(Pose::SHUT, 1, 2),
    ],
};
const BEAM: Story = Story {
    name: "beam",
    beats: &[beat(Pose::BEAMING.dots(Mouth::Smile), 4, 8)],
};

/// How one mood spends its time.
pub(super) struct Rhythm {
    /// Ticks per window; a window holds at most one story.
    pub(super) window: usize,
    /// Ticks of neutral every window keeps, at the least, around its story.
    pub(super) quiet: usize,
    /// One window in `idle_one_in` holds no story at all.
    idle_one_in: u64,
    /// The deck: each round of windows deals every story once, so a story
    /// listed twice comes twice as often. No two neighbours share a name,
    /// which is the order dealt when no shuffle keeps them apart.
    pub(super) stories: &'static [&'static Story],
}

/// Focused and busy: a glance, a look round, a think, and now and then
/// a struggle.
pub(super) const WORKING: Rhythm = Rhythm {
    window: 40,
    quiet: 12,
    idle_one_in: 5,
    stories: &[
        &SNEAKY_GLANCE,
        &LOOK_AROUND,
        &BLINK,
        &THINKING,
        &DOUBLE_TAKE,
        &LOOK_AROUND,
        &LAGGING_BLINK,
        &BLINK,
        &AWKWARD_STARE,
        &TANTRUM,
        &WINK,
        &EFFORT,
    ],
};

/// Finished while nobody looked: bouncing and calling for attention.
pub(super) const GLAD: Rhythm = Rhythm {
    window: 22,
    quiet: 5,
    idle_one_in: 0,
    stories: &[&HAPPY_HOP, &SURPRISE, &HAPPY_HOP, &FLUTTER, &BEAM],
};

/// One expressive story in `DOTS_ONE_IN` is granted the braille face.
const DOTS_ONE_IN: u64 = 3;

/// Shuffles a round may try before it falls back on the declared order,
/// looking for one where no story follows itself.
const SHUFFLES: u64 = 8;

/// The ways a creature greets the operator the moment it becomes the
/// selected one. Each selection draws one, its beat lengths and its side
/// anew, and every one ends with a neutral tick so it rests open-eyed.
const GREETINGS: [Story; 10] = [
    Story {
        name: "perk up and blink",
        beats: &[
            beat(Pose::WIDE, 2, 3),
            beat(Pose::NEUTRAL, 1, 2),
            beat(Pose::SHUT, 1, 1),
        ],
    },
    Story {
        name: "oh!",
        beats: &[
            beat(Pose::WIDE.dots(Mouth::Oh), 3, 5),
            beat(Pose::NEUTRAL, 1, 2),
        ],
    },
    Story {
        name: "shy peek",
        beats: &[
            beat(Pose::BASHFUL.dots(Mouth::Shy), 2, 3),
            beat(Pose::PEEK.dots(Mouth::Shy), 1, 2),
            beat(Pose::BASHFUL.dots(Mouth::Shy), 1, 2),
        ],
    },
    Story {
        name: "wink",
        beats: &[
            beat(Pose::WIDE, 1, 1),
            beat(Pose::WINK.dots(Mouth::Smile), 2, 4),
        ],
    },
    Story {
        name: "curious look",
        beats: &[
            beat(Pose::ASIDE, 2, 4),
            beat(Pose::NEUTRAL, 1, 1),
            beat(Pose::UP, 1, 2),
        ],
    },
    Story {
        name: "happy squint",
        beats: &[
            beat(Pose::WIDE, 1, 2),
            beat(Pose::BEAMING.dots(Mouth::Smile), 2, 4),
        ],
    },
    Story {
        name: "crouch and pop",
        beats: &[
            beat(Pose::CROUCH, 1, 2),
            beat(Pose::WIDE, 2, 3),
            beat(Pose::NEUTRAL, 1, 1),
        ],
    },
    Story {
        name: "double blink",
        beats: &[
            beat(Pose::SHUT, 1, 1),
            beat(Pose::NEUTRAL, 1, 1),
            beat(Pose::SHUT, 1, 1),
        ],
    },
    Story {
        name: "grin",
        beats: &[
            beat(Pose::UP, 1, 2),
            beat(Pose::NEUTRAL.dots(Mouth::Smile), 3, 5),
        ],
    },
    Story {
        name: "glance over",
        beats: &[
            beat(Pose::OTHER_SIDE, 1, 2),
            beat(Pose::NEUTRAL, 1, 2),
            beat(Pose::WIDE, 1, 2),
            beat(Pose::SHUT, 1, 1),
        ],
    },
];

/// Ticks the longest greeting can last, its closing neutral tick
/// included: no greeting turns the clock longer.
pub(crate) const GREETING_TICKS: usize = 8;

/// One greeting under way: how many ticks ago the creature became the
/// selected agent, and which selection that was, since each one greets
/// differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Greeted {
    pub(crate) age: usize,
    pub(crate) serial: u64,
}

/// The greeting the creature `seed` names gives on selection `serial`:
/// the story, its beat lengths, its side, and whether its expressive
/// beats get the braille face.
struct Greeting {
    story: &'static Story,
    lengths: Vec<usize>,
    mirrored: bool,
    dots: bool,
}

impl Greeting {
    fn of(seed: u64, serial: u64) -> Self {
        let roll = mix(mix(seed, 0x6772_6565), serial);
        let story = &GREETINGS[(mix(roll, 1) % GREETINGS.len() as u64) as usize];
        Self {
            story,
            lengths: story.lengths(roll),
            mirrored: mix(roll, 2) % 2 == 1,
            dots: mix(roll, 3).is_multiple_of(2),
        }
    }

    /// Its beats and the neutral tick it closes on.
    fn ticks(&self) -> usize {
        let ticks = self.lengths.iter().sum::<usize>() + 1;
        debug_assert!(ticks <= GREETING_TICKS, "{} overruns", self.story.name);
        ticks
    }

    fn pose_at(&self, age: usize) -> Pose {
        let pose = beat_at(self.story.beats, &self.lengths, age).unwrap_or(Pose::NEUTRAL);
        shown(pose, self.dots, self.mirrored)
    }
}

/// Ticks the greeting the creature `seed` names gives on selection
/// `serial` lasts: the clock turns for it this long and no more.
pub(crate) fn greeting_ticks(seed: u64, serial: u64) -> usize {
    Greeting::of(seed, serial).ticks()
}

/// The pose of the creature `seed` names at `tick`, and greeting if it
/// became the selected agent a moment ago.
pub(super) fn pose_at(seed: u64, mood: Mood, tick: usize, greeted: Option<Greeted>) -> Pose {
    match mood {
        Mood::Working => played(&WORKING, seed, tick),
        Mood::Glad => played(&GLAD, seed, tick),
        Mood::Resting => greeted.map_or(Pose::NEUTRAL, |greeted| {
            Greeting::of(seed, greeted.serial).pose_at(greeted.age)
        }),
        Mood::Asleep => Pose::SHUT,
    }
}

/// `pose` as it is drawn: in braille only when `dots` grants it, and
/// seen in a mirror when `mirrored`.
fn shown(pose: Pose, dots: bool, mirrored: bool) -> Pose {
    let pose = if dots { pose } else { pose.in_blocks() };
    if mirrored { pose.mirrored() } else { pose }
}

/// Where `rhythm` has the creature `seed` names at `tick`.
fn played(rhythm: &Rhythm, seed: u64, tick: usize) -> Pose {
    let shifted = tick as u64 + mix(seed, 2) % rhythm.window as u64;
    let slot = shifted / rhythm.window as u64;
    let at = (shifted % rhythm.window as u64) as usize;
    let Some(story) = story_in(rhythm, seed, slot) else {
        return Pose::NEUTRAL;
    };
    let roll = roll(seed, slot);
    let lengths = story.lengths(roll);
    let length: usize = lengths.iter().sum();
    let room = rhythm.window.saturating_sub(length + rhythm.quiet);
    let start = rhythm.quiet / 2 + (mix(roll, 64) % (room as u64 + 1)) as usize;
    at.checked_sub(start)
        .and_then(|into| beat_at(story.beats, &lengths, into))
        .map_or(Pose::NEUTRAL, |pose| {
            shown(pose, dots_in(rhythm, seed, slot), mirrored_in(seed, slot))
        })
}

/// The chance a window draws everything else from.
fn roll(seed: u64, slot: u64) -> u64 {
    mix(seed, slot.wrapping_add(3))
}

/// Whether the window `slot` holds no story. Never two quiet windows
/// running, or a creature could seem to have stopped.
fn is_quiet(rhythm: &Rhythm, seed: u64, slot: u64) -> bool {
    let quiet =
        |slot: u64| rhythm.idle_one_in > 0 && roll(seed, slot).is_multiple_of(rhythm.idle_one_in);
    quiet(slot) && !quiet(slot.wrapping_sub(1))
}

/// The story the window `slot` holds, if it holds one.
fn story_in(rhythm: &Rhythm, seed: u64, slot: u64) -> Option<&'static Story> {
    (!is_quiet(rhythm, seed, slot)).then(|| dealt(rhythm, seed, slot))
}

/// The story dealt to the window `slot`. Every round of windows deals the
/// whole deck in an order of its own; where a round would open with the
/// story the last one closed on, that story is moved inside the round,
/// which leaves the round's own last story where it was.
fn dealt(rhythm: &Rhythm, seed: u64, slot: u64) -> &'static Story {
    let size = rhythm.stories.len() as u64;
    let round = slot / size;
    let mut deck = shuffled(rhythm.stories, mix(seed, round ^ 0x0064_6563_6b00));
    let closed = shuffled(
        rhythm.stories,
        mix(seed, round.wrapping_sub(1) ^ 0x0064_6563_6b00),
    )
    .last()
    .map(|story| story.name);
    if closed == Some(deck[0].name) {
        let opening = deck.remove(0);
        let inside = (1..deck.len())
            .find(|at| deck[at - 1].name != opening.name && deck[*at].name != opening.name);
        deck.insert(inside.unwrap_or(0), opening);
    }
    deck[(slot % size) as usize]
}

/// `stories` in an order `key` draws where no story follows itself, or in
/// their declared order when no shuffle finds one.
fn shuffled(stories: &[&'static Story], key: u64) -> Vec<&'static Story> {
    let apart = |deck: &[&Story]| deck.windows(2).all(|pair| pair[0].name != pair[1].name);
    (0..SHUFFLES)
        .map(|attempt| {
            let mut deck = stories.to_vec();
            for at in (1..deck.len()).rev() {
                let other = (mix(key, attempt * 64 + at as u64) % (at as u64 + 1)) as usize;
                deck.swap(at, other);
            }
            deck
        })
        .find(|deck| apart(deck))
        .unwrap_or_else(|| stories.to_vec())
}

/// Whether the window `slot` would show its story's expressive beats in
/// braille, before its neighbours have their say.
fn may_dot(rhythm: &Rhythm, seed: u64, slot: u64) -> bool {
    story_in(rhythm, seed, slot).is_some_and(Story::is_expressive)
        && mix(roll(seed, slot), 66).is_multiple_of(DOTS_ONE_IN)
}

/// Whether the window `slot` shows its expressive beats in braille: when
/// its roll grants it and the story before it, past a quiet window if
/// there is one, was not granted it too.
fn dots_in(rhythm: &Rhythm, seed: u64, slot: u64) -> bool {
    let previous = slot.wrapping_sub(1);
    may_dot(rhythm, seed, slot)
        && !may_dot(rhythm, seed, previous)
        && !(is_quiet(rhythm, seed, previous) && may_dot(rhythm, seed, previous.wrapping_sub(1)))
}

/// Whether the window `slot` plays its story mirrored. A side the window
/// before also drew is drawn again once, so the same side seldom comes
/// twice running.
fn mirrored_in(seed: u64, slot: u64) -> bool {
    let side = |slot: u64| mix(roll(seed, slot), 65) % 2 == 1;
    if side(slot) == side(slot.wrapping_sub(1)) {
        mix(roll(seed, slot), 67) % 2 == 1
    } else {
        side(slot)
    }
}

/// A splitmix64 step over two words: the one source of chance, so a
/// creature's whole life follows from its seed.
pub(super) fn mix(seed: u64, salt: u64) -> u64 {
    let mut z = seed ^ salt.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Every pose any mood can strike, in both faces and mirrored too: what
/// the drawing's own tests hold to the pixel rules.
#[cfg(test)]
pub(super) fn every_pose() -> Vec<Pose> {
    let mut poses = vec![Pose::NEUTRAL, Pose::SHUT];
    for rhythm in [&WORKING, &GLAD] {
        for story in rhythm.stories {
            poses.extend(story.beats.iter().map(|beat| beat.pose));
        }
    }
    for story in &GREETINGS {
        poses.extend(story.beats.iter().map(|beat| beat.pose));
    }
    let blocks: Vec<Pose> = poses.iter().map(|pose| pose.in_blocks()).collect();
    poses.extend(blocks);
    let mirrored: Vec<Pose> = poses.iter().map(|pose| pose.mirrored()).collect();
    poses.extend(mirrored);
    poses
}

#[cfg(test)]
mod tests {
    use super::*;

    const RHYTHMS: [&Rhythm; 2] = [&WORKING, &GLAD];

    fn longest(story: &Story) -> usize {
        story
            .beats
            .iter()
            .map(|beat| usize::from(beat.longest))
            .sum()
    }

    #[test]
    fn every_story_fits_its_window_with_its_quiet() {
        for rhythm in RHYTHMS {
            for (index, story) in rhythm.stories.iter().enumerate() {
                assert!(
                    longest(story) + rhythm.quiet <= rhythm.window,
                    "story {index} overruns its window"
                );
                assert!(story.beats.iter().all(|beat| beat.shortest >= 1
                    && beat.shortest <= beat.longest
                    && beat.longest <= 14));
            }
        }
    }

    #[test]
    fn a_creature_is_the_same_at_the_same_moment() {
        for tick in 0..500 {
            assert_eq!(
                pose_at(42, Mood::Working, tick, None),
                pose_at(42, Mood::Working, tick, None)
            );
        }
    }

    #[test]
    fn two_creatures_do_not_move_in_step() {
        let life = |seed| -> Vec<Pose> {
            (0..2000)
                .map(|tick| pose_at(seed, Mood::Working, tick, None))
                .collect()
        };
        assert_ne!(life(1), life(2));
        assert_ne!(life(3), life(4));
    }

    /// A gag always ends: no stretch away from the neutral face is longer
    /// than the longest story, and every window has its neutral stretch.
    #[test]
    fn a_working_creature_always_comes_back_to_neutral() {
        for (rhythm, mood) in [(&WORKING, Mood::Working), (&GLAD, Mood::Glad)] {
            let bound = rhythm
                .stories
                .iter()
                .map(|story| longest(story))
                .max()
                .unwrap();
            for seed in 0..60 {
                let mut away = 0;
                for tick in 0..3000 {
                    if pose_at(seed, mood, tick, None) == Pose::NEUTRAL {
                        away = 0;
                    } else {
                        away += 1;
                        assert!(away <= bound, "seed {seed} stuck at {tick}");
                    }
                }
            }
        }
    }

    /// The comedy is in the rarity: a working creature spends most of its
    /// time on its neutral face, and still does something every few
    /// seconds.
    #[test]
    fn gags_are_rare_but_come() {
        for seed in 0..40 {
            let poses: Vec<Pose> = (0..4000)
                .map(|tick| pose_at(seed, Mood::Working, tick, None))
                .collect();
            let neutral = poses.iter().filter(|pose| **pose == Pose::NEUTRAL).count();
            assert!(neutral * 100 / poses.len() >= 60, "seed {seed} is restless");
            let longest_neutral = poses
                .split(|pose| *pose != Pose::NEUTRAL)
                .map(<[Pose]>::len)
                .max()
                .unwrap();
            assert!(
                longest_neutral <= WORKING.window * 4,
                "seed {seed} fell asleep"
            );
        }
    }

    /// The deck keeps a story from following itself, across the seam
    /// between two rounds too, and still deals every story.
    #[test]
    fn the_same_story_never_runs_in_consecutive_windows() {
        for rhythm in RHYTHMS {
            for seed in 0..80 {
                let mut seen = std::collections::BTreeSet::new();
                for slot in 1..600 {
                    let story = dealt(rhythm, seed, slot);
                    seen.insert(story.name);
                    assert_ne!(
                        story.name,
                        dealt(rhythm, seed, slot - 1).name,
                        "seed {seed} slot {slot}"
                    );
                }
                assert_eq!(
                    seen.len(),
                    rhythm
                        .stories
                        .iter()
                        .map(|story| story.name)
                        .collect::<std::collections::BTreeSet<_>>()
                        .len()
                );
            }
            assert!(
                rhythm
                    .stories
                    .windows(2)
                    .all(|pair| pair[0].name != pair[1].name),
                "the declared order is the fallback and must keep stories apart"
            );
        }
    }

    /// The side a story plays to changes more often than not.
    #[test]
    fn the_same_side_seldom_comes_twice_running() {
        let mut same = 0;
        let mut total = 0;
        for seed in 0..40 {
            for slot in 1..400 {
                total += 1;
                same += usize::from(mirrored_in(seed, slot) == mirrored_in(seed, slot - 1));
            }
        }
        assert!(same * 100 / total <= 40, "{same} of {total}");
    }

    fn is_dotted(pose: Pose) -> bool {
        matches!(pose.face, Face::Dots(_))
    }

    /// The braille face is an occasional surprise: a small share of the
    /// ticks, long stretches without it, and never in two stories running.
    #[test]
    fn the_braille_face_is_rare() {
        for (rhythm, mood, gap) in [(&WORKING, Mood::Working, 300), (&GLAD, Mood::Glad, 60)] {
            for seed in 0..60 {
                let poses: Vec<Pose> = (0..6000)
                    .map(|tick| pose_at(seed, mood, tick, None))
                    .collect();
                let dotted = poses.iter().filter(|pose| is_dotted(**pose)).count();
                assert!(dotted * 100 / poses.len() < 12, "seed {seed}: {dotted}");
                let longest_plain = poses
                    .split(|pose| is_dotted(*pose))
                    .map(<[Pose]>::len)
                    .max()
                    .unwrap();
                assert!(longest_plain > gap, "seed {seed} {mood:?}");
                let mut shown_before = false;
                for slot in 0..300 {
                    let Some(_) = story_in(rhythm, seed, slot) else {
                        continue;
                    };
                    let shown = dots_in(rhythm, seed, slot);
                    assert!(!(shown && shown_before), "seed {seed} slot {slot}");
                    shown_before = shown;
                }
            }
        }
    }

    /// ...and it does come: every creature shows it now and then.
    #[test]
    fn the_braille_face_does_come() {
        for seed in 0..40 {
            assert!(
                (0..20_000).any(|tick| is_dotted(pose_at(seed, Mood::Working, tick, None))),
                "seed {seed}"
            );
        }
    }

    #[test]
    fn resting_and_asleep_never_move_on_the_clock() {
        for seed in 0..20 {
            for tick in 0..500 {
                assert_eq!(pose_at(seed, Mood::Resting, tick, None), Pose::NEUTRAL);
                assert_eq!(pose_at(seed, Mood::Asleep, tick, None), Pose::SHUT);
            }
        }
    }

    fn greeting(seed: u64, serial: u64) -> Vec<Pose> {
        (0..greeting_ticks(seed, serial))
            .map(|age| pose_at(seed, Mood::Resting, age, Some(Greeted { age, serial })))
            .collect()
    }

    /// Every greeting is bounded, and its last tick and every one after
    /// it is the open-eyed neutral face: no greeting can leave a shut eye.
    #[test]
    fn every_greeting_is_bounded_and_ends_open_eyed() {
        for seed in 0..30 {
            for serial in 0..60 {
                let ticks = greeting_ticks(seed, serial);
                assert!(ticks <= GREETING_TICKS, "seed {seed} serial {serial}");
                assert_ne!(greeting(seed, serial)[0], Pose::NEUTRAL);
                for age in ticks - 1..ticks + 40 {
                    let greeted = Some(Greeted { age, serial });
                    assert_eq!(pose_at(seed, Mood::Resting, age, greeted), Pose::NEUTRAL);
                }
            }
        }
        assert!(
            GREETINGS
                .iter()
                .all(|story| longest(story) < GREETING_TICKS)
        );
        assert_eq!(
            GREETINGS.iter().map(longest).max(),
            Some(GREETING_TICKS - 1),
            "the bound is the longest greeting's, no looser"
        );
    }

    #[test]
    fn each_selection_greets_differently() {
        for seed in 0..20 {
            let greetings: std::collections::BTreeSet<String> = (0..12)
                .map(|serial| format!("{:?}", greeting(seed, serial)))
                .collect();
            assert!(greetings.len() >= 4, "seed {seed}: {}", greetings.len());
            assert_eq!(greeting(seed, 5), greeting(seed, 5));
        }
        let names: std::collections::BTreeSet<_> = (0..200)
            .map(|serial| Greeting::of(3, serial).story.name)
            .collect();
        assert_eq!(names.len(), GREETINGS.len());
    }
}
