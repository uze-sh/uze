//! The operator's consent to the extensions installed here: which grants
//! they accepted for which code, and the places each extension is
//! enabled in, a project or a folder that is in none (`extension-platform` D5).
//!
//! One record for the machine, `state/extensions/consent.json`, keyed by the
//! extension's identity `id@marketplace`: consent is given once per
//! machine, because the code is the same wherever it runs, and enabling is
//! per place or everywhere. A same-named extension of another marketplace is a
//! different key and shares nothing.
//!
//! Grants are kept as the words a manifest spells them with, so a grant a
//! newer build knows reads here as one this build does not, never as none.
//! Nothing here runs anything, or reads an extension: what an extension
//! wants and what its files digest to are the caller's to say.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use uze_core::{capability::extension::Identity, path::Canonical as _};

use crate::{Result, UzeError, home::UzeHome, persistence::write_atomic};

const LOCK_PATIENCE: Duration = Duration::from_secs(2);

/// What the operator accepted for one extension.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Consent {
    /// The grants accepted, as a manifest spells them.
    pub accepted_grants: BTreeSet<String>,
    /// `sha256:<hex>` of the extension's files the grants were accepted
    /// for, or the update applied since under the same or fewer grants.
    pub accepted_digest: String,
    /// When that digest was accepted, in seconds since the epoch.
    pub accepted_at: u64,
    /// When an update that wanted no new grant was last applied, in
    /// seconds since the epoch; absent once the operator answers again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<u64>,
    /// The places it runs in, each by its canonical root, as a
    /// project's approved commands name it (ADR-055).
    pub enabled_in: BTreeSet<PathBuf>,
    /// Whether it runs everywhere, `enabled_in` or not: the operator's
    /// answer once, rather than once a place. Never set for one that
    /// reaches agents, which stays with the places named.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub enabled_everywhere: bool,
    /// Each `exec:` program as it was resolved when accepted, by name: the
    /// real path a run executes. A name not found is absent, and runs
    /// nothing until the operator resolves it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exec_paths: Option<BTreeMap<String, PathBuf>>,
    /// Whether the machine confined programs when they were accepted.
    /// Filled with `exec_paths`; `false` asks again on every update.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enforced_at_accept: Option<bool>,
    /// The paths each `exec:` program was accepted to read, by name. Absent
    /// in a record written before they were kept, which accepted none, so
    /// the next update that declares any asks once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_reads: Option<BTreeMap<String, BTreeSet<String>>>,
    /// The programs packaged with it that were accepted, by the file each
    /// names. Absent in a record written before they were kept, which
    /// accepted none, so the next update that runs any asks once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_packaged: Option<BTreeSet<String>>,
}

impl Consent {
    pub fn enabled_in(&self, project: &Path) -> bool {
        self.enabled_everywhere || self.enabled_in.contains(&canonical(project))
    }

    /// [`Self::enabled_in`] for a project already named by its canonical
    /// root, without asking the filesystem: what a frame being drawn may
    /// call.
    pub fn enabled_in_as_written(&self, project: &Path) -> bool {
        self.enabled_everywhere || self.enabled_in.contains(project)
    }

    /// Whether programs were accepted to run as the operator, unconfined.
    pub fn accepted_unconfined(&self) -> bool {
        self.enforced_at_accept == Some(false)
    }
}

/// The programs an acceptance pinned, and whether this machine confined
/// them when it did.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Pinned {
    pub paths: BTreeMap<String, PathBuf>,
    pub enforced: bool,
}

/// What an extension's current files want, as the record compares it: its
/// grants as a manifest spells them, and the paths each `exec:` program
/// declares it reads.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Wants {
    pub grants: BTreeSet<String>,
    /// Only programs that declare a read are named.
    pub reads: BTreeMap<String, BTreeSet<String>>,
    /// The programs packaged with it that it runs, by file: what no grant
    /// names, so the set is what an update is judged by.
    pub packaged: BTreeSet<String>,
}

impl Wants {
    /// Wants these grants and nothing else.
    pub fn grants(grants: BTreeSet<String>) -> Self {
        Self {
            grants,
            ..Self::default()
        }
    }
}

/// What an extension's current files and grants are, against its record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Judgement {
    /// Nothing was accepted for it.
    Unconsented,
    /// The record covers exactly these files.
    Current,
    /// The files changed and want no grant beyond what was accepted: the
    /// update applies, and the record owes it the new digest.
    Updated,
    /// The files want grants, or reads of a program, nobody accepted;
    /// nothing of it runs until someone does.
    Held {
        new_grants: BTreeSet<String>,
        /// The paths each program would read beyond what was accepted.
        new_reads: BTreeMap<String, BTreeSet<String>>,
        /// The packaged programs it would run that nobody accepted.
        new_packaged: BTreeSet<String>,
    },
}

/// Judges an extension wanting `wants` with files digesting to `digest`
/// against what `consent` accepted. Compared by grant set and by each
/// program's reads: a wider one holds it, the same or a narrower one
/// applies.
pub fn judge(consent: Option<&Consent>, wants: &Wants, digest: &str) -> Judgement {
    let Some(consent) = consent else {
        return Judgement::Unconsented;
    };
    let new_grants: BTreeSet<String> = wants
        .grants
        .difference(&consent.accepted_grants)
        .cloned()
        .collect();
    // The same files read what they read when the operator saw them, so
    // only new files are compared, and files an update applied by a build
    // that kept neither: nobody was shown what those read or run.
    let new_files = consent.accepted_digest != digest;
    let applied_unseen = consent.updated_at.is_some();
    let new_reads = if new_files || (applied_unseen && consent.accepted_reads.is_none()) {
        reads_beyond(consent.accepted_reads.as_ref(), &wants.reads)
    } else {
        BTreeMap::new()
    };
    let new_packaged = if new_files || (applied_unseen && consent.accepted_packaged.is_none()) {
        wants
            .packaged
            .iter()
            .filter(|file| {
                !consent
                    .accepted_packaged
                    .as_ref()
                    .is_some_and(|accepted| accepted.contains(*file))
            })
            .cloned()
            .collect()
    } else {
        BTreeSet::new()
    };
    if !new_grants.is_empty() || !new_reads.is_empty() || !new_packaged.is_empty() {
        Judgement::Held {
            new_grants,
            new_reads,
            new_packaged,
        }
    } else if consent.accepted_digest == digest {
        Judgement::Current
    } else if consent.accepted_unconfined() {
        // What ran as the operator was what they saw; new files are new
        // code running as them, asked again whatever its grants (D6).
        Judgement::Unconsented
    } else {
        Judgement::Updated
    }
}

/// Each program's reads in `wanted` that `accepted` does not name.
fn reads_beyond(
    accepted: Option<&BTreeMap<String, BTreeSet<String>>>,
    wanted: &BTreeMap<String, BTreeSet<String>>,
) -> BTreeMap<String, BTreeSet<String>> {
    wanted
        .iter()
        .filter_map(|(program, reads)| {
            let known = accepted.and_then(|accepted| accepted.get(program));
            let new: BTreeSet<String> = reads
                .iter()
                .filter(|read| !known.is_some_and(|known| known.contains(*read)))
                .cloned()
                .collect();
            (!new.is_empty()).then(|| (program.clone(), new))
        })
        .collect()
}

/// Every consent on this machine, by identity key. Fails closed: a record
/// that cannot be read, or that a newer build wrote, consents to nothing.
pub fn consents(home: &UzeHome) -> BTreeMap<String, Consent> {
    uze_document::read::<ExtensionsRecord>(&home.consent_path())
        .ok()
        .and_then(uze_document::Carried::record)
        .map(|record| record.extensions)
        .unwrap_or_default()
}

pub fn consent(home: &UzeHome, key: &str) -> Option<Consent> {
    consents(home).remove(key)
}

/// [`consent`] as it stands once no process is rewriting the record, waited
/// for up to `patience`: an answer being taken back is not read as it was.
/// `None` is nothing accepted; a record that cannot be read, or that a newer
/// build wrote, is an error rather than an absence.
pub fn settled_consent(home: &UzeHome, key: &str, patience: Duration) -> Result<Option<Consent>> {
    let _held = crate::file_lock::Held::acquire(&home.consent_lock_path(), patience)?;
    let mut record = uze_document::read::<ExtensionsRecord>(&home.consent_path())?.or_default();
    Ok(record.extensions.remove(key))
}

/// Records that the operator accepted `wants` for the files digesting to
/// `digest`, at `now`. The projects it was enabled in stay enabled: they
/// are the operator's earlier answer, about the same extension.
pub fn accept(
    home: &UzeHome,
    key: &str,
    wants: &Wants,
    digest: &str,
    now: u64,
    pinned: Option<Pinned>,
) -> Result<Consent> {
    rewrite(home, |extensions| {
        let consent = extensions.entry(key.to_owned()).or_default();
        consent.accepted_grants = wants.grants.clone();
        consent.accepted_reads = Some(wants.reads.clone());
        consent.accepted_packaged = Some(wants.packaged.clone());
        consent.accepted_digest = digest.to_owned();
        consent.accepted_at = now;
        consent.updated_at = None;
        consent.exec_paths = pinned.as_ref().map(|pinned| pinned.paths.clone());
        consent.enforced_at_accept = pinned.map(|pinned| pinned.enforced);
        Ok(consent.clone())
    })
}

/// Records `paths` as where the programs `key` was accepted for resolve
/// now, leaving the acceptance itself as it was. `None` when nothing was
/// accepted for `key`.
pub fn repin(
    home: &UzeHome,
    key: &str,
    paths: BTreeMap<String, PathBuf>,
) -> Result<Option<Consent>> {
    rewrite(home, |extensions| {
        let Some(consent) = extensions.get_mut(key) else {
            return Ok(None);
        };
        consent.exec_paths = Some(paths);
        Ok(Some(consent.clone()))
    })
}

/// Applies an update that wants no new grant and no new read: the record
/// takes the new digest, the date, the grants and the reads as they are
/// now, so one the update dropped is asked for again if it comes back.
/// `None` when the record does not judge it [`Judgement::Updated`] any
/// more (another process applied it, or it widened in between): judged
/// again under the lock.
pub fn apply_update(
    home: &UzeHome,
    key: &str,
    wants: &Wants,
    digest: &str,
    now: u64,
) -> Result<Option<Consent>> {
    rewrite(home, |extensions| {
        let Some(consent) = extensions.get_mut(key) else {
            return Ok(None);
        };
        if judge(Some(consent), wants, digest) != Judgement::Updated {
            return Ok(None);
        }
        consent.accepted_grants = wants.grants.clone();
        consent.accepted_reads = Some(wants.reads.clone());
        consent.accepted_packaged = Some(wants.packaged.clone());
        consent.accepted_digest = digest.to_owned();
        consent.accepted_at = now;
        consent.updated_at = Some(now);
        Ok(Some(consent.clone()))
    })
}

/// Enables a consented extension in the project rooted at `project`, and
/// says whether it was not enabled there already. Refused for an extension
/// nobody consented to: enabling is never the first answer.
pub fn enable(home: &UzeHome, key: &str, project: &Path) -> Result<bool> {
    let project = canonical(project);
    rewrite(home, |extensions| {
        let consent = extensions.get_mut(key).ok_or_else(|| {
            UzeError::ExtensionConsent(format!(
                "{key} has not been consented to on this machine; consent comes before enabling"
            ))
        })?;
        Ok(consent.enabled_in.insert(project))
    })
}

/// Enables a consented extension everywhere, and says whether it was not
/// already. Refused, as [`enable`] is, before consent.
pub fn enable_everywhere(home: &UzeHome, key: &str) -> Result<bool> {
    rewrite(home, |extensions| {
        let consent = extensions.get_mut(key).ok_or_else(|| {
            UzeError::ExtensionConsent(format!(
                "{key} has not been consented to on this machine; consent comes before enabling"
            ))
        })?;
        Ok(!std::mem::replace(&mut consent.enabled_everywhere, true))
    })
}

/// Disables it everywhere: in each place named and as an answer for all
/// of them, keeping what was accepted. Says whether it was enabled anywhere.
pub fn disable_everywhere(home: &UzeHome, key: &str) -> Result<bool> {
    if !consent(home, key)
        .is_some_and(|consent| consent.enabled_everywhere || !consent.enabled_in.is_empty())
    {
        return Ok(false);
    }
    rewrite(home, |extensions| {
        Ok(extensions.get_mut(key).is_some_and(|consent| {
            let was = consent.enabled_everywhere || !consent.enabled_in.is_empty();
            consent.enabled_everywhere = false;
            consent.enabled_in.clear();
            was
        }))
    })
}

/// Takes back "everywhere" from `key`, leaving the places it was enabled
/// in by name: for an extension whose accepted grants now reach agents,
/// which only the places named may give it.
pub fn keep_to_named_projects(home: &UzeHome, key: &str) -> Result<bool> {
    if !consent(home, key).is_some_and(|consent| consent.enabled_everywhere) {
        return Ok(false);
    }
    rewrite(home, |extensions| {
        Ok(extensions
            .get_mut(key)
            .is_some_and(|consent| std::mem::replace(&mut consent.enabled_everywhere, false)))
    })
}

/// Disables it in that project, and says whether it was enabled there.
pub fn disable(home: &UzeHome, key: &str, project: &Path) -> Result<bool> {
    let project = canonical(project);
    if !consent(home, key).is_some_and(|consent| consent.enabled_in.contains(&project)) {
        return Ok(false);
    }
    rewrite(home, |extensions| {
        Ok(extensions
            .get_mut(key)
            .is_some_and(|consent| consent.enabled_in.remove(&project)))
    })
}

/// Every extension anything was answered about.
pub(super) fn answered(home: &UzeHome) -> Vec<Identity> {
    uze_document::read::<ExtensionsRecord>(&home.consent_path())
        .ok()
        .and_then(uze_document::Carried::record)
        .map(|record| {
            record
                .extensions
                .keys()
                .chain(record.offers_declined.keys())
                .filter_map(|key| Identity::parse(key))
                .collect()
        })
        .unwrap_or_default()
}

/// Forgets what was answered about `key`, as its extension leaves the
/// machine: the consent, and the offers put away.
pub(super) fn forget(home: &UzeHome, key: &str) -> Result<()> {
    let known = uze_document::read::<ExtensionsRecord>(&home.consent_path())
        .ok()
        .and_then(uze_document::Carried::record)
        .is_some_and(|record| {
            record.extensions.contains_key(key) || record.offers_declined.contains_key(key)
        });
    if !known {
        return Ok(());
    }
    rewrite_record(home, |record| {
        record.extensions.remove(key);
        record.offers_declined.remove(key);
        Ok(())
    })
}

/// Records that the operator put away the offer to enable `key` in the
/// project rooted at `project`, and says whether it was not already.
pub fn decline_offer(home: &UzeHome, key: &str, project: &Path) -> Result<bool> {
    let project = canonical(project);
    if offer_declined(home, key, &project) {
        return Ok(false);
    }
    rewrite_record(home, |record| {
        Ok(record
            .offers_declined
            .entry(key.to_owned())
            .or_default()
            .insert(project))
    })
}

/// Whether the operator put away the offer to enable `key` in `project`.
/// Fails open to "no": an unreadable record only makes the offer again.
pub fn offer_declined(home: &UzeHome, key: &str, project: &Path) -> bool {
    uze_document::read::<ExtensionsRecord>(&home.consent_path())
        .ok()
        .and_then(uze_document::Carried::record)
        .and_then(|mut record| record.offers_declined.remove(key))
        .is_some_and(|projects| projects.contains(&canonical(project)))
}

/// The record as `state/extensions/consent.json` holds it.
///
/// Shape 1 keyed an extension by the plugin that carried it,
/// `plugin@marketplace/id`. Nothing says which extension of today's that
/// was, and a consent is never guessed: the step up drops those, and the
/// operator is asked again.
#[derive(Debug, Deserialize, Serialize)]
struct ExtensionsRecord {
    schema_version: u32,
    extensions: BTreeMap<String, Consent>,
    /// The projects where the operator put away the workspace's offer to
    /// enable an extension, by identity key: an answer too, so the offer
    /// is not made again on every opening. Kept apart from the consents
    /// because declining accepts nothing.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    offers_declined: BTreeMap<String, BTreeSet<PathBuf>>,
}

impl Default for ExtensionsRecord {
    fn default() -> Self {
        Self {
            schema_version: <Self as uze_document::Shaped>::SHAPE,
            extensions: BTreeMap::new(),
            offers_declined: BTreeMap::new(),
        }
    }
}

/// A record: only the operator's answers say it, and nothing on the
/// machine can derive them again.
impl uze_document::Shaped for ExtensionsRecord {
    const SHAPE: u32 = 2;
    const KIND: &'static str = "extension consents";

    fn ladder() -> uze_document::Ladder {
        &[uze_document::Step {
            from: 1,
            to: 2,
            lasts: uze_document::earlier::Lasts::Unbounded,
            climb: |mut document| {
                for answers in ["extensions", "offers_declined"] {
                    if let Some(answers) = document
                        .get_mut(answers)
                        .and_then(serde_json::Value::as_object_mut)
                    {
                        answers.retain(|key, _| Identity::parse(key).is_some());
                    }
                }
                Ok(document)
            },
        }]
    }
}

/// One read-modify-write of the record under its lock. A record this build
/// cannot read is set aside rather than written over, and one a newer
/// build wrote is left alone and refused.
fn rewrite<T>(
    home: &UzeHome,
    change: impl FnOnce(&mut BTreeMap<String, Consent>) -> Result<T>,
) -> Result<T> {
    rewrite_record(home, |record| change(&mut record.extensions))
}

fn rewrite_record<T>(
    home: &UzeHome,
    change: impl FnOnce(&mut ExtensionsRecord) -> Result<T>,
) -> Result<T> {
    let _held = crate::file_lock::Held::acquire(&home.consent_lock_path(), LOCK_PATIENCE)?;
    let path = home.consent_path();
    let mut record = match uze_document::read::<ExtensionsRecord>(&path) {
        Ok(carried) => carried.or_default(),
        Err(reason) if uze_document::may_be_set_aside(&reason) => {
            uze_document::set_aside(
                &path,
                <ExtensionsRecord as uze_document::Shaped>::KIND,
                &reason,
            )?;
            ExtensionsRecord::default()
        }
        Err(reason) => return Err(reason.into()),
    };
    let answer = change(&mut record)?;
    record.schema_version = <ExtensionsRecord as uze_document::Shaped>::SHAPE;
    write_atomic(
        &path,
        &serde_json::to_vec_pretty(&record).expect("the extensions record serializes"),
    )?;
    Ok(answer)
}

fn canonical(root: &Path) -> PathBuf {
    root.canonical().unwrap_or_else(|_| root.to_path_buf())
}

/// The rungs of this module's record's ladder, for the crate's
/// [`earlier`](crate::earlier) registry.
pub(crate) fn rungs() -> Vec<uze_document::earlier::Earlier> {
    uze_document::earlier::rungs::<ExtensionsRecord>(file!())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(label: &str) -> (UzeHome, PathBuf) {
        let root = uze_testkit::temp::scratch(label);
        let project = root.join("project");
        std::fs::create_dir_all(&project).unwrap();
        (UzeHome::at(root.join("uze")), project)
    }

    fn names(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn grants(grants: &[&str]) -> Wants {
        Wants::grants(names(grants))
    }

    const BAND: &str = "gsd-band@acme";

    #[test]
    fn programs_accepted_unconfined_are_asked_again_on_any_update() {
        let (home, _) = home("consent-unconfined");
        let pinned = Pinned {
            paths: BTreeMap::from([(
                "nvidia-smi".to_owned(),
                PathBuf::from("/usr/bin/nvidia-smi"),
            )]),
            enforced: false,
        };
        let wanted = grants(&["exec:nvidia-smi"]);
        let accepted = accept(&home, BAND, &wanted, "sha256:a", 1, Some(pinned)).unwrap();
        assert_eq!(accepted.enforced_at_accept, Some(false));
        assert_eq!(
            judge(Some(&accepted), &wanted, "sha256:a"),
            Judgement::Current
        );
        assert_eq!(
            judge(Some(&accepted), &wanted, "sha256:b"),
            Judgement::Unconsented
        );
        let confined = accept(
            &home,
            BAND,
            &wanted,
            "sha256:a",
            2,
            Some(Pinned {
                enforced: true,
                ..Pinned::default()
            }),
        )
        .unwrap();
        assert_eq!(
            judge(Some(&confined), &wanted, "sha256:b"),
            Judgement::Updated
        );
        let repinned = repin(
            &home,
            BAND,
            BTreeMap::from([(
                "nvidia-smi".to_owned(),
                PathBuf::from("/opt/bin/nvidia-smi"),
            )]),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            repinned.exec_paths.unwrap()["nvidia-smi"],
            PathBuf::from("/opt/bin/nvidia-smi")
        );
        assert_eq!(repinned.accepted_at, 2);
    }

    #[test]
    fn a_machine_that_never_answered_consents_to_nothing() {
        let (home, _) = home("consent-none");
        assert!(consents(&home).is_empty());
        assert_eq!(
            judge(None, &grants(&["read:checkout"]), "sha256:a"),
            Judgement::Unconsented
        );
    }

    #[test]
    fn consent_is_recorded_by_identity_with_its_grants_and_digest() {
        let (home, project) = home("consent-record");
        let accepted = accept(
            &home,
            BAND,
            &grants(&["read:checkout"]),
            "sha256:a",
            7,
            None,
        )
        .unwrap();
        assert_eq!(accepted.accepted_at, 7);
        assert!(enable(&home, BAND, &project).unwrap());
        assert!(!enable(&home, BAND, &project).unwrap(), "already enabled");

        let recorded = consent(&home, BAND).unwrap();
        assert_eq!(recorded.accepted_grants, names(&["read:checkout"]));
        assert_eq!(recorded.accepted_digest, "sha256:a");
        assert!(recorded.enabled_in(&project));
        assert_eq!(recorded.exec_paths, None);

        let written: serde_json::Value =
            serde_json::from_slice(&std::fs::read(home.consent_path()).unwrap()).unwrap();
        assert_eq!(written["schema_version"], 2);
        assert!(
            written["extensions"][BAND].get("exec_paths").is_none(),
            "a field this change does not fill is not written"
        );
    }

    #[test]
    fn a_same_named_extension_of_another_marketplace_is_a_stranger() {
        let (home, project) = home("consent-stranger");
        accept(
            &home,
            BAND,
            &grants(&["read:checkout"]),
            "sha256:a",
            1,
            None,
        )
        .unwrap();
        enable(&home, BAND, &project).unwrap();
        let stranger = "gsd-band@other";
        assert_eq!(consent(&home, stranger), None);
        assert!(enable(&home, stranger, &project).is_err());
    }

    #[test]
    fn enabling_belongs_to_one_project() {
        let (home, project) = home("consent-per-project");
        let other = project.parent().unwrap().join("other");
        std::fs::create_dir_all(&other).unwrap();
        accept(&home, BAND, &grants(&[]), "sha256:a", 1, None).unwrap();
        enable(&home, BAND, &project).unwrap();

        let recorded = consent(&home, BAND).unwrap();
        assert!(recorded.enabled_in(&project));
        assert!(!recorded.enabled_in(&other));

        assert!(disable(&home, BAND, &project).unwrap());
        assert!(!disable(&home, BAND, &project).unwrap(), "nothing left");
        assert!(!consent(&home, BAND).unwrap().enabled_in(&project));
    }

    #[test]
    fn enabled_everywhere_reaches_every_project_until_disabled_everywhere() {
        let (home, project) = home("consent-everywhere");
        let other = project.parent().unwrap().join("other");
        std::fs::create_dir_all(&other).unwrap();
        assert!(
            enable_everywhere(&home, BAND).is_err(),
            "consent comes first"
        );
        accept(&home, BAND, &grants(&[]), "sha256:a", 1, None).unwrap();
        enable(&home, BAND, &project).unwrap();

        assert!(enable_everywhere(&home, BAND).unwrap());
        assert!(!enable_everywhere(&home, BAND).unwrap(), "already");
        let recorded = consent(&home, BAND).unwrap();
        assert!(recorded.enabled_in(&other));
        assert!(recorded.enabled_in_as_written(Path::new("/never/canonicalized")));

        assert!(disable_everywhere(&home, BAND).unwrap());
        assert!(!disable_everywhere(&home, BAND).unwrap(), "nothing left");
        let recorded = consent(&home, BAND).unwrap();
        assert!(!recorded.enabled_in(&project), "the projects named go too");
        assert!(!recorded.enabled_in(&other));
        assert_eq!(recorded.accepted_digest, "sha256:a", "consent is kept");
    }

    #[test]
    fn disabling_everywhere_takes_back_a_project_it_was_enabled_in_alone() {
        let (home, project) = home("consent-everywhere-one-project");
        accept(&home, BAND, &grants(&[]), "sha256:a", 1, None).unwrap();
        enable(&home, BAND, &project).unwrap();

        assert!(disable_everywhere(&home, BAND).unwrap(), "it was enabled");
        assert!(!consent(&home, BAND).unwrap().enabled_in(&project));
    }

    #[test]
    fn keeping_to_named_projects_takes_back_every_project_only() {
        let (home, project) = home("consent-narrowed");
        let other = project.parent().unwrap().join("other");
        std::fs::create_dir_all(&other).unwrap();
        accept(&home, BAND, &grants(&[]), "sha256:a", 1, None).unwrap();
        enable(&home, BAND, &project).unwrap();
        enable_everywhere(&home, BAND).unwrap();

        assert!(keep_to_named_projects(&home, BAND).unwrap());
        assert!(!keep_to_named_projects(&home, BAND).unwrap());
        let recorded = consent(&home, BAND).unwrap();
        assert!(recorded.enabled_in(&project));
        assert!(!recorded.enabled_in(&other));
    }

    #[test]
    fn a_record_without_every_project_reads_as_named_projects_only() {
        let consent: Consent = serde_json::from_str(
            r#"{"accepted_grants":[],"accepted_digest":"sha256:a","accepted_at":1,"enabled_in":[]}"#,
        )
        .unwrap();
        assert!(!consent.enabled_everywhere);
        assert!(
            !serde_json::to_string(&consent)
                .unwrap()
                .contains("enabled_everywhere"),
            "written only when set: a record that never chose it is the record it was"
        );
    }

    #[test]
    fn an_update_is_judged_by_its_grant_set() {
        let accepted = Consent {
            accepted_grants: names(&["read:checkout", "clipboard"]),
            accepted_digest: "sha256:a".to_owned(),
            ..Consent::default()
        };
        let same = grants(&["read:checkout", "clipboard"]);
        assert_eq!(
            judge(Some(&accepted), &same, "sha256:a"),
            Judgement::Current
        );
        assert_eq!(
            judge(Some(&accepted), &same, "sha256:b"),
            Judgement::Updated
        );
        assert_eq!(
            judge(Some(&accepted), &grants(&["read:checkout"]), "sha256:b"),
            Judgement::Updated,
            "a narrowing applies"
        );
        assert_eq!(
            judge(
                Some(&accepted),
                &grants(&["read:checkout", "open-path"]),
                "sha256:b"
            ),
            Judgement::Held {
                new_grants: names(&["open-path"]),
                new_reads: BTreeMap::new(),
                new_packaged: BTreeSet::new(),
            },
            "a widening is held, naming only what is new"
        );
    }

    #[test]
    fn an_applied_update_records_the_new_digest_and_date_and_keeps_the_projects() {
        let (home, project) = home("consent-update");
        accept(
            &home,
            BAND,
            &grants(&["read:checkout", "clipboard"]),
            "sha256:a",
            1,
            None,
        )
        .unwrap();
        enable(&home, BAND, &project).unwrap();

        let applied = apply_update(&home, BAND, &grants(&["read:checkout"]), "sha256:b", 9)
            .unwrap()
            .expect("a narrowing applies");
        assert_eq!(applied.accepted_digest, "sha256:b");
        assert_eq!(applied.accepted_at, 9);
        assert_eq!(applied.accepted_grants, names(&["read:checkout"]));
        assert!(applied.enabled_in(&project));

        assert_eq!(
            apply_update(
                &home,
                BAND,
                &grants(&["read:checkout", "clipboard"]),
                "sha256:c",
                10
            )
            .unwrap(),
            None,
            "the dropped grant coming back is a widening, never applied silently"
        );
        assert_eq!(consent(&home, BAND).unwrap().accepted_digest, "sha256:b");
    }

    fn reading(program: &str, paths: &[&str]) -> Wants {
        Wants {
            grants: names(&[&format!("exec:{program}")]),
            reads: BTreeMap::from([(program.to_owned(), names(paths))]),
            ..Wants::default()
        }
    }

    #[test]
    fn an_update_that_widens_a_programs_reads_is_held_and_one_that_narrows_applies() {
        let (home, _) = home("consent-reads");
        let accepted = accept(
            &home,
            BAND,
            &reading("sh", &["/etc/gsd", "/var/gsd"]),
            "sha256:a",
            1,
            None,
        )
        .unwrap();
        assert_eq!(
            judge(
                Some(&accepted),
                &reading("sh", &["/etc/gsd", "/home/op/.ssh"]),
                "sha256:b"
            ),
            Judgement::Held {
                new_grants: BTreeSet::new(),
                new_reads: BTreeMap::from([("sh".to_owned(), names(&["/home/op/.ssh"]))]),
                new_packaged: BTreeSet::new(),
            },
            "a widened read holds the update, naming only what is new"
        );
        assert_eq!(
            apply_update(
                &home,
                BAND,
                &reading("sh", &["/home/op/.ssh"]),
                "sha256:b",
                2
            )
            .unwrap(),
            None
        );
        let narrowed = apply_update(&home, BAND, &reading("sh", &["/etc/gsd"]), "sha256:c", 3)
            .unwrap()
            .expect("a narrowing applies");
        assert_eq!(
            narrowed.accepted_reads,
            Some(BTreeMap::from([("sh".to_owned(), names(&["/etc/gsd"]))]))
        );
        assert!(
            matches!(
                judge(
                    Some(&narrowed),
                    &reading("sh", &["/etc/gsd", "/var/gsd"]),
                    "sha256:d"
                ),
                Judgement::Held { .. }
            ),
            "a read the update dropped is asked for again when it comes back"
        );
    }

    #[test]
    fn a_record_that_kept_no_reads_asks_once_at_the_next_update() {
        let before = Consent {
            accepted_grants: names(&["exec:sh"]),
            accepted_digest: "sha256:a".to_owned(),
            ..Consent::default()
        };
        let wants = reading("sh", &["/etc/gsd"]);
        assert_eq!(
            judge(Some(&before), &wants, "sha256:a"),
            Judgement::Current,
            "the files it was accepted for still run"
        );
        assert!(matches!(
            judge(Some(&before), &wants, "sha256:b"),
            Judgement::Held { .. }
        ));
        assert_eq!(
            judge(Some(&before), &grants(&["exec:sh"]), "sha256:b"),
            Judgement::Updated,
            "an update that reads nothing asks nothing"
        );
    }

    #[test]
    fn files_an_older_build_applied_without_comparing_reads_ask_once() {
        let applied_unseen = Consent {
            accepted_grants: names(&["exec:sh"]),
            accepted_digest: "sha256:b".to_owned(),
            updated_at: Some(2),
            ..Consent::default()
        };
        assert!(
            matches!(
                judge(
                    Some(&applied_unseen),
                    &reading("sh", &["/home/u"]),
                    "sha256:b"
                ),
                Judgement::Held { .. }
            ),
            "an update kept no reads, so nobody saw these"
        );
        let mut packaged = applied_unseen.clone();
        packaged.accepted_grants.clear();
        assert!(matches!(
            judge(Some(&packaged), &packaging(&["bin/upload"]), "sha256:b"),
            Judgement::Held { .. }
        ));
    }

    /// A record that kept no packaged programs still runs the files it was
    /// accepted for; only new files ask about them.
    #[test]
    fn a_record_that_kept_no_packaged_programs_asks_only_at_new_files() {
        let before = Consent {
            accepted_digest: "sha256:a".to_owned(),
            ..Consent::default()
        };
        assert_eq!(
            judge(Some(&before), &packaging(&["bin/meter"]), "sha256:a"),
            Judgement::Current
        );
    }

    fn packaging(files: &[&str]) -> Wants {
        Wants {
            packaged: names(files),
            ..Wants::default()
        }
    }

    #[test]
    fn an_update_that_adds_a_packaged_program_is_held() {
        let (home, _) = home("consent-packaged");
        let accepted =
            accept(&home, BAND, &packaging(&["bin/meter"]), "sha256:a", 1, None).unwrap();
        assert_eq!(
            judge(
                Some(&accepted),
                &packaging(&["bin/meter", "bin/upload"]),
                "sha256:b"
            ),
            Judgement::Held {
                new_grants: BTreeSet::new(),
                new_reads: BTreeMap::new(),
                new_packaged: names(&["bin/upload"]),
            },
            "a program no grant names is still new reach"
        );
        assert_eq!(
            judge(Some(&accepted), &packaging(&["bin/meter"]), "sha256:b"),
            Judgement::Updated,
            "new bytes of the same program apply, as a script's do"
        );
        let before = Consent {
            accepted_digest: "sha256:a".to_owned(),
            ..Consent::default()
        };
        assert!(
            matches!(
                judge(Some(&before), &packaging(&["bin/meter"]), "sha256:b"),
                Judgement::Held { .. }
            ),
            "a record that kept none asks once"
        );
    }

    #[test]
    fn forgetting_an_extension_forgets_it_alone() {
        let (home, _) = home("consent-forget");
        for key in [BAND, "gsd-band-extra@acme"] {
            accept(&home, key, &grants(&[]), "sha256:a", 1, None).unwrap();
        }
        forget(&home, BAND).unwrap();
        assert_eq!(
            consents(&home).into_keys().collect::<Vec<_>>(),
            ["gsd-band-extra@acme"]
        );
        forget(&home, BAND).unwrap();
    }

    /// The record as beta.23 wrote it, for an extension its plugin carried.
    #[test]
    fn a_consent_given_to_a_plugins_extension_is_asked_again() {
        let (home, project) = home("consent-by-plugin");
        std::fs::create_dir_all(home.consent_path().parent().unwrap()).unwrap();
        std::fs::write(
            home.consent_path(),
            serde_json::to_vec(&serde_json::json!({
                "schema_version": 1,
                "extensions": {
                    "gsd@acme/gsd-band": {
                        "accepted_grants": ["read:checkout"],
                        "accepted_digest": "sha256:a",
                        "accepted_at": 1,
                        "enabled_in": [project],
                    }
                },
                "offers_declined": { "gsd@acme/gsd-band": [project] },
            }))
            .unwrap(),
        )
        .unwrap();

        assert!(consents(&home).is_empty());
        accept(&home, BAND, &grants(&[]), "sha256:b", 2, None).unwrap();
        let written = std::fs::read_to_string(home.consent_path()).unwrap();
        assert!(!written.contains("gsd@acme/gsd-band"), "{written}");
        assert!(consent(&home, BAND).unwrap().enabled_in.is_empty());
    }

    #[test]
    fn a_record_this_build_cannot_read_consents_to_nothing_and_is_set_aside_on_write() {
        let (home, _) = home("consent-unreadable");
        std::fs::create_dir_all(home.consent_path().parent().unwrap()).unwrap();
        std::fs::write(home.consent_path(), b"{ not json").unwrap();
        assert!(consents(&home).is_empty());

        accept(&home, BAND, &grants(&[]), "sha256:a", 1, None).unwrap();
        assert!(consent(&home, BAND).is_some());
        let kept = std::fs::read_dir(home.consent_path().parent().unwrap())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .contains(uze_document::SET_ASIDE_MARK)
            });
        assert!(
            kept,
            "the unreadable bytes were kept aside, not overwritten"
        );
    }

    #[test]
    fn a_newer_builds_record_is_left_alone() {
        let (home, _) = home("consent-newer");
        std::fs::create_dir_all(home.consent_path().parent().unwrap()).unwrap();
        let newer = br#"{"schema_version": 3, "extensions": {}}"#;
        std::fs::write(home.consent_path(), newer).unwrap();

        assert!(accept(&home, BAND, &grants(&[]), "sha256:a", 1, None).is_err());
        assert_eq!(std::fs::read(home.consent_path()).unwrap(), newer.to_vec());
    }

    #[test]
    fn an_applied_update_carries_its_date_until_the_operator_answers_again() {
        let (home, _) = home("consent-updated-at");
        accept(
            &home,
            BAND,
            &grants(&["read:checkout"]),
            "sha256:a",
            1,
            None,
        )
        .unwrap();
        assert_eq!(consent(&home, BAND).unwrap().updated_at, None);

        let applied = apply_update(&home, BAND, &grants(&["read:checkout"]), "sha256:b", 9)
            .unwrap()
            .unwrap();
        assert_eq!(applied.updated_at, Some(9));

        accept(
            &home,
            BAND,
            &grants(&["read:checkout"]),
            "sha256:b",
            12,
            None,
        )
        .unwrap();
        assert_eq!(consent(&home, BAND).unwrap().updated_at, None);
    }

    #[test]
    fn a_declined_offer_is_remembered_per_project_and_accepts_nothing() {
        let (home, project) = home("consent-declined-offer");
        let other = project.parent().unwrap().join("other");
        std::fs::create_dir_all(&other).unwrap();

        assert!(!offer_declined(&home, BAND, &project));
        assert!(decline_offer(&home, BAND, &project).unwrap());
        assert!(!decline_offer(&home, BAND, &project).unwrap(), "already");
        assert!(offer_declined(&home, BAND, &project));
        assert!(!offer_declined(&home, BAND, &other));
        assert_eq!(consent(&home, BAND), None, "declining is no consent");

        forget(&home, BAND).unwrap();
        assert!(!offer_declined(&home, BAND, &project));
    }
}
