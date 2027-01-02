//! The bits: each agent in the sidebar drawn as a small animated
//! creature, between its status dot and its name.
//!
//! # A presentation, not a surface
//!
//! Every other built-in opens something: a surface over the workspace or a
//! section of the sidebar, spoken to through `contract::Extension`. This
//! one opens nothing. It changes how the host draws a row the host already
//! owns, the agent's, so it has no `extension.rs` and no engine in the
//! slot map: what it contributes is its switch and the creature's
//! behaviour, here, as data the host draws from.
//!
//! The split is the one every extension keeps. What a creature *does*, a
//! [`story::Pose`] at a beat of the activity clock, is a pure function of
//! its seed, its [`Mood`] and the tick, and lives here. How a pose *looks*
//! (the shapes, the quadrant and braille cells, the theme's hues) is
//! drawing, and stays with the host's renderer in `src/ui/widget/avatar.rs`.
//!
//! Switched off, the host draws the agent rows as they were before the
//! creatures: the status dot, then the name, and no clock turning for a
//! greeting or a story.

pub mod story;

use crate::registry::BuiltinExtension;

pub use story::{
    Eye, Face, GREETING_TICKS, Gaze, Greeted, Mouth, Pose, every_pose, greeting_ticks, pose_at,
};

pub const CATALOG: BuiltinExtension = BuiltinExtension {
    id: "bits",
    name: "Bits",
    description: "Draws each agent as a small animated creature in the sidebar, beside its name: it works, finishes and greets you when you select it.",
    slots: &[uze_contract::Slot::Section],
    usage: "Nothing to open: each agent in the sidebar wears its creature while this is on; off, its row keeps the status dot alone.",
    declares: crate::registry::no_preferences,
};

/// What the creature is doing, which is what its agent is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    /// The agent the operator is on, with nothing in flight: still, eyes
    /// open, except for the greeting it gives when it is selected.
    Resting,
    /// Working: busy, and now and then up to something (see [`story`]).
    Working,
    /// Finished while nobody looked: hopping and calling for attention
    /// until somebody does.
    Glad,
    /// A quiet agent the operator is not on: eyes shut, the colour held
    /// back.
    Asleep,
}
