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
}

impl Default for InstalledRecord {
    fn default() -> Self {
        Self {
            schema_version: <Self as uze_document::Shaped>::SHAPE,
            extensions: BTreeMap::new(),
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

/// Records `extension` as installed from `provenance`.
pub fn record(home: &UzeHome, extension: &Identity, provenance: Provenance) -> Result<()> {
    rewrite(home, |extensions| {
        extensions.insert(extension.to_string(), provenance);
    })
}

/// Takes `extension` off the list.
pub fn forget(home: &UzeHome, extension: &Identity) -> Result<()> {
    rewrite(home, |extensions| {
        extensions.remove(&extension.to_string());
    })
}

fn rewrite(home: &UzeHome, change: impl FnOnce(&mut BTreeMap<String, Provenance>)) -> Result<()> {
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
    change(&mut record.extensions);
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
