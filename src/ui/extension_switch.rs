//! Which built-in extensions the workspace offers, as it stands in this
//! process.
//!
//! Held process-wide for the reason the chime is: the management modal
//! switches, the workspace under it obeys, and neither owns the other's
//! model. The workspace compares its own copy against this one every
//! frame, so an extension switched off in the modal is gone — its keys,
//! its buttons, its sidebar section, the creatures beside the agents — by
//! the time the modal closes.
//!
//! The plugin set is told the same way: every install, update or removal
//! the modal lands moves [`plugins_revision`], and the workspace looks
//! for the extensions plugins carry again on the next frame.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use uze_application::UzeHome;
use uze_extensions::{architect, code, spec};
use uze_keys::Action;

use super::tui_application;

static DISABLED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
static PLUGINS: AtomicU64 = AtomicU64::new(0);

/// How many times the installed plugins changed in this process.
pub(crate) fn plugins_revision() -> u64 {
    PLUGINS.load(Ordering::Relaxed)
}

/// Says that the installed plugins may have changed.
pub(crate) fn plugins_changed() {
    PLUGINS.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn disabled() -> BTreeSet<String> {
    DISABLED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

pub(crate) fn set(id: &str, enabled: bool) {
    let mut disabled = DISABLED.lock().unwrap_or_else(PoisonError::into_inner);
    if enabled {
        disabled.remove(id);
    } else {
        disabled.insert(id.to_owned());
    }
}

/// What the operator chose, or everything on when it cannot be read: a
/// surface is never worth refusing to start over.
pub(crate) fn load(home: &UzeHome) {
    let chosen = tui_application(home.clone())
        .and_then(|app| app.extensions().disabled())
        .unwrap_or_default();
    *DISABLED.lock().unwrap_or_else(PoisonError::into_inner) = chosen;
}

/// The key a declared extension is switched by in `config.toml`: the one
/// its consent is filed under in `state/extensions.json` too
/// (`plugin@marketplace/id`), so one extension has one id wherever the
/// operator reads it. No built-in's id can collide with it: theirs carry
/// neither `@` nor `/`. The attribution a surface draws reads like it but
/// drops an id its plugin already names (`focus@uze`), so it is never a
/// key.
pub(crate) fn declared_id(identity: &uze_application::ExtensionIdentity) -> String {
    uze_application::consent_key(identity)
}

/// The extension whose surface `action` opens, so that switching an
/// extension off takes its keys with it. `None` for every action that
/// belongs to the workspace itself; the actions *inside* a surface need no
/// entry, since a surface that cannot open can never be where they are
/// asked.
pub(crate) fn owner(action: Action) -> Option<&'static str> {
    match action {
        Action::ToggleChanges => Some(uze_extensions::review::CATALOG.id),
        Action::ToggleFiles => Some(code::CATALOG.id),
        Action::ToggleArchitect => Some(architect::CATALOG.id),
        Action::ToggleSpec => Some(spec::CATALOG.id),
        _ => None,
    }
}

/// Whether `action` is offered with `disabled` switched off.
pub(crate) fn offered(action: Action, disabled: &BTreeSet<String>) -> bool {
    owner(action).is_none_or(|id| !disabled.contains(id))
}

/// What a switch did, for the status line.
pub(crate) fn outcome(name: &str, enabled: bool) -> String {
    if enabled {
        format!("{name} is back in the workspace")
    } else {
        format!("{name} is out of the workspace")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The built-ins that open no surface: they change how the host draws
    /// what it already draws, so switching one off takes that drawing away
    /// rather than an action. The avatars are the creatures in the agent
    /// rows.
    const PRESENTATIONS: &[&str] = &[uze_extensions::avatars::CATALOG.id];

    /// Switching any built-in off takes something away: the action that
    /// opens its surface, or, for a presentation, the drawing itself
    /// (the sidebar's own tests say the creatures go).
    #[test]
    fn every_extension_owns_an_action_that_opens_it_or_is_a_presentation() {
        for extension in uze_extensions::registry::ExtensionRegistry::builtin().all() {
            let opened = uze_keys::ALL_ACTIONS
                .iter()
                .any(|action| owner(*action) == Some(extension.id));
            let presentation = PRESENTATIONS.contains(&extension.id);
            assert!(
                opened != presentation,
                "`{}` must either own the action that opens it or be a presentation",
                extension.id
            );
        }
    }

    #[test]
    fn switching_an_extension_off_withdraws_only_its_own_actions() {
        let disabled = BTreeSet::from([code::CATALOG.id.to_owned()]);
        assert!(
            offered(Action::ToggleChanges, &disabled),
            "the review's own"
        );
        assert!(!offered(Action::ToggleFiles, &disabled));
        let disabled = BTreeSet::from([uze_extensions::review::CATALOG.id.to_owned()]);
        assert!(!offered(Action::ToggleChanges, &disabled));
        assert!(offered(Action::ToggleFiles, &disabled));
        assert!(offered(Action::ToggleSpec, &disabled));
        assert!(offered(Action::NewAgent, &disabled));
    }
}
