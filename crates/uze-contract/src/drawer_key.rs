//! Which keys a drawer may answer.
//!
//! A drawer holds the keyboard beside a pane that stays live, so a key that
//! types, edits or moves in the agent's prompt is never one of its actions',
//! nor is one UZE answers over it. One predicate says so, for the check and
//! for the workspace alike.

use crate::manifest::KeySuggestion;

/// Why a drawer never answers a key.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeptKey {
    /// It types or edits in the agent's prompt.
    Typed,
    /// It moves in any surface: its lists, its tabs, its pages.
    Moves,
    /// A terminal sends it as another key.
    Aliased,
    /// UZE's own keyboard binds it over every surface. The operator may
    /// have moved it, which only the keymap in force knows.
    Bound,
}

impl KeptKey {
    /// What completes "the key `…` …".
    pub fn why(self) -> &'static str {
        match self {
            Self::Typed => "is typed to the agent beside a drawer",
            Self::Moves => "moves in the surface itself",
            Self::Aliased => "reaches a terminal as another key",
            Self::Bound => "is one UZE answers itself",
        }
    }
}

/// The chords UZE's keyboard binds over every surface before an extension
/// is asked, as a manifest spells them.
pub const BOUND_KEYS: &[&str] = &[
    "f1", "f2", "f8", "ctrl-o", "ctrl-q", "ctrl-t", "ctrl-w", "alt-a", "alt-e", "alt-g", "alt-i",
    "alt-k", "alt-n", "alt-o", "alt-p", "alt-s", "alt-x", "alt-.", "alt-1", "alt-2", "alt-3",
    "alt-4", "alt-5", "alt-6", "alt-7", "alt-8", "alt-9",
];

/// What a terminal cannot tell from another key, held with ctrl alone.
const ALIASED: &[&str] = &["i", "m", "j", "h", "[", "@"];

impl KeySuggestion {
    /// Why a drawer never answers this key; `None` when it may.
    pub fn kept_from_a_drawer(&self) -> Option<KeptKey> {
        let key = self.key.to_ascii_lowercase();
        let function = key.len() > 1 && key.starts_with('f');
        let held = self.ctrl || self.alt;
        // A Windows console reports AltGr as Ctrl+Alt, so a symbol under
        // both is one a layout types (`uze_keys::Mods::alt_graph_types`).
        let alt_graph = self.ctrl && self.alt && !key.chars().all(|ch| ch.is_ascii_alphanumeric());
        match key.as_str() {
            "esc" | "tab" | "enter" | "up" | "down" | "left" | "right" | "pageup" | "pagedown" => {
                Some(KeptKey::Moves)
            }
            "space" | "backspace" | "delete" | "insert" | "home" | "end" => Some(KeptKey::Typed),
            _ if alt_graph || (!function && !held) => Some(KeptKey::Typed),
            key if self.ctrl && !self.alt && ALIASED.contains(&key) => Some(KeptKey::Aliased),
            _ if self.is_bound() => Some(KeptKey::Bound),
            _ => None,
        }
    }

    fn is_bound(&self) -> bool {
        let shift = self.shift || self.key.contains(|ch: char| ch.is_ascii_uppercase());
        let plain = Self {
            shift,
            key: self.key.to_ascii_lowercase(),
            ..self.clone()
        };
        BOUND_KEYS.contains(&plain.to_string().as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawer_answers_a_function_key_or_a_character_held_with_ctrl_or_alt() {
        let kept = |text: &str| KeySuggestion::parse(text).expect(text).kept_from_a_drawer();
        for free in ["ctrl-r", "alt-shift-x", "f5", "shift-f5", "ctrl--", "alt-m"] {
            assert_eq!(kept(free), None, "{free}");
        }
        for typed in [
            "r",
            "R",
            "shift-r",
            "?",
            "space",
            "shift-space",
            "ctrl-space",
            "backspace",
            "alt-backspace",
            "delete",
            "insert",
            "home",
            "end",
        ] {
            assert_eq!(kept(typed), Some(KeptKey::Typed), "{typed}");
        }
        for moves in [
            "esc",
            "tab",
            "shift-tab",
            "enter",
            "up",
            "down",
            "left",
            "right",
            "pageup",
            "pagedown",
            "shift-up",
            "ctrl-up",
        ] {
            assert_eq!(kept(moves), Some(KeptKey::Moves), "{moves}");
        }
        for alt_graph in ["ctrl-alt-/", "ctrl-alt-@", "ctrl-alt-{", "ctrl-alt-shift-/"] {
            assert_eq!(kept(alt_graph), Some(KeptKey::Typed), "{alt_graph}");
        }
        for chord in ["ctrl-alt-r", "ctrl-alt-5", "ctrl-alt-f5"] {
            assert_eq!(kept(chord), None, "{chord}");
        }
        for aliased in ["ctrl-m", "ctrl-i", "ctrl-["] {
            assert_eq!(kept(aliased), Some(KeptKey::Aliased), "{aliased}");
        }
        for bound in ["f1", "ctrl-q", "alt-k", "alt-."] {
            assert_eq!(kept(bound), Some(KeptKey::Bound), "{bound}");
        }
        assert_eq!(kept("alt-K"), None, "with shift it is another chord");
    }
}
