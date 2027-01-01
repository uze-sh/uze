//! OpenCode V2 does not consume the external plugin envelope. It does natively
//! discover user Agent Skills in `~/.config/opencode/skills` and reads local
//! MCP definitions from its global config, so this integration decomposes
//! only those portable capabilities — including the canonical invocation
//! policy, which OpenCode V2 expresses natively in SKILL.md frontmatter
//! (`metadata.opencode/autoinvoke`), so the vendor Command
//! primitive is never needed (ADR-030 §9).
//!
//! Split by concern: [`mcp`] (the global `mcp.<name>` config entries),
//! [`skills`] (the managed skills-dir reference), and [`provision`]
//! (install/update, plus detecting whichever of `opencode`/`opencode2` is
//! present). Dispatching `opencode` to a binary actually named `opencode2`
//! is handled by the generic PATH shim (`runtime_executable_aliases` below),
//! not by anything in this module. This file is the composition root: the
//! `OpenCodeIntegration` struct and its `IntegrationPort` impl, delegating
//! to each submodule.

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
    exposure::{ExposureMechanism, ExposurePlan},
    home::UzeHome,
    hook::PortableHook,
    integration::{
        AttachmentInspection, AttachmentReceipt, AttachmentState, ContextDelivery,
        HarnessDetection, IntegrationPort, ManagedArtifact, UnreadableDelivery, active_plugin_name,
        default_exposure_name_candidates, qualified_exposure_name_candidates,
    },
    provisioning::{ProcessRunner, ProvisioningResult},
    router::HarnessCapabilities,
    state,
    store::PackageId,
};

mod agent_context;
mod distribution;
pub(crate) mod earlier;
mod flags;
mod hooks;
mod inventory;
mod mcp;
mod project_agents;
mod provision;
pub(crate) mod runtime_plugin;
mod session;
mod skills;
mod usage;

pub(crate) use hooks::{HOOKS, RULES};

/// This harness's vendor store: the one directory under `$UZE_HOME` it
/// reads, holding one build per package.
pub(crate) const STORE: crate::shared::build::VendorStore = crate::shared::build::VendorStore {
    vendor: "opencode",
    dialect: 1,
    build_name: crate::shared::build::package_id_name,
    carried: &[],
};

use crate::hooks as hook_projection;
use crate::shared::agent::{
    MarkdownAgent, PORTABLE_AGENT_FIELDS, agent_file_plan, agent_label, delivered_agent,
    fields_not_carried, markdown_agent, projection_route,
};
use crate::shared::arguments;
use crate::shared::dialect::{AgentDialect, Shape, agent_block, withheld};
use crate::shared::json_config;
use crate::shared::mcp::McpEntry;
use crate::shared::plan::blocked;
use mcp::attach_mcp_config;
use provision::{provision_opencode, resolve_opencode_binary};
use uze_core::capability::harness::Findings;
use uze_core::integration::{HarnessFact, ProjectResourceRoute, SetupShortfall};
use uze_core::project_context::AgentsDirectoryResource;

/// OpenCode does not consume the external plugin envelope. It natively
/// discovers user Agent Skills in its own `~/.config/opencode/skills` and
/// reads local MCP definitions from its global config, so this integration
/// decomposes only those portable capabilities.
#[derive(Clone)]
pub struct OpenCodeIntegration {
    skills_dir: PathBuf,
    agents_dir: PathBuf,
    config_path: PathBuf,
    /// `HOME` for the conversation listing the harness answers: the parent
    /// of `agents_home`, as for every peer.
    command_home: PathBuf,
    /// Where `worktree_create` makes checkouts by default: `<data>/worktree`,
    /// `<data>` being `$XDG_DATA_HOME/opencode`, else
    /// `~/.local/share/opencode` (`opencode debug paths`, 2.0.29).
    worktree_dir: PathBuf,
    uze_home: UzeHome,
}

impl OpenCodeIntegration {
    pub fn new(agents_home: PathBuf, config_path: PathBuf, uze_home: UzeHome) -> Self {
        let config_dir = config_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let command_home = agents_home
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| agents_home.clone());
        Self {
            // Its own root, not the `~/.agents/skills` it also reads: that
            // one is Codex's, and OpenCode's own root wins a name found in
            // both, so the skill it shows is the one encoded for it.
            skills_dir: config_dir.join("skills"),
            agents_dir: config_dir.join("agents"),
            config_path,
            worktree_dir: command_home.join(".local/share/opencode/worktree"),
            command_home,
            uze_home,
        }
    }
    /// What a conversation query needs: the real binary to ask, and the
    /// `HOME` to ask it under. `None` when the harness is not installed.
    fn session_query(&self) -> Option<(PathBuf, PathBuf)> {
        let executable = session::executable(&self.uze_home.shims_dir())?;
        Some((executable, self.command_home.clone()))
    }

    /// Env-based constructor for the CLI composition root (`registry.rs`).
    pub fn from_env(uze_home: UzeHome) -> Result<Self> {
        let home = uze_core::user_home().ok_or(UzeError::MissingHomeDirectory)?;
        let config_root = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));
        let mut integration = Self::new(
            home.join(".agents"),
            config_root.join("opencode/opencode.json"),
            uze_home,
        );
        if let Some(data_root) = std::env::var_os("XDG_DATA_HOME") {
            integration.worktree_dir = PathBuf::from(data_root).join("opencode/worktree");
        }
        Ok(integration)
    }
}

impl IntegrationPort for OpenCodeIntegration {
    fn id(&self) -> &'static str {
        "opencode"
    }

    /// No derived view to rebuild; what an earlier layout staged for this
    /// harness and nothing names any more goes.
    fn republish_packages(&self, _packages: &[uze_core::store::StoredPackage]) -> Result<()> {
        crate::shared::earlier::retire_unnamed_attachments(&self.uze_home, "opencode", Vec::new)
    }

    /// `opencode` is both the stable id and the name people type — the
    /// label capitalizes the product name so every harness reads as one.
    fn display_name(&self) -> &'static str {
        "OpenCode"
    }

    fn description(&self) -> &'static str {
        "Open-source, model-agnostic coding agent CLI"
    }

    /// A **mention**, not a slash command. V2's picker renders every
    /// discovered Skill as `"@" + id` and `SessionPrompt.prepare` expands a
    /// mentioned Skill's body into the user message, whatever its policy,
    /// which is one reason `invoke.user: false` is Degraded here (see
    /// `skills.rs`). The Lab
    /// types this exact form (`harnesses/opencode/bindings.py::invoke`).
    fn invocation_prefix(&self) -> &'static str {
        "@"
    }

    /// simple-icons' `opencode` mark (CC0-1.0). Monochrome, carrying one dark
    /// fill that the docs site inverts for its dark theme — see `codex.rs` for
    /// why `currentColor` cannot be used here.
    fn icon_path(&self) -> Option<&'static str> {
        Some("/harnesses/opencode.svg")
    }

    fn homepage(&self) -> Option<&'static str> {
        Some("https://opencode.ai")
    }

    /// Reads the shared `AGENTS.md` natively; since 2.4.0 a directory with
    /// no `AGENTS.md` is read through its `CLAUDE.md`, and with no global
    /// `AGENTS.md` it reads `~/.claude/CLAUDE.md` (instructions docs). UZE
    /// maintains no artifact for it.
    fn context_delivery(&self) -> ContextDelivery {
        ContextDelivery::Native { files: &[] }
    }

    /// OpenCode's own Skills docs (opencode.ai/docs/skills, 2026) document
    /// loading `.agents/skills/*/SKILL.md` "along the way" walking up from
    /// cwd — a project-local convention read directly by the `opencode`
    /// binary, with no UZE involvement, independent of the user-scope skills
    /// this integration writes elsewhere. Measured on 2.0.18 (Lab
    /// `context-project-skill-reaches-model`).
    ///
    /// It does not read `./.agents/agents`, and no launch can hand it a
    /// project's agents: `OPENCODE_CONFIG_DIR` replaces the user's
    /// configuration directory, and the additive `OPENCODE_CONFIG` and
    /// `OPENCODE_CONFIG_CONTENT` are read by the process that starts the
    /// server. A default launch attaches to the shared background service,
    /// which keeps the environment of whichever launch started it and
    /// serves every project from it: one project's agents would reach the
    /// next, and a later launch's would reach none (measured,
    /// `experiments/opencode/project-agents`). The one path left,
    /// `.opencode/agents` inside the checkout, is a write UZE never makes.
    fn withheld_paths(
        &self,
        package: &uze_core::store::StoredPackage,
    ) -> Vec<uze_core::integration::WithheldPath> {
        crate::rules::withheld(package).into_iter().collect()
    }

    fn rules_route(&self) -> uze_core::integration::RulesRoute {
        crate::rules::adapted_route(hooks::RULES_REASON)
    }

    /// UZE's plugin, once setup has written it: delivered on no package's
    /// account, and owned by receipts like anything else UZE delivers.
    fn setup_artifacts(&self) -> Vec<ManagedArtifact> {
        if self.plugin_state() == runtime_plugin::PluginState::Installed {
            runtime_plugin::artifacts(self.config_root()).into()
        } else {
            Vec::new()
        }
    }

    /// The rules section rides UZE's plugin, so an operator's file at its
    /// path refuses the delivery rather than recording one nothing runs.
    fn attach_rules_engine(&self) -> Result<Vec<ManagedArtifact>> {
        if let runtime_plugin::PluginState::Foreign(path) = self.plugin_state() {
            return Err(UzeError::ManagedEntryConflict(path));
        }
        RULES.attach(
            &self.uze_home,
            self.id(),
            &runtime_plugin::path(self.config_root()),
        )
    }

    fn configuration_in_a_directory(&self) -> &'static [&'static str] {
        &[
            "opencode.json",
            "opencode.jsonc",
            ".opencode",
            ".agents/skills",
            ".claude/skills",
            // Registered by UZE's plugin.
            ".agents/agents",
        ]
    }

    /// Its one argument is the directory to start in.
    fn directories_named_by(&self, arguments: &[OsString]) -> Vec<PathBuf> {
        arguments::words(arguments)
    }

    /// OpenCode reads `./.agents/skills` itself; `./.agents/agents` it
    /// never reads, and UZE's plugin registers them for each project the
    /// shared service serves.
    fn project_resource_route(&self, resource: AgentsDirectoryResource) -> ProjectResourceRoute {
        match resource {
            AgentsDirectoryResource::Skills => ProjectResourceRoute::Native,
            AgentsDirectoryResource::Agents => ProjectResourceRoute::SetupDelivered,
        }
    }

    fn project_resource_shortfall(
        &self,
        resource: AgentsDirectoryResource,
    ) -> Option<SetupShortfall> {
        if resource != AgentsDirectoryResource::Agents {
            return None;
        }
        match self.plugin_state() {
            runtime_plugin::PluginState::Installed => None,
            runtime_plugin::PluginState::Missing => Some(SetupShortfall::Missing),
            runtime_plugin::PluginState::Foreign(path) => Some(SetupShortfall::Blocked(path)),
        }
    }

    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities {
            native: [CapabilityKind::AgentSkill, CapabilityKind::Agent, CapabilityKind::Mcp]
                .into_iter()
                .collect(),
            // Hooks reach OpenCode through UZE's generated bridge — an
            // explicit adapter, never a native hook file (OpenCode exposes
            // no declarative hook surface; ADR-033).
            adaptable: [CapabilityKind::Hook].into_iter().collect(),
            evidence: "OpenCode V2 reads global Agent Skills from its own ~/.config/opencode/skills, where UZE delivers each as a directory of its own, and local MCP as a global `mcp.servers.<name>` entry in opencode.json, which UZE writes, inspects and detaches directly. Skills carry the model half of the invocation policy natively in SKILL.md frontmatter (metadata.opencode/autoinvoke — ADR-030 §9); V2 defines nothing for the person's half. Portable Hooks are delivered as one owned, regenerable document of each package's groups, read by the hooks section of UZE's one auto-discovered plugin (`plugins/uze/`): it is the same wrapper the other harnesses get as a shell script — handlers run sequentially against the portable HOOK_* contract, first-deny-wins across every package, per-handler timeouts, fail-closed by effect — with no author TypeScript toolchain (ADR-033)."
                .to_owned(),
            ..HarnessCapabilities::default()
        }
    }

    fn hook_capabilities(&self) -> uze_core::hook::HookCapabilities {
        HOOKS.capabilities()
    }
    /// `worktree_create` (2.0.27) makes a checkout there, and `session_move`
    /// can carry the session into it.
    fn own_worktree_places(&self) -> Vec<uze_core::integration::WorktreePlace> {
        vec![uze_core::integration::WorktreePlace::Outside(
            self.worktree_dir.clone(),
        )]
    }

    /// `--session <id>` creates the conversation when none has that id
    /// (measured on 2.0.29, `experiments/opencode/session-assigned`), so UZE
    /// names it at launch. The read-back stays, for a conversation the
    /// person starts from inside the TUI.
    fn flag_catalog(&self) -> uze_core::flag_catalog::FlagCatalog {
        flags::CATALOG
    }

    fn machine_inventory(&self) -> Option<Vec<uze_core::inventory::FoundResource>> {
        Some(inventory::inventory(self.config_root(), &self.config_path))
    }

    fn session_counts(&self) -> Option<uze_core::inventory::SessionCounts> {
        let (executable, home) = self.session_query()?;
        inventory::session_counts(&executable, &home)
    }

    fn usage_records(
        &self,
        since: std::time::SystemTime,
    ) -> Option<Vec<uze_core::usage::UsageRecord>> {
        let (executable, home) = self.session_query()?;
        usage::records(&executable, &home, since)
    }

    /// An export is rewritten as its session grows, so it is read whole.
    fn read_usage(
        &self,
        record: &uze_core::usage::UsageRecord,
        _from: uze_core::usage::Resume,
    ) -> Option<uze_core::usage::UsageRead> {
        let (executable, home) = self.session_query()?;
        let servers: Vec<String> = inventory::inventory(self.config_root(), &self.config_path)
            .into_iter()
            .filter(|found| found.kind == uze_core::inventory::ResourceKind::Mcp)
            .map(|found| found.name)
            .collect();
        usage::read(&executable, &home, &record.id, &servers)
    }

    fn managed_environment(&self) -> &'static [&'static str] {
        flags::MANAGED_ENVIRONMENT
    }

    fn session_continuity(&self) -> uze_core::integration::SessionContinuity {
        uze_core::integration::SessionContinuity::Assigned
    }

    fn new_session_id(&self) -> uze_core::session::SessionId {
        session::new_id()
    }

    fn start_session_args(
        &self,
        session: &uze_core::session::SessionId,
    ) -> Vec<std::ffi::OsString> {
        session::resume_args(session)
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

    fn context_channel(&self) -> uze_core::integration::ContextChannel {
        uze_core::integration::ContextChannel::SessionPlugin
    }

    fn context_channel_unavailable(&self) -> Option<String> {
        runtime_plugin::shortfall(
            self.config_root(),
            &self.runtime_plugin(),
            "this agent's context",
        )
    }

    fn deliver_context(
        &self,
        _home: &UzeHome,
        ctx: &uze_core::integration::AgentContext,
    ) -> Result<uze_core::integration::ContextContribution> {
        agent_context::deliver(&self.session_context_dir(), ctx)
    }

    /// The plugin reads the conversation's document on every request, so a
    /// launch with nothing to give removes it rather than leaving the last
    /// one there.
    fn withdraw_context(&self, _home: &UzeHome, session: Option<&uze_core::session::SessionId>) {
        agent_context::withdraw(&self.session_context_dir(), session);
    }

    fn observe_session(
        &self,
        ctx: &uze_core::integration::ObservationContext,
    ) -> Option<uze_core::session::SessionId> {
        let (executable, home) = self.session_query()?;
        session::observe(&executable, &home, ctx)
    }

    fn session_exists(&self, session: &uze_core::session::SessionId, _cwd: &Path) -> bool {
        match self.session_query() {
            Some((executable, home)) => session::exists(&executable, &home, session),
            // Nothing to ask: an uninstalled harness is not evidence that a
            // conversation is gone.
            None => true,
        }
    }

    fn detect(&self) -> HarnessDetection {
        resolve_opencode_binary(&self.uze_home.shims_dir())
            .map(|(_, detection)| detection)
            .unwrap_or_default()
    }

    /// OpenCode V2 installs as `opencode` (current, 1.18.x) with a legacy
    /// `opencode2` alias. Both are probed in PATH order excluding the shim.
    fn detection_program_candidates(&self) -> Vec<&'static str> {
        vec!["opencode", "opencode2"]
    }

    /// UZE keeps `opencode` as its stable shim name; the legacy `opencode2`
    /// alias is still resolved generically without mutating vendor paths.
    fn runtime_executable_aliases(&self) -> &'static [&'static str] {
        &["opencode2"]
    }

    fn install_locations(&self) -> Vec<std::path::PathBuf> {
        provision::install_locations()
    }

    /// OpenCode derives a skill's ID from its path (verified in the V2
    /// docs: the ID comes from the path, never the frontmatter `name`), so
    /// UZE exposes the stable namespaced invocation label verbatim
    /// (`flow:review`) as the single, deterministic candidate. No bare
    /// alias, no collision-dependent qualification (ADR-026). MCP stays on
    /// the default fully-qualified policy — capability naming policies are
    /// never mixed just because all are `Resource`s.
    fn exposure_name_candidates(&self, resource: &Resource) -> Vec<String> {
        if resource.capability.kind.is_invoked_by_label() {
            let active_name = active_plugin_name(&self.uze_home, resource);
            return qualified_exposure_name_candidates(resource, &active_name);
        }
        default_exposure_name_candidates(resource)
    }

    fn check_capability(&self, resource: &Resource) -> Findings {
        match resource.capability.kind {
            CapabilityKind::Agent => opencode_agent_findings(&self.harness_keys(), resource),
            // `slash` is V1's, which V2 no longer reads; `autoinvoke` is
            // what UZE writes from `invoke.model`; Claude's
            // `disable-model-invocation` hides a skill from OpenCode's model
            // too (measured on 2.0.29, `experiments/opencode/claude-skill-control`).
            _ => crate::shared::skill::hand_written_controls(
                resource,
                &[
                    &["slash"],
                    &["metadata", "opencode/autoinvoke"],
                    &["disable-model-invocation"],
                ],
            ),
        }
    }

    fn facts(&self) -> &'static [HarnessFact] {
        FACTS
    }

    fn skill_discovery_root(&self) -> Option<PathBuf> {
        Some(self.skills_dir.clone())
    }

    /// Provisioning targets the current V2 beta channel and verifies its
    /// distinct `opencode2` executable. Runtime invocation remains through
    /// UZE's stable `opencode` shim above.
    fn provision(&self, runner: &dyn ProcessRunner) -> Result<ProvisioningResult> {
        provision_opencode(runner, || self.detect(), &self.uze_home.shims_dir())
    }
    fn install(&self, home: &UzeHome, detection: &HarnessDetection) -> Result<()> {
        fs::create_dir_all(&self.skills_dir).map_err(UzeError::write(&self.skills_dir))?;
        // The hooks section watches this directory from setup on, so a
        // package installed while the service runs reaches it.
        let documents = hook_projection::opencode_documents_dir(&self.uze_home, HOOKS);
        fs::create_dir_all(&documents).map_err(UzeError::write(&documents))?;
        runtime_plugin::ensure(self.config_root(), &self.runtime_plugin())?;
        self.retire_bridges_with_documents(&documents)?;
        state::record(
            home,
            self.id(),
            state::IntegrationRecord {
                version: detection.version.clone(),
                strategy: "native-user-scope-skills-plus-managed-mcp-config".to_owned(),
            },
        )
    }
    fn generated_requirements(
        &self,
        _package: &uze_core::StoredPackage,
        resources: &[&Resource],
    ) -> Vec<(
        uze_core::requirement::Requirement,
        uze_core::requirement::RequirementSource,
    )> {
        crate::hooks::generated_requirements(self, HOOKS, resources)
    }

    fn exposure_plan(&self, resource: &Resource) -> ExposurePlan {
        match resource.capability.kind {
            CapabilityKind::AgentSkill => self.skill_plan(resource),
            CapabilityKind::Mcp => self.mcp_plan(resource),
            CapabilityKind::Agent => self.agent_plan(resource),
            CapabilityKind::Hook => self.hook_plan(resource),
        }
    }
    fn attach(&self, resource: &Resource) -> Result<Option<ManagedArtifact>> {
        let ExposureMechanism::Managed(artifact) = self.exposure_plan(resource).mechanism else {
            return Ok(None);
        };
        let attached = match &artifact {
            ManagedArtifact::GeneratedTree { path, .. } => {
                return self.attach_skill(resource, path).map(Some);
            }
            ManagedArtifact::ManagedHookFile { path } => {
                self.attach_hook_bridge(resource, path)?;
                true
            }
            ManagedArtifact::VendorConfigEntry {
                entry_name,
                command,
                args,
                ..
            } => {
                attach_mcp_config(&self.config_path, entry_name, command, args)?;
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

    /// An agent file OpenCode cannot read is dropped without a word, so a
    /// definition an earlier build wrote, or one edited since, is read the
    /// way OpenCode reads it.
    fn unreadable(
        &self,
        _package: &uze_core::store::StoredPackage,
        receipt: &AttachmentReceipt,
        served: &[&Resource],
    ) -> Vec<UnreadableDelivery> {
        let ManagedArtifact::GeneratedFile { path, .. } = &receipt.artifact else {
            return Vec::new();
        };
        served
            .iter()
            .filter(|resource| resource.capability.kind == CapabilityKind::Agent)
            .filter_map(|resource| {
                opencode_agent_unreadable(path).map(|reason| UnreadableDelivery {
                    capability: resource.identity(),
                    reason,
                })
            })
            .collect()
    }

    /// The build is the package mirrored for OpenCode: the root
    /// `${PLUGIN_ROOT}` names on every route here, and where the package's
    /// hook document is written by the hook's own delivery.
    fn publish_build(
        &self,
        package: &uze_core::store::StoredPackage,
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
            |dir, _root| {
                crate::shared::build::mirror_package(package, dir, &[], &[])?;
                Ok(None)
            },
        )
        .map(Some)
    }

    fn inspect_receipt(&self, receipt: &AttachmentReceipt) -> AttachmentInspection {
        if crate::rules::is_rules_artifact(&receipt.artifact) {
            return crate::rules::inspect(&receipt.artifact);
        }
        if crate::shared::build::is_build(&receipt.artifact) {
            return crate::shared::build::inspect(&STORE, &self.uze_home, receipt);
        }
        if let Some(path) = runtime_plugin_path(&receipt.artifact) {
            return runtime_plugin::inspect(&path);
        }
        if let ManagedArtifact::ManagedHookFile { path } = &receipt.artifact {
            return self.inspect_hook_bridge(receipt, &self.hook_place(receipt, path));
        }
        let Some(entry) = McpEntry::recorded(&receipt.artifact) else {
            return receipt.artifact.inspect_standard();
        };
        match json_config::read_object(&self.config_path) {
            Ok(config) => mcp::inspect_mcp_entry(&config, &entry),
            Err(reason) => blocked(reason),
        }
    }

    fn detach_receipt(&self, receipt: &AttachmentReceipt) -> Result<AttachmentInspection> {
        let inspection = self.inspect_receipt(receipt);
        if inspection.state != AttachmentState::Matched {
            return Ok(inspection);
        }
        if crate::rules::is_rules_artifact(&receipt.artifact) {
            return crate::rules::detach(&receipt.artifact);
        }
        if crate::shared::build::is_build(&receipt.artifact) {
            return crate::shared::build::detach(&STORE, &self.uze_home, receipt);
        }
        if let Some(path) = runtime_plugin_path(&receipt.artifact) {
            return runtime_plugin::detach(&path);
        }
        let Some(entry) = McpEntry::recorded(&receipt.artifact) else {
            if let ManagedArtifact::ManagedHookFile { path } = &receipt.artifact {
                return self.detach_hook_bridge(receipt, &self.hook_place(receipt, path));
            }
            return crate::shared::path::detach_skill_link(receipt, |target| {
                self.cleanup_unused_wrapper(target)
            });
        };
        mcp::detach_mcp_config(&self.config_path, &entry)
    }
}

/// The file a runtime-plugin receipt records.
fn runtime_plugin_path(artifact: &ManagedArtifact) -> Option<PathBuf> {
    match artifact {
        ManagedArtifact::IntegrationOwned { kind, detail, .. } if kind == runtime_plugin::KIND => {
            detail.get("path")?.as_str().map(PathBuf::from)
        }
        _ => None,
    }
}

/// Why OpenCode would not offer the agent at `path` to the model: the
/// fields it refuses (measured on 2.0.15 and 2.0.18) and the `mode` without
/// which the agent is a primary one it never dispatches.
fn opencode_agent_unreadable(path: &Path) -> Option<String> {
    let document = match delivered_agent(path) {
        Ok(document) => document,
        Err(reason) => return Some(reason),
    };
    let field = |name: &str| document.frontmatter.get(name);
    let mut problems = Vec::new();
    if field("mode").and_then(|mode| mode.as_str()) != Some("subagent") {
        problems
            .push("`mode` is not `subagent`, so OpenCode never offers it to the model".to_owned());
    }
    if let Some(model) = field("model")
        && model.as_str().is_none_or(|model| !model.contains('/'))
    {
        problems.push(
            "`model` is not the `provider/model` form OpenCode reads, so it drops the agent"
                .to_owned(),
        );
    }
    if field("tools").is_some_and(|tools| !tools.is_mapping()) {
        problems.push("`tools` is not a map, so OpenCode drops the agent".to_owned());
    }
    if field("color").is_some_and(|color| {
        color.as_str().is_none_or(|color| {
            color.len() != 7
                || !color.starts_with('#')
                || !color[1..].chars().all(|digit| digit.is_ascii_hexdigit())
        })
    }) {
        problems
            .push("`color` is not a `#rrggbb` color, so OpenCode V2 drops the agent".to_owned());
    }
    (!problems.is_empty()).then(|| format!("{}: {}", path.display(), problems.join("; ")))
}

/// OpenCode's agent file: named after the file, so no `name`; `mode:
/// subagent`, without which OpenCode makes the agent a primary one it never
/// offers the model to dispatch; and no authored field beyond the
/// description, since one it cannot read drops the agent and one it does
/// not know is forwarded to the provider as a request field (measured on
/// 2.0.18).
const OPENCODE_AGENT: MarkdownAgent = MarkdownAgent {
    store: &STORE,
    name_in_frontmatter: false,
    set: &[("mode", "subagent")],
    keep: |_| false,
    dialect: &OPENCODE_AGENT_DIALECT,
};

/// What OpenCode V2 reads under `harness.opencode` on an agent, from its
/// agent schema (anomalyco/opencode `v2`, `packages/schema/src/config/
/// agent.ts`). A single key outside it sends the whole file down V2's
/// legacy path (`core/src/config/plugin/agent.ts`), where a V2 field is
/// lost and `temperature`/`top_p` land in a request body V2 does not send —
/// so no unknown key is carried, and V1's fields are left out with the V2
/// field that says the same thing.
pub(super) const OPENCODE_AGENT_DIALECT: AgentDialect = AgentDialect {
    known: &[
        ("model", Shape::Qualified),
        ("color", Shape::HexColor),
        ("mode", Shape::OneOf(&["subagent", "all"])),
        ("permissions", Shape::Rules),
        ("steps", Shape::Count),
        ("hidden", Shape::Flag),
        ("disabled", Shape::Flag),
        (
            "tools",
            Shape::Refused(
                "OpenCode V2 reads it only on its legacy path; restrict tools with `permissions` rules",
            ),
        ),
        (
            "permission",
            Shape::Refused(
                "OpenCode V2 reads it only on its legacy path; write the same as `permissions` rules",
            ),
        ),
        (
            "temperature",
            Shape::Refused("OpenCode V2 keeps it in a request body it does not send"),
        ),
        (
            "top_p",
            Shape::Refused("OpenCode V2 keeps it in a request body it does not send"),
        ),
    ],
    carries_unknown: false,
};

/// The fields an agent loses on OpenCode, and what its `harness.opencode`
/// block would do there.
fn opencode_agent_findings(keys: &[&str], resource: &Resource) -> Findings {
    let Some(document) = AgentDocument::parse(&resource.capability.payload) else {
        return Findings::default();
    };
    let (_, mut findings) = agent_block(&OPENCODE_AGENT_DIALECT, keys, &document);
    // The common layer already speaks for `model` and `tools`.
    for field in fields_not_carried(&document, PORTABLE_AGENT_FIELDS)
        .into_iter()
        .filter(|field| {
            !uze_core::capability::harness::PER_HARNESS_FIELDS.contains(&field.as_str())
        })
    {
        findings.warnings.push(format!(
            "`{field}` at the root is not carried to OpenCode; write what OpenCode should get \
             under `harness.opencode`"
        ));
    }
    findings
}

impl OpenCodeIntegration {
    /// OpenCode names an agent after its file and silently drops one whose
    /// frontmatter it cannot read — a Claude-style `model: haiku` (it wants
    /// `provider/model`) or `tools: Read, Grep` (it wants a map) makes the
    /// agent vanish (measured on 2.0.15 and 2.0.18) — so the file is named
    /// with the label and carries the portable fields only ([`OPENCODE_AGENT`]).
    fn agent_plan(&self, resource: &Resource) -> ExposurePlan {
        let keys = self.harness_keys();
        let not_carried = AgentDocument::parse(&resource.capability.payload)
            .map(|document| {
                let mut lost = fields_not_carried(&document, PORTABLE_AGENT_FIELDS);
                lost.extend(withheld(&OPENCODE_AGENT_DIALECT, &keys, &document));
                lost
            })
            .unwrap_or_default();
        let label = agent_label(&self.uze_home, resource);
        let content = markdown_agent(&label, resource, &OPENCODE_AGENT, &keys);
        agent_file_plan(
            &self.agents_dir,
            &label,
            "md",
            content,
            projection_route(
                "OpenCode natively discovers Markdown agents from its configuration agents directory and names each after its file; UZE writes the definition there under the agent's label, receipt-owned by its content.",
                &not_carried,
            ),
        )
    }

    /// The per-resource hook plan: semantic compatibility assessed against
    /// the bridged profile (Adaptable for a faithfully executed bridge,
    /// never Native — the generated source is UZE's own adapter), delivered
    /// as one owned bridge file in the harness's auto-discovered global
    /// plugin directory — a single load source, with no `plugin` config
    /// entry to duplicate (verified against the real harness).
    fn hook_plan(&self, resource: &Resource) -> ExposurePlan {
        let path = hook_projection::opencode_document_path(
            &self.uze_home,
            HOOKS,
            resource.package_id.as_str(),
        );
        let evidence = "OpenCode V2 (spec: opencode.ai/v2/docs/build/plugins) exposes no declarative hook file, so the delivered artifact is a document of the package's groups, read by the hooks section of UZE's one generated plugin, which IS the wrapper: it registers ctx.tool.hook callbacks and runs the authored handlers sequentially on the harness's embedded Bun runtime against the portable HOOK_* contract (per-handler timeouts, PLUGIN_ROOT injected, first-deny-wins across every package's groups, fail-closed by effect), reading the documents again when one changes. The tool hook refuses a denied call whether or not the tool asks for permission, and `permission.evaluate` puts an `ask` to the person on the tools that ask before they act. One load source: the harness's auto-discovered global plugin directory, with no `plugin` config entry, so the plugin can never be loaded twice; a document that cannot be read refuses every call until it is written again. A new session is `session.created` on the plugin's event stream; a resumed one announces nothing, so `startup` is the only session source (Conformance Lab, `hooks > events`).";
        hook_projection::hook_plan(resource, HOOKS, true, evidence, |_| {
            Some(ManagedArtifact::ManagedHookFile { path })
        })
    }

    /// The config root is the parent of `opencode.json` — the physical
    /// anchor for the owned `plugins/` bridge file.
    /// Where the plugin finds each conversation's document.
    fn session_context_dir(&self) -> PathBuf {
        self.uze_home.session_context_dir(self.id())
    }

    /// UZE's one plugin, as this machine's paths make it.
    fn runtime_plugin(&self) -> runtime_plugin::Plugin {
        runtime_plugin::Plugin::new(
            &[
                runtime_plugin::Section {
                    name: "hooks",
                    source: hook_projection::opencode_hooks_section(
                        HOOKS,
                        &hook_projection::opencode_documents_dir(&self.uze_home, HOOKS),
                    ),
                },
                agent_context::section(&self.session_context_dir()),
                project_agents::section(&OPENCODE_AGENT_DIALECT, &self.harness_keys()),
            ]
            .into_iter()
            // The engine is POSIX `sh`: where it cannot run, the rules route is
            // Unsupported and the plugin carries no section for it.
            .chain(
                crate::rules::deliverable_here().then(|| runtime_plugin::Section {
                    name: "rules",
                    source: crate::rules::plugin::source(
                        &RULES.engine_path(&self.uze_home),
                        &crate::rules::engine::arguments(
                            &self.uze_home.rules_sessions_dir(),
                            None,
                            &self.uze_home.clones_path(),
                        ),
                    ),
                }),
            )
            .collect::<Vec<_>>(),
            &agent_context::terminal(),
        )
    }

    fn config_root(&self) -> &Path {
        self.config_path
            .parent()
            .expect("OpenCode config path has a parent")
    }

    /// Emits the owned bridge for the resource's package. The bridge is
    /// package-scoped: it always covers every canonical group that still
    /// has a receipt, plus the group being attached, so a multi-group
    /// package converges on one deterministic file regardless of attach
    /// order.
    fn attach_hook_bridge(&self, resource: &Resource, bridge_path: &Path) -> Result<()> {
        // The hooks section rides UZE's plugin: under an operator's file at
        // its path, the groups would be recorded and never run.
        if let runtime_plugin::PluginState::Foreign(path) = self.plugin_state() {
            return Err(UzeError::ManagedEntryConflict(path));
        }
        let package_root = resource.package_root.as_path();
        let package_id = resource.package_id.as_str();
        let current = serde_json::from_slice::<PortableHook>(&resource.capability.payload)
            .map_err(|source| UzeError::Json {
                path: resource.capability.path.clone(),
                source,
            })?;
        let active = self.active_hook_ids(package_id, None)?;
        // Manifest order, the attached group included, is the order
        // inspection regenerates in; appending it would make the file
        // depend on which group happened to attach last.
        let mut groups = hook_projection::groups_with_ids(package_root, &|id| {
            id == current.id || active.iter().any(|active| active == id)
        })?;
        if !groups.iter().any(|group| group.id == current.id) {
            groups.push(current);
        }
        let references: Vec<&PortableHook> = groups.iter().collect();
        uze_core::persistence::write_atomic(
            bridge_path,
            hook_projection::opencode_hook_document(
                HOOKS,
                &references,
                STORE.root_of(package_root).path(),
            )
            .as_bytes(),
        )?;
        if self.plugin_reads_documents() {
            self.retire_package_bridge(package_id)?;
        }
        Ok(())
    }

    /// Whether UZE's plugin, which reads the hook documents, is the one
    /// OpenCode loads: until it is, an earlier release's bridge is what
    /// still runs a package's hooks.
    fn plugin_reads_documents(&self) -> bool {
        self.plugin_state() == runtime_plugin::PluginState::Installed
    }

    /// Where UZE's plugin stands against the one this machine would write.
    fn plugin_state(&self) -> runtime_plugin::PluginState {
        runtime_plugin::state(self.config_root(), &self.runtime_plugin())
    }

    /// Setup's half of replacing the earlier bridges: those of packages an
    /// attach moved into a document before the plugin reading it was there.
    fn retire_bridges_with_documents(&self, documents: &Path) -> Result<()> {
        if !self.plugin_reads_documents() {
            return Ok(());
        }
        let Ok(entries) = fs::read_dir(documents) else {
            return Ok(());
        };
        // One build per package, named by its id, holding its document.
        for entry in entries.flatten() {
            if entry
                .path()
                .join(hook_projection::OPENCODE_DOCUMENT)
                .is_file()
                && let Some(package_id) = entry.file_name().to_str()
            {
                self.retire_package_bridge(package_id)?;
            }
        }
        Ok(())
    }

    /// Takes out the plugin an earlier release delivered this package's
    /// hooks as, once its document is in place: the two would run its
    /// groups twice. A file there that is not one of those plugins is left.
    fn retire_package_bridge(&self, package_id: &str) -> Result<()> {
        let legacy = earlier::hook_bridge_path(self.config_root(), package_id);
        if fs::read_to_string(&legacy)
            .is_ok_and(|text| text.starts_with(hook_projection::BRIDGE_HEADER))
        {
            hook_projection::remove_bridge_file(&legacy)?;
        }
        Ok(())
    }

    /// Where a hook receipt's groups are now. A sibling group's detach takes
    /// the bridge an earlier release wrote out and moves the groups still
    /// attached into the package's document, this receipt's among them.
    fn hook_place(&self, receipt: &AttachmentReceipt, recorded: &Path) -> PathBuf {
        if self.is_legacy_bridge(recorded) && !recorded.exists() {
            let document =
                hook_projection::opencode_document_path(&self.uze_home, HOOKS, &receipt.package_id);
            if document.exists() {
                return document;
            }
        }
        recorded.to_path_buf()
    }

    /// Whether `path` is where an earlier release put a package's hooks.
    fn is_legacy_bridge(&self, path: &Path) -> bool {
        path.parent() == Some(self.config_root().join("plugins").as_path())
    }

    /// The hook group ids this integration still has receipts for on one
    /// package, extracted from each receipt's resource identity
    /// (`package:<id>:hooks.json:<group-id>`). `exclude` skips one receipt
    /// during its own detach, when the ledger still holds it. An unreadable
    /// ledger is an error, not "no groups": the bridge rewritten on that
    /// answer would drop every group still attached.
    fn active_hook_ids(&self, package_id: &str, exclude: Option<&str>) -> Result<Vec<String>> {
        let ledger = state::receipts(&self.uze_home, Some(package_id))?;
        let mut ids = Vec::new();
        for receipt in ledger {
            if receipt.integration != self.id() {
                continue;
            }
            if !matches!(receipt.artifact, ManagedArtifact::ManagedHookFile { .. }) {
                continue;
            }
            let Some(identity) = &receipt.resource_identity else {
                continue;
            };
            if exclude.is_some_and(|skipped| skipped == identity) {
                continue;
            }
            if let Some(id) = identity.rsplit(':').next() {
                ids.push(id.to_owned());
            }
        }
        ids.sort();
        ids.dedup();
        Ok(ids)
    }

    /// The bridge file itself is the entire managed artifact: it must exist
    /// (a missing file is drift — derived artifacts are regenerated by
    /// `plugin install`/`update`) and its content must match what UZE would
    /// regenerate from the Store for the receipt's package.
    fn inspect_hook_bridge(
        &self,
        receipt: &AttachmentReceipt,
        bridge_path: &Path,
    ) -> AttachmentInspection {
        let Ok(package) = PackageId::from_qualified(&receipt.package_id, Path::new("plugin.json"))
        else {
            return AttachmentInspection {
                state: AttachmentState::Blocked,
                reason: "receipt package id is not a stored package id".to_owned(),
            };
        };
        let package_root = self.uze_home.plugin_dir(&package);
        // The expected bridge covers exactly the groups this integration
        // still owns receipts for — a bridge regenerated after one group's
        // detach is not drift just because the manifest still declares it.
        let active = match self.active_hook_ids(&receipt.package_id, None) {
            Ok(active) => active,
            Err(error) => {
                return AttachmentInspection {
                    state: AttachmentState::Blocked,
                    reason: format!("the receipt ledger cannot be read: {error}"),
                };
            }
        };
        let Ok(groups) = hook_projection::groups_with_ids(&package_root, &|id| {
            active.iter().any(|active| active == id)
        }) else {
            return AttachmentInspection {
                state: AttachmentState::Blocked,
                reason: "the stored package hooks.json cannot be re-read".to_owned(),
            };
        };
        let references: Vec<&PortableHook> = groups.iter().collect();
        let legacy = self.is_legacy_bridge(bridge_path);
        let expected = hook_projection::opencode_hook_document(
            HOOKS,
            &references,
            STORE.root_of(&package_root).path(),
        );
        let carries = |text: &str| {
            if legacy {
                hook_projection::bridge_carries_groups(HOOKS, text, &references, &package_root)
            } else {
                hook_projection::document_carries_groups(HOOKS, text, &references, &package_root)
            }
        };
        match fs::read(bridge_path) {
            Ok(bytes) if !legacy && String::from_utf8_lossy(&bytes) == expected => {
                AttachmentInspection {
                    state: AttachmentState::Matched,
                    reason: "the managed hook document matches the Store-derived content"
                        .to_owned(),
                }
            }
            Ok(bytes) if carries(&String::from_utf8_lossy(&bytes)) => {
                AttachmentInspection {
                    state: AttachmentState::Matched,
                    reason: "the managed hooks carry the Store's groups in an earlier build's form; the next install rewrites them".to_owned(),
                }
            }
            Ok(_) => AttachmentInspection {
                state: AttachmentState::Drifted,
                reason:
                    "the managed hooks differ from the Store; re-run plugin install to regenerate them"
                        .to_owned(),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => AttachmentInspection {
                state: AttachmentState::Missing,
                reason: if legacy {
                    "the managed bridge file is missing".to_owned()
                } else {
                    "the package's hook document is missing, so OpenCode runs none of its hooks; re-run plugin install to write it".to_owned()
                },
            },
            Err(error) => AttachmentInspection {
                state: AttachmentState::Blocked,
                reason: format!("the managed hooks cannot be read: {error}"),
            },
        }
    }

    /// Removes one group's receipt ownership: the bridge is regenerated
    /// from the remaining groups (manifest order preserved), and when the
    /// last group goes the owned bridge file is removed entirely. No
    /// configuration entry exists to orphan.
    fn detach_hook_bridge(
        &self,
        receipt: &AttachmentReceipt,
        bridge_path: &Path,
    ) -> Result<AttachmentInspection> {
        let inspection = self.inspect_hook_bridge(receipt, bridge_path);
        if inspection.state != AttachmentState::Matched {
            return Ok(inspection);
        }
        let package_id = receipt.package_id.as_str();
        let identity = receipt.resource_identity.clone();
        let remaining = self.active_hook_ids(package_id, identity.as_deref())?;
        let package = PackageId::from_qualified(package_id, Path::new("plugin.json"))?;
        let package_root = self.uze_home.plugin_dir(&package);
        let groups = hook_projection::groups_with_ids(&package_root, &|id| {
            remaining.iter().any(|active| active == id)
        })?;
        if self.is_legacy_bridge(bridge_path) {
            if !groups.is_empty() && !self.plugin_reads_documents() {
                return Ok(AttachmentInspection {
                    state: AttachmentState::Blocked,
                    reason: "an earlier release's bridge still runs this package's other hook groups, and no plugin of UZE's reads them yet; run `uze setup`, then detach again".to_owned(),
                });
            }
            hook_projection::remove_bridge_file(bridge_path)?;
        } else if groups.is_empty() {
            // The file alone: the directory is the one the runtime plugin
            // watches for the next package.
            match fs::remove_file(bridge_path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(source) => {
                    return Err(UzeError::Write {
                        path: bridge_path.to_path_buf(),
                        source,
                    });
                }
            }
            // An attach before setup left the earlier bridge running these
            // groups; with none left, nothing is to run them.
            self.retire_package_bridge(package_id)?;
        }
        if !groups.is_empty() {
            let references: Vec<&PortableHook> = groups.iter().collect();
            let document =
                hook_projection::opencode_document_path(&self.uze_home, HOOKS, package_id);
            uze_core::persistence::write_atomic(
                &document,
                hook_projection::opencode_hook_document(
                    HOOKS,
                    &references,
                    STORE.root_of(&package_root).path(),
                )
                .as_bytes(),
            )?;
        }
        Ok(AttachmentInspection {
            state: AttachmentState::Missing,
            reason: "managed OpenCode hook bridge detached".to_owned(),
        })
    }
}

/// What opencode was measured to do, each fact with the Lab check proving it.
const FACTS: &[HarnessFact] = &[
    HarnessFact {
        subject: "project agents",
        fact: "reads no `./.agents/agents`, and its extra-configuration environment reaches only the shared service a launch starts, which serves it to every project",
        measured_on: "2.0.18",
        proven_by: "experiments/opencode/project-agents.py::run",
    },
    HarnessFact {
        subject: "project agents",
        fact: "sets a global plugin up once per location of its shared service, handing it the \
               checkout's own top level, and offers the agents that plugin registers there to \
               that location alone, reloading them when the plugin asks",
        measured_on: "2.1.2",
        proven_by: "experiments/opencode/project-agents-plugin.py::run",
    },
    HarnessFact {
        subject: "project agents",
        fact: "runs an external plugin's agent transform after its built-in agents and before \
               its configured ones, which apply over an agent of the same id",
        measured_on: "2.1.2",
        proven_by: "experiments/opencode/project-agents-precedence.py::run",
    },
    HarnessFact {
        subject: "agents",
        fact: "names an agent after its file and runs it on a `provider/model` its block names",
        measured_on: VERSION,
        proven_by: "contract/agent.py::_assert_block_model",
    },
    HarnessFact {
        subject: "skills",
        fact: "lists a skill's supporting files only when its directory is not a link",
        measured_on: "2.0.18",
        proven_by: "experiments/opencode/skill_files.py::run",
    },
    HarnessFact {
        subject: "placeholders",
        fact: "expands no plugin-root placeholder, so UZE resolves `${PLUGIN_ROOT}` itself",
        measured_on: VERSION,
        proven_by: "contract/skill.py::_assert_plugin_root",
    },
    HarnessFact {
        subject: "hooks",
        fact: "runs a delivered tool hook through the bridge plugin, relaying the V2 \
               tool's own name and input, before and after the call",
        measured_on: VERSION,
        proven_by: "contract/hooks.py::_rows",
    },
    HarnessFact {
        subject: "hooks",
        fact: "fails a call whose `execute.before` renamed it to a tool that does not exist, \
               before it runs and whether or not the tool asks for permission (`read` does \
               not), relaying the name with the reason in it to the model and showing it as \
               a refusal rather than a hook error",
        measured_on: VERSION,
        proven_by: "contract/hooks.py::_deny_unprompted",
    },
    HarnessFact {
        subject: "hooks",
        fact: "asks the person about a call through `permission.evaluate` for a tool that \
               asks for permission",
        measured_on: VERSION,
        proven_by: "contract/hooks.py::_ask",
    },
    HarnessFact {
        subject: "hooks",
        fact: "announces a new session and the end of a turn on its event bus, and continues \
               a session given synthetic input",
        measured_on: VERSION,
        proven_by: "contract/hooks.py::_events",
    },
    HarnessFact {
        subject: "hooks",
        fact: "runs the input a plugin assigns to `execute.before`'s `input`",
        measured_on: VERSION,
        proven_by: "contract/hooks.py::_transform",
    },
];
/// The version the facts above were measured on.
const VERSION: &str = "2.2.5";

/// Bun, to load a generated plugin in a test. A developer without it skips
/// those checks; CI installs it, so there its absence fails the job rather
/// than leaving the plugin unchecked.
///
/// The executable Bun reports running as, never the `bun` found on `PATH`:
/// that one may be a version manager's shim, which finds its tool through
/// `HOME`, and the checks run Bun under a `HOME` of their own.
// Only the Unix jobs install Bun, as for the sibling plugin checks.
#[cfg(all(test, unix))]
pub(crate) fn bun_for_tests() -> Option<&'static str> {
    static BUN: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let bun = BUN.get_or_init(|| {
        let executable = std::process::Command::new("bun")
            .args(["-e", "process.stdout.write(process.execPath)"])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .filter(|path| !path.is_empty());
        if executable.is_none() {
            assert!(
                std::env::var_os("CI").is_none(),
                "bun is not installed, and CI must run the OpenCode plugin checks"
            );
            eprintln!("bun is not installed; the OpenCode plugin check is skipped");
        }
        executable
    });
    bun.as_deref()
}

#[cfg(test)]
mod lifecycle_tests {
    use std::path::Path;

    use super::*;

    fn receipt() -> AttachmentReceipt {
        AttachmentReceipt {
            package_id: "plugin".to_owned(),
            resource_identity: Some("mcp:example".to_owned()),
            integration: "opencode".to_owned(),
            artifact: ManagedArtifact::VendorConfigEntry {
                entry_name: "uze-example".to_owned(),
                transport: "stdio".to_owned(),
                command: PathBuf::from("/bin/example"),
                args: vec!["--serve".to_owned()],
                cwd: None,
                environment: Vec::new(),
                enabled: Some(true),
            },
        }
    }

    fn integration(root: &Path) -> OpenCodeIntegration {
        OpenCodeIntegration::new(
            root.join("agents"),
            root.join("config/opencode.json"),
            UzeHome::at(root.join("uze")),
        )
    }

    #[test]
    fn mcp_inspection_tolerates_unrelated_fields_and_detaches_only_owned_entry() {
        let root = uze_testkit::temp::scratch("mcp");
        fs::create_dir_all(root.join("config")).unwrap();
        let integration = integration(&root);
        let receipt = receipt();
        fs::write(
            &integration.config_path,
            r#"{"mcp":{"servers":{"uze-example":{"type":"local","command":["/bin/example","--serve"],"future":true},"foreign":{"type":"local","command":["foreign"]}},"unrelated":true},"unrelated":true}"#,
        )
        .unwrap();

        assert_eq!(
            integration.inspect_receipt(&receipt).state,
            AttachmentState::Matched
        );
        assert_eq!(
            integration.detach_receipt(&receipt).unwrap().state,
            AttachmentState::Missing
        );
        let after: serde_json::Value =
            serde_json::from_slice(&fs::read(&integration.config_path).unwrap()).unwrap();
        assert!(after.pointer("/mcp/servers/uze-example").is_none());
        assert!(after.pointer("/mcp/servers/foreign").is_some());
        assert_eq!(after["unrelated"], true);
        assert_eq!(
            integration.detach_receipt(&receipt).unwrap().state,
            AttachmentState::Missing
        );
        fs::remove_dir_all(root).unwrap();
    }

    /// A ledger that cannot be read says nothing about which groups are
    /// still attached, so neither the bridge nor its inspection may act as
    /// if none were.
    #[test]
    fn an_unreadable_ledger_blocks_the_hook_bridge() {
        let root = uze_testkit::temp::scratch("opencode-bridge-ledger");
        let integration = integration(&root);
        let ledger = integration.uze_home.attachments_path();
        fs::create_dir_all(ledger.parent().unwrap()).unwrap();
        fs::write(&ledger, b"{ not json").unwrap();
        let bridge = root.join("config/plugins/bridge.ts");
        let receipt = AttachmentReceipt {
            package_id: "pkg@market".to_owned(),
            resource_identity: Some("package:pkg@market:hooks.json:guard".to_owned()),
            integration: "opencode".to_owned(),
            artifact: ManagedArtifact::ManagedHookFile {
                path: bridge.clone(),
            },
        };

        assert_eq!(
            integration.inspect_receipt(&receipt).state,
            AttachmentState::Blocked
        );
        assert!(integration.active_hook_ids("pkg@market", None).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn mcp_drift_and_invalid_config_are_preserved() {
        let root = uze_testkit::temp::scratch("drift");
        fs::create_dir_all(root.join("config")).unwrap();
        let integration = integration(&root);
        let receipt = receipt();
        fs::write(
            &integration.config_path,
            r#"{"mcp":{"servers":{"uze-example":{"type":"local","command":["/bin/changed","--serve"]}}}}"#,
        )
        .unwrap();
        assert_eq!(
            integration.inspect_receipt(&receipt).state,
            AttachmentState::Drifted
        );
        assert_eq!(
            integration.detach_receipt(&receipt).unwrap().state,
            AttachmentState::Drifted
        );
        assert!(
            serde_json::from_slice::<serde_json::Value>(
                &fs::read(&integration.config_path).unwrap()
            )
            .is_ok()
        );

        fs::write(&integration.config_path, "not json").unwrap();
        assert_eq!(
            integration.inspect_receipt(&receipt).state,
            AttachmentState::Blocked
        );
        assert_eq!(
            integration.detach_receipt(&receipt).unwrap().state,
            AttachmentState::Blocked
        );
        fs::remove_dir_all(root).unwrap();
    }

    const HOOK_GROUPS: &str = r#"{"hooks":{"PreToolUse":[
        {"id":"observe-first","matcher":"shell","hooks":[{"type":"command","command":{"posix":"first","windows":"first"}}]},
        {"id":"observe-second","matcher":"shell","hooks":[{"type":"command","command":{"posix":"second","windows":"second"}}]}
    ]}}"#;

    /// A stored package of two observing hook groups, where installation
    /// leaves it: what attach, inspection and detach all read.
    fn hook_package(integration: &OpenCodeIntegration) -> Vec<Resource> {
        let id = PackageId::from_plugin_name("hook-demo", Path::new("plugin.json")).unwrap();
        let root = integration.uze_home.plugin_dir(&id);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("plugin.json"),
            r#"{"name":"hook-demo","version":"1.0.0","description":"Hooks fixture"}"#,
        )
        .unwrap();
        fs::write(root.join("hooks.json"), HOOK_GROUPS).unwrap();
        uze_core::engine::package_resources_at(&id, &root).unwrap()
    }

    fn group<'a>(resources: &'a [Resource], id: &str) -> &'a Resource {
        resources
            .iter()
            .find(|resource| resource.resource_name.as_deref() == Some(id))
            .unwrap_or_else(|| panic!("hook group `{id}` was discovered"))
    }

    /// Attaches `resource` and records its receipt, as an install does.
    fn attached(integration: &OpenCodeIntegration, resource: &Resource) -> AttachmentReceipt {
        let receipt = integration.attach_receipt(resource).unwrap().unwrap();
        state::record_receipt(&integration.uze_home, receipt.clone()).unwrap();
        receipt
    }

    fn document_of(receipt: &AttachmentReceipt) -> PathBuf {
        let ManagedArtifact::ManagedHookFile { path } = &receipt.artifact else {
            panic!("an OpenCode hook receipt is a ManagedHookFile");
        };
        path.clone()
    }

    fn set_up(integration: &OpenCodeIntegration) {
        integration
            .install(
                &integration.uze_home,
                &HarnessDetection {
                    present: true,
                    version: None,
                },
            )
            .unwrap();
    }

    /// The hook document is UZE's while it holds what UZE would write: an
    /// edit is drift doctor reports, and a path that cannot be read is
    /// neither absent nor UZE's.
    #[test]
    fn a_hook_document_edited_or_unreadable_is_not_matched() {
        let root = uze_testkit::temp::scratch("opencode-hook-document-drift");
        let integration = integration(&root);
        let resources = hook_package(&integration);
        let receipt = attached(&integration, group(&resources, "observe-first"));
        let document = document_of(&receipt);
        assert_eq!(
            integration.inspect_receipt(&receipt).state,
            AttachmentState::Matched
        );

        fs::write(&document, "{ edited by hand }").unwrap();
        assert_eq!(
            integration.inspect_receipt(&receipt).state,
            AttachmentState::Drifted
        );

        fs::remove_file(&document).unwrap();
        fs::create_dir(&document).unwrap();
        assert_eq!(
            integration.inspect_receipt(&receipt).state,
            AttachmentState::Blocked
        );
        let _ = fs::remove_dir_all(root);
    }

    /// Removing the last group's document can fail, and then the detach
    /// fails: a document left behind still runs the package's hooks.
    // Unix: mode bits are what make the file unreadable or unremovable here.
    #[cfg(unix)]
    #[test]
    fn a_hook_document_that_cannot_be_removed_fails_the_detach() {
        use std::os::unix::fs::PermissionsExt;
        let root = uze_testkit::temp::scratch("opencode-hook-document-remove");
        let integration = integration(&root);
        let resources = hook_package(&integration);
        let receipt = attached(&integration, group(&resources, "observe-first"));
        let document = document_of(&receipt);
        let directory = document.parent().unwrap().to_path_buf();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o500)).unwrap();
        // Root ignores the mode, and then the file can be removed after all.
        if fs::write(directory.join("probe"), "").is_err() {
            let detached = integration.detach_receipt(&receipt);
            assert!(
                matches!(detached, Err(UzeError::Write { .. })),
                "{detached:?}"
            );
            assert!(document.exists());
        }
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        let _ = fs::remove_dir_all(root);
    }

    /// A receipt an earlier release recorded for its bridge, still there,
    /// takes that bridge out: left, it would run the package's groups
    /// beside the document.
    #[test]
    fn an_earlier_bridge_still_there_is_what_its_receipt_detaches() {
        let root = uze_testkit::temp::scratch("opencode-hook-legacy-place");
        let integration = integration(&root);
        let resources = hook_package(&integration);
        set_up(&integration);
        let first = attached(&integration, group(&resources, "observe-first"));
        attached(&integration, group(&resources, "observe-second"));
        let document = document_of(&first);
        let written: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&document).unwrap()).unwrap();
        let bridge = earlier::hook_bridge_path(integration.config_root(), &first.package_id);
        fs::write(
            &bridge,
            format!(
                "{}\nconst GROUPS = {};\nexport default {{}};\n",
                hook_projection::BRIDGE_HEADER,
                written["groups"]
            ),
        )
        .unwrap();
        let legacy = AttachmentReceipt {
            artifact: ManagedArtifact::ManagedHookFile {
                path: bridge.clone(),
            },
            ..first
        };
        state::record_receipt(&integration.uze_home, legacy.clone()).unwrap();

        assert_eq!(
            integration.detach_receipt(&legacy).unwrap().state,
            AttachmentState::Missing
        );
        assert!(!bridge.exists(), "the earlier bridge is taken out");
        let left = fs::read_to_string(&document).unwrap();
        assert!(left.contains("observe-second"), "{left}");
        assert!(!left.contains("observe-first"), "{left}");
        let _ = fs::remove_dir_all(root);
    }

    /// Hooks reach OpenCode through UZE's adapter, and what the harness
    /// declares it can take says so.
    #[test]
    fn hooks_are_declared_adaptable_as_their_plan_routes_them() {
        let root = uze_testkit::temp::scratch("opencode-hook-capabilities");
        let integration = integration(&root);
        let resources = hook_package(&integration);
        assert_eq!(
            integration
                .exposure_plan(group(&resources, "observe-first"))
                .route,
            uze_core::router::CompatibilityRoute::Adaptable
        );
        assert!(
            integration
                .capabilities()
                .adaptable
                .contains(&CapabilityKind::Hook)
        );
        let _ = fs::remove_dir_all(root);
    }

    /// A project's agents reach OpenCode only through UZE's plugin; its
    /// skills OpenCode reads itself.
    #[test]
    fn project_agents_wait_for_uzes_plugin_and_project_skills_do_not() {
        let root = uze_testkit::temp::scratch("opencode-project-shortfall");
        let integration = integration(&root);
        let plugin = runtime_plugin::path(integration.config_root());
        let agents = AgentsDirectoryResource::Agents;
        assert_eq!(
            integration.project_resource_shortfall(agents),
            Some(SetupShortfall::Missing)
        );
        assert_eq!(
            integration.project_resource_shortfall(AgentsDirectoryResource::Skills),
            None
        );

        fs::create_dir_all(plugin.parent().unwrap()).unwrap();
        fs::write(&plugin, "// the operator's own plugin").unwrap();
        assert_eq!(
            integration.project_resource_shortfall(agents),
            Some(SetupShortfall::Blocked(plugin.clone()))
        );

        fs::remove_file(&plugin).unwrap();
        runtime_plugin::ensure(integration.config_root(), &integration.runtime_plugin()).unwrap();
        assert_eq!(integration.project_resource_shortfall(agents), None);
        let _ = fs::remove_dir_all(root);
    }

    /// The context channel is UZE's plugin: unavailable until it is in
    /// place, and fed a document where the plugin reads it.
    #[test]
    fn a_conversations_context_reaches_it_through_uzes_plugin() {
        let root = uze_testkit::temp::scratch("opencode-context-channel");
        let integration = integration(&root);
        assert!(integration.context_channel_unavailable().is_some());
        runtime_plugin::ensure(integration.config_root(), &integration.runtime_plugin()).unwrap();
        assert_eq!(integration.context_channel_unavailable(), None);

        let session = uze_core::session::SessionId::parse("ses_1").unwrap();
        let home = integration.uze_home.clone();
        integration
            .deliver_context(
                &home,
                &uze_core::integration::AgentContext {
                    dir: &root.join("agent"),
                    file: &root.join("agent/context.md"),
                    text: "facts",
                    instructions: "",
                    notes: Some("facts"),
                    checkout: &root,
                    link: &root.join("link"),
                    launch: "l",
                    session: Some(&session),
                    rules: None,
                },
            )
            .unwrap();
        let directory = home.session_context_dir("opencode");
        let document = directory.join("ses_1.md");
        assert!(document.is_absolute(), "{}", document.display());
        assert_eq!(fs::read_to_string(&document).unwrap(), "facts");
        let named = serde_json::to_string(&directory.to_string_lossy()).unwrap();
        assert!(
            fs::read_to_string(runtime_plugin::path(integration.config_root()))
                .unwrap()
                .contains(&named),
            "the plugin reads the directory the document is written to"
        );

        integration.withdraw_context(&home, Some(&session));
        assert!(!document.exists());
        let _ = fs::remove_dir_all(root);
    }

    fn agent_file(root: &Path, name: &str, color: &str) -> PathBuf {
        let path = root.join(format!("agents/{name}.md"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            format!("---\ndescription: d\nmode: subagent\ncolor: \"{color}\"\n---\nBody\n"),
        )
        .unwrap();
        path
    }

    /// OpenCode V2 drops an agent whose color is not `#rrggbb` without a
    /// word, so doctor says so, and of a valid color says nothing.
    #[test]
    fn an_agent_color_that_is_not_rrggbb_is_reported() {
        let root = uze_testkit::temp::scratch("opencode-agent-color");
        assert_eq!(
            opencode_agent_unreadable(&agent_file(&root, "valid", "#a0b1c2")),
            None
        );
        for (name, color) in [
            ("unmarked", "aa0b1c2"),
            ("short", "#a0b1c"),
            ("not-hex", "#zzzzzz"),
        ] {
            let finding = opencode_agent_unreadable(&agent_file(&root, name, color));
            assert!(
                finding.as_deref().is_some_and(|f| f.contains("`color`")),
                "{color}: {finding:?}"
            );
        }
        let _ = fs::remove_dir_all(root);
    }

    fn agent_resource(root: &Path, frontmatter: &str) -> Resource {
        let package = crate::shared::test_support::stored_at(root, "flow");
        Resource::from_package(
            package.id.clone(),
            package.root.clone(),
            uze_core::capability::Capability {
                kind: CapabilityKind::Agent,
                path: root.join("agents/planner.md"),
                payload: format!(
                    "---\nname: planner\ndescription: plans\n{frontmatter}---\nBody\n"
                )
                .into_bytes(),
            },
        )
    }

    /// A root field OpenCode is not given is named, with where to write it
    /// for OpenCode; `model` and `tools` the common layer speaks for.
    #[test]
    fn a_root_field_not_carried_to_opencode_is_named() {
        let root = uze_testkit::temp::scratch("opencode-agent-root-fields");
        let integration = integration(&root);
        let names_root_loss = |warnings: &[String], field: &str| {
            warnings.iter().any(|warning| {
                warning.contains(&format!("`{field}`"))
                    && warning.contains("not carried to OpenCode")
                    && warning.contains("harness.opencode")
            })
        };

        let colored = integration.check_capability(&agent_resource(&root, "color: red\n"));
        assert!(
            names_root_loss(&colored.warnings, "color"),
            "{:?}",
            colored.warnings
        );
        let modeled = integration.check_capability(&agent_resource(&root, "model: haiku\n"));
        assert!(
            !names_root_loss(&modeled.warnings, "model"),
            "{:?}",
            modeled.warnings
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn the_machine_inventory_lists_what_opencodes_own_locations_hold() {
        let root = uze_testkit::temp::scratch("opencode-machine-inventory");
        let integration = integration(&root);
        let skill = integration.config_root().join("skills/review/SKILL.md");
        fs::create_dir_all(skill.parent().unwrap()).unwrap();
        fs::write(&skill, "---\nname: review\n---\n").unwrap();

        let found = integration.machine_inventory().unwrap();
        assert!(
            found.iter().any(
                |found| found.kind == uze_core::inventory::ResourceKind::Skill
                    && found.name == "review"
            ),
            "{found:?}"
        );
        let _ = fs::remove_dir_all(root);
    }

    /// What an earlier layout staged for OpenCode and nothing names any
    /// more goes when packages are republished.
    #[test]
    fn republishing_retires_what_an_earlier_layout_left_unnamed() {
        let root = uze_testkit::temp::scratch("opencode-republish");
        let integration = integration(&root);
        let stale = integration
            .uze_home
            .generated_attachments_dir("opencode")
            .join("plugins");
        fs::create_dir_all(&stale).unwrap();

        integration.republish_packages(&[]).unwrap();
        assert!(!stale.exists());
        let _ = fs::remove_dir_all(root);
    }

    /// An entry an earlier build linked to a wrapper it generated takes
    /// that wrapper with it once nothing links to it.
    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn detaching_an_earlier_skill_link_removes_the_wrapper_it_pointed_at() {
        use std::os::unix::fs::symlink;
        let root = uze_testkit::temp::scratch("opencode-earlier-wrapper");
        let integration = integration(&root);
        let wrapper = crate::shared::earlier::skill_wrapper_root(&integration.uze_home, "opencode")
            .join("flow@local")
            .join("flow:review");
        fs::create_dir_all(&wrapper).unwrap();
        fs::write(wrapper.join("SKILL.md"), "---\nname: flow:review\n---\n").unwrap();
        fs::create_dir_all(&integration.skills_dir).unwrap();
        let reference = integration.skills_dir.join("flow:review");
        symlink(&wrapper, &reference).unwrap();
        let receipt = AttachmentReceipt {
            package_id: "flow@local".to_owned(),
            resource_identity: Some("skill:flow:review".to_owned()),
            integration: "opencode".to_owned(),
            artifact: ManagedArtifact::SymlinkReference {
                path: reference,
                target: wrapper.clone(),
            },
        };

        assert_eq!(
            integration.detach_receipt(&receipt).unwrap().state,
            AttachmentState::Missing
        );
        assert!(!wrapper.exists());
        let _ = fs::remove_dir_all(root);
    }

    /// OpenCode is told the conversation UZE named at every launch, and
    /// the first turn rides as one word.
    #[test]
    fn every_launch_names_the_assigned_conversation_and_the_first_turn_is_one_word() {
        let root = uze_testkit::temp::scratch("opencode-launch-words");
        let integration = integration(&root);
        let session = integration.new_session_id();
        let named = std::ffi::OsString::from(session.as_str());
        for words in [
            integration.start_session_args(&session),
            integration.resume_session_args(&session),
        ] {
            assert!(words.contains(&named), "{words:?}");
            assert!(words.iter().all(|word| !word.is_empty()), "{words:?}");
        }
        let turn = integration.first_turn_args("read your briefing");
        assert!(
            turn.contains(&std::ffi::OsString::from("read your briefing")),
            "{turn:?}"
        );
        assert!(turn.iter().all(|word| !word.is_empty()), "{turn:?}");
        let _ = fs::remove_dir_all(root);
    }

    /// The variables that move OpenCode's configuration and data off the
    /// directories UZE delivered to are not an override's to set.
    #[test]
    fn where_opencode_keeps_its_configuration_and_data_is_managed() {
        let root = uze_testkit::temp::scratch("opencode-managed-environment");
        let managed = integration(&root).managed_environment();
        for variable in ["XDG_CONFIG_HOME", "XDG_DATA_HOME"] {
            assert!(managed.contains(&variable), "{variable} in {managed:?}");
        }
        let _ = fs::remove_dir_all(root);
    }

    /// A skill is invoked as a mention, the form the Lab types.
    #[test]
    fn a_skill_is_invoked_as_a_mention() {
        let root = uze_testkit::temp::scratch("opencode-invocation");
        let prefix = integration(&root).invocation_prefix();
        assert_eq!(format!("{prefix}flow:review"), "@flow:review");
        let _ = fs::remove_dir_all(root);
    }

    /// `worktree_create` makes its checkouts under OpenCode's data
    /// directory, `~/.local/share/opencode/worktree`.
    #[test]
    fn opencodes_own_worktrees_are_under_its_data_directory() {
        let root = uze_testkit::temp::scratch("opencode-worktrees");
        assert_eq!(
            integration(&root).own_worktree_places(),
            [uze_core::integration::WorktreePlace::Outside(
                root.join(".local/share/opencode/worktree")
            )]
        );
        let _ = fs::remove_dir_all(root);
    }

    /// A package's `rules/` reaches OpenCode by the project's rules, never
    /// machine-wide, and inspect says so.
    #[test]
    fn a_packages_rules_are_reported_withheld() {
        let root = uze_testkit::temp::scratch("opencode-withheld");
        let package_root = root.join("pkg");
        fs::create_dir_all(package_root.join("rules")).unwrap();
        let package = crate::shared::test_support::stored_at(&package_root, "flow");
        let withheld = integration(&root).withheld_paths(&package);
        assert!(
            withheld.iter().any(|path| path.path == "rules"),
            "{withheld:?}"
        );
        let _ = fs::remove_dir_all(root);
    }

    /// A skill waits for setup, and then lands in the root OpenCode
    /// discovers skills in.
    #[test]
    fn a_skill_lands_where_opencode_discovers_skills_once_set_up() {
        let root = uze_testkit::temp::scratch("opencode-skill-plan");
        let integration = integration(&root);
        let package_root = root.join("pkg");
        fs::create_dir_all(package_root.join("skills/commit")).unwrap();
        fs::write(
            package_root.join("skills/commit/SKILL.md"),
            "---\nname: commit\ndescription: commits\n---\nBody\n",
        )
        .unwrap();
        let package = crate::shared::test_support::stored_at(&package_root, "flow");
        let skill = crate::shared::test_support::skill_resource(&package);
        assert!(
            matches!(
                integration.exposure_plan(&skill).mechanism,
                ExposureMechanism::Unsupported { .. }
            ),
            "before setup"
        );

        state::record(
            &integration.uze_home,
            "opencode",
            state::IntegrationRecord {
                version: None,
                strategy: "test".to_owned(),
            },
        )
        .unwrap();
        let ExposureMechanism::Managed(ManagedArtifact::GeneratedTree { path, .. }) =
            integration.exposure_plan(&skill).mechanism
        else {
            panic!("a skill is a managed tree once set up");
        };
        let discovered = integration.skill_discovery_root().unwrap();
        assert_eq!(path.parent(), Some(discovered.as_path()), "{path:?}");

        // Only a skill withheld from the model is said to be withheld.
        let said_withheld =
            |plan: &ExposurePlan| plan.evidence.contains("opencode/autoinvoke: false");
        assert!(!said_withheld(&integration.exposure_plan(&skill)));
        let user_only = Resource {
            skill_policy: Some(uze_core::capability::skill::SkillInvocationPolicy {
                model: false,
                user: true,
            }),
            ..skill.clone()
        };
        assert!(said_withheld(&integration.exposure_plan(&user_only)));
        let _ = fs::remove_dir_all(root);
    }

    /// A stand-in for the installed `opencode`, answering what UZE asks it
    /// as 2.2.5 does.
    // Unix: the stand-in harness is a `#!/bin/sh` script.
    #[cfg(unix)]
    fn installed_harness(root: &Path) -> PathBuf {
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        let answers = root.join("answers");
        fs::create_dir_all(&answers).unwrap();
        let answer = |name: &str, body: String| {
            let path = answers.join(name);
            fs::write(&path, body).unwrap();
            path.display().to_string()
        };
        let stats = answer("stats", r#"{"sessions":7,"subagents":3}"#.to_owned());
        let sessions = answer(
            "sessions",
            serde_json::json!([
                {"id": "ses_new", "time": {"updated": 2_000_000_u64}},
                {"id": "ses_old", "time": {"updated": 1_000_u64}},
            ])
            .to_string(),
        );
        let export = answer(
            "export",
            serde_json::json!({"info": {"id": "ses_new"}, "messages": [
                {"type": "assistant", "time": {"created": 1}, "content": [
                    {"type": "tool", "name": "github_search", "state": {"status": "completed", "input": {}}},
                ]},
            ]})
            .to_string(),
        );
        let listing = answer(
            "listing",
            serde_json::json!({"data": [
                {"id": "ses_new", "location": {"directory": "/work/slot"}, "time": {"created": 200_000_u64}},
            ]})
            .to_string(),
        );
        let gone = answer(
            "gone",
            r#"{"_tag":"SessionNotFoundError","sessionID":"ses_gone"}"#.to_owned(),
        );
        let held = answer("held", r#"{"data":{"id":"ses_new"}}"#.to_owned());
        uze_testkit::process::install_executable(
            &bin.join("opencode"),
            format!(
                "#!/bin/sh\ncase \"$*\" in\n\
                 'stats --json') cat '{stats}' ;;\n\
                 'api session.list '*) cat '{sessions}' ;;\n\
                 'session export ses_new') cat '{export}' ;;\n\
                 'api GET /api/session') cat '{listing}' ;;\n\
                 'api GET /api/session/ses_gone') cat '{gone}'; exit 1 ;;\n\
                 'api GET /api/session/'*) cat '{held}' ;;\n\
                 *) exit 2 ;;\nesac\n"
            )
            .as_bytes(),
        );
        bin
    }

    /// Conversations, session counts and uses are what the installed
    /// harness answers, found on `PATH`.
    // Unix: the stand-in harness is a `#!/bin/sh` script.
    #[cfg(unix)]
    #[test]
    fn what_the_installed_harness_answers_reaches_the_workspace_and_the_overview() {
        let root = uze_testkit::temp::scratch("opencode-installed-answers");
        let integration = integration(&root);
        let bin = installed_harness(&root);
        // A server and a skill: only a server can own a tool.
        fs::create_dir_all(integration.config_root()).unwrap();
        fs::write(
            &integration.config_path,
            r#"{"mcp":{"servers":{"github":{"type":"local","command":["gh-mcp"]}}}}"#,
        )
        .unwrap();
        let skill = integration.config_root().join("skills/review/SKILL.md");
        fs::create_dir_all(skill.parent().unwrap()).unwrap();
        fs::write(&skill, "---\nname: review\n---\n").unwrap();
        let mut env = uze_testkit::env::scope();
        env.set("PATH", uze_testkit::process::path_with(&[&bin]));

        assert_eq!(
            integration.session_counts().map(|counts| counts.total),
            Some(7)
        );
        let records = integration
            .usage_records(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000))
            .unwrap();
        assert_eq!(
            records.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            ["ses_new"]
        );
        let read = integration
            .read_usage(&records[0], uze_core::usage::Resume::Start)
            .unwrap();
        let credited: Vec<_> = read
            .uses
            .iter()
            .map(|found| (found.kind, found.target.clone()))
            .collect();
        assert_eq!(
            credited,
            [(
                uze_core::inventory::ResourceKind::Mcp,
                uze_core::usage::Target::Name("github".to_owned())
            )]
        );
        assert_eq!(
            integration.observe_session(&uze_core::integration::ObservationContext {
                cwd: Path::new("/work/slot"),
                since_unix: 50,
                preceded_by: None,
                claimed_elsewhere: &[],
            }),
            Some(uze_core::session::SessionId::parse("ses_new").unwrap())
        );
        let gone = uze_core::session::SessionId::parse("ses_gone").unwrap();
        let held = uze_core::session::SessionId::parse("ses_new").unwrap();
        assert!(!integration.session_exists(&gone, &root));
        assert!(integration.session_exists(&held, &root));
        drop(env);
        let _ = fs::remove_dir_all(root);
    }

    /// With no harness to ask, a recorded conversation is kept: an
    /// uninstalled harness is not evidence that it is gone.
    // Unix: the stand-in harness is a `#!/bin/sh` script.
    #[cfg(unix)]
    #[test]
    fn an_uninstalled_harness_keeps_every_recorded_conversation() {
        let root = uze_testkit::temp::scratch("opencode-uninstalled");
        let integration = integration(&root);
        let empty = root.join("empty");
        fs::create_dir_all(&empty).unwrap();
        let mut env = uze_testkit::env::scope();
        env.set("PATH", &empty);

        let session = uze_core::session::SessionId::parse("ses_x").unwrap();
        assert!(integration.session_exists(&session, &root));
        assert_eq!(integration.session_counts(), None);
        drop(env);
        let _ = fs::remove_dir_all(root);
    }

    /// Detection may resolve either name OpenCode installs as, and each is
    /// a name the detection cache watches.
    // Unix: the stand-in harness is a `#!/bin/sh` script.
    #[cfg(unix)]
    #[test]
    fn every_name_opencode_is_detected_as_is_a_detection_candidate() {
        let root = uze_testkit::temp::scratch("opencode-detection-candidates");
        let integration = integration(&root);
        for name in ["opencode", "opencode2"] {
            let bin = root.join(format!("bin-{name}"));
            fs::create_dir_all(&bin).unwrap();
            uze_testkit::process::install_executable(
                &bin.join(name),
                format!("#!/bin/sh\necho '{name} v2.2.5'\n").as_bytes(),
            );
            let mut env = uze_testkit::env::scope();
            env.set("PATH", uze_testkit::process::path_with(&[&bin]));
            assert!(integration.detect().present, "{name} is detected");
            drop(env);
            assert!(
                integration.detection_program_candidates().contains(&name),
                "{name}"
            );
        }
        let _ = fs::remove_dir_all(root);
    }
}
