//! Which extensions are installed on this machine, and where each came from.
//!
//! The workspace's own list: no harness is handed an extension, so the
//! package manager's registry never names one.

use std::{collections::BTreeMap, time::Duration};

use serde::{Deserialize, Serialize};
use uze_core::{Provenance, capability::extension::Identity};

use crate::{Result, home::UzeHome, persistence::write_atomic};

const LOCK_PATIENCE: Duration = Duration::from_secs(2);

#[derive(Debug, Deserialize, Serialize)]
struct InstalledRecord {
    schema_version: u32,
    extensions: BTreeMap<String, Provenance>,
    /// Whose each extension is: the repository its marketplace's name meant
    /// when something was last kept for it, installed or not. What a person
    /// allowed is theirs to give to a repository, and the name can come to
    /// mean another.
    repositories: BTreeMap<String, String>,
}

impl Default for InstalledRecord {
    fn default() -> Self {
        Self {
            schema_version: <Self as uze_document::Shaped>::SHAPE,
            extensions: BTreeMap::new(),
            repositories: BTreeMap::new(),
        }
    }
}

/// A record: bytes on disk do not say whose they are or where they came
/// from.
impl uze_document::Shaped for InstalledRecord {
    const SHAPE: u32 = uze_document::FIRST_SHAPE;
    const KIND: &'static str = "installed extensions";
}

/// Every extension installed here, with its provenance. One whose bytes are
/// gone is not installed, and a record this build cannot read names none.
pub fn installed(home: &UzeHome) -> Vec<(Identity, Provenance)> {
    uze_document::read::<InstalledRecord>(&home.installed_extensions_path())
        .ok()
        .and_then(uze_document::Carried::record)
        .map(|record| record.extensions)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(key, provenance)| Some((Identity::parse(&key)?, provenance)))
        .filter(|(identity, _)| home.extension_dir(identity).is_dir())
        .collect()
}

/// The repository each extension anything is kept for belongs to, its bytes
/// here or not.
pub fn repositories(home: &UzeHome) -> Result<BTreeMap<Identity, String>> {
    let record = match uze_document::read::<InstalledRecord>(&home.installed_extensions_path()) {
        Ok(carried) => carried.or_default(),
        Err(reason) if uze_document::may_be_set_aside(&reason) => InstalledRecord::default(),
        Err(reason) => return Err(reason.into()),
    };
    Ok(record
        .repositories
        .into_iter()
        .filter_map(|(key, repository)| Some((Identity::parse(&key)?, repository)))
        .collect())
}

/// Records `extension` as installed from `provenance`, out of `repository`.
pub fn record(
    home: &UzeHome,
    extension: &Identity,
    repository: &str,
    provenance: Provenance,
) -> Result<()> {
    rewrite(home, |record| {
        record.extensions.insert(extension.to_string(), provenance);
        record
            .repositories
            .insert(extension.to_string(), repository.to_owned());
    })
}

/// Records what is kept for `extension`, which is not installed, as
/// belonging to `repository`.
pub(super) fn keep_for(home: &UzeHome, extension: &Identity, repository: &str) -> Result<()> {
    rewrite(home, |record| {
        record
            .repositories
            .insert(extension.to_string(), repository.to_owned());
    })
}

/// Takes `extension` off the list.
pub fn forget(home: &UzeHome, extension: &Identity) -> Result<()> {
    rewrite(home, |record| {
        record.extensions.remove(&extension.to_string());
        record.repositories.remove(&extension.to_string());
    })
}

fn rewrite(home: &UzeHome, change: impl FnOnce(&mut InstalledRecord)) -> Result<()> {
    let _held =
        crate::file_lock::Held::acquire(&home.installed_extensions_lock_path(), LOCK_PATIENCE)?;
    let path = home.installed_extensions_path();
    let mut record = match uze_document::read::<InstalledRecord>(&path) {
        Ok(carried) => carried.or_default(),
        Err(reason) if uze_document::may_be_set_aside(&reason) => {
            uze_document::set_aside(
                &path,
                <InstalledRecord as uze_document::Shaped>::KIND,
                &reason,
            )?;
            InstalledRecord::default()
        }
        Err(reason) => return Err(reason.into()),
    };
    change(&mut record);
    write_atomic(
        &path,
        &serde_json::to_vec_pretty(&record).expect("the installed extensions serialize"),
    )
}

/// The rungs of this module's record's ladder, for the crate's
/// [`earlier`](crate::earlier) registry.
pub(crate) fn rungs() -> Vec<uze_document::earlier::Earlier> {
    uze_document::earlier::rungs::<InstalledRecord>(file!())
}
