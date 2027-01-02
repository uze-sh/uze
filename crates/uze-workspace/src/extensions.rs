//! The `[extensions]` section: which of the workspace's built-in
//! extensions the operator switched off.
//!
//! Keyed by the extension's id, and only ever holding a value worth
//! keeping: an extension ships switched on, bar [`OFF_BY_DEFAULT`], so a
//! machine that never chose has nothing written, and one that switched
//! something back on has `true` beside it — the operator's text, left as
//! they would expect to find it. What an extension *is* belongs to the client that draws it;
//! the domain holds the choice and nothing about what it switches.
//!
//! Machine-scoped, like the theme: which surfaces a person wants in their
//! workspace is theirs, not the project's.
//!
//! A declared extension that runs code answers to more than this switch:
//! [`consent`] holds what the operator accepted for it and where it is
//! enabled. The switch stays authored text in `config.toml`, beside the
//! record rather than absorbed by it, because a built-in's switch is a
//! preference, not a consent.

use std::{collections::BTreeSet, path::Path};

use uze_core::capability::extension::Identity;

pub mod consent;
pub(crate) mod earlier;
pub mod installed;
pub mod preferences;
pub mod secrets;
pub mod store;

use crate::{Result, UzeError, config, home::UzeHome};

const SECTION: &str = "extensions";

/// The built-ins that ship switched off until the operator switches them on.
const OFF_BY_DEFAULT: &[&str] = &["architect"];

/// The ids switched off: those the operator switched off, and those that
/// ship off and were never switched on. Anything but a boolean reads as
/// the extension's default: an unrecognised value is not a reason to take
/// a surface away.
pub fn disabled(home: &UzeHome) -> Result<BTreeSet<String>> {
    let chosen = config::bools(home, SECTION)?;
    let mut off: BTreeSet<String> = OFF_BY_DEFAULT
        .iter()
        .filter(|id| chosen.get(**id).copied() != Some(true))
        .map(|id| (*id).to_owned())
        .collect();
    off.extend(
        chosen
            .into_iter()
            .filter_map(|(id, enabled)| (!enabled).then_some(id)),
    );
    Ok(off)
}

pub fn set_enabled(home: &UzeHome, id: &str, enabled: bool) -> Result<()> {
    config::set_bool(home, SECTION, id, enabled)
}

/// Every extension of `marketplace` this machine keeps anything about,
/// installed or not.
pub fn kept_from(home: &UzeHome, marketplace: &str) -> Result<BTreeSet<Identity>> {
    let mut kept: BTreeSet<Identity> = installed::repositories(home)?.into_keys().collect();
    kept.extend(consent::answered(home));
    kept.extend(
        std::fs::read_dir(home.extensions_state_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| Identity::parse(&entry.file_name().to_string_lossy())),
    );
    kept.retain(|extension| extension.marketplace == marketplace);
    Ok(kept)
}

/// Forgets everything kept about `extension`, as it leaves the machine:
/// what was answered for it, its secrets and what it remembered. Its
/// preferences stay, being the operator's own text in `config.toml`.
pub fn forget(home: &UzeHome, extension: &Identity) -> Result<()> {
    consent::forget(home, &extension.to_string())?;
    secrets::forget(home, extension)?;
    remove_dir(&home.extension_state_dir(extension))
}

fn remove_dir(dir: &Path) -> Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(source) if source.kind() != std::io::ErrorKind::NotFound => Err(UzeError::Write {
            path: dir.to_path_buf(),
            source,
        }),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn home(label: &str) -> UzeHome {
        UzeHome::at(uze_testkit::temp::scratch(label))
    }

    #[test]
    fn a_machine_that_never_chose_has_only_the_default_off_ones_off() {
        let home = home("extensions-none");
        assert_eq!(
            disabled(&home).expect("readable"),
            BTreeSet::from(["architect".to_owned()])
        );
    }

    #[test]
    fn a_default_off_extension_switched_on_stays_on() {
        let home = home("extensions-default-off");
        set_enabled(&home, "architect", true).expect("written");
        assert!(disabled(&home).expect("readable").is_empty());
        set_enabled(&home, "architect", false).expect("written");
        assert_eq!(
            disabled(&home).expect("readable"),
            BTreeSet::from(["architect".to_owned()])
        );
    }

    /// A built-in that ships on, the bits among them, goes off by its
    /// own key written by hand in `config.toml`, as the switch writes it.
    #[test]
    fn a_built_in_that_ships_on_is_switched_off_by_its_key() {
        let home = home("extensions-bits");
        assert!(!disabled(&home).expect("readable").contains("bits"));
        fs::create_dir_all(home.config_path().parent().unwrap()).unwrap();
        fs::write(home.config_path(), "[extensions]\nbits = false\n").unwrap();
        assert_eq!(
            disabled(&home).expect("readable"),
            BTreeSet::from(["architect".to_owned(), "bits".to_owned()])
        );
        set_enabled(&home, "bits", true).expect("written");
        assert!(!disabled(&home).expect("readable").contains("bits"));
    }

    #[test]
    fn switching_off_and_back_on_round_trips() {
        let home = home("extensions-round-trip");
        set_enabled(&home, "spec", false).expect("written");
        assert!(disabled(&home).expect("readable").contains("spec"));
        set_enabled(&home, "spec", true).expect("written");
        assert!(!disabled(&home).expect("readable").contains("spec"));
    }

    /// A declared extension is switched by its identity, `@` included.
    #[test]
    fn a_declared_extension_s_identity_round_trips_as_its_key() {
        let home = home("extensions-declared-key");
        let key = "gsd-band@market";
        set_enabled(&home, key, false).expect("written");
        assert!(disabled(&home).expect("readable").contains(key));
        set_enabled(&home, key, true).expect("written");
        assert!(!disabled(&home).expect("readable").contains(key));
    }

    #[test]
    fn a_forgotten_extension_leaves_nothing_and_its_neighbour_everything() {
        let home = home("extensions-forgotten");
        let band = Identity::parse("gsd-band@acme").unwrap();
        let panel = Identity::parse("gsd-panel@acme").unwrap();
        let kept = serde_json::json!({ "last": 5 })
            .as_object()
            .unwrap()
            .clone();
        for extension in [&band, &panel] {
            let store = store::StoreOf {
                extension,
                project: None,
            };
            store::patch(&home, &store, &kept).expect("patched");
        }
        forget(&home, &band).expect("forgotten");
        assert!(!home.extension_state_dir(&band).exists());
        assert!(home.extension_state_dir(&panel).is_dir());
        forget(&home, &band).expect("nothing left to forget");
    }

    #[test]
    fn a_value_that_is_not_a_boolean_leaves_the_extension_on() {
        let home = home("extensions-unknown");
        fs::create_dir_all(home.config_path().parent().unwrap()).unwrap();
        fs::write(
            home.config_path(),
            "[extensions]\ncode = \"off\"\nspec = false\n",
        )
        .unwrap();
        assert_eq!(
            disabled(&home).expect("readable"),
            BTreeSet::from(["architect".to_owned(), "spec".to_owned()])
        );
    }
}
