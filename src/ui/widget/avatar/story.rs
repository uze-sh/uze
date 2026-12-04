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
    pub(super) beats: &'static [Beat],
}

/// The eyes dart aside for a beat, the face giving nothing away, then
/// back as if nothing happened.
const SNEAKY_GLANCE: Story = Story {
    beats: &[beat(Pose::ASIDE, 1, 2)],
};
const LOOK_AROUND: Story = Story {
    beats: &[
        beat(Pose::ASIDE, 3, 5),
        beat(Pose::NEUTRAL, 2, 3),
        beat(Pose::OTHER_SIDE, 3, 5),
    ],
};
const THINKING: Story = Story {
    beats: &[beat(Pose::UP, 6, 12), beat(Pose::SHUT, 1, 1)],
};
/// Looks away, looks back, and a beat later it registers.
const DOUBLE_TAKE: Story = Story {
    beats: &[
        beat(Pose::ASIDE, 3, 5),
        beat(Pose::NEUTRAL, 2, 3),
        beat(Pose::WIDE, 3, 5),
    ],
};
const BLINK: Story = Story {
    beats: &[beat(Pose::SHUT, 1, 1)],
};
/// A slow blink with one eye lagging behind the other.
const LAGGING_BLINK: Story = Story {
    beats: &[beat(Pose::SHUT, 2, 3), beat(Pose::WINK, 2, 3)],
};
/// Eyes locked ahead for a suspiciously long time, then a very quick
/// blink.
const AWKWARD_STARE: Story = Story {
    beats: &[beat(Pose::WIDE, 8, 14), beat(Pose::SHUT, 1, 1)],
};
/// Brows slam on, it trembles with rage, then it deflates, embarrassed
/// it got angry: blushing, it looks away, peeks back, and looks away
/// again. The trembling beats drop the scowl: a slanted brow moved a
/// pixel sideways would cut a cell on most shapes.
const TANTRUM: Story = Story {
    beats: &[
        beat(Pose::FROWN, 2, 3),
        beat(Pose::wobble(-1), 1, 1),
        beat(Pose::wobble(1), 1, 1),
        beat(Pose::wobble(-1), 1, 1),
        beat(Pose::FROWN, 2, 4),
        beat(Pose::BASHFUL, 4, 7),
        beat(Pose::PEEK, 1, 2),
        beat(Pose::BASHFUL, 2, 4),
    ],
};
/// A wink at the operator, then it pretends it never happened.
const WINK: Story = Story {
    beats: &[beat(Pose::WINK, 3, 5), beat(Pose::OTHER_SIDE, 3, 4)],
};
/// Squashes down with the effort, and pops back up wide-eyed.
const EFFORT: Story = Story {
    beats: &[beat(Pose::CROUCH, 2, 3), beat(Pose::WIDE, 2, 3)],
};
/// Down, up with the eyes wide, a late landing and a wobble, then
/// beaming.
const HAPPY_HOP: Story = Story {
    beats: &[
        beat(Pose::CROUCH, 1, 2),
        beat(Pose::WIDE, 2, 3),
        beat(Pose::CROUCH, 1, 1),
        beat(Pose::wobble(1), 1, 1),
        beat(Pose::wobble(-1), 1, 1),
        beat(Pose::BEAMING, 3, 5),
    ],
};
const SURPRISE: Story = Story {
    beats: &[beat(Pose::WIDE, 4, 8)],
};
/// Eyes opening and closing, calling for attention.
const FLUTTER: Story = Story {
    beats: &[
        beat(Pose::SHUT, 1, 1),
        beat(Pose::NEUTRAL, 1, 1),
        beat(Pose::SHUT, 1, 1),
        beat(Pose::NEUTRAL, 1, 1),
        beat(Pose::SHUT, 1, 2),
    ],
};
const BEAM: Story = Story {
    beats: &[beat(Pose::BEAMING, 4, 8)],
};

/// How one mood spends its time.
pub(super) struct Rhythm {
    /// Ticks per window; a window holds at most one story.
    pub(super) window: usize,
    /// Ticks of neutral every window keeps, at the least, around its story.
    pub(super) quiet: usize,
    /// One window in `idle_one_in` holds no story at all.
    idle_one_in: u64,
    /// Drawn from evenly: a story listed twice comes twice as often.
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
        &LOOK_AROUND,
        &THINKING,
        &DOUBLE_TAKE,
        &BLINK,
        &BLINK,
        &LAGGING_BLINK,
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
    stories: &[&HAPPY_HOP, &HAPPY_HOP, &SURPRISE, &FLUTTER, &BEAM],
};

/// The beats a creature plays the moment it becomes the selected one:
/// it perks up, then blinks or beams, and rests open-eyed.
const GREETINGS: [&[Pose]; 2] = [
    &[
        Pose::WIDE,
        Pose::WIDE,
        Pose::WIDE,
        Pose::NEUTRAL,
        Pose::SHUT,
        Pose::NEUTRAL,
    ],
    &[
        Pose::WIDE,
        Pose::WIDE,
        Pose::BEAMING,
        Pose::BEAMING,
        Pose::BEAMING,
        Pose::NEUTRAL,
    ],
];

/// Ticks a greeting lasts; the clock turns for it this long and no more.
pub(crate) const GREETING_TICKS: usize = 6;

/// The pose of the creature `seed` names at `tick`. `greeted` is how many
/// ticks ago it became the selected agent, if it did.
pub(super) fn pose_at(seed: u64, mood: Mood, tick: usize, greeted: Option<usize>) -> Pose {
    match mood {
        Mood::Working => played(&WORKING, seed, tick),
        Mood::Glad => played(&GLAD, seed, tick),
        Mood::Resting => greeted
            .and_then(|age| GREETINGS[(mix(seed, 1) % 2) as usize].get(age))
            .copied()
            .unwrap_or(Pose::NEUTRAL),
        Mood::Asleep => Pose::SHUT,
    }
}

/// Where `rhythm` has the creature `seed` names at `tick`.
fn played(rhythm: &Rhythm, seed: u64, tick: usize) -> Pose {
    let shifted = tick as u64 + mix(seed, 2) % rhythm.window as u64;
    let slot = shifted / rhythm.window as u64;
    let at = (shifted % rhythm.window as u64) as usize;
    let roll = mix(seed, slot.wrapping_add(3));
    // Never two quiet windows running, or a creature could seem to have
    // stopped.
    let quiet = |roll: u64| rhythm.idle_one_in > 0 && roll.is_multiple_of(rhythm.idle_one_in);
    if quiet(roll) && !quiet(mix(seed, slot.wrapping_add(2))) {
        return Pose::NEUTRAL;
    }
    let story = rhythm.stories[(mix(roll, 4) % rhythm.stories.len() as u64) as usize];
    let lengths: Vec<usize> = story
        .beats
        .iter()
        .enumerate()
        .map(|(index, beat)| {
            let spread = u64::from(beat.longest - beat.shortest) + 1;
            usize::from(beat.shortest) + (mix(roll, 5 + index as u64) % spread) as usize
        })
        .collect();
    let length: usize = lengths.iter().sum();
    let room = rhythm.window.saturating_sub(length + rhythm.quiet);
    let start = rhythm.quiet / 2 + (mix(roll, 64) % (room as u64 + 1)) as usize;
    let Some(mut into) = at.checked_sub(start) else {
        return Pose::NEUTRAL;
    };
    let mirrored = mix(roll, 65) % 2 == 1;
    for (beat, ticks) in story.beats.iter().zip(lengths) {
        if into < ticks {
            return if mirrored {
                beat.pose.mirrored()
            } else {
                beat.pose
            };
        }
        into -= ticks;
    }
    Pose::NEUTRAL
}

/// A splitmix64 step over two words: the one source of chance, so a
/// creature's whole life follows from its seed.
pub(super) fn mix(seed: u64, salt: u64) -> u64 {
    let mut z = seed ^ salt.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Every pose any mood can strike, mirrored too: what the drawing's own
/// tests hold to the pixel rules.
#[cfg(test)]
pub(super) fn every_pose() -> Vec<Pose> {
    let mut poses = vec![Pose::NEUTRAL, Pose::SHUT];
    for rhythm in [&WORKING, &GLAD] {
        for story in rhythm.stories {
            poses.extend(story.beats.iter().map(|beat| beat.pose));
        }
    }
    poses.extend(GREETINGS.iter().flat_map(|beats| beats.iter().copied()));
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

    #[test]
    fn resting_and_asleep_never_move_on_the_clock() {
        for seed in 0..20 {
            for tick in 0..500 {
                assert_eq!(pose_at(seed, Mood::Resting, tick, None), Pose::NEUTRAL);
                assert_eq!(pose_at(seed, Mood::Asleep, tick, None), Pose::SHUT);
            }
        }
    }

    #[test]
    fn a_greeting_perks_up_and_ends_open_eyed() {
        for seed in 0..20 {
            assert_eq!(pose_at(seed, Mood::Resting, 0, Some(0)), Pose::WIDE);
            for age in GREETING_TICKS - 1..GREETING_TICKS + 50 {
                assert_eq!(
                    pose_at(seed, Mood::Resting, age, Some(age)),
                    Pose::NEUTRAL,
                    "seed {seed} age {age}"
                );
            }
        }
        assert!(GREETINGS.iter().all(|beats| beats.len() == GREETING_TICKS));
    }
}
