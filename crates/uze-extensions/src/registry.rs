//! Built-in extension registry — the TUI-side mirror of
//! `uze-integrations::registry::IntegrationRegistry`: the single
//! composition root that knows which extensions exist, in registration
//! order. Everything that lists extensions (the management TUI's
//! Extensions screen) consumes the registry or the catalog entry it
//! exposes, never a hand-maintained list of its own. Adding an extension
//! means one module under `crates/uze-extensions/src/` and one entry in
//! `builtin` — nothing else in the product needs to know it exists.

use crate::{architect, avatars, code, review, spec};

/// Catalog metadata for one built-in extension — what the Extensions
/// screen renders. Built-ins are compiled into the binary (no loading or
/// enablement yet), so this is also the shape a future user-installable
/// extension would populate from its manifest.
#[derive(Clone, Copy, Debug)]
pub struct BuiltinExtension {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// Which uze surface the extension extends (`Workspace TUI`, …).
    pub surface: &'static str,
    /// One-line how-to-open hint shown in the detail drawer.
    pub usage: &'static str,
    /// What it lets the operator set, in the order its drawer lists them:
    /// declared as a manifest declares them, kept and edited the same way.
    /// Never a `secret`: a built-in reaches nothing a secret opens.
    pub declares: fn() -> Vec<uze_contract::PreferenceDecl>,
}

/// The preferences of a built-in that lets the operator set nothing.
pub fn no_preferences() -> Vec<uze_contract::PreferenceDecl> {
    Vec::new()
}

impl BuiltinExtension {
    pub fn preferences(&self) -> Vec<uze_contract::PreferenceDecl> {
        (self.declares)()
    }
}

/// The built-in extension set, in registration order.
pub struct ExtensionRegistry {
    extensions: Vec<BuiltinExtension>,
}

impl ExtensionRegistry {
    /// Composition root: the one place that names the concrete extension
    /// modules. Unlike the integration registry there is deliberately no
    /// `isolated` variant: an extension reaches the machine only through
    /// the [`Host`](crate::Host) it is handed, so there is no environment
    /// of its own to root under.
    pub fn builtin() -> Self {
        Self {
            extensions: vec![
                review::CATALOG,
                code::CATALOG,
                architect::CATALOG,
                spec::CATALOG,
                avatars::CATALOG,
            ],
        }
    }

    pub fn all(&self) -> &[BuiltinExtension] {
        &self.extensions
    }

    pub fn get(&self, id: &str) -> Option<&BuiltinExtension> {
        self.extensions.iter().find(|extension| extension.id == id)
    }

    pub fn ids(&self) -> Vec<&'static str> {
        self.extensions
            .iter()
            .map(|extension| extension.id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::ExtensionRegistry;

    #[test]
    fn builtin_exposes_the_whole_extension_set_in_order() {
        let registry = ExtensionRegistry::builtin();
        let ids = registry.ids();
        assert!(!ids.is_empty(), "at least the code extension ships");
        assert_eq!(ids.len(), registry.all().len());
        assert!(ids.iter().all(|id| !id.is_empty()));
        assert_eq!(registry.get(ids[0]).map(|e| e.id), Some(ids[0]));
        assert!(registry.get("nope").is_none());
    }

    #[test]
    fn a_builtin_declares_no_secret_and_defaults_it_may_hold() {
        for extension in ExtensionRegistry::builtin().all() {
            assert!(
                extension
                    .preferences()
                    .iter()
                    .all(|decl| !decl.is_secret() && decl.holds(&decl.default)),
                "{}",
                extension.id
            );
        }
    }

    #[test]
    fn a_builtin_lists_the_preferences_it_declares() {
        let registry = ExtensionRegistry::builtin();
        let review = registry.get("review").expect("the review ships");
        let names: Vec<String> = review
            .preferences()
            .into_iter()
            .map(|decl| decl.name)
            .collect();
        assert_eq!(names, [crate::review::MARK_VIEWED_AUTOMATICALLY]);
    }

    /// The creatures are a built-in like the others: listed, described,
    /// and switched by the same id the sidebar asks about.
    #[test]
    fn the_avatars_are_listed_with_what_they_do() {
        let registry = ExtensionRegistry::builtin();
        let avatars = registry.get("avatars").expect("the avatars ship");
        assert_eq!(avatars.name, "Avatars");
        assert!(avatars.description.contains("animated creature"));
        assert!(avatars.preferences().is_empty());
        assert_eq!(registry.ids().last(), Some(&"avatars"));
    }

    #[test]
    fn catalog_entries_are_well_formed() {
        for extension in ExtensionRegistry::builtin().all() {
            assert!(!extension.name.is_empty());
            assert!(!extension.description.is_empty());
            assert!(!extension.surface.is_empty());
            assert!(!extension.usage.is_empty());
        }
    }
}
