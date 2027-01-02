//! Typing into an extension's surface that ended without the person ending
//! it: its field went with the data, its form sends to something else, the
//! frame has no room for its box. What they type next was meant for it, so
//! it is for nothing else: no action's key, no chosen row and no agent hears
//! a letter, a paste or Enter until they show they saw it end, by any
//! gesture that is not text, or stop typing for [`QUIET`].
//!
//! What the person ends themselves (Esc, a press elsewhere, the field
//! scrolled away, another tab) is over as they ended it, and what they type
//! next goes where the keys are.

use crossterm::event::{Event, MouseEventKind};
use uze_keys::{Chord, Key};

use super::front::{Front, TakesText};
use super::*;

/// How long no key has to come for the typing cut short to be over.
const QUIET: Duration = Duration::from_secs(1);

/// What the person types into, and whether that was cut short.
#[derive(Debug, Default)]
pub(super) struct FieldTyping {
    /// The surface with a field the person types into, as it stood after
    /// the last thing they did.
    into: Option<SlotId>,
    /// The tab in front when they asked for another one.
    left: Option<TabId>,
    /// Whether typing was cut short and what is typed is for nothing yet.
    cut: bool,
    /// When the cut, or what was typed for nothing since, was first seen by
    /// the clock the engines are told.
    quiet_since: Option<Instant>,
}

impl FieldTyping {
    /// The clock every engine is told, once a turn.
    pub(super) fn pass(&mut self, now: Instant) {
        if !self.cut {
            return;
        }
        let since = *self.quiet_since.get_or_insert(now);
        self.cut = now.saturating_duration_since(since) < QUIET;
    }
}

/// What a gesture is to typing that was cut short.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Gesture {
    /// Text, or what edits or sends it: meant for the field that went.
    Typed,
    /// Esc, which was to end the typing, and ends this.
    Ended,
    Other,
}

fn gesture_of(event: &Event) -> Option<Gesture> {
    match event {
        Event::Paste(_) => Some(Gesture::Typed),
        Event::Key(key) => crate::ui::keys::chord_of(*key).map(|chord| {
            if chord.key == Key::Esc {
                Gesture::Ended
            } else if is_typed(chord) {
                Gesture::Typed
            } else {
                Gesture::Other
            }
        }),
        Event::Mouse(mouse) => matches!(
            mouse.kind,
            MouseEventKind::Down(_) | MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
        )
        .then_some(Gesture::Other),
        _ => None,
    }
}

fn is_typed(chord: Chord) -> bool {
    match chord.key {
        Key::Enter => true,
        Key::Char(_) | Key::Space | Key::Backspace | Key::Delete => {
            !chord.mods.ctrl && !chord.mods.alt
        }
        _ => false,
    }
}

impl WorkspaceModel {
    /// The surface of an extension what is typed now goes into a field of.
    fn typed_into(&self) -> Option<SlotId> {
        match self.takes_text()? {
            TakesText::Overlay => self.open_overlay,
            TakesText::Drawer => self.open_drawer(),
            TakesText::View => self.open_slot,
            _ => None,
        }
    }

    /// Sees whether the field the person was typing into stopped taking it
    /// since they typed. Asked before each event and after each frame.
    pub(super) fn notice_typing_cut_short(&mut self) {
        let Some(into) = self.field_typing.into else {
            return;
        };
        if self.typed_into() == Some(into) {
            return;
        }
        self.field_typing.into = None;
        let left = self.field_typing.left.take();
        let left = left.is_some() && left != self.selected_tab();
        // What came in front of it takes its own keys.
        let in_front = !matches!(
            self.front(),
            Front::Overlay(_) | Front::View(_) | Front::Overview | Front::Pane
        );
        self.field_typing.cut = !in_front && !left && !self.is_done_with_the_keys(into);
        self.field_typing.quiet_since = None;
    }

    fn is_done_with_the_keys(&self, id: SlotId) -> bool {
        let declared = &self.remembered.declared;
        declared
            .slot(id)
            .and_then(|slot| Some((slot, declared.engine(&slot.owner)?)))
            .is_some_and(|(slot, engine)| engine.done_with_the_keys(&slot.surface.id))
    }

    /// Whether `event` was meant for typing cut short, and so is for
    /// nothing. Any other gesture ends that, and does what it does.
    pub(super) fn is_for_nothing(&mut self, event: &Event) -> bool {
        let Some(gesture) = gesture_of(event).filter(|_| self.field_typing.cut) else {
            return false;
        };
        self.field_typing.quiet_since = None;
        self.field_typing.cut = gesture == Gesture::Typed;
        gesture != Gesture::Other
    }

    /// Notes what the person is typing into once `event` was handled, as the
    /// surfaces themselves have it: whatever the key or the press was, a
    /// field still typed into is still theirs, and one it closed is not.
    pub(super) fn follow_the_typing(&mut self, event: &Event) {
        let into = self.typed_into();
        let opens = matches!(
            event,
            Event::Key(_)
                | Event::Paste(_)
                | Event::Mouse(crossterm::event::MouseEvent {
                    kind: MouseEventKind::Down(_),
                    ..
                })
        );
        let held = self.field_typing.into;
        self.field_typing.into = into.filter(|id| opens || held == Some(*id));
    }

    /// Notes that the person asked for another tab than the one in front,
    /// which comes to the front once the server says so.
    pub(super) fn leaves_the_tab(&mut self) {
        if self.field_typing.into.is_some() {
            self.field_typing.left = self.selected_tab();
        }
    }

    /// Tells the surface with the keys that one other than Enter was
    /// pressed, whoever it is for.
    pub(super) fn tell_another_key(&mut self, event: &Event) {
        let other = matches!(event, Event::Key(key)
            if crate::ui::keys::chord_of(*key).is_some_and(|chord| chord.key != Key::Enter));
        if !other {
            return;
        }
        if let Some(id) = self.surface_with_the_keys()
            && let Some((surface, engine)) = self.remembered.declared.slot_engine_mut(id)
        {
            engine.another_key(&surface);
        }
    }
}
