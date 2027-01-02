//! Installing, updating and removing an extension, which the workspace alone
//! does: no harness is handed one, so none of it reaches the package
//! manager's store, its receipts or its delivery.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use uze_contract::Identity;
use uze_core::acquisition::marketplace::{Kind, MarketplaceRepository};
use uze_core::capability::extension::{self, Loaded};
use uze_core::persistence::MutationLock;
use uze_core::{MaterializedPackage, PackageSource, Result, UzeError};
use uze_workspace::extensions::installed;

use super::UPKEEP_PATIENCE;
use super::consent::refusal;
use crate::application::BUILT_IN_MARKETPLACE;
use crate::application::marketplace::{MarketplaceRequest, MirrorAt, RECENT};
use crate::application::services::Extensions;
use crate::bootstrap;

impl Extensions<'_> {
    /// Installs `extension` from its marketplace, as its catalogue was last
    /// listed. Runs nothing of it and records no consent: it stands in the
    /// Marketplace, off, until the operator answers for what it wants.
    #[tracing::instrument(name = "extensions.install", skip_all, fields(extension = %extension), err)]
    pub fn install(&self, extension: &Identity) -> Result<()> {
        self.put(extension, Some(RECENT))
    }

    /// [`Self::install`] of one the project rooted at `project` recommends,
    /// from the marketplace that project declares: registered first, where
    /// this machine does not know it.
    #[tracing::instrument(name = "extensions.install_recommended", skip_all, fields(extension = %extension), err)]
    pub fn install_recommended(&self, extension: &Identity, project: &Path) -> Result<()> {
        self.0
            .project()
            .register_declared(project, &extension.marketplace)?;
        self.install(extension)
    }

    /// Brings `extension` to what its marketplace offers now. What was
    /// accepted for it is judged against the new files where it next runs.
    #[tracing::instrument(name = "extensions.update", skip_all, fields(extension = %extension), err)]
    pub fn update(&self, extension: &Identity) -> Result<()> {
        if self.provenance_of(extension).is_none() {
            return Err(not_installed(extension));
        }
        self.put(extension, None)
    }

    /// Takes `extension` off this machine with everything kept about it:
    /// what was accepted, its secrets and what it remembered.
    #[tracing::instrument(name = "extensions.remove", skip_all, fields(extension = %extension), err)]
    pub fn remove(&self, extension: &Identity) -> Result<()> {
        let _mutation = MutationLock::acquire_within(&self.0.home, UPKEEP_PATIENCE)?;
        self.remove_held(extension)
    }

    /// Every extension of `marketplace` this machine keeps anything about,
    /// installed or not.
    pub(crate) fn kept_from(&self, marketplace: &str) -> Result<BTreeSet<Identity>> {
        uze_workspace::extensions::kept_from(&self.0.home, marketplace)
    }

    /// [`Self::remove`] under a mutation lock the caller holds.
    pub(crate) fn remove_held(&self, extension: &Identity) -> Result<()> {
        // Off the list only once nothing is kept: a secret the keychain
        // refuses to let go of leaves it there to be removed again, and bytes
        // no list names are inert.
        uze_workspace::extensions::forget(&self.0.home, extension)?;
        installed::forget(&self.0.home, extension)?;
        remove_dir(&self.0.home.extension_dir(extension))
    }

    fn put(&self, extension: &Identity, recent: Option<Duration>) -> Result<()> {
        self.0.begin_operation();
        // Outside the mutation lock: it may reach the network, and what it
        // writes is scratch nobody else can see.
        let (repository, materialized) = self.materialized(extension, recent)?;
        let loaded = self.checked(extension, materialized.root())?;
        let _mutation = MutationLock::acquire_within(&self.0.home, UPKEEP_PATIENCE)?;
        let recorded = installed::repositories(&self.0.home)?;
        if !recorded
            .get(extension)
            .is_some_and(|recorded| repository.is(recorded))
        {
            uze_workspace::extensions::forget(&self.0.home, extension)?;
        }
        // The bytes that were read and compiled, never a second copy of the
        // directory: what consent is asked over is what was checked here.
        let installing = self.0.home.installing_dir(extension);
        remove_dir(&installing)?;
        let (staged, replaced) = (installing.join("new"), installing.join("replaced"));
        for path in loaded.paths() {
            write_file(&staged.join(path), loaded.bytes(path).unwrap_or_default())?;
        }
        let dir = self.0.home.extension_dir(extension);
        if let Some(parent) = dir.parent() {
            fs::create_dir_all(parent).map_err(UzeError::write(parent))?;
        }
        // Aside in one rename and deleted last, so one that cannot be moved
        // or deleted is never left with half its files.
        if dir.exists() {
            fs::rename(&dir, &replaced).map_err(UzeError::write(&dir))?;
        }
        if let Err(refused) = fs::rename(&staged, &dir) {
            let _ = fs::rename(&replaced, &dir);
            return Err(UzeError::write(&dir)(refused));
        }
        installed::record(
            &self.0.home,
            extension,
            &repository.identity,
            materialized.provenance().clone(),
        )?;
        // What stays is scratch, emptied by the next install of it.
        let _ = remove_dir(&installing);
        Ok(())
    }

    fn materialized(
        &self,
        extension: &Identity,
        recent: Option<Duration>,
    ) -> Result<(MarketplaceRepository, MaterializedPackage)> {
        let marketplace = &extension.marketplace;
        if marketplace == BUILT_IN_MARKETPLACE {
            return Ok((
                MarketplaceRepository::built_in(),
                bootstrap::materialize(Kind::Extension, &extension.id)?,
            ));
        }
        let record = uze_core::state::marketplace_get(&self.0.home, marketplace)?
            .ok_or_else(|| UzeError::UnknownMarketplace(marketplace.clone()))?;
        // A directory is listed as it is now, not as its mirror was fetched.
        let recent = recent.filter(|_| !matches!(record.source, PackageSource::Local { .. }));
        let request = MarketplaceRequest::of(&record.source)?;
        let materialized = request.materialize(
            Kind::Extension,
            &extension.id,
            MirrorAt {
                home: &self.0.home,
                marketplace,
                recent,
                fetched: &self.0.mirrors_fetched,
                catalogues: &self.0.marketplace_catalogues,
            },
        )?;
        Ok((request.repository, materialized))
    }

    /// The files of `extension` in `dir`, when they make one this build runs
    /// under the name its marketplace offers it by.
    fn checked(&self, extension: &Identity, dir: &Path) -> Result<Loaded> {
        let loaded = Loaded::read(dir)
            .map_err(|refused| refusal(format!("{extension} cannot be installed: {refused}")))?;
        extension::compile_loaded(extension.clone(), &loaded).map_err(|problems| {
            let first = problems
                .first()
                .map(ToString::to_string)
                .unwrap_or_default();
            refusal(format!("{extension} cannot be installed: {first}"))
        })?;
        Ok(loaded)
    }
}

/// What is said of an extension asked about that is not on this machine.
pub(super) fn not_installed(extension: &Identity) -> UzeError {
    refusal(format!("{extension} is not installed"))
}

fn remove_dir(dir: &Path) -> Result<()> {
    match fs::remove_dir_all(dir) {
        Err(source) if source.kind() != std::io::ErrorKind::NotFound => {
            Err(UzeError::write(dir)(source))
        }
        _ => Ok(()),
    }
}

/// Writes one file, runnable when its first line says it is: what was read
/// holds no mode.
fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(UzeError::write(parent))?;
    }
    fs::write(path, bytes).map_err(UzeError::write(path))?;
    if bytes.starts_with(b"#!") {
        uze_platform::executable::make_runnable(path).map_err(UzeError::write(path))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::Duration;

    use uze_contract::Identity;
    use uze_core::UzeHome;
    use uze_core::acquisition::ResolvedSource;
    use uze_core::persistence::MutationLock;

    use crate::{Asker, UzeApplication};

    const BAND: &str = "gsd-band@studio";

    /// A machine that added the marketplace `studio`, which offers the
    /// fixtures `gsd-band` and `gsd-panel`.
    struct Studio {
        app: UzeApplication,
        market: PathBuf,
    }

    impl Studio {
        fn new(label: &str) -> Self {
            let root = uze_testkit::temp::scratch(label);
            let market = root.join("market");
            uze_testkit::marketplace::stage_extensions(
                &market,
                "studio",
                &["gsd-band", "gsd-panel"],
            );
            let app = UzeApplication::new(UzeHome::at(root.join("uze")), Vec::new());
            app.marketplace()
                .add(&market.display().to_string())
                .unwrap();
            Self { app, market }
        }

        fn home(&self) -> &UzeHome {
            &self.app.home
        }

        /// The band's `file` in the marketplace now reads `text`, committed.
        fn releases(&self, file: &str, text: &str) {
            fs::write(self.market.join("extensions/gsd-band").join(file), text).unwrap();
            uze_testkit::git::commit_everything_in(&self.market);
        }

        fn installed_text(&self, file: &str) -> String {
            fs::read_to_string(self.home().extension_dir(&band()).join(file)).unwrap()
        }

        /// Another repository offering a `gsd-band`, which this machine now
        /// knows by the same name: the record of the first is gone.
        fn renamed_to_another(&mut self) {
            let other = self.market.with_file_name("other");
            uze_testkit::marketplace::stage_extensions(&other, "studio", &["gsd-band"]);
            fs::remove_file(self.home().marketplaces_path()).unwrap();
            self.app = UzeApplication::new(UzeHome::at(self.home().root()), Vec::new());
            self.app
                .marketplace()
                .add(&other.display().to_string())
                .unwrap();
            self.market = other;
        }

        /// Writes what the band would have kept for the machine.
        fn remembers(&self) -> PathBuf {
            let store = self.home().extension_store_path(&band(), None);
            fs::create_dir_all(store.parent().unwrap()).unwrap();
            fs::write(&store, "{}").unwrap();
            store
        }

        fn accept(&self) {
            let extensions = self.app.extensions();
            let shown = extensions.digest(&band()).unwrap();
            extensions
                .consent(&band(), &shown, Asker::Operator)
                .unwrap();
        }
    }

    fn band() -> Identity {
        Identity::parse(BAND).unwrap()
    }

    #[test]
    fn installing_records_where_it_came_from_and_accepts_nothing() {
        let studio = Studio::new("extension-install");
        studio.app.extensions().install(&band()).unwrap();

        let provenance = studio.app.extensions().provenance_of(&band()).unwrap();
        let head = uze_testkit::git::isolated_git_in(&studio.market, &["rev-parse", "HEAD"]);
        assert!(
            matches!(&provenance.resolved, ResolvedSource::Git { commit, .. } if commit == head.trim()),
            "{provenance:?}"
        );
        assert_eq!(studio.app.extensions().consent_record(&band()), None);
        assert!(
            studio.app.store.packages().unwrap().is_empty(),
            "the package manager's store never holds one"
        );
        assert!(
            uze_core::state::receipts(studio.home(), None)
                .unwrap()
                .is_empty()
        );
        assert!(!studio.home().installing_dir(&band()).exists());
    }

    /// A marketplace read where it is lists what its author just committed,
    /// so installing takes it from there too, however recently it was read.
    /// The workspace updates its own plugins as it opens, and an offer
    /// answered meanwhile is installed once that is over.
    #[test]
    fn an_install_asked_for_during_another_mutation_waits_for_it() {
        let studio = Studio::new("extension-install-waits");
        let held = MutationLock::acquire(studio.home()).unwrap();
        let upkeep = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(held);
        });

        studio.app.extensions().install(&band()).unwrap();

        upkeep.join().unwrap();
        assert_eq!(studio.app.extensions().installed().len(), 1);
    }

    #[test]
    fn one_committed_to_a_directory_a_moment_ago_is_installed() {
        let studio = Studio::new("extension-install-fresh");
        studio.app.extensions().install(&band()).unwrap();
        uze_testkit::marketplace::stage_extensions(
            &studio.market,
            "studio",
            &["gsd-band", "gsd-panel", "gsd-next"],
        );

        let next = Identity::parse("gsd-next@studio").unwrap();
        studio.app.extensions().install(&next).unwrap();

        assert_eq!(studio.app.extensions().installed().len(), 2);
    }

    #[test]
    fn one_declaring_another_id_than_its_entry_is_not_installed() {
        let studio = Studio::new("extension-install-mismatch");
        let manifest =
            fs::read_to_string(studio.market.join("extensions/gsd-band/extension.kdl")).unwrap();
        studio.releases(
            "extension.kdl",
            &manifest.replace("id \"gsd-band\"", "id \"gsd-panel\""),
        );

        let refused = studio
            .app
            .extensions()
            .install(&band())
            .unwrap_err()
            .to_string();

        assert!(refused.contains("offered as `gsd-band`"), "{refused}");
        assert!(studio.app.extensions().installed().is_empty());
        assert!(!studio.home().extension_dir(&band()).exists());
    }

    /// A file the new release dropped goes with the update, and what was
    /// accepted stays to be judged against the new files.
    #[test]
    fn updating_replaces_the_files_and_keeps_what_was_accepted() {
        let studio = Studio::new("extension-update");
        studio.releases("dropped.json", "{}");
        studio.app.extensions().install(&band()).unwrap();
        studio.accept();
        let accepted = studio.app.extensions().consent_record(&band());
        assert!(accepted.is_some());
        let state = studio.installed_text("state.uze");
        fs::remove_file(studio.market.join("extensions/gsd-band/dropped.json")).unwrap();
        studio.releases("state.uze", &format!("{state}\n"));

        studio.app.extensions().update(&band()).unwrap();

        assert_eq!(studio.installed_text("state.uze"), format!("{state}\n"));
        let dropped = studio.home().extension_dir(&band()).join("dropped.json");
        assert!(!dropped.exists());
        assert_eq!(studio.app.extensions().consent_record(&band()), accepted);
    }

    /// A release that does not compile leaves the one installed working.
    #[test]
    fn an_update_that_does_not_compile_leaves_what_is_installed() {
        let studio = Studio::new("extension-update-broken");
        studio.app.extensions().install(&band()).unwrap();
        let manifest = studio.installed_text("extension.kdl");
        studio.releases("extension.kdl", "protocol 1\n");

        assert!(studio.app.extensions().update(&band()).is_err());

        assert_eq!(studio.installed_text("extension.kdl"), manifest);
        assert_eq!(studio.app.extensions().installed().len(), 1);
    }

    #[test]
    fn only_an_installed_one_is_updated() {
        let studio = Studio::new("extension-update-absent");
        let refused = studio.app.extensions().update(&band()).unwrap_err();
        assert!(refused.to_string().contains("is not installed"));
        assert!(studio.app.extensions().installed().is_empty());
    }

    #[test]
    fn removing_forgets_it_and_leaves_the_other() {
        let studio = Studio::new("extension-remove");
        let panel = Identity::parse("gsd-panel@studio").unwrap();
        for extension in [&band(), &panel] {
            studio.app.extensions().install(extension).unwrap();
        }
        studio.accept();
        studio.remembers();

        studio.app.extensions().remove(&band()).unwrap();

        assert!(!studio.home().extension_dir(&band()).exists());
        assert!(!studio.home().extension_state_dir(&band()).exists());
        assert_eq!(studio.app.extensions().consent_record(&band()), None);
        let left: Vec<_> = studio.app.extensions().installed();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].identity, panel);
    }

    #[test]
    fn a_marketplace_leaving_takes_its_extensions_with_it() {
        let studio = Studio::new("extension-market-remove");
        studio.app.extensions().install(&band()).unwrap();
        studio.app.marketplace().remove("studio").unwrap();
        assert!(studio.app.extensions().installed().is_empty());
        assert!(!studio.home().extension_dir(&band()).exists());
    }

    #[test]
    fn a_marketplace_leaving_takes_what_was_kept_of_one_whose_files_are_gone() {
        let studio = Studio::new("extension-market-remove-gone");
        studio.app.extensions().install(&band()).unwrap();
        studio.accept();
        studio.remembers();
        fs::remove_dir_all(studio.home().extension_dir(&band())).unwrap();

        studio.app.marketplace().remove("studio").unwrap();

        assert_eq!(studio.app.extensions().consent_record(&band()), None);
        assert!(!studio.home().extension_state_dir(&band()).exists());
    }

    /// A marketplace's name is this machine's for a repository, and what was
    /// allowed and kept belongs to the repository.
    #[test]
    fn what_was_allowed_belongs_to_one_repository() {
        for bytes_gone in [false, true] {
            let mut studio = Studio::new("extension-repository");
            studio.app.extensions().install(&band()).unwrap();
            studio.accept();
            let store = studio.remembers();
            if bytes_gone {
                fs::remove_dir_all(studio.home().extension_dir(&band())).unwrap();
            }
            studio.renamed_to_another();

            studio.app.extensions().install(&band()).unwrap();

            assert_eq!(studio.app.extensions().consent_record(&band()), None);
            assert!(!store.exists());

            studio.accept();
            let store = studio.remembers();
            studio.app.extensions().update(&band()).unwrap();
            assert!(studio.app.extensions().consent_record(&band()).is_some());
            assert!(store.exists());
        }
    }

    /// Something kept that nothing says whose it was is nobody's.
    #[test]
    fn what_was_kept_with_no_record_of_its_repository_is_forgotten() {
        let studio = Studio::new("extension-unrecorded");
        studio.app.extensions().install(&band()).unwrap();
        studio.accept();
        fs::remove_file(studio.home().installed_extensions_path()).unwrap();

        studio.app.extensions().install(&band()).unwrap();

        assert_eq!(studio.app.extensions().consent_record(&band()), None);
    }

    /// An author publishing the directory they work in gives it a remote,
    /// and a link reads it from a checkout: the repository is the same one.
    #[test]
    fn a_directory_that_gains_a_remote_or_a_link_is_still_its_repository() {
        let studio = Studio::new("extension-remote");
        studio.app.extensions().install(&band()).unwrap();
        studio.accept();

        uze_testkit::git::isolated_git_in(
            &studio.market,
            &["remote", "add", "origin", "https://example.com/studio.git"],
        );
        studio.app.extensions().update(&band()).unwrap();
        assert!(studio.app.extensions().consent_record(&band()).is_some());

        studio
            .app
            .marketplace()
            .link("studio", &studio.market)
            .unwrap();
        studio.app.extensions().update(&band()).unwrap();
        assert!(studio.app.extensions().consent_record(&band()).is_some());
    }

    // Only where secrets are kept in a file, where a directory in its place
    // cannot be deleted: macOS and Windows keep them in a keychain.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn a_removal_a_secret_refuses_leaves_it_listed_to_be_removed_again() {
        let studio = Studio::new("extension-remove-refused");
        studio.app.extensions().install(&band()).unwrap();
        uze_workspace::extensions::secrets::store(studio.home(), &band(), "token", "v").unwrap();
        let secret = studio.home().extension_secret_path(&band(), "token");
        fs::remove_file(&secret).unwrap();
        fs::create_dir(&secret).unwrap();

        assert!(studio.app.extensions().remove(&band()).is_err());
        assert_eq!(studio.app.extensions().installed().len(), 1);
        assert!(
            !studio
                .app
                .marketplace()
                .remove("studio")
                .unwrap()
                .record_removed
        );

        fs::remove_dir(&secret).unwrap();
        studio.app.extensions().remove(&band()).unwrap();
        assert!(studio.app.extensions().installed().is_empty());
        assert!(!studio.home().extension_state_dir(&band()).exists());
        assert!(!studio.home().extension_dir(&band()).exists());
    }

    /// Old files that will not go are no reason to be left with half of them.
    // Linux and macOS alone refuse to delete by a directory's mode.
    #[cfg(unix)]
    #[test]
    fn an_update_stands_when_the_files_it_replaced_cannot_be_deleted() {
        use std::os::unix::fs::PermissionsExt as _;
        let studio = Studio::new("extension-update-undeletable");
        studio.app.extensions().install(&band()).unwrap();
        let locked = studio.home().extension_dir(&band()).join("locked");
        fs::create_dir(&locked).unwrap();
        fs::write(locked.join("held"), "").unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).unwrap();
        let state = studio.installed_text("state.uze");
        studio.releases("state.uze", &format!("{state}\n"));

        studio.app.extensions().update(&band()).unwrap();

        assert_eq!(studio.installed_text("state.uze"), format!("{state}\n"));
        assert!(!locked.exists());
        let kept = studio
            .home()
            .installing_dir(&band())
            .join("replaced/locked");
        fs::set_permissions(kept, fs::Permissions::from_mode(0o700)).unwrap();
    }

    #[test]
    fn one_of_the_built_in_marketplace_is_installed_from_this_binary() {
        let home = UzeHome::at(uze_testkit::temp::scratch("extension-built-in"));
        let app = UzeApplication::new(home, Vec::new());
        let focus = Identity::parse("focus@uze").unwrap();
        app.extensions().install(&focus).unwrap();
        let installed = app.extensions().installed();
        assert_eq!(installed.len(), 1);
        assert!(app.extensions().load(&installed[0]).is_ok());
    }
}
