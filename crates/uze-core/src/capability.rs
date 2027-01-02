//! Canonical capability identities.
//!
//! # What lives under `capability/`
//!
//! One module per *canonical capability* — a thing a plugin declares once,
//! portably, which UZE then translates into each harness's own encoding.
//! [`skill`] is the canonical capability; [`hook`] is the portable Hook
//! surface (ADR-033). Neither is a harness's own mechanism: they are the
//! vendor-neutral statement of intent that `delivery` projects outward.
pub mod agent;
pub mod extension;
pub mod harness;
pub mod hook;
pub mod skill;

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::{
    skill::{SkillInvocationPolicy, parse_skill_invocation},
    store::PackageId,
};

/// Canonical capability identities. Vendor-neutral: a kind says what a
/// capability *is*, never which harness consumes it or how.
///
/// There is exactly one Skill-family capability kind: `AgentSkill`. Whether
/// a Skill is model-discoverable background knowledge, an explicit
/// user-only action, or both is carried by its invocation policy
/// (`crate::skill::SkillInvocationPolicy`, declared in the Skill's
/// `invoke:` frontmatter block), never by a second capability kind —
/// ADR-030. Vendor resource taxonomy (Claude `commands/`, OpenCode custom
/// commands, Codex explicit-only skills) is a projection detail owned by
/// integrations, not a canonical concept. (`Command` was removed as a
/// canonical capability by ADR-030.)
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityKind {
    AgentSkill,
    Mcp,
    Agent,
    Hook,
}

impl CapabilityKind {
    /// Whether a harness exposes this kind to people and models under the
    /// plugin-qualified label `<plugin>:<name>` (ADR-026): what a Skill is
    /// invoked by and what an Agent is dispatched by.
    pub fn is_invoked_by_label(self) -> bool {
        matches!(self, Self::AgentSkill | Self::Agent)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Capability {
    pub kind: CapabilityKind,
    pub path: PathBuf,
    pub payload: Vec<u8>,
}

impl Capability {
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("unknown")
            .to_owned()
    }

    pub fn display_path(&self, root: &Path) -> String {
        self.path
            .strip_prefix(root)
            .unwrap_or(&self.path)
            .to_string_lossy()
            .into_owned()
    }
}

/// One capability an installed package contributes, as delivery sees it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Resource {
    pub package_id: PackageId,
    /// Where the package's bytes live in the Store.
    pub package_root: PathBuf,
    pub capability: Capability,
    /// Standard-defined resource name when several resources share one
    /// manifest path (for example, named MCP servers in `mcp.json`).
    pub resource_name: Option<String>,
    /// The canonical invocation policy of a Skill resource, parsed from its
    /// SKILL.md `invoke:` frontmatter block at discovery time. `None` when
    /// the resource is not a Skill or declares no `invoke:` block — the
    /// canonical default (`model: true, user: true`) then applies (ADR-030).
    pub skill_policy: Option<SkillInvocationPolicy>,
    /// A physical exposure name an Application-layer naming resolution has
    /// already chosen for this resource on one specific integration —
    /// existing-receipt reuse or fresh collision resolution against the
    /// ledger, neither of which `uze-core` performs itself. Set once,
    /// immediately before an attach call, on a short-lived clone of the
    /// resource; never persisted. `None` means no resolution has happened
    /// yet, and an integration's `exposure_plan` falls back to its own
    /// first-choice `exposure_name_candidates` entry — correct for preview
    /// calls that never attach anything.
    pub resolved_exposure_name: Option<String>,
}

impl Resource {
    pub fn from_package(
        package_id: PackageId,
        package_root: PathBuf,
        capability: Capability,
    ) -> Self {
        let skill_policy = derive_skill_policy(&capability);
        Self {
            package_id,
            package_root,
            capability,
            resource_name: None,
            skill_policy,
            resolved_exposure_name: None,
        }
    }

    pub fn from_package_named(
        package_id: PackageId,
        package_root: PathBuf,
        capability: Capability,
        resource_name: String,
    ) -> Self {
        Self {
            resource_name: Some(resource_name),
            ..Self::from_package(package_id, package_root, capability)
        }
    }

    pub fn name(&self) -> String {
        self.resource_name
            .clone()
            .unwrap_or_else(|| self.capability.name())
    }

    /// The bare, harness-agnostic logical name of this capability within
    /// its package — a Skill's directory name, a named MCP server's name,
    /// or an Agent's `agent::logical_name`. No package qualification and no vendor exposure semantics:
    /// what a harness's discovery location calls it is
    /// `IntegrationPort::exposure_name_candidates`' decision, built from
    /// this name. `None` for a capability kind with no logical name.
    pub fn logical_capability_name(&self) -> Option<String> {
        match self.capability.kind {
            // A skill's path is `skills/<skill-name>/SKILL.md`: the parent
            // directory name is the skill's own logical name.
            CapabilityKind::AgentSkill => {
                let skill_name = self.capability.path.parent()?.file_name()?.to_str()?;
                Some(skill_name.to_owned())
            }
            CapabilityKind::Mcp | CapabilityKind::Hook => self.resource_name.clone(),
            CapabilityKind::Agent => {
                let relative = self
                    .capability
                    .path
                    .strip_prefix(self.package_root.join("agents"))
                    .unwrap_or(&self.capability.path);
                agent::logical_name(relative, &self.capability.payload)
            }
        }
    }

    /// The canonical invocation policy that governs this resource. A Skill
    /// with no `invoke:` declaration gets the canonical default
    /// (model + user) (ADR-030).
    pub fn skill_invocation(&self) -> SkillInvocationPolicy {
        self.skill_policy
            .unwrap_or(SkillInvocationPolicy::MODEL_AND_USER)
    }

    pub fn display_path(&self, environment_root: &Path) -> String {
        self.capability.display_path(environment_root)
    }

    /// A stable operational identity for a resource. It retains the
    /// external standard payload at its original path instead of creating a
    /// UZE-specific skill format.
    pub fn identity(&self) -> String {
        let path = self
            .capability
            .path
            .strip_prefix(&self.package_root)
            .unwrap_or(&self.capability.path);
        let path = crate::path::portable(path);
        match &self.resource_name {
            Some(name) => format!("package:{}:{path}:{name}", self.package_id.as_str()),
            None => format!("package:{}:{path}", self.package_id.as_str()),
        }
    }
}

/// One derivation point for every `Resource` constructor. A Skill without
/// an `invoke:` block yields `None` (canonical default applies); an
/// explicit declaration — even invalid — is preserved so consumers can
/// refuse to project it instead of silently changing its meaning.
fn derive_skill_policy(capability: &Capability) -> Option<SkillInvocationPolicy> {
    if capability.kind != CapabilityKind::AgentSkill {
        return None;
    }
    parse_skill_invocation(&capability.payload)
}

/// Refuses a name no extension may have: an id ends up in paths and in key
/// names, so a marketplace listing one is refused before anything uses it.
pub(crate) fn check_extension_id(id: &str) -> crate::Result<()> {
    if uze_contract::is_valid_id(id) {
        Ok(())
    } else {
        Err(crate::UzeError::InvalidExtensionId(id.to_owned()))
    }
}

#[cfg(test)]
mod resource_tests {
    use super::*;

    fn skill_capability(path: &str) -> Capability {
        Capability {
            kind: CapabilityKind::AgentSkill,
            path: PathBuf::from(path),
            payload: Vec::new(),
        }
    }

    #[test]
    fn package_skill_resource_has_a_bare_logical_capability_name() {
        let id = PackageId::from_plugin_name("demo-package", Path::new("plugin.json")).unwrap();
        let resource = Resource::from_package(
            id,
            PathBuf::from("/uze-home/store/packages/demo-package"),
            skill_capability("/uze-home/store/packages/demo-package/skills/demo-skill/SKILL.md"),
        );
        // Bare — no package qualification, no "uze-" prefix. Physical
        // exposure naming (with qualification when needed) is decided by
        // `IntegrationPort::exposure_name_candidates`, not here.
        assert_eq!(
            resource.logical_capability_name().as_deref(),
            Some("demo-skill")
        );
    }

    #[test]
    fn mcp_package_resource_logical_name_is_the_server_name() {
        let id = PackageId::from_plugin_name("demo-package", Path::new("plugin.json")).unwrap();
        let resource = Resource::from_package_named(
            id,
            PathBuf::from("/uze-home/store/packages/demo-package"),
            Capability {
                kind: CapabilityKind::Mcp,
                path: PathBuf::from("/uze-home/store/packages/demo-package/mcp.json"),
                payload: Vec::new(),
            },
            "github".to_owned(),
        );
        assert_eq!(
            resource.logical_capability_name().as_deref(),
            Some("github")
        );
    }

    #[test]
    fn agent_package_resource_logical_name_is_its_markdown_stem() {
        let id = PackageId::from_plugin_name("demo-package", Path::new("plugin.json")).unwrap();
        let resource = Resource::from_package(
            id,
            PathBuf::from("/uze-home/store/packages/demo-package"),
            Capability {
                kind: CapabilityKind::Agent,
                path: PathBuf::from("/uze-home/store/packages/demo-package/agents/reviewer.md"),
                payload: Vec::new(),
            },
        );
        assert_eq!(
            resource.logical_capability_name().as_deref(),
            Some("reviewer")
        );
    }

    #[test]
    fn skill_policy_is_derived_from_the_skill_payload_at_construction() {
        let id = PackageId::from_plugin_name("demo-package", Path::new("plugin.json")).unwrap();
        let capability = Capability {
            kind: CapabilityKind::AgentSkill,
            path: PathBuf::from("/uze-home/store/packages/demo-package/skills/demo-skill/SKILL.md"),
            payload: b"---\ninvoke:\n  model: false\n  user: true\n---\nbody\n".to_vec(),
        };
        let resource = Resource::from_package(
            id,
            PathBuf::from("/uze-home/store/packages/demo-package"),
            capability,
        );
        assert_eq!(
            resource.skill_policy,
            Some(crate::skill::SkillInvocationPolicy::USER_ONLY)
        );
        assert_eq!(
            resource.skill_invocation(),
            crate::skill::SkillInvocationPolicy::USER_ONLY
        );
    }

    #[test]
    fn skill_without_invocation_block_defaults_and_is_not_reattached() {
        let id = PackageId::from_plugin_name("demo-package", Path::new("plugin.json")).unwrap();
        let capability = Capability {
            kind: CapabilityKind::AgentSkill,
            path: PathBuf::from("/uze-home/store/packages/demo-package/skills/demo-skill/SKILL.md"),
            payload: b"---\nname: demo-skill\n---\nbody\n".to_vec(),
        };
        let resource = Resource::from_package(
            id,
            PathBuf::from("/uze-home/store/packages/demo-package"),
            capability,
        );
        assert_eq!(resource.skill_policy, None);
        assert_eq!(
            resource.skill_invocation(),
            crate::skill::SkillInvocationPolicy::MODEL_AND_USER,
            "absent policy keeps the exact prior default behavior"
        );
    }

    #[test]
    fn non_skill_resources_have_no_policy() {
        let id = PackageId::from_plugin_name("demo-package", Path::new("plugin.json")).unwrap();
        let resource = Resource::from_package_named(
            id,
            PathBuf::from("/uze-home/store/packages/demo-package"),
            Capability {
                kind: CapabilityKind::Mcp,
                path: PathBuf::from("/uze-home/store/packages/demo-package/mcp.json"),
                payload: Vec::new(),
            },
            "github".to_owned(),
        );
        assert_eq!(resource.skill_policy, None);
    }

    #[test]
    fn skills_and_agents_are_the_kinds_reached_by_their_plugin_qualified_label() {
        assert!(CapabilityKind::AgentSkill.is_invoked_by_label());
        assert!(CapabilityKind::Agent.is_invoked_by_label());
        assert!(!CapabilityKind::Mcp.is_invoked_by_label());
        assert!(!CapabilityKind::Hook.is_invoked_by_label());
    }

    #[test]
    fn a_capability_is_named_by_its_file_and_shown_relative_to_its_root() {
        let root = PathBuf::from("demo-package");
        let path = root.join("agents").join("reviewer.md");
        let capability = Capability {
            kind: CapabilityKind::Agent,
            path: path.clone(),
            payload: Vec::new(),
        };

        assert_eq!(capability.name(), "reviewer.md");
        let relative = Path::new("agents").join("reviewer.md");
        assert_eq!(capability.display_path(&root), relative.to_string_lossy());
        // Outside the root there is nothing to strip: the path shows whole.
        assert_eq!(
            capability.display_path(Path::new("elsewhere")),
            path.to_string_lossy()
        );

        let id = PackageId::from_plugin_name("demo-package", Path::new("plugin.json")).unwrap();
        let resource = Resource::from_package(id, root.clone(), capability);
        assert_eq!(resource.display_path(&root), relative.to_string_lossy());
    }
}
