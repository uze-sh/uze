//! What extensions kept when each belonged to a plugin, taken off the
//! machine. Nothing says which of today's extensions it would be, so none of
//! it is carried over.

use std::path::Path;

use uze_platform::secrets::{self, SecretKey};

use super::{
    remove_dir,
    secrets::{SERVICE, recorded},
};
use crate::home::UzeHome;

/// Forgets every store and secret kept by `plugin@marketplace/id`. A secret
/// the keychain keeps leaves its plugin's records where they are, to be
/// tried again on the next start.
pub(crate) fn forget_what_plugins_carried(home: &UzeHome) {
    forget_with(home, secrets::delete);
}

fn forget_with(home: &UzeHome, delete: impl Fn(&SecretKey<'_>) -> std::io::Result<()>) {
    let _ = remove_dir(&home.retired_extension_stores_dir());
    let root = home.retired_extension_secrets_dir();
    for plugin in entries(&root) {
        let forgotten = entries(&plugin)
            .iter()
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .all(|set| {
                let directory = set.with_extension("");
                let owner = format!("{}/{}", file_name(&plugin), file_name(&directory));
                recorded(set).iter().all(|name| {
                    delete(&SecretKey {
                        service: SERVICE,
                        account: &format!("{owner}/{name}"),
                        file: &directory.join(name),
                    })
                    .is_ok()
                })
            });
        if forgotten {
            let _ = remove_dir(&plugin);
        }
    }
    let _ = std::fs::remove_dir(root);
}

fn entries(dir: &Path) -> Vec<std::path::PathBuf> {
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

    #[test]
    fn a_secret_kept_by_plugin_is_forgotten_and_one_the_keychain_keeps_stays_recorded() {
        let home = UzeHome::at(uze_testkit::temp::scratch("extensions-by-plugin"));
        let secrets = home.retired_extension_secrets_dir();
        for plugin in ["ci@studio", "gsd@studio"] {
            let dir = secrets.join(plugin);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("status.json"),
                r#"{"schema_version":1,"set":["token"]}"#,
            )
            .unwrap();
        }
        let store = home.retired_extension_stores_dir().join("ci@studio/status");
        std::fs::create_dir_all(&store).unwrap();
        let asked = std::cell::RefCell::new(Vec::new());

        forget_with(&home, |key| {
            asked.borrow_mut().push(key.account.to_owned());
            match key.account.starts_with("ci@") {
                true => Ok(()),
                false => Err(std::io::Error::other("the keychain is locked")),
            }
        });

        let mut asked = asked.into_inner();
        asked.sort();
        assert_eq!(asked, ["ci@studio/status/token", "gsd@studio/status/token"]);
        assert!(!home.retired_extension_stores_dir().exists());
        assert!(!secrets.join("ci@studio").exists());
        assert!(secrets.join("gsd@studio/status.json").is_file());

        forget_with(&home, |_| Ok(()));
        assert!(!secrets.exists());
    }
}
