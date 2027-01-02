//! What extensions kept when each belonged to a plugin, carried to the
//! identity each has now. Consent is not: what was allowed was a plugin's.

use std::path::{Path, PathBuf};

use uze_core::{
    acquisition::marketplace::{MarketplaceRepository, repository_of},
    capability::extension::Identity,
    manifest::BUILT_IN_MARKETPLACE,
    state::marketplace_get,
};
use uze_platform::secrets::{self, SecretKey};

use super::{
    installed, remove_dir,
    secrets::{SERVICE, recorded, set_names, store},
};
use crate::{Result, home::UzeHome, persistence::MutationLock};

/// What could not be carried. It is set aside under
/// [`UzeHome::uncarried_extensions_dir`] and never tried again, so a
/// keychain that refuses is asked once.
#[derive(Debug, Default, Eq, PartialEq)]
pub struct LeftBehind {
    /// Whose it was, as `plugin@marketplace/id`.
    pub extensions: Vec<String>,
    /// How many secrets are not set under the identity of today.
    pub secrets: usize,
}

/// Carries every store and secret kept by `plugin@marketplace/id` to
/// `id@marketplace`, where nothing is kept yet.
pub(crate) fn carry_what_plugins_kept(home: &UzeHome) -> LeftBehind {
    let mut left = LeftBehind::default();
    let (stores, secrets) = (
        home.retired_extension_stores_dir(),
        home.retired_extension_secrets_dir(),
    );
    if !stores.is_dir() && !secrets.is_dir() {
        return left;
    }
    // Another process is at it, or at something as large: the next start is
    // soon enough.
    let Ok(_mutation) = MutationLock::acquire(home) else {
        return left;
    };
    let mut whole = true;
    for store in entries(&stores).iter().flat_map(|plugin| entries(plugin)) {
        let owner = Owner::of(home, &store);
        if !owner.takes_store(home, &store) {
            whole &= set_aside(home, &store);
            left.extensions.push(owner.was);
        }
    }
    let sets = entries(&secrets)
        .iter()
        .flat_map(|plugin| entries(plugin))
        .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
        .collect::<Vec<_>>();
    for set in sets {
        let values = set.with_extension("");
        let owner = Owner::of(home, &values);
        let names = recorded(&set);
        let stayed: Vec<&String> = names
            .iter()
            .flatten()
            .filter(|name| !owner.takes_secret(home, &values, name))
            .collect();
        if names.is_err() || !stayed.is_empty() {
            whole &= set_aside(home, &set) && (!values.exists() || set_aside(home, &values));
            left.secrets += stayed
                .iter()
                .filter(|name| !owner.has_secret(home, name))
                .count();
            if !left.extensions.contains(&owner.was) {
                left.extensions.push(owner.was);
            }
        }
    }
    if whole {
        let _ = remove_dir(&stores);
        let _ = remove_dir(&secrets);
    }
    left
}

/// Whose what is kept at a `<plugin>@<marketplace>/<id>` was, and whose it
/// is now: nobody's, when what its marketplace's name means now cannot be
/// said, or is not the repository that holds the identity already.
struct Owner {
    was: String,
    now: Option<Identity>,
}

impl Owner {
    fn of(home: &UzeHome, kept: &Path) -> Self {
        let plugin = kept.parent().map(file_name).unwrap_or_default();
        let id = file_name(kept);
        let now = plugin
            .split_once('@')
            .and_then(|(_, marketplace)| Identity::parse(&format!("{id}@{marketplace}")))
            .filter(|extension| holds(home, extension).unwrap_or(false));
        Self {
            was: format!("{plugin}/{id}"),
            now,
        }
    }

    fn takes_store(&self, home: &UzeHome, store: &Path) -> bool {
        let Some(now) = &self.now else { return false };
        let state = home.extension_state_dir(now);
        let to = home.extension_store_dir(now);
        !to.exists() && std::fs::create_dir_all(state).is_ok() && std::fs::rename(store, to).is_ok()
    }

    fn has_secret(&self, home: &UzeHome, name: &str) -> bool {
        self.now
            .as_ref()
            .is_some_and(|now| set_names(home, now).contains(name))
    }

    fn takes_secret(&self, home: &UzeHome, values: &Path, name: &str) -> bool {
        let Some(now) = &self.now else { return false };
        let was = SecretKey {
            service: SERVICE,
            account: &format!("{}/{name}", self.was),
            file: &values.join(name),
        };
        !self.has_secret(home, name)
            && secrets::read(&was)
                .is_ok_and(|value| value.is_none_or(|value| store(home, now, name, &value).is_ok()))
            && secrets::delete(&was).is_ok()
    }
}

/// Whether what is kept for `extension` belongs to the repository its
/// marketplace's name means now, recorded as its own when it is nobody's.
fn holds(home: &UzeHome, extension: &Identity) -> Result<bool> {
    let repository = if extension.marketplace == BUILT_IN_MARKETPLACE {
        MarketplaceRepository::built_in()
    } else {
        let Some(registered) = marketplace_get(home, &extension.marketplace)? else {
            return Ok(false);
        };
        repository_of(&registered.source)?
    };
    match installed::repositories(home)?.get(extension) {
        Some(recorded) => Ok(repository.is(recorded)),
        None => {
            installed::keep_for(home, extension, &repository.identity)?;
            Ok(true)
        }
    }
}

/// Moves `kept` out of what is read on every start, in the place it had.
fn set_aside(home: &UzeHome, kept: &Path) -> bool {
    let Ok(place) = kept.strip_prefix(home.extensions_state_dir()) else {
        return false;
    };
    let aside = home.uncarried_extensions_dir().join(place);
    aside
        .parent()
        .is_some_and(|parent| std::fs::create_dir_all(parent).is_ok())
        && std::fs::rename(kept, aside).is_ok()
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect()
}

fn file_name(path: &Path) -> std::borrow::Cow<'_, str> {
    path.file_name().unwrap_or_default().to_string_lossy()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extensions::{consent, store as stores};

    /// A machine the release before left, which knows the marketplace
    /// `studio`, with what `ci@studio` kept for its extension `status`.
    fn machine(label: &str) -> UzeHome {
        let root = uze_testkit::temp::scratch(label);
        let market = root.join("market");
        uze_testkit::marketplace::stage_extensions(&market, "studio", &["gsd-band"]);
        let home = UzeHome::at(root.join("uze"));
        uze_core::state::marketplace_add(&home, "studio", uze_core::PackageSource::local(&market))
            .unwrap();
        keeps(&home, "ci@studio", 5);
        home
    }

    fn keeps(home: &UzeHome, plugin: &str, last: u64) {
        let store = home
            .retired_extension_stores_dir()
            .join(plugin)
            .join("status");
        write(
            &store.join("global.json"),
            &format!(r#"{{"schema_version":1,"store":{{"last":{last}}}}}"#),
        );
    }

    fn keeps_a_secret(home: &UzeHome, plugin: &str) -> PathBuf {
        let secrets = home.retired_extension_secrets_dir().join(plugin);
        write(
            &secrets.join("status.json"),
            r#"{"schema_version":1,"set":["token"]}"#,
        );
        write(&secrets.join("status/token"), "ghp_value");
        secrets.join("status/token")
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn status() -> Identity {
        Identity::parse("status@studio").unwrap()
    }

    fn remembered(home: &UzeHome) -> Option<u64> {
        stores::read(
            home,
            &stores::StoreOf {
                extension: &status(),
                project: None,
            },
        )
        .get("last")?
        .as_u64()
    }

    fn nothing_waits(home: &UzeHome) {
        assert!(!home.retired_extension_stores_dir().exists());
        assert!(!home.retired_extension_secrets_dir().exists());
        assert_eq!(carry_what_plugins_kept(home), LeftBehind::default());
    }

    #[test]
    fn what_an_extension_remembered_follows_it_and_what_was_allowed_does_not() {
        let home = machine("extensions-carried");

        assert_eq!(carry_what_plugins_kept(&home), LeftBehind::default());

        assert_eq!(remembered(&home), Some(5));
        assert!(consent::consent(&home, "status@studio").is_none());
        let owner = installed::repositories(&home).unwrap();
        assert!(owner.contains_key(&status()), "{owner:?}");
        nothing_waits(&home);
    }

    /// Two plugins of one marketplace could each carry one, and whatever is
    /// kept under the name already is not written over.
    #[test]
    fn what_finds_something_kept_already_is_set_aside_and_named() {
        let home = machine("extensions-collision");
        carry_what_plugins_kept(&home);
        keeps(&home, "other@studio", 7);

        let left = carry_what_plugins_kept(&home);

        assert_eq!(left.extensions, ["other@studio/status"]);
        assert_eq!(remembered(&home), Some(5));
        let aside = home.uncarried_extensions_dir();
        assert!(
            aside
                .join("store/other@studio/status/global.json")
                .is_file()
        );
        nothing_waits(&home);
    }

    /// Nothing says whose it would be.
    #[test]
    fn what_a_marketplace_no_longer_known_kept_is_set_aside_and_named() {
        let home = machine("extensions-unknown-market");
        std::fs::remove_file(home.marketplaces_path()).unwrap();

        assert_eq!(
            carry_what_plugins_kept(&home).extensions,
            ["ci@studio/status"]
        );

        assert_eq!(remembered(&home), None);
        nothing_waits(&home);
    }

    /// The names it holds are all that finds a secret again.
    #[test]
    fn a_secrets_record_that_cannot_be_read_is_set_aside_and_named() {
        let home = machine("extensions-secrets-unreadable");
        keeps_a_secret(&home, "ci@studio");
        let set = home
            .retired_extension_secrets_dir()
            .join("ci@studio/status.json");
        write(&set, "{");

        assert_eq!(
            carry_what_plugins_kept(&home).extensions,
            ["ci@studio/status"]
        );

        let aside = home.uncarried_extensions_dir().join("secrets/ci@studio");
        assert!(aside.join("status.json").is_file());
        assert!(aside.join("status/token").is_file());
        nothing_waits(&home);
    }

    // Only where secrets are kept in a file: on macOS and Windows this
    // would write to the operator's own Keychain or Credential Manager.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn a_secret_follows_its_extension() {
        let home = machine("extensions-secret-carried");
        keeps_a_secret(&home, "ci@studio");

        assert_eq!(carry_what_plugins_kept(&home), LeftBehind::default());

        let value = crate::extensions::secrets::read(&home, &status(), "token").unwrap();
        assert_eq!(value.as_deref(), Some("ghp_value"));
        assert!(set_names(&home, &status()).contains("token"));
        nothing_waits(&home);
    }

    // A directory in the secret's place is a keychain that refuses. Only
    // where secrets are kept in a file, which is neither macOS nor Windows.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn a_secret_that_is_refused_is_counted_and_not_asked_for_again() {
        let home = machine("extensions-secret-refused");
        let token = keeps_a_secret(&home, "ci@studio");
        std::fs::remove_file(&token).unwrap();
        std::fs::create_dir(&token).unwrap();

        let left = carry_what_plugins_kept(&home);

        assert_eq!(left.secrets, 1);
        assert_eq!(left.extensions, ["ci@studio/status"]);
        assert_eq!(remembered(&home), Some(5), "its store is carried");
        assert!(set_names(&home, &status()).is_empty());
        nothing_waits(&home);
    }
}
