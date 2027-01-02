//! Built-in integration registry — the single production composition root.
//!
//! Everything about which harnesses exist and how they are constructed lives
//! here. `IntegrationRegistry::builtin` is the one production call site that
//! names a concrete integration type; application, CLI, the runtime shim,
//! and tooling all consume the registry or the `IntegrationPort` contract
//! instead. Adding a harness means adding one vertical under
//! `crates/uze-integrations/src/` and one entry in `builtin` (plus
//! conformance and docs) — nothing else in the product needs to know it
//! exists.

use std::path::Path;

use uze_core::{Result, home::UzeHome, integration::IntegrationPort};

use crate::{antigravity, claude, codex, opencode};

/// The built-in integration set, in registration order.
pub struct IntegrationRegistry {
    integrations: Vec<Box<dyn IntegrationPort>>,
}

impl IntegrationRegistry {
    /// Composition root: constructs every built-in integration from the
    /// environment. The one place that knows the harness set.
    pub fn builtin(home: &UzeHome) -> Result<Self> {
        Ok(Self::from_integrations(
            claude::ClaudeIntegration::from_env(home.clone())?,
            codex::CodexIntegration::from_env(home.clone())?,
            opencode::OpenCodeIntegration::from_env(home.clone())?,
            antigravity::AntigravityIntegration::from_env(home.clone())?,
        ))
    }

    /// Isolated composition for tooling and tests that must not touch the
    /// real machine: every harness home is rooted under `root` instead of
    /// `$HOME`, mirroring `builtin`'s environment construction exactly.
    pub fn isolated(root: &Path, home: &UzeHome) -> Self {
        Self::from_integrations(
            claude::ClaudeIntegration::new(root.join("claude"), home.clone()),
            codex::CodexIntegration::new(root.join("agents"), home.clone()),
            opencode::OpenCodeIntegration::new(
                root.join("agents"),
                root.join("opencode-config/opencode.json"),
                home.clone(),
            ),
            antigravity::AntigravityIntegration::new(root.join("agents"), home.clone()),
        )
    }

    fn from_integrations(
        claude: claude::ClaudeIntegration,
        codex: codex::CodexIntegration,
        opencode: opencode::OpenCodeIntegration,
        antigravity: antigravity::AntigravityIntegration,
    ) -> Self {
        Self {
            integrations: vec![
                Box::new(claude),
                Box::new(codex),
                Box::new(opencode),
                Box::new(antigravity),
            ],
        }
    }

    /// Consumes the registry into its raw integration list for embedding
    /// (`UzeApplication::new`, tests, callers that own their own composition).
    pub fn into_inner(self) -> Vec<Box<dyn IntegrationPort>> {
        self.integrations
    }

    pub fn all(&self) -> &[Box<dyn IntegrationPort>] {
        &self.integrations
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn IntegrationPort> {
        self.integrations.iter().map(Box::as_ref)
    }

    pub fn get(&self, id: &str) -> Option<&dyn IntegrationPort> {
        self.iter().find(|integration| integration.id() == id)
    }

    /// Resolves a requested harness name against the registered set: an id
    /// or any alias the integration itself declares.
    pub fn resolve(&self, requested: &str) -> Option<&dyn IntegrationPort> {
        self.iter().find(|integration| {
            integration.id() == requested || integration.aliases().contains(&requested)
        })
    }

    pub fn ids(&self) -> Vec<&'static str> {
        self.iter().map(IntegrationPort::id).collect()
    }

    /// The shim symlink names this registry's runtime-integration opt-ins
    /// are created under (`ensure_runtime_shim`) — the argv[0] names the
    /// PATH shim dispatches on.
    pub fn shim_names(&self) -> Vec<&'static str> {
        self.iter()
            .filter(|integration| integration.supports_runtime_integration())
            .map(IntegrationPort::shim_name)
            .collect()
    }

    /// The registered integration whose shim symlink uses `name`, if any.
    pub fn by_shim_name(&self, name: &str) -> Option<&dyn IntegrationPort> {
        self.iter().find(|integration| {
            integration.supports_runtime_integration() && integration.shim_name() == name
        })
    }
}

#[cfg(test)]
mod tests {
    use uze_core::home::UzeHome;

    use super::{IntegrationPort, IntegrationRegistry};

    fn registry() -> (UzeHome, IntegrationRegistry) {
        let root = uze_testkit::temp::scratch("registry");
        std::fs::create_dir_all(&root).unwrap();
        let home = UzeHome::at(root.join("uze"));
        let registry = IntegrationRegistry::isolated(&root, &home);
        (home, registry)
    }

    #[test]
    fn builtin_and_isolated_expose_the_same_integration_set() {
        let (_home, registry) = registry();
        let ids = registry.ids();
        assert_eq!(ids.len(), 4, "registration order is the built-in order");
        assert!(ids.iter().all(|id| !id.is_empty()));
        assert_eq!(registry.get(ids[0]).map(IntegrationPort::id), Some(ids[0]));
    }

    /// One that answers nothing would have its configuration loaded from a
    /// dots a person was sent, with nobody told.
    #[test]
    fn every_integration_says_what_its_harness_loads_from_a_directory() {
        let (_home, registry) = registry();
        for integration in registry.iter() {
            let loaded = integration.configuration_in_a_directory();
            assert!(!loaded.is_empty(), "{}", integration.id());
            for file in loaded
                .iter()
                .chain(integration.configuration_below_a_directory())
            {
                let path = std::path::Path::new(file);
                assert!(
                    path.components()
                        .all(|part| matches!(part, std::path::Component::Normal(_))),
                    "{file}"
                );
            }
        }
    }

    #[test]
    fn every_integration_says_which_directories_its_arguments_name() {
        let (_home, registry) = registry();
        let named = |shim: &str, line: &str| -> Vec<String> {
            let arguments: Vec<_> = line.split_whitespace().map(Into::into).collect();
            let integration = registry.by_shim_name(shim).expect("a harness");
            integration
                .directories_named_by(&arguments)
                .iter()
                .map(|directory| directory.display().to_string())
                .collect()
        };
        for line in ["--cd a", "-C a", "-Ca", "--cd=a", "resume --last -C a"] {
            assert_eq!(named("codex", line), ["a"], "{line}");
        }
        assert_eq!(named("opencode", "--auto a"), ["a"]);
        assert_eq!(named("claude", "--add-dir a b --print"), ["a", "b"]);
        for line in ["--add-dir a", "-add-dir=a"] {
            assert_eq!(named("agy", line), ["a"], "{line}");
        }
    }

    #[test]
    fn resolve_matches_id_or_declared_alias() {
        let (_home, registry) = registry();
        let by_id = registry.resolve("claude-code").expect("id resolves");
        let by_alias = registry.resolve("claude").expect("alias resolves");
        assert_eq!(by_id.id(), by_alias.id());
        assert!(registry.resolve("nope").is_none());
    }

    #[test]
    fn shim_names_cover_exactly_the_runtime_integration_opt_ins() {
        let (_home, registry) = registry();
        // Every registered harness gets a transparent runtime shim after
        // explicit setup. The registry remains the one composition root for
        // both the harness set and the names that shim dispatch accepts.
        let shim_names = registry.shim_names();
        assert_eq!(shim_names, vec!["claude", "codex", "opencode", "agy"]);
        for name in &shim_names {
            let integration = registry.by_shim_name(name).expect("shim name resolves");
            assert!(integration.supports_runtime_integration());
            assert_eq!(integration.shim_name(), *name);
        }
        assert!(registry.by_shim_name("unknown").is_none());
    }
}
