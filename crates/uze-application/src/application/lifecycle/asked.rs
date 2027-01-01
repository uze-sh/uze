//! Who asked for a plugin. The rules of the ones a person named to `uze add`
//! reach every checkout of no solution; one that only a project or a
//! solution declared brings its own nowhere else.

use uze_core::{Result, persistence::MutationLock, store::PackageId};

use crate::application::services::Plugins;
use crate::application::{AddPluginReport, UzeApplication};

impl Plugins<'_> {
    /// Runs `install`, which installs the `plugin@marketplace` a person
    /// named, and keeps that they did. One that was installed and not
    /// delivered everywhere was asked for all the same.
    #[tracing::instrument(name = "plugins.asked_for", skip_all, err, fields(plugin, marketplace))]
    pub fn asked_for(
        &self,
        plugin: &str,
        marketplace: &str,
        install: impl FnOnce() -> Result<AddPluginReport>,
    ) -> Result<AddPluginReport> {
        let id = PackageId::from_marketplace_plugin(marketplace, plugin, self.0.home.root())?;
        let held = |app: &UzeApplication| app.store.package(&id).is_ok();
        let held_before = held(self.0);
        let installed = install();
        if installed.is_ok() || (!held_before && held(self.0)) {
            let _mutation = MutationLock::acquire(&self.0.home)?;
            self.0.record_asked_by_person(&id);
        }
        installed
    }
}

impl UzeApplication {
    /// Keeps that a person asked for `id`, under the caller's mutation lock.
    /// The plugin is installed either way, so what cannot be kept is logged
    /// and costs its rules outside the projects that declare it.
    pub(super) fn record_asked_by_person(&self, id: &PackageId) {
        match self.store.record_asked_by_person(id) {
            Ok(()) => self.bring_rule_folders_in_step(),
            Err(error) => {
                tracing::warn!(package = id.as_str(), %error, "who asked for the plugin went unrecorded");
            }
        }
    }
}
