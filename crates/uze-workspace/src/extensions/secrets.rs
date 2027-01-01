//! The secret preferences of declared extensions (`extension-growth` 2.1),
//! kept by `uze-platform` in the operating system's keychain, or in a
//! `0600` file under the extension's own state where there is none. A
//! value is written and read here and nowhere else in the workspace:
//! whether one is set is a record of its own beside the secrets' files,
//! never the value, so its drawer says "set" without reading
//! the keychain. Never in `config.toml`, which holds the other
//! preferences: nothing about a secret is in the operator's text.

use std::{collections::BTreeSet, path::Path, time::Duration};

use serde::{Deserialize, Serialize};
use uze_core::capability::extension::Identity;
use uze_platform::secrets::{self, SecretKey};

use crate::{Result, UzeError, home::UzeHome, persistence::write_atomic};

const LOCK_PATIENCE: Duration = Duration::from_secs(2);

#[derive(Debug, Default, Deserialize, Serialize)]
struct SetRecord {
    schema_version: u32,
    set: BTreeSet<String>,
}

/// A record: only the operator's typing says it.
impl uze_document::Shaped for SetRecord {
    const SHAPE: u32 = uze_document::FIRST_SHAPE;
    const KIND: &'static str = "extension secrets set";
}

/// The service a keychain files every UZE secret under.
pub(super) const SERVICE: &str = "uze";

/// What the screen says secrets are kept in on this machine.
pub fn kept_in() -> &'static str {
    secrets::kept_in()
}

fn with_key<T>(
    home: &UzeHome,
    extension: &Identity,
    name: &str,
    then: impl FnOnce(&SecretKey<'_>) -> std::io::Result<T>,
) -> Result<T> {
    let file = home.extension_secret_path(extension, name);
    let account = format!("{extension}/{name}");
    then(&SecretKey {
        service: SERVICE,
        account: &account,
        file: &file,
    })
    .map_err(|source| UzeError::Write { path: file, source })
}

/// Keeps `value` as the secret `name` of `extension`, and says it is set. A
/// secret its record cannot say is set is taken back out: forgetting the
/// extension finds a secret only through that record, and would leave it
/// behind.
pub fn store(home: &UzeHome, extension: &Identity, name: &str, value: &str) -> Result<()> {
    with_key(home, extension, name, |key| secrets::store(key, value))?;
    mark(home, extension, name, true).inspect_err(|_| {
        let _ = with_key(home, extension, name, secrets::delete);
    })
}

/// Forgets the secret `name`, and says it is not set.
pub fn delete(home: &UzeHome, extension: &Identity, name: &str) -> Result<()> {
    with_key(home, extension, name, secrets::delete)?;
    mark(home, extension, name, false)
}

/// The names of `extension`'s secrets that are set: unread, absent or
/// unreadable is none.
pub fn set_names(home: &UzeHome, extension: &Identity) -> BTreeSet<String> {
    recorded(&home.extension_secrets_set_path(extension))
}

/// The names the set record at `path` holds.
pub(super) fn recorded(path: &Path) -> BTreeSet<String> {
    uze_document::read::<SetRecord>(path)
        .ok()
        .and_then(uze_document::Carried::record)
        .map(|record| record.set)
        .unwrap_or_default()
}

fn mark(home: &UzeHome, extension: &Identity, name: &str, set: bool) -> Result<()> {
    let path = home.extension_secrets_set_path(extension);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|source| UzeError::Write {
            path: dir.to_path_buf(),
            source,
        })?;
    }
    let _held = crate::file_lock::Held::acquire(
        &home.extension_secrets_set_lock_path(extension),
        LOCK_PATIENCE,
    )?;
    let mut names = set_names(home, extension);
    if set {
        names.insert(name.to_owned());
    } else {
        names.remove(name);
    }
    let record = SetRecord {
        schema_version: <SetRecord as uze_document::Shaped>::SHAPE,
        set: names,
    };
    write_atomic(
        &path,
        &serde_json::to_vec_pretty(&record).expect("secrets set serialize"),
    )
}

/// The secret `name`'s value, `None` when it is not set.
pub fn read(home: &UzeHome, extension: &Identity, name: &str) -> Result<Option<String>> {
    with_key(home, extension, name, secrets::read)
}

/// Takes every secret `extension` keeps out of where it is kept, as it
/// leaves the machine: each one its record says is set. One the keychain
/// keeps stays recorded as set, so the next forgetting tries it again, and
/// the error names it: without its record nothing would ever find it.
pub(super) fn forget(home: &UzeHome, extension: &Identity) -> Result<()> {
    forget_with(home, extension, secrets::delete)
}

fn forget_with(
    home: &UzeHome,
    extension: &Identity,
    delete: impl Fn(&SecretKey<'_>) -> std::io::Result<()>,
) -> Result<()> {
    let mut kept = Vec::new();
    for name in set_names(home, extension) {
        match with_key(home, extension, &name, &delete) {
            Ok(()) => mark(home, extension, &name, false)?,
            Err(UzeError::Write { source, .. }) => kept.push(format!("`{name}` ({source})")),
            Err(error) => kept.push(format!("`{name}` ({error})")),
        }
    }
    if kept.is_empty() {
        return Ok(());
    }
    Err(UzeError::Write {
        path: home.extension_secrets_set_path(extension),
        source: std::io::Error::other(format!(
            "{} of {extension} could not be removed from {}; their record is kept",
            kept.join(", "),
            kept_in()
        )),
    })
}

/// The rungs of this module's record's ladder, for the crate's
/// [`earlier`](crate::earlier) registry.
pub(crate) fn rungs() -> Vec<uze_document::earlier::Earlier> {
    uze_document::earlier::rungs::<SetRecord>(file!())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ci() -> Identity {
        Identity::parse("ci-status@studio").unwrap()
    }

    // Only where secrets are kept in a file: on macOS and Windows this
    // would write to the operator's own Keychain or Credential Manager.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn a_secret_is_kept_out_of_the_config_file_and_leaves_with_its_extension() {
        let root = uze_testkit::temp::scratch("workspace-secrets");
        let home = UzeHome::at(root.join("uze"));
        store(&home, &ci(), "token", "ghp_value").unwrap();
        assert_eq!(
            read(&home, &ci(), "token").unwrap().as_deref(),
            Some("ghp_value")
        );
        assert!(set_names(&home, &ci()).contains("token"));
        let record = std::fs::read_to_string(home.extension_secrets_set_path(&ci())).unwrap();
        assert!(!record.contains("ghp_value"), "{record}");
        assert!(!home.config_path().exists(), "a secret reached config.toml");
        forget(&home, &ci()).unwrap();
        assert!(set_names(&home, &ci()).is_empty());
        assert_eq!(read(&home, &ci(), "token").unwrap(), None);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A secret the keychain would not let go of stays recorded as set, so
    /// forgetting the extension again tries it again, and the removal says so;
    /// the ones it did let go of are no longer recorded.
    #[test]
    fn a_secret_the_keychain_kept_stays_recorded_and_is_reported() {
        let root = uze_testkit::temp::scratch("workspace-secrets-kept");
        let home = UzeHome::at(root.join("uze"));
        mark(&home, &ci(), "token", true).unwrap();
        mark(&home, &ci(), "other", true).unwrap();

        let error = forget_with(&home, &ci(), |key| {
            if key.account == "ci-status@studio/token" {
                Err(std::io::Error::other("the keychain is locked"))
            } else {
                Ok(())
            }
        })
        .unwrap_err()
        .to_string();

        assert!(error.contains("`token`"), "{error}");
        assert!(error.contains("the keychain is locked"), "{error}");
        assert_eq!(
            set_names(&home, &ci()),
            BTreeSet::from(["token".to_owned()])
        );

        forget_with(&home, &ci(), |_| Ok(())).unwrap();
        assert!(set_names(&home, &ci()).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    // Only where secrets are kept in a file: on macOS and Windows this
    // would write to the operator's own Keychain or Credential Manager.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn a_secret_that_cannot_be_recorded_as_set_is_not_kept() {
        let root = uze_testkit::temp::scratch("workspace-secrets-unrecorded");
        let home = UzeHome::at(root.join("uze"));
        std::fs::create_dir_all(home.extension_secrets_set_path(&ci())).unwrap();

        assert!(store(&home, &ci(), "token", "ghp_value").is_err());

        assert_eq!(
            read(&home, &ci(), "token").unwrap(),
            None,
            "a secret nothing records as set is never forgotten"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    // Only where secrets are kept in a file: on macOS and Windows this
    // would write to the operator's own Keychain or Credential Manager.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn a_deleted_secret_is_gone_and_no_longer_set() {
        let root = uze_testkit::temp::scratch("workspace-secrets-deleted");
        let home = UzeHome::at(root.join("uze"));
        store(&home, &ci(), "token", "ghp_value").unwrap();

        delete(&home, &ci(), "token").unwrap();

        assert_eq!(read(&home, &ci(), "token").unwrap(), None);
        assert!(set_names(&home, &ci()).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
