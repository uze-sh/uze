//! Where a press becomes a [`Gesture`], which is what opens a page: read
//! from the event the terminal sent and made nowhere else.

use crossterm::event::{Event, KeyEventKind, MouseButton, MouseEventKind};
use uze_extensions::contract::Gesture;

/// The gesture `event` is: the left button going down, or a key going down.
/// Nothing else a terminal reports is one, a key's repeat included.
pub(crate) fn of(event: &Event) -> Option<Gesture> {
    let pressed = match event {
        Event::Mouse(mouse) => mouse.kind == MouseEventKind::Down(MouseButton::Left),
        Event::Key(key) => key.kind == KeyEventKind::Press,
        Event::Paste(_) | Event::Resize(..) | Event::FocusGained | Event::FocusLost => false,
    };
    pressed.then(Gesture::of_a_press)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::keys;
    use crossterm::event::{KeyEvent, KeyModifiers, MouseEvent};

    #[test]
    fn only_a_press_makes_a_gesture() {
        let mouse = |kind| {
            Event::Mouse(MouseEvent {
                kind,
                column: 1,
                row: 1,
                modifiers: KeyModifiers::NONE,
            })
        };
        let key = |kind| {
            let mut key: KeyEvent = keys::key_event(uze_keys::Chord::parse("enter").unwrap());
            key.kind = kind;
            Event::Key(key)
        };
        for pressed in [
            mouse(MouseEventKind::Down(MouseButton::Left)),
            key(KeyEventKind::Press),
        ] {
            assert!(of(&pressed).is_some(), "{pressed:?}");
        }
        for other in [
            mouse(MouseEventKind::Down(MouseButton::Right)),
            mouse(MouseEventKind::Down(MouseButton::Middle)),
            mouse(MouseEventKind::Up(MouseButton::Left)),
            mouse(MouseEventKind::Drag(MouseButton::Left)),
            mouse(MouseEventKind::Moved),
            mouse(MouseEventKind::ScrollDown),
            mouse(MouseEventKind::ScrollUp),
            mouse(MouseEventKind::ScrollLeft),
            mouse(MouseEventKind::ScrollRight),
            key(KeyEventKind::Repeat),
            key(KeyEventKind::Release),
            Event::Paste("https://gitlab.com".to_owned()),
            Event::Resize(80, 24),
            Event::FocusGained,
            Event::FocusLost,
        ] {
            assert!(of(&other).is_none(), "{other:?}");
        }
    }
}
