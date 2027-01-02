//! A question that has just come to the front answers nothing until the
//! person can have seen it: what they press then was aimed at what was there
//! before. So does whatever a question leaves in front as it goes, a second
//! one under it above all.
//!
//! What they opened themselves and what is no question answers at once, and
//! the workspace always does: what is typed on into the agent is not lost.

use uze_extensions::declared::RELAYOUT_GUARD;

use super::front::{Front, Layer};
use super::*;

/// What is in front, and whether it is too new to answer.
#[derive(Debug, Default)]
pub(super) struct Arrival {
    front: Option<(Layer, Front)>,
    newness: Newness,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Newness {
    #[default]
    Seen,
    /// No frame has shown it.
    Undrawn,
    /// A frame has, and the clock has not been told since.
    Drawn,
    DrawnAt(Instant),
}

impl Arrival {
    /// The clock every engine is told, once a turn.
    pub(super) fn pass(&mut self, now: Instant) {
        self.newness = match self.newness {
            Newness::Drawn => Newness::DrawnAt(now),
            Newness::DrawnAt(at) if now.saturating_duration_since(at) >= RELAYOUT_GUARD => {
                Newness::Seen
            }
            newness => newness,
        };
    }
}

fn asks(front: Front) -> bool {
    matches!(
        front,
        Front::Question(_) | Front::OfferChoice | Front::ViewQuestion(_)
    )
}

impl WorkspaceModel {
    /// Sees whether something else came to the front. Asked before and after
    /// each event and after each frame, so that one question answered and
    /// another of its kind asked are two.
    pub(super) fn notice_arrivals(&mut self) {
        let now = (self.front_layer(), self.front());
        let before = self.arrival.front.replace(now);
        if before == Some(now) {
            return;
        }
        let left_by_a_question =
            now.0 != Layer::Workspace && before.is_some_and(|(_, front)| asks(front));
        self.arrival.newness = match asks(now.1) || left_by_a_question {
            true => Newness::Undrawn,
            false => Newness::Seen,
        };
    }

    /// Notes that the frame just drawn showed what is in front.
    pub(super) fn arrival_drawn(&mut self) {
        self.notice_arrivals();
        if self.arrival.newness == Newness::Undrawn {
            self.arrival.newness = Newness::Drawn;
        }
    }

    /// Whether `event` is a key, a paste or a press too soon for what is in
    /// front.
    pub(super) fn is_too_soon(&self, event: &Event) -> bool {
        let acts = match event {
            Event::Key(_) | Event::Paste(_) => true,
            Event::Mouse(mouse) => matches!(mouse.kind, MouseEventKind::Down(_)),
            _ => false,
        };
        acts && self.arrival.newness != Newness::Seen
    }

    /// Has the person look at what is in front for as long as it takes.
    #[cfg(test)]
    pub(super) fn look_at_the_front(&mut self) {
        self.notice_arrivals();
        self.arrival.newness = Newness::Seen;
        self.pages.look();
    }
}
