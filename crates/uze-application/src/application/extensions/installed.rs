//! Which extensions are installed here, and where their files are read from.

use std::path::{Path, PathBuf};

use uze_contract::Identity;
use uze_core::Provenance;
use uze_core::acquisition::marketplace::{Kind, repository_of};
use uze_core::capability::extension;
use uze_workspace::extensions::installed;

use crate::application::services::Extensions;

/// An extension installed on this machine.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstalledExtension {
    pub identity: Identity,
    /// The extension's own directory, holding its `extension.kdl`.
    pub dir: PathBuf,
    /// Read from the working tree of a marketplace this machine develops,
    /// so a save there is what the workspace draws next. Every other
    /// extension is read from its installed copy and never watched.
    pub linked: bool,
}

impl Extensions<'_> {
    /// Every extension installed here, by identity.
    ///
    /// One from a linked marketplace is read from its place in the working
    /// tree, so an author's save is seen without reinstalling; every other
    /// from the bytes installed. Reads the record and the marketplace
    /// registry only, since this runs whenever the workspace opens. Lenient:
    /// what cannot be read offers nothing rather than failing the rest.
    #[tracing::instrument(name = "extensions.installed", skip_all)]
    pub fn installed(&self) -> Vec<InstalledExtension> {
        installed::installed(&self.0.home)
            .into_iter()
            .map(|(identity, _)| self.located(identity))
            .collect()
    }

    /// The one of [`Self::installed`] that is `identity`, reading its own
    /// marketplace alone.
    pub(super) fn installed_as(&self, identity: &Identity) -> Option<InstalledExtension> {
        self.provenance_of(identity)
            .map(|_| self.located(identity.clone()))
    }

    /// Where the installed extension `identity` came from; nothing when it
    /// is not installed.
    pub(super) fn provenance_of(&self, identity: &Identity) -> Option<Provenance> {
        installed::installed(&self.0.home)
            .into_iter()
            .find(|(installed, _)| installed == identity)
            .map(|(_, provenance)| provenance)
    }

    fn located(&self, identity: Identity) -> InstalledExtension {
        let linked = self.linked_dir(&identity);
        InstalledExtension {
            linked: linked.is_some(),
            dir: linked.unwrap_or_else(|| self.0.home.extension_dir(&identity)),
            identity,
        }
    }

    /// Where the linked working tree of `identity`'s marketplace keeps it.
    fn linked_dir(&self, identity: &Identity) -> Option<PathBuf> {
        let record = uze_core::state::marketplace_get(&self.0.home, &identity.marketplace)
            .ok()
            .flatten()?;
        let repository = repository_of(&record.source).ok()?;
        let recorded = installed::repositories(&self.0.home).ok()?;
        if !repository.is(recorded.get(identity)?) {
            return None;
        }
        repository
            .subpath
            .linked_entry_dir(record.link.as_ref()?, Kind::Extension, &identity.id)
            .ok()
            .filter(|dir: &PathBuf| is_extension(dir))
    }
}

fn is_extension(dir: &Path) -> bool {
    dir.join(extension::MANIFEST_FILE).is_file()
}

#[cfg(test)]
mod tests {
    use uze_contract::Identity;
    use uze_platform::path::canonical;

    use crate::UzeApplication;
    use crate::application::extensions::runner::World;

    #[test]
    fn one_from_a_linked_marketplace_is_read_from_its_working_tree() {
        let world = World::new("installed-linked");
        let extensions = world.app.extensions();
        let linked = extensions.installed_as(&world.band()).unwrap();
        assert!(linked.linked);
        assert_eq!(canonical(&linked.dir).unwrap(), world.band);
        assert!(extensions.installed().contains(&linked));

        world.app.marketplace().unlink("studio").unwrap();
        let installed = extensions.installed_as(&world.band()).unwrap();
        assert!(!installed.linked);
        assert_eq!(installed.dir, world.app.home.extension_dir(&world.band()));
        assert!(installed.dir.join("extension.kdl").is_file());
    }

    /// A link reads what it is installed from as its author saves it, and
    /// only that: the same name over another repository is another extension.
    #[test]
    fn a_link_to_another_repository_is_not_where_an_installed_one_is_read() {
        let world = World::new("installed-linked-other");
        let other = world.scratch.join("other-market");
        uze_testkit::marketplace::stage_extensions(&other, "studio", &["gsd-band"]);
        std::fs::remove_file(world.app.home.marketplaces_path()).unwrap();
        let marketplace = world.app.marketplace();
        marketplace.add(&other.display().to_string()).unwrap();
        marketplace.link("studio", &other).unwrap();

        let found = world.app.extensions().installed_as(&world.band()).unwrap();

        assert!(!found.linked);
        assert_eq!(found.dir, world.app.home.extension_dir(&world.band()));
    }

    /// A working tree that no longer holds it falls back to the copy
    /// installed, rather than losing it.
    #[test]
    fn one_gone_from_the_working_tree_is_read_from_its_installed_copy() {
        let world = World::new("installed-gone");
        std::fs::remove_dir_all(&world.band).unwrap();
        let found = world.app.extensions().installed_as(&world.band()).unwrap();
        assert!(!found.linked);
        assert_eq!(found.dir, world.app.home.extension_dir(&world.band()));
    }

    /// The record is what says an extension is installed: bytes alone, and a
    /// marketplace offering one, say nothing.
    #[test]
    fn what_no_record_names_is_not_installed() {
        let world = World::new("installed-record");
        let extensions = world.app.extensions();
        let absent = Identity::parse("gsd-next@studio").unwrap();
        uze_testkit::fixtures::copy_tree(
            &uze_testkit::fixtures::extension("gsd-next"),
            &world.app.home.extension_dir(&absent),
        );
        assert_eq!(extensions.installed_as(&absent), None);
        let ids: Vec<String> = extensions
            .installed()
            .into_iter()
            .map(|extension| extension.identity.to_string())
            .collect();
        assert_eq!(ids, ["gsd-band@studio", "gsd-panel@studio"]);

        let elsewhere = UzeApplication::new(
            uze_core::UzeHome::at(world.scratch.join("other")),
            Vec::new(),
        );
        assert!(elsewhere.extensions().installed().is_empty());
    }
}
