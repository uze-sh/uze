//! Whether an extension may show a page of a site, asked when it is about
//! to: what the workspace drew a link from is some seconds old by then.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use uze_contract::{Grant, Identity};
use uze_workspace::extensions::consent::{self, Judgement};

use super::consent::weighed;
use crate::application::services::Extensions;

/// How long an opening waits on a record another process is rewriting. A
/// page that comes long after the press is one nobody is expecting.
const PATIENCE: Duration = Duration::from_millis(500);

/// Whether a page of a site may open, or what stands in its way.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SiteAnswer {
    MayOpen,
    /// The extension does not want the site.
    NotAllowed,
    /// Nothing is accepted of the extension.
    Undecided,
    /// An update wants more than was accepted.
    Held,
    NotEnabledHere,
    /// What the operator answered, or the extension itself, could not be
    /// read.
    Unreadable,
}

impl Extensions<'_> {
    /// Whether `identity` may show a page of `host` from `place`, by what is
    /// recorded and installed now. Writes nothing.
    #[tracing::instrument(name = "extensions.may_open", skip_all, fields(extension = %identity))]
    pub fn may_open(&self, identity: &Identity, place: &Path, host: &str) -> SiteAnswer {
        let key = identity.to_string();
        let recorded = match consent::settled_consent(&self.0.home, &key, PATIENCE) {
            Ok(Some(recorded)) => recorded,
            Ok(None) => return SiteAnswer::Undecided,
            Err(_) => return SiteAnswer::Unreadable,
        };
        match self.disabled() {
            Ok(off) if off.contains(&key) => return SiteAnswer::NotEnabledHere,
            Ok(_) => {}
            Err(_) => return SiteAnswer::Unreadable,
        }
        let Ok(load) = self.load_identity(identity) else {
            return SiteAnswer::Unreadable;
        };
        let manifest = &load.compiled.manifest;
        if !manifest.sites().contains(host) {
            return SiteAnswer::NotAllowed;
        }
        match weighed(&load, Some(&recorded)) {
            Judgement::Unconsented => SiteAnswer::Undecided,
            Judgement::Held { .. } => SiteAnswer::Held,
            Judgement::Current | Judgement::Updated if recorded.enabled_in(place) => {
                SiteAnswer::MayOpen
            }
            Judgement::Current | Judgement::Updated => SiteAnswer::NotEnabledHere,
        }
    }

    /// The sites that stand accepted for `identity` as it is installed now,
    /// for what draws its links: none while an update of it is held. Where it
    /// is enabled is asked apart.
    pub fn sites_accepted(&self, identity: &Identity) -> BTreeSet<String> {
        let Some(recorded) = self.consent_record(identity) else {
            return BTreeSet::new();
        };
        // Asked of everything installed at each discovery, and most of it
        // opens no page: its files are read only when it may.
        let opens = |name: &String| name.starts_with(Grant::OPEN_URL);
        if !recorded.accepted_grants.iter().any(opens) {
            return BTreeSet::new();
        }
        self.load_identity(identity)
            .ok()
            .filter(|load| {
                matches!(
                    weighed(load, Some(&recorded)),
                    Judgement::Current | Judgement::Updated
                )
            })
            .map(|load| load.compiled.manifest.sites())
            .unwrap_or_default()
    }
}
