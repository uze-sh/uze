//! The workspace's extensions as this machine has them: which ones the
//! operator switched off, the declared ones installed here — how each comes
//! and goes, where its files are and what they compile to — what the operator
//! accepted for each and where it is enabled, the checkout one may
//! read, and the runner that answers their sources. What an extension draws is the client's.

use std::collections::BTreeSet;

use uze_core::Result;

use uze_workspace::extensions;

use super::services::Extensions;

mod checked;
mod checkout;
mod compiled;
mod consent;
mod costs;
mod fetch;
mod install;
mod installed;
mod mcp;
mod place;
mod preferences;
mod program;
mod reach;
mod report;
mod runner;
mod runs;
mod site;
mod summary;
mod warrant;
mod watch;

pub use checked::{CheckedExtension, Overlay};
pub use checkout::{ExtensionCheckout, NEEDS_A_CHECKOUT, NotACheckout, needs_a_checkout};
pub(crate) use compiled::CompiledViews;
pub use compiled::{ExtensionLoad, FIXTURE_LIMIT, SourceData, extension_stamp};
pub use consent::{
    Asker, Consented, ExtensionConsent, ExtensionStanding, ExtensionState, ProgramPin, Switched,
    confinement, enabled_per_project,
};
pub use costs::{MeasuredCost, MeasuredCosts, bytes_text};
pub use installed::InstalledExtension;
pub(crate) use mcp::DeliveredPackages;
pub use place::ExtensionPlace;
pub(crate) use program::{ExtensionPictures, ExtensionScratch};
use reach::CheckoutReach;
pub use report::{
    ExtensionCondition, ExtensionReport, PreferenceRow, grant_meaning, secrets_kept_in,
};
pub use runner::ExtensionRunner;
pub use runs::{ExtensionCost, ExtensionRun, MEMORY_TARGET, P95_TARGET, RunOutcome};
pub use site::SiteRefused;
pub use summary::ExtensionSummary;
pub use watch::{WATCH_DEPTH, WATCH_ENTRIES, paths_digest};

/// How long what a person asked for waits on another mutation: opening the
/// workspace brings its plugins up to date behind the first frame, and an
/// offer can be answered while it does.
pub(crate) const UPKEEP_PATIENCE: std::time::Duration = std::time::Duration::from_secs(30);

impl Extensions<'_> {
    /// The ids switched off; empty until the operator switches one off.
    #[tracing::instrument(name = "extensions.disabled", skip_all, err)]
    pub fn disabled(&self) -> Result<BTreeSet<String>> {
        extensions::disabled(&self.0.home)
    }

    #[tracing::instrument(name = "extensions.set_enabled", skip_all, fields(id, enabled), err)]
    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<()> {
        extensions::set_enabled(&self.0.home, id, enabled)
    }
}

#[cfg(test)]
mod tests {
    use crate::UzeApplication;

    /// A built-in extension switched off is among those disabled until it
    /// is switched on again.
    #[test]
    fn an_extension_switched_off_is_disabled_until_switched_on() {
        let root = uze_testkit::temp::scratch("extensions-switch");
        let app = UzeApplication::new(uze_core::UzeHome::at(root.join("uze")), Vec::new());
        let extensions = app.extensions();
        assert!(!extensions.disabled().unwrap().contains("focus"));

        extensions.set_enabled("focus", false).unwrap();
        assert_eq!(
            extensions
                .disabled()
                .unwrap()
                .into_iter()
                .collect::<Vec<_>>(),
            ["architect", "focus"]
        );
        extensions.set_enabled("focus", true).unwrap();
        assert!(!extensions.disabled().unwrap().contains("focus"));
        let _ = std::fs::remove_dir_all(root);
    }

    /// The bits ship on, and are switched off through the same path
    /// architect is switched on.
    #[test]
    fn the_bits_ship_on_and_switch_off_like_any_built_in() {
        let root = uze_testkit::temp::scratch("extensions-bits");
        let app = UzeApplication::new(uze_core::UzeHome::at(root.join("uze")), Vec::new());
        let extensions = app.extensions();
        assert!(!extensions.disabled().unwrap().contains("bits"));
        extensions.set_enabled("bits", false).unwrap();
        assert!(extensions.disabled().unwrap().contains("bits"));
        let written = std::fs::read_to_string(root.join("uze/config.toml")).unwrap();
        assert!(written.contains("bits = false"), "{written}");
        let _ = std::fs::remove_dir_all(root);
    }
}
