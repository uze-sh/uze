//! Every extension a marketplace offers or this machine has, as the
//! Marketplace lists it: what each is, whether it is installed and current,
//! and what was wrong with it when it last compiled.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use uze_contract::{Clean, CompiledExtension, Identity};
use uze_core::acquisition::marketplace::Kind;
use uze_core::capability::extension::{Diagnostic, Listing};

use super::InstalledExtension;
use crate::application::read_models::Freshness;
use crate::application::services::Extensions;

/// One extension, offered or installed. Every text it holds is its
/// author's, cleaned to be drawn.
#[derive(Clone, Debug)]
pub struct ExtensionSummary {
    pub identity: Identity,
    /// What its manifest says: the installed one's when it is installed and
    /// compiles, else the one its marketplace offers.
    pub listing: Listing,
    /// Its marketplace entry's `category`, as written.
    pub category: Option<String>,
    pub installed: bool,
    /// Read from a linked marketplace's working tree.
    pub linked: bool,
    /// `NotChecked` while it is not installed.
    pub freshness: Freshness,
    /// The plugins it relies on that this machine does not have, each
    /// `<plugin>@<marketplace>`.
    pub unmet: Vec<String>,
    /// What its last compile said was wrong, one problem a line. Empty when
    /// it compiled, or is not installed.
    pub errors: Vec<String>,
}

impl ExtensionSummary {
    /// Whether uze publishes it, in its own marketplace.
    pub fn is_official(&self) -> bool {
        self.identity.marketplace == uze_core::manifest::BUILT_IN_MARKETPLACE
    }
}

impl Extensions<'_> {
    /// Every extension a known marketplace offers, in its catalogue's
    /// order, then each installed one that no catalogue lists any more, then
    /// each `recommended` one this machine knows by name alone. The
    /// installed are compiled (from the cache when nothing changed) to say
    /// what they are or why they cannot run.
    #[tracing::instrument(name = "extensions.summaries", skip_all, err)]
    pub fn summaries(&self, recommended: &[Identity]) -> uze_core::Result<Vec<ExtensionSummary>> {
        let mut installed: BTreeMap<Identity, InstalledExtension> = self
            .installed()
            .into_iter()
            .map(|installed| (installed.identity.clone(), installed))
            .collect();
        let plugins: BTreeSet<String> = self
            .0
            .installed_packages()
            .iter()
            .map(|package| package.id.as_str().to_owned())
            .collect();
        let mut out = Vec::new();
        for mut offered in self.0.marketplace().offered(&[Kind::Extension], |_| true)? {
            for entry in offered.manifest.extensions {
                let identity = Identity {
                    marketplace: offered.marketplace.clone(),
                    id: entry.name,
                };
                let listing = offered.listings.extensions.remove(&identity.id);
                let here = installed.remove(&identity);
                out.push(ExtensionSummary {
                    category: entry.category,
                    ..self.summarize(identity, listing, here.as_ref(), &plugins)
                });
            }
        }
        for (identity, here) in installed {
            out.push(self.summarize(identity, None, Some(&here), &plugins));
        }
        for identity in recommended {
            if !out.iter().any(|summary| summary.identity == *identity) {
                out.push(self.summarize(identity.clone(), None, None, &plugins));
            }
        }
        Ok(out)
    }

    fn summarize(
        &self,
        identity: Identity,
        offered: Option<Listing>,
        installed: Option<&InstalledExtension>,
        plugins: &BTreeSet<String>,
    ) -> ExtensionSummary {
        let (listing, errors) = match installed {
            None => (offered, Vec::new()),
            Some(installed) => described(offered, self.compile(installed).as_ref()),
        };
        let mut listing = listing.unwrap_or_default();
        if listing.name.is_empty() {
            listing.name = Clean::label(&identity.id).into_string();
        }
        ExtensionSummary {
            category: None,
            installed: installed.is_some(),
            linked: installed.is_some_and(|installed| installed.linked),
            freshness: installed
                .and_then(|installed| self.freshness_of(&identity, &installed.dir))
                .unwrap_or_else(Freshness::not_checked),
            unmet: listing
                .needs
                .iter()
                .filter(|plugin| !plugins.contains(*plugin))
                .cloned()
                .collect(),
            listing,
            identity,
            errors,
        }
    }

    fn freshness_of(&self, identity: &Identity, dir: &Path) -> Option<Freshness> {
        let provenance = self.provenance_of(identity)?;
        Some(
            self.0
                .freshness(Kind::Extension, &identity.marketplace, dir, &provenance),
        )
    }
}

/// What an installed extension says of itself and what was wrong with it: as
/// its marketplace offers it while it does not compile.
fn described(
    offered: Option<Listing>,
    compiled: Result<&CompiledExtension, &Vec<Diagnostic>>,
) -> (Option<Listing>, Vec<String>) {
    match compiled {
        Ok(compiled) => (Some(Listing::from(&compiled.manifest)), Vec::new()),
        Err(diagnostics) => {
            let said =
                |diagnostic: &Diagnostic| Clean::label(&diagnostic.to_string()).into_string();
            (offered, diagnostics.iter().map(said).collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use uze_contract::Identity;

    use super::ExtensionSummary;
    use crate::application::FreshnessState;
    use crate::application::extensions::runner::World;

    fn summary(world: &World, id: &str) -> ExtensionSummary {
        let identity = Identity::parse(id).unwrap();
        world
            .app
            .extensions()
            .summaries(&[])
            .unwrap()
            .into_iter()
            .find(|summary| summary.identity == identity)
            .unwrap()
    }

    /// What nobody installed is described from its catalogue, in the words
    /// it would have once installed.
    #[test]
    fn one_offered_is_described_before_it_is_installed() {
        let world = World::new("summary-offered");
        let installed = summary(&world, "gsd-band@studio");
        assert!(installed.installed && installed.linked);

        world.app.extensions().remove(&world.band()).unwrap();
        let offered = summary(&world, "gsd-band@studio");

        assert!(!offered.installed && !offered.linked);
        assert_eq!(offered.listing, installed.listing);
        assert!(!offered.listing.surfaces.is_empty());
        assert!(matches!(
            offered.freshness.state,
            FreshnessState::NotChecked
        ));
    }

    /// What uze offers is listed before anything is installed or registered.
    #[test]
    fn the_built_in_marketplaces_are_listed_and_official() {
        let world = World::new("summary-official");
        let gsd = summary(&world, "gsd@uze");
        assert!(gsd.is_official() && !gsd.installed);
        assert!(!summary(&world, "gsd-band@studio").is_official());
    }

    #[test]
    fn one_that_does_not_compile_keeps_its_name_and_says_why() {
        let world = World::new("summary-broken");
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(&manifest, text.replace("protocol 1", "protocol 99")).unwrap();

        let broken = summary(&world, "gsd-band@studio");
        assert!(broken.installed);
        assert_eq!(broken.listing.name, "gsd-band");
        assert!(broken.errors[0].contains("99"), "{:?}", broken.errors);
    }

    /// What a project recommends from a marketplace this machine does not know
    /// is listed by name, so an offer put away is still found.
    #[test]
    fn one_recommended_from_an_unknown_marketplace_is_listed_by_name() {
        let world = World::new("summary-recommended");
        let recommended =
            ["board@elsewhere", "gsd-band@studio"].map(|id| Identity::parse(id).unwrap());
        let listed = world.app.extensions().summaries(&recommended).unwrap();
        let board: Vec<_> = listed
            .iter()
            .filter(|summary| summary.identity == recommended[0])
            .collect();
        assert_eq!(board.len(), 1);
        assert!(!board[0].installed && board[0].listing.name == "board");
        let known = listed
            .iter()
            .filter(|summary| summary.identity == recommended[1]);
        assert_eq!(known.count(), 1, "one known already is not listed again");
    }

    /// One its marketplace lists no more stays on the list: it still runs,
    /// and can still be removed.
    #[test]
    fn one_its_marketplace_dropped_is_still_listed() {
        let world = World::new("summary-dropped");
        let market = world.band.parent().unwrap().parent().unwrap();
        fs::write(market.join("marketplace.json"), r#"{"name":"studio"}"#).unwrap();
        assert!(summary(&world, "gsd-band@studio").installed);
    }

    #[test]
    fn a_plugin_it_relies_on_that_is_absent_is_named() {
        let world = World::new("summary-unmet");
        assert!(summary(&world, "gsd-band@studio").unmet.is_empty());
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(&manifest, format!("{text}\nneeds \"std@cardinal\"\n")).unwrap();
        assert_eq!(summary(&world, "gsd-band@studio").unmet, ["std@cardinal"]);
    }
}
