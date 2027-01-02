//! Claude Code peer integration. A package reaches Claude as a plugin of the
//! one marketplace UZE registers with it, its vendor store
//! (`store/claude`), which Claude reads in place; a capability a plugin
//! cannot carry is a directory of its own, copied, under
//! `<claude_home>/skills/<name>`. Until `uze setup` has completed, a Skill
//! is reported Unsupported with that instruction.
//!
//! Split by concern: [`mcp`] (MCP server registration/inspection),
//! [`skills`] (the managed skills-dir shim), [`plugin`] (the native
//! `.claude-plugin/marketplace.json` catalogue and its exact-coverage
//! computation), and [`runtime`] (the experimental `--add-dir` runtime
//! projection). This
//! file is the composition root: the `ClaudeIntegration` struct and its
//! `IntegrationPort` impl, delegating to each submodule.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use uze_core::capability::agent::AgentDocument;
use uze_core::{
    Result, UzeError,
    capability::CapabilityKind,
    capability::Resource,
    exposure::{ExposureMechanism, ExposurePlan, PackageExposurePlan},
    harness_runtime::RuntimeContext,
    home::UzeHome,
    integration::{
        AttachmentInspection, AttachmentReceipt, AttachmentState, ContextDelivery,
        HarnessDetection, IntegrationPort, ManagedArtifact, PublicationStatus, UnreadableDelivery,
        active_plugin_name, default_exposure_name_candidates, qualified_exposure_name_candidates,
    },
    provisioning::{ProcessRunner, ProcessSpec, ProvisioningResult},
    router::{CompatibilityRoute, HarnessCapabilities},
    state,
    store::StoredPackage,
};

mod digest;
mod flags;
mod generate;
mod hooks;
mod inventory;
mod mcp;
mod memory;
mod plugin;
mod runtime;
mod session;
mod skills;
#[cfg(test)]
mod tests;
mod usage;

pub(crate) use hooks::{HOOKS, RULES};

/// This harness's vendor store: the one directory under `$UZE_HOME` it
/// reads, holding one build per package.
pub(crate) const STORE: crate::shared::build::VendorStore = crate::shared::build::VendorStore {
    vendor: "claude",
    // 2: what a build leaves out of the plugin root is carried in it.
    dialect: 2,
    build_name: crate::shared::build::package_id_name,
    carried: generate::NOT_PORTABLE,
};
pub use mcp::detach_mcp_entry;

use crate::hooks::HookEntry;
use crate::shared::agent::{
    MarkdownAgent, agent_file_plan, agent_label, delivered_agent, markdown_agent, projection_route,
};
use crate::shared::arguments::DirectoryFlag;
use crate::shared::dialect::{AgentDialect, Shape, agent_block, withheld};
use crate::shared::marketplace;
use crate::shared::mcp::McpEntry;
use crate::shared::process::{VersionToken, detect_version, real_executable};
use crate::shared::provision::{
    OfficialRoute, native_installer_destination, official_installer, provision_cli,
};
use mcp::attach_mcp_entry;
use plugin::ClaudeMarketplace;
use uze_core::capability::harness::Findings;
use uze_core::integration::{HarnessFact, ProjectResourceRoute, RulesRoute};
use uze_core::project_context::AgentsDirectoryResource;
/// Claude Code peer integration. Its transparent-attachment strategy is a
/// UZE-managed "skills-dir plugin" reference at `<claude_home>/skills/<name>`
/// (see ADR-006): Claude auto-loads any directory there containing
/// `.claude-plugin/plugin.json` + `SKILL.md` at the start of every session,
/// with no per-session flag. Until `uze setup` has completed, a Skill is
/// reported Unsupported with that instruction.
#[derive(Clone)]
pub struct ClaudeIntegration {
    skills_dir: std::path::PathBuf,
    agents_dir: std::path::PathBuf,
    /// `HOME` to set explicitly whenever a `claude` subcommand is shelled
    /// out to for MCP registration (`mcp add`/`get`/`remove`) — unlike the
    /// Skills path (pure filesystem operations on `skills_dir`, no process
    /// spawn), MCP commands read `~/.claude.json` themselves, so a caller
    /// invoking this integration's methods directly (not via a spawned
    /// `uze` subprocess whose own environment was already isolated) must
    /// not have those commands silently fall back to the real `$HOME`.
    /// Derived from `claude_home`'s parent so an isolated test fixture
    /// (whose `claude_home` need not literally be `$HOME/.claude`) still
    /// gets a consistent, isolated value.
    command_home: std::path::PathBuf,
    /// The user-scope settings file carrying the `hooks` key Claude Code
    /// reads (ADR-033): `<claude_home>/settings.json` — inside the Claude
    /// config directory, not the HOME root where `~/.claude.json` lives.
    hooks_config: std::path::PathBuf,
    /// Where Claude Code keeps one transcript directory per working
    /// directory. Read only to prove a recorded conversation still exists
    /// and to notice the agent moving to another one — never for content.
    transcripts_root: std::path::PathBuf,
    uze_home: UzeHome,
}

impl ClaudeIntegration {
    pub fn new(claude_home: std::path::PathBuf, uze_home: UzeHome) -> Self {
        let command_home = claude_home
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| claude_home.clone());
        Self {
            skills_dir: claude_home.join("skills"),
            agents_dir: claude_home.join("agents"),
            command_home,
            hooks_config: claude_home.join("settings.json"),
            transcripts_root: claude_home.join("projects"),
            uze_home,
        }
    }

    /// The shared user-scope settings file whose `hooks` key receives every
    /// managed group entry (ADR-033): Claude Code documents hook
    /// configuration through `settings.json`, and UZE namespaces its
    /// entries by exact content so foreign hooks and ordering never change.
    fn hooks_config_path(&self) -> std::path::PathBuf {
        self.hooks_config.clone()
    }

    /// Env-based constructor for the CLI composition root (`registry.rs`).
    pub fn from_env(uze_home: UzeHome) -> Result<Self> {
        let home = uze_core::user_home().ok_or(UzeError::MissingHomeDirectory)?;
        Ok(Self::new(home.join(".claude"), uze_home))
    }

    fn provisioning_executable(&self) -> String {
        real_executable(
            "claude",
            &self.uze_home.shims_dir(),
            native_installer_destination("claude"),
        )
    }
}

impl IntegrationPort for ClaudeIntegration {
    fn id(&self) -> &'static str {
        "claude-code"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["claude"]
    }

    fn install_locations(&self) -> Vec<std::path::PathBuf> {
        native_installer_destination("claude").into_iter().collect()
    }

    fn display_name(&self) -> &'static str {
        "Claude Code"
    }

    fn description(&self) -> &'static str {
        "Anthropic's official coding agent CLI"
    }

    fn own_worktree_places(&self) -> Vec<uze_core::integration::WorktreePlace> {
        vec![uze_core::integration::WorktreePlace::InCheckout(
            ".claude/worktrees",
        )]
    }

    fn invocation_prefix(&self) -> &'static str {
        "/"
    }

    /// simple-icons' `claudecode` mark (CC0-1.0), filled with Claude's own
    /// `#D97757`. Not `currentColor`: the docs matrix renders this through
    /// `<img>`, and an SVG loaded that way is its own document — it inherits
    /// no colour from the page, so `currentColor` resolved to black and the
    /// mark vanished on a dark theme. A brand colour is legible on both.
    fn icon_path(&self) -> Option<&'static str> {
        Some("/harnesses/claude-code.svg")
    }

    fn homepage(&self) -> Option<&'static str> {
        Some("https://code.claude.com")
    }

    /// Reads the project's `AGENTS.md` itself, beside its own `CLAUDE.md`,
    /// where an earlier release wrote the `@AGENTS.md` bridge the cleanup
    /// now takes out.
    fn context_delivery(&self) -> ContextDelivery {
        ContextDelivery::Bridge {
            file_name: "CLAUDE.md",
        }
    }

    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities {
            native: [
                CapabilityKind::AgentSkill,
                CapabilityKind::Mcp,
                CapabilityKind::Agent,
                CapabilityKind::Hook,
            ]
                .into_iter()
                .collect(),
            evidence: "Claude Code consumes UZE's derived marketplaces: a package shipping .claude-plugin/plugin.json is installed as a native plugin covering its declared skills/mcpServers (`claude plugin install <sel>@uze-local`, empirically confirmed via `claude plugin validate`/`plugin list`); one without gets a deterministically synthesized envelope published through the generated-only `uze-store` marketplace (ADR-013). Invocation policy is translated into Claude's own SKILL.md frontmatter (disable-model-invocation / user-invocable — both verified against the current Claude Code skill docs); an explicit-envelope Skill is only claimed as covered when its canonical policy is actually preserved by the vendor content it ships. Capability-level shims (`<claude_home>/skills` reference, `claude mcp add`) remain only as fallback for resources outside the envelope's coverage. Portable Hooks are projected into the `hooks` key of the user settings file as entries running the generated `hooks/exec` wrapper, which carries the portable ABI with no UZE binary on the execution path (ADR-040; deterministic emission, real-binary verification pending in the conformance lab). Behavioral (prompted) verification remains a separate opt-in conformance probe."
                .to_owned(),
            ..HarnessCapabilities::default()
        }
    }

    fn hook_capabilities(&self) -> uze_core::hook::HookCapabilities {
        HOOKS.capabilities()
    }

    fn detect(&self) -> HarnessDetection {
        claude_version(&self.provisioning_executable())
    }

    /// `id()` is `claude-code`; the binary people actually have on `PATH`
    /// is `claude`.
    fn detection_program_candidates(&self) -> Vec<&'static str> {
        vec!["claude"]
    }

    /// The project's `.agents/` linked into an `--add-dir` target; see
    /// `runtime::claude_runtime_projection`.
    fn runtime_contribution(
        &self,
        ctx: &RuntimeContext,
    ) -> uze_core::harness_runtime::HarnessRuntimeContribution {
        runtime::runtime_contribution(ctx)
    }

    fn session_continuity(&self) -> uze_core::integration::SessionContinuity {
        uze_core::integration::SessionContinuity::Assigned
    }

    /// Claude's hooks, through a `--settings` file this launch alone names.
    fn reporter(
        &self,
        ctx: &uze_core::integration::ReporterContext,
    ) -> Option<uze_core::integration::ContextContribution> {
        runtime::reporter(ctx)
    }

    fn reported_events(&self) -> &'static [&'static str] {
        runtime::REPORTED_EVENTS
    }

    fn start_session_args(
        &self,
        session: &uze_core::session::SessionId,
    ) -> Vec<std::ffi::OsString> {
        session::start_args(session)
    }

    fn resume_session_args(
        &self,
        session: &uze_core::session::SessionId,
    ) -> Vec<std::ffi::OsString> {
        session::resume_args(session)
    }

    fn first_turn_args(&self, turn: &str) -> Vec<std::ffi::OsString> {
        session::first_turn_args(turn)
    }

    /// A `CLAUDE.md` in the agent's own `--add-dir` directory, which Claude
    /// loads like the project's instructions and loads again on every
    /// launch. Measured on 2.1.301: nothing in the pane, present after a
    /// resume, and each launch's copy kept in the transcript beside the
    /// earlier ones (`experiments/claude/agent-context`).
    fn context_channel(&self) -> uze_core::integration::ContextChannel {
        uze_core::integration::ContextChannel::Directory
    }

    fn context_accumulates(&self) -> bool {
        true
    }

    /// Claude's auto memory, read where Claude keeps it; never written.
    fn memory_source(&self, project_root: &Path) -> Vec<uze_core::memory::MemoryEntry> {
        memory::source(&self.transcripts_root, project_root, self.id())
    }

    /// Claude's system prompt carries its own memory instruction, which
    /// outweighs anything a project's context says, so a Claude agent
    /// remembers the way Claude does and UZE reads it.
    fn writes_own_memory(&self) -> bool {
        true
    }

    fn deliver_context(
        &self,
        _home: &uze_core::UzeHome,
        ctx: &uze_core::integration::AgentContext,
    ) -> Result<uze_core::integration::ContextContribution> {
        runtime::agent_context(ctx)
    }

    fn flag_catalog(&self) -> uze_core::flag_catalog::FlagCatalog {
        flags::CATALOG
    }

    fn managed_environment(&self) -> &'static [&'static str] {
        flags::MANAGED_ENVIRONMENT
    }

    fn machine_inventory(&self) -> Option<Vec<uze_core::inventory::FoundResource>> {
        let config = self.skills_dir.parent()?;
        Some(inventory::machine_inventory(&inventory::ClaudeHome {
            config,
            command_home: &self.command_home,
            uze_home: &self.uze_home,
        }))
    }

    fn session_counts(&self) -> Option<uze_core::inventory::SessionCounts> {
        inventory::session_counts(&self.transcripts_root)
    }

    fn usage_records(
        &self,
        since: std::time::SystemTime,
    ) -> Option<Vec<uze_core::usage::UsageRecord>> {
        Some(usage::records(&self.transcripts_root, since))
    }

    fn read_usage(
        &self,
        record: &uze_core::usage::UsageRecord,
        from: uze_core::usage::Resume,
    ) -> Option<uze_core::usage::UsageRead> {
        usage::read(record, from)
    }

    fn conversation_digest(
        &self,
        session: &uze_core::session::SessionId,
        cwd: &Path,
        since_unix: Option<u64>,
    ) -> Option<uze_core::session::ConversationDigest> {
        digest::read(
            &session::transcript_path(&self.transcripts_root, cwd, session),
            since_unix,
        )
    }

    fn observe_session(
        &self,
        ctx: &uze_core::integration::ObservationContext,
    ) -> Option<uze_core::session::SessionId> {
        session::observe(&self.transcripts_root, ctx)
    }

    fn session_exists(&self, session: &uze_core::session::SessionId, cwd: &Path) -> bool {
        session::exists(&self.transcripts_root, cwd, session)
    }

    /// Pure check for status views: `claude_runtime_projection` writes its
    /// files as an idempotent refresh, so the launch path and the status
    /// path must not share the write — the popup asks this instead of the
    /// real contribution (see `runtime::projection_would_activate`).
    fn runtime_contribution_would_activate(&self, ctx: &RuntimeContext) -> bool {
        runtime::projection_would_activate(ctx)
    }

    fn runtime_projects_project_context(&self) -> bool {
        true
    }

    fn configuration_in_a_directory(&self) -> &'static [&'static str] {
        &[
            ".mcp.json",
            // Whole, since it lists the directory.
            ".claude",
            // Handed to it by the launcher.
            ".agents/agents",
            ".agents/skills",
        ]
    }

    fn configuration_below_a_directory(&self) -> &'static [&'static str] {
        &[".claude/skills"]
    }

    /// It loads the skills of a directory it is handed.
    fn directories_named_by(&self, arguments: &[OsString]) -> Vec<PathBuf> {
        DirectoryFlag {
            names: &[runtime::ADD_DIR_FLAG],
            attached: None,
            takes_many: true,
        }
        .values(arguments)
    }

    /// Claude Code reads neither `.agents/` kind; its launcher links both
    /// into the `--add-dir` target (see `runtime::project_resource_projection`).
    fn project_resource_route(&self, _resource: AgentsDirectoryResource) -> ProjectResourceRoute {
        ProjectResourceRoute::RuntimeProjection
    }

    fn rules_route(&self) -> RulesRoute {
        crate::rules::adapted_route(hooks::RULES_REASON)
    }

    fn attach_rules_engine(&self) -> Result<Vec<ManagedArtifact>> {
        RULES.attach(&self.uze_home, self.id(), &self.hooks_config_path())
    }

    fn provision(&self, runner: &dyn ProcessRunner) -> Result<ProvisioningResult> {
        let executable = self.provisioning_executable();
        let route = OfficialRoute {
            label: "Claude Code",
            program: "claude",
            install: official_installer(
                Some(("https://claude.ai/install.sh", "bash")),
                Some("https://claude.ai/install.ps1"),
            ),
            update: ProcessSpec::new(executable.clone(), ["update"]).with_inherited_output(),
            environment: &[],
            method: "official-native-installer",
            manual_route: "https://code.claude.com/docs/en/installation",
        };
        provision_cli(
            runner,
            route,
            &executable,
            &self.uze_home.shims_dir(),
            self.detect(),
            claude_version,
        )
    }

    fn install(&self, home: &UzeHome, detection: &HarnessDetection) -> Result<()> {
        fs::create_dir_all(&self.skills_dir).map_err(UzeError::write(&self.skills_dir))?;
        state::record(
            home,
            self.id(),
            state::IntegrationRecord {
                version: detection.version.clone(),
                strategy: "managed-user-scope-skills-dir".to_owned(),
            },
        )
    }

    fn generated_requirements(
        &self,
        _package: &StoredPackage,
        resources: &[&Resource],
    ) -> Vec<(
        uze_core::requirement::Requirement,
        uze_core::requirement::RequirementSource,
    )> {
        crate::hooks::generated_requirements(self, HOOKS, resources)
    }

    fn exposure_plan(&self, resource: &Resource) -> ExposurePlan {
        match resource.capability.kind {
            CapabilityKind::AgentSkill => self.skill_exposure_plan(resource),
            CapabilityKind::Mcp => self.mcp_exposure_plan(resource),
            CapabilityKind::Agent => self.agent_exposure_plan(resource),
            CapabilityKind::Hook => self.hook_exposure_plan(resource),
        }
    }

    fn facts(&self) -> &'static [HarnessFact] {
        FACTS
    }

    fn skill_discovery_root(&self) -> Option<std::path::PathBuf> {
        Some(self.skills_dir.clone())
    }

    /// Claude namespaces plugin skills itself (`/flow:review` for a plugin
    /// named `flow` — see `docs/capabilities/skill-invocation-policy.md`),
    /// so UZE never materializes the namespace into the plugin: the plugin
    /// declares the plain logical name and Claude owns the `plugin:` prefix.
    /// For the capability-level fallback the physical name is the stable
    /// namespaced label (ADR-026).
    ///
    /// An MCP server registered outside a plugin goes through `claude mcp
    /// add`, which accepts only letters, digits, `-` and `_` ("Invalid name
    /// std@cardinal-rtc" refused the whole install on 1.0.0-beta.3): the
    /// plugin and server name first, then qualified by the marketplace for
    /// the rare collision, every other character spelled as `-`.
    fn exposure_name_candidates(&self, resource: &Resource) -> Vec<String> {
        if resource.capability.kind == CapabilityKind::Mcp {
            return mcp_registry_names(&self.uze_home, resource);
        }
        if !resource.capability.kind.is_invoked_by_label() {
            return default_exposure_name_candidates(resource);
        }
        let active_name = active_plugin_name(&self.uze_home, resource);
        qualified_exposure_name_candidates(resource, &active_name)
    }

    fn package_receipt_serves(&self, receipt: &AttachmentReceipt) -> bool {
        marketplace::receipt_serves::<ClaudeMarketplace>(receipt)
    }

    fn package_exposure_plan(
        &self,
        package: &StoredPackage,
        resources: &[&Resource],
    ) -> Option<PackageExposurePlan> {
        marketplace::package_plan::<ClaudeMarketplace>(package, resources)
    }

    /// Claude loads a plugin's agents but ignores four fields a user agent
    /// honours (plugin components reference: "Ignored fields:
    /// `permissionMode`, `hooks`, `mcpServers`, and `initialPrompt`"), so an
    /// agent that declares one reaches it without that part.
    fn check_capability(&self, resource: &Resource) -> Findings {
        if resource.capability.kind != CapabilityKind::Agent {
            return crate::shared::skill::hand_written_controls(
                resource,
                &[&["disable-model-invocation"], &["user-invocable"]],
            );
        }
        let Some(document) = AgentDocument::parse(&resource.capability.payload) else {
            return Findings::default();
        };
        agent_block(&CLAUDE_AGENT_DIALECT, &self.harness_keys(), &document).1
    }

    fn packaged_shortfall(
        &self,
        _package: &StoredPackage,
        resource: &Resource,
    ) -> Option<(CompatibilityRoute, String)> {
        if resource.capability.kind != CapabilityKind::Agent {
            return None;
        }
        let document = AgentDocument::parse(&resource.capability.payload)?;
        let ignored = plugin_agent_ignored(&document, &self.harness_keys());
        (!ignored.is_empty()).then(|| {
            (
                CompatibilityRoute::Degraded,
                format!(
                    "Claude Code ignores these fields on an agent a plugin delivers: {}.",
                    ignored.join(", ")
                ),
            )
        })
    }

    /// The plugin UZE handed Claude must still be there, in Claude's cache
    /// as much as in UZE's marketplace; and a user agent is named by its
    /// frontmatter `name`, which must be the label it is filed under.
    fn withheld_paths(&self, package: &StoredPackage) -> Vec<uze_core::integration::WithheldPath> {
        generate::withheld_paths(package)
    }

    fn package_executions(
        &self,
        package_root: &std::path::Path,
    ) -> Result<Vec<uze_core::trust::ExecutableCapability>> {
        plugin::envelope_executions(package_root)
    }

    fn unreadable(
        &self,
        package: &StoredPackage,
        receipt: &AttachmentReceipt,
        served: &[&Resource],
    ) -> Vec<UnreadableDelivery> {
        match &receipt.artifact {
            ManagedArtifact::IntegrationOwned {
                kind,
                selector,
                detail,
            } if marketplace::receipt_origin::<ClaudeMarketplace>(kind).is_some() => {
                plugin::plugin_unreadable(
                    &self.command_home,
                    marketplace::detail_path(detail, "package_root")
                        .unwrap_or_else(|| package.root.clone()),
                    selector,
                    served,
                )
            }
            ManagedArtifact::GeneratedFile { path, .. } => served
                .iter()
                .filter(|resource| resource.capability.kind == CapabilityKind::Agent)
                .filter_map(|resource| {
                    user_agent_unreadable(path).map(|reason| UnreadableDelivery {
                        capability: resource.identity(),
                        reason,
                    })
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn attach_package(
        &self,
        package: &StoredPackage,
        _plan: &PackageExposurePlan,
    ) -> Result<Option<AttachmentReceipt>> {
        let executable = self.provisioning_executable();
        marketplace::attach_package::<ClaudeMarketplace>(
            Path::new(&executable),
            &self.command_home,
            &self.uze_home,
            self.id(),
            package,
        )
        .map(Some)
    }

    fn switched_off(&self, receipt: &AttachmentReceipt) -> bool {
        match &receipt.artifact {
            ManagedArtifact::IntegrationOwned { kind, selector, .. }
                if marketplace::receipt_origin::<ClaudeMarketplace>(kind).is_some() =>
            {
                plugin::plugin_switched_off(
                    Path::new(&self.provisioning_executable()),
                    &self.command_home,
                    selector,
                )
            }
            _ => false,
        }
    }

    fn switch_off(&self, receipt: &AttachmentReceipt) -> Result<()> {
        match &receipt.artifact {
            ManagedArtifact::IntegrationOwned { kind, selector, .. }
                if marketplace::receipt_origin::<ClaudeMarketplace>(kind).is_some() =>
            {
                plugin::switch_off_plugin(
                    Path::new(&self.provisioning_executable()),
                    &self.command_home,
                    selector,
                )
            }
            _ => Ok(()),
        }
    }

    fn registrations(
        &self,
        read: uze_core::integration::RegistrationRead,
    ) -> Vec<uze_core::integration::VendorRegistration> {
        let executable = self.provisioning_executable();
        marketplace::registration::<ClaudeMarketplace>(
            Path::new(&executable),
            &self.command_home,
            &self.uze_home,
            read,
        )
        .into_iter()
        .collect()
    }

    fn repoint_registration(
        &self,
        registration: &uze_core::integration::VendorRegistration,
    ) -> Result<()> {
        let executable = self.provisioning_executable();
        marketplace::repoint::<ClaudeMarketplace>(
            Path::new(&executable),
            &self.command_home,
            &self.uze_home,
            registration,
        )
    }

    fn withdraw_registrations(&self) -> Result<Vec<String>> {
        let executable = self.provisioning_executable();
        crate::shared::withdraw::marketplaces::<ClaudeMarketplace>(
            Path::new(&executable),
            &self.command_home,
            &self.uze_home,
        )
    }

    fn republish_packages(&self, packages: &[StoredPackage]) -> Result<()> {
        let executable = self.provisioning_executable();
        marketplace::republish::<ClaudeMarketplace>(
            Path::new(&executable),
            &self.command_home,
            &self.uze_home,
            self.id(),
            packages,
        )
    }

    fn publication(&self, packages: &[StoredPackage]) -> PublicationStatus {
        marketplace::publication::<ClaudeMarketplace>(&self.uze_home, self.id(), packages)
    }

    fn publish_build(
        &self,
        package: &StoredPackage,
        inputs: &uze_core::integration::BuildInputs<'_>,
        recorded: Option<&AttachmentReceipt>,
    ) -> Result<Option<AttachmentReceipt>> {
        crate::shared::build::publish(
            crate::shared::build::Publication::new(
                &STORE,
                &self.uze_home,
                self.id(),
                package,
                inputs,
                recorded,
            ),
            |dir, root| marketplace::render_build::<ClaudeMarketplace>(package, dir, root),
        )
        .map(Some)
    }

    fn attach(&self, resource: &Resource) -> Result<Option<ManagedArtifact>> {
        let ExposureMechanism::Managed(artifact) = self.exposure_plan(resource).mechanism else {
            return Ok(None);
        };
        let attached = match &artifact {
            ManagedArtifact::GeneratedTree { path, .. } => {
                return self.attach_skill(resource, path).map(Some);
            }
            ManagedArtifact::VendorConfigEntry {
                entry_name,
                command,
                args,
                ..
            } => {
                let executable = self.provisioning_executable();
                attach_mcp_entry(
                    Path::new(&executable),
                    &self.command_home,
                    entry_name,
                    command,
                    args,
                )?;
                true
            }
            artifact @ ManagedArtifact::HookConfigEntry { .. } => {
                HOOKS.attach_entry(
                    &self.uze_home,
                    self.id(),
                    &HookEntry::recorded(artifact).expect("a hook config entry"),
                )?;
                true
            }
            ManagedArtifact::GeneratedFile { .. } => {
                artifact.attach_standard()?;
                true
            }
            _ => false,
        };
        Ok(attached.then_some(artifact))
    }

    fn inspect_receipt(&self, receipt: &AttachmentReceipt) -> AttachmentInspection {
        match &receipt.artifact {
            artifact @ ManagedArtifact::VendorConfigEntry { .. } => mcp::inspect_claude_mcp(
                &mcp::user_config_path(&self.command_home),
                &McpEntry::recorded(artifact).expect("a vendor config entry"),
            ),
            artifact @ ManagedArtifact::HookConfigEntry { .. } => {
                HOOKS.inspect_entry(&HookEntry::recorded(artifact).expect("a hook config entry"))
            }
            artifact if crate::rules::is_rules_artifact(artifact) => {
                crate::rules::inspect(artifact)
            }
            artifact if crate::shared::build::is_build(artifact) => {
                crate::shared::build::inspect(&STORE, &self.uze_home, receipt)
            }
            ManagedArtifact::IntegrationOwned {
                kind,
                selector,
                detail,
            } if marketplace::receipt_origin::<ClaudeMarketplace>(kind).is_some() => {
                let executable = self.provisioning_executable();
                marketplace::inspect_package::<ClaudeMarketplace>(
                    Path::new(&executable),
                    &self.command_home,
                    selector,
                    detail,
                )
            }
            _ => receipt.artifact.inspect_standard(),
        }
    }

    fn detach_receipt(&self, receipt: &AttachmentReceipt) -> Result<AttachmentInspection> {
        let inspection = self.inspect_receipt(receipt);
        if inspection.state != AttachmentState::Matched {
            return Ok(inspection);
        }
        match &receipt.artifact {
            ManagedArtifact::VendorConfigEntry { entry_name, .. } => {
                let executable = self.provisioning_executable();
                mcp::detach_mcp_entry(Path::new(&executable), &self.command_home, entry_name)?;
                Ok(AttachmentInspection {
                    state: AttachmentState::Missing,
                    reason: "Claude managed MCP entry detached via CLI".to_owned(),
                })
            }
            artifact @ ManagedArtifact::HookConfigEntry { .. } => {
                HOOKS.detach_entry(&HookEntry::recorded(artifact).expect("a hook config entry"))
            }
            artifact if crate::rules::is_rules_artifact(artifact) => crate::rules::detach(artifact),
            artifact if crate::shared::build::is_build(artifact) => {
                crate::shared::build::detach(&STORE, &self.uze_home, receipt)
            }
            ManagedArtifact::IntegrationOwned { kind, selector, .. }
                if marketplace::receipt_origin::<ClaudeMarketplace>(kind).is_some() =>
            {
                let executable = self.provisioning_executable();
                marketplace::detach_package::<ClaudeMarketplace>(
                    Path::new(&executable),
                    &self.command_home,
                    &self.uze_home,
                    receipt,
                    selector,
                )?;
                Ok(AttachmentInspection {
                    state: AttachmentState::Missing,
                    reason: "Claude native plugin detached".to_owned(),
                })
            }
            _ => crate::shared::path::detach_skill_link(receipt, |target| {
                self.cleanup_unused_wrapper(target)
            }),
        }
    }
}

/// What Claude Code ignores on an agent a plugin ships (plugin components
/// reference, "Ignored fields"): each would let the agent's author widen
/// what Claude lets it do, which only the operator grants.
const PLUGIN_AGENT_IGNORED: [&str; 4] = ["permissionMode", "hooks", "mcpServers", "initialPrompt"];

const PLUGIN_AGENT_IGNORED_REASON: &str = "Claude Code ignores it on an agent a plugin ships, and \
     UZE delivers a plugin's agent under the same rule wherever it lands";

/// A plugin's agent delivered outside the plugin, as a Claude user agent:
/// named by its frontmatter `name`, which becomes the label, and keeping
/// every authored field but those Claude ignores on a plugin's agent.
/// Claude would honour them in a user agent, so a plugin could otherwise
/// grant itself, by being delivered loose, what its envelope denies it.
const CLAUDE_USER_AGENT: MarkdownAgent = MarkdownAgent {
    store: &STORE,
    name_in_frontmatter: true,
    set: &[],
    keep: |field| !PLUGIN_AGENT_IGNORED.contains(&field),
    dialect: &CLAUDE_AGENT_DIALECT,
};

/// What Claude Code reads under `harness.claude-code` on an agent (subagents
/// reference). Claude tolerates a field it does not know, so one outside
/// this list is carried, unverified.
pub(crate) const CLAUDE_AGENT_DIALECT: AgentDialect = AgentDialect {
    known: &[
        ("model", Shape::Text),
        ("tools", Shape::TextOrList),
        ("disallowedTools", Shape::TextOrList),
        ("color", Shape::Text),
        (
            "permissionMode",
            Shape::Withheld(PLUGIN_AGENT_IGNORED_REASON),
        ),
        ("hooks", Shape::Withheld(PLUGIN_AGENT_IGNORED_REASON)),
        ("mcpServers", Shape::Withheld(PLUGIN_AGENT_IGNORED_REASON)),
        (
            "initialPrompt",
            Shape::Withheld(PLUGIN_AGENT_IGNORED_REASON),
        ),
    ],
    carries_unknown: true,
};

/// The authored fields a plugin's agent does not carry, at the root and in
/// its `harness.claude-code` block.
fn plugin_agent_ignored(document: &AgentDocument, keys: &[&str]) -> Vec<String> {
    PLUGIN_AGENT_IGNORED
        .into_iter()
        .filter(|field| document.frontmatter.contains_key(field))
        .map(str::to_owned)
        .chain(withheld(&CLAUDE_AGENT_DIALECT, keys, document))
        .collect()
}

impl ClaudeIntegration {
    /// Only reached when the package is not delivered as a plugin: Claude
    /// names a user agent after its frontmatter `name`, so the generated
    /// definition is named with the label and keeps every other field
    /// a plugin's agent may hold, Claude's own format being the canonical
    /// one.
    fn agent_exposure_plan(&self, resource: &Resource) -> ExposurePlan {
        let keys = self.harness_keys();
        let not_carried = AgentDocument::parse(&resource.capability.payload)
            .map(|document| plugin_agent_ignored(&document, &keys))
            .unwrap_or_default();
        let label = agent_label(&self.uze_home, resource);
        let content = markdown_agent(&label, resource, &CLAUDE_USER_AGENT, &keys);
        agent_file_plan(
            &self.agents_dir,
            &label,
            "md",
            content,
            projection_route(
                "Claude Code natively discovers Markdown subagents from its user agents directory; outside a plugin UZE writes the definition there under the agent's label, receipt-owned by its content, without the fields Claude ignores on a plugin's agent (permissionMode, hooks, mcpServers, initialPrompt), since a user agent would honour them.",
                &not_carried,
            ),
        )
    }

    fn hook_exposure_plan(&self, resource: &Resource) -> ExposurePlan {
        HOOKS.entry_plan(
            &self.uze_home,
            resource,
            self.hooks_config_path(),
            "Claude Code reads `hooks` from its user settings file; UZE merges one group entry per canonical hook (matcher and timeout preserved) whose command is the generated `hooks/exec` wrapper — the handlers run against the portable HOOK_* contract with no UZE binary on the execution path — and keeps the exact entry receipt-owned. The generated settings entry follows the plugin `hooks/hooks.json` group form; SessionStart is Claude's own event, matched on the session's source.",
        )
    }
}

/// Why Claude Code would not show the agent at `path` under the label it
/// is filed under.
fn user_agent_unreadable(path: &Path) -> Option<String> {
    let document = match delivered_agent(path) {
        Ok(document) => document,
        Err(reason) => return Some(reason),
    };
    let label = path.file_stem()?.to_str()?;
    match document.name.as_deref() {
        None => Some(format!(
            "{} has no `name`, which is what Claude Code names a user agent by",
            path.display()
        )),
        Some(name) if name != label => Some(format!(
            "Claude Code names this agent `{name}` after its frontmatter, not `{label}`, the \
             label it is delivered under"
        )),
        Some(_) => None,
    }
}

/// `claude --version` prints "2.1.239 (Claude Code)" — the version leads.
fn claude_version(program: &str) -> HarnessDetection {
    detect_version(program, VersionToken::First)
}

/// The names Claude's MCP registry accepts for a server, most readable
/// first: `<plugin>-<server>`, then `<plugin>-<marketplace>-<server>`.
fn mcp_registry_names(uze_home: &UzeHome, resource: &Resource) -> Vec<String> {
    let Some(server) = resource.logical_capability_name() else {
        return Vec::new();
    };
    let plugin = active_plugin_name(uze_home, resource);
    let marketplace = resource.package_id.marketplace();
    [
        format!("{plugin}-{server}"),
        format!("{plugin}-{marketplace}-{server}"),
    ]
    .into_iter()
    .map(|name| {
        name.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '-'
                }
            })
            .collect()
    })
    .collect()
}

/// What claude was measured to do, each fact with the Lab check proving it.
const FACTS: &[HarnessFact] = &[
    HarnessFact {
        subject: "project agents",
        fact: "reads no `./.agents/agents`, and offers an agent linked into an `--add-dir` target's `.claude/agents`",
        measured_on: VERSION,
        proven_by: "contract/context.py::_assert_project_agent",
    },
    HarnessFact {
        subject: "agents",
        fact: "offers a plugin's agent as `<plugin>:<subdirectories>:<name>`",
        measured_on: VERSION,
        proven_by: "contract/agent.py::_assert_dispatch",
    },
    HarnessFact {
        subject: "agents",
        fact: "runs an agent on the model its `harness.claude-code` block names",
        measured_on: VERSION,
        proven_by: "contract/agent.py::_assert_block_model",
    },
    HarnessFact {
        subject: "plugins",
        fact: "reads a directory-marketplace plugin live from its source; its cache copy drops linked files",
        measured_on: "2.1.283",
        proven_by: "experiments/claude/parity.py::observed",
    },
    HarnessFact {
        subject: "placeholders",
        fact: "expands only `${CLAUDE_PLUGIN_ROOT}`, so UZE resolves `${PLUGIN_ROOT}` itself",
        measured_on: VERSION,
        proven_by: "contract/skill.py::_assert_plugin_root",
    },
    HarnessFact {
        subject: "skills",
        fact: "honours `disable-model-invocation` and `user-invocable`",
        measured_on: VERSION,
        proven_by: "contract/skill.py::_assert_invocation",
    },
    HarnessFact {
        subject: "hooks",
        fact: "runs a delivered `SessionStart`, `PostToolUse` and `Stop` group, each \
               naming its event",
        measured_on: VERSION,
        proven_by: "contract/hooks.py::_events",
    },
    HarnessFact {
        subject: "hooks",
        fact: "puts a call a hook answers with `permissionDecision: ask` to the person, \
               showing the hook's reason, and runs it once approved",
        measured_on: VERSION,
        proven_by: "contract/hooks.py::_ask",
    },
    HarnessFact {
        subject: "hooks",
        fact: "runs the input a PreToolUse hook hands back as `updatedInput` beside `allow`",
        measured_on: VERSION,
        proven_by: "contract/hooks.py::_transform",
    },
    HarnessFact {
        subject: "marketplaces",
        fact: "holds an author-enveloped plugin and a generated one in one directory marketplace, and installs both",
        measured_on: "2.1.316",
        proven_by: "experiments/claude/source-tie.py::_assert_enveloped_beside_generated",
    },
    HarnessFact {
        subject: "marketplaces",
        fact: "installs, enabled, a plugin uninstalled from one directory marketplace and installed from another that lists it beside a generated plugin, which stays enabled; removing the first leaves none of its plugins",
        measured_on: "2.1.316",
        proven_by: "experiments/claude/marketplace-merge.py::_assert_merged_plugin_comes_back_enabled",
    },
    HarnessFact {
        subject: "marketplaces",
        fact: "reads an installed directory-marketplace plugin in place from the marketplace source, not from its cache copy",
        measured_on: "2.1.316",
        proven_by: "experiments/claude/source-tie.py::_assert_loads_in_place",
    },
    HarnessFact {
        subject: "marketplaces",
        fact: "fails to load a directory-marketplace plugin whose source was moved away",
        measured_on: "2.1.316",
        proven_by: "experiments/claude/source-tie.py::_assert_source_gone_fails",
    },
    HarnessFact {
        subject: "marketplaces",
        fact: "repoints a marketplace on a same-name `marketplace add` of another directory, its plugins kept installed and enabled",
        measured_on: "2.1.316",
        proven_by: "experiments/claude/source-tie.py::_assert_same_name_add_repoints",
    },
    HarnessFact {
        subject: "marketplaces",
        fact: "refuses a `file://` marketplace source",
        measured_on: "2.1.316",
        proven_by: "experiments/claude/source-tie.py::_assert_file_url_refused",
    },
];
/// The version the facts above were measured on.
const VERSION: &str = "2.1.314";

#[cfg(test)]
mod lifecycle_tests {
    use std::path::Path;

    use crate::shared::mcp::McpEntry;
    use uze_core::integration::AttachmentState;

    use super::fs;
    use super::mcp::inspect_claude_mcp;

    fn check(value: &str) -> AttachmentState {
        let root = uze_testkit::temp::scratch("claude-config");
        fs::create_dir_all(&root).unwrap();
        let path = root.join(".claude.json");
        fs::write(&path, value).unwrap();
        let state = inspect_claude_mcp(
            &path,
            &McpEntry::planned("uze-x", Path::new("tool"), &["a".to_owned()]),
        )
        .state;
        let _ = fs::remove_dir_all(root);
        state
    }
    #[test]
    fn intact_is_matched_and_unknown_fields_tolerated() {
        assert_eq!(
            check(
                r#"{"mcpServers":{"uze-x":{"command":"tool","args":["a"],"extra":true},"other":{"command":"x"}},"unknown":1}"#
            ),
            AttachmentState::Matched
        );
    }
    #[test]
    fn absent_is_missing() {
        assert_eq!(check(r#"{"mcpServers":{}}"#), AttachmentState::Missing);
    }
    #[test]
    fn command_or_args_change_is_drifted() {
        assert_eq!(
            check(r#"{"mcpServers":{"uze-x":{"command":"other","args":["a"]}}}"#),
            AttachmentState::Drifted
        );
        assert_eq!(
            check(r#"{"mcpServers":{"uze-x":{"command":"tool","args":["b"]}}}"#),
            AttachmentState::Drifted
        );
    }
    #[test]
    fn malformed_is_blocked() {
        assert_eq!(check("{bad"), AttachmentState::Blocked);
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn detaching_a_skill_reference_cleans_an_unreferenced_owned_shim() {
        use super::ClaudeIntegration;
        use std::os::unix::fs::symlink;
        use uze_core::home::UzeHome;
        use uze_core::integration::{AttachmentReceipt, IntegrationPort, ManagedArtifact};

        let root = uze_testkit::temp::scratch("claude-shim");
        let uze_home = UzeHome::at(root.join("uze"));
        let integration = ClaudeIntegration::new(root.join("claude"), uze_home.clone());
        fs::create_dir_all(&integration.skills_dir).unwrap();
        let shim = uze_home
            .generated_attachments_dir("claude")
            .join("uze-example");
        fs::create_dir_all(shim.join(".claude-plugin")).unwrap();
        fs::write(shim.join(".claude-plugin/plugin.json"), "{}").unwrap();
        let source = root.join("source/SKILL.md");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "skill").unwrap();
        symlink(&source, shim.join("SKILL.md")).unwrap();
        let reference = integration.skills_dir.join("uze-example");
        symlink(&shim, &reference).unwrap();
        let receipt = AttachmentReceipt {
            package_id: "example".to_owned(),
            resource_identity: Some("skill:example".to_owned()),
            integration: integration.id().to_owned(),
            artifact: ManagedArtifact::SymlinkReference {
                path: reference,
                target: shim.clone(),
            },
        };
        assert_eq!(
            integration.detach_receipt(&receipt).unwrap().state,
            AttachmentState::Missing
        );
        assert!(!shim.exists());
        let _ = fs::remove_dir_all(root);
    }
}
