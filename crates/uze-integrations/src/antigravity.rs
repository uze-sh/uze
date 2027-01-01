//! Antigravity CLI peer integration — the Google-family v0 harness.
//!
//! Antigravity CLI (`agy`, validated against 1.1.19) is the Go-based,
//! terminal-runtime of the Antigravity 2.0 agent harness. Its native
//! package delivery is a **Plugin**: a directory with a mandatory
//! `plugin.json` plus optional `skills/`, `commands/` (converted to skills
//! by the CLI), `mcp_config.json`, `agents/`, `hooks.json` and `rules/`.
//!
//! Every fact below was confirmed empirically against `agy` 1.1.19 in an
//! isolated `$HOME` (see `docs/architecture/antigravity-compatibility.md`):
//!
//! - `agy plugin install <dir>` stages a **byte copy** at
//!   `~/.gemini/config/plugins/<name>/` (the vendor keeps the legacy
//!   Google config area) and registers it in
//!   `~/.gemini/config/import_manifest.json`; it dereferences symlinks, so
//!   there is no link-preserving install route at all. The staged tree is
//!   therefore always a Derived Artifact (ADR-013 §5): integration-owned,
//!   rebuildable from the Store, never authoritative.
//! - `agy plugin list --json` prints every plugin it holds, imported or
//!   installed from its marketplace, as an array of
//!   `{name, enabled, version, source, path, skills}` (1.3.4); its own
//!   `import_manifest.json` (`{"imports":[{name,source,...}]}`) knows the
//!   imports alone. Inspection reads the manifest, install and detach ask
//!   the CLI. `plugin uninstall` removes the staged tree and the
//!   registration, by name.
//! - The canonical UZE `plugin.json` (name + description) **is** a valid
//!   Antigravity plugin manifest — extra fields are tolerated — so the
//!   North Star package ships no Antigravity-specific file and still takes
//!   the explicit native route. The one surface needing translation is
//!   MCP: the plugin system reads `mcp_config.json`, never canonical
//!   `mcp.json`, so a package with a canonical MCP surface is delivered
//!   through a generated plugin carrying a translated `mcp_config.json`.
//! - `agy` has **no independent custom-command primitive**: the official
//!   migration path converts legacy commands to skills
//!   (`commands: N legacy commands converted to skills`, verified against
//!   1.1.19). How a Skill's invocation policy reaches it is stated once, in
//!   [`skills`].
//! - MCP servers are managed through `agy mcp add <name> <cmd> [args...]`
//!   (global `~/.gemini/config/mcp_config.json`, schema `command/args/
//!   disabled`, remote `url`, legacy `serverUrl`), inspected by reading that JSON file
//!   directly (`agy mcp list` is human-readable only) and removed via
//!   `agy mcp remove`.
//! - Workspace context is read directly from `AGENTS.md` and `GEMINI.md`
//!   (official docs: identical workspace context rules, no modifications
//!   needed), so UZE's context route is Native — no bridge file is
//!   generated for Antigravity.
//! - Global skills live under `~/.gemini/antigravity-cli/skills/` (CLI
//!   docs; the binary's own builtin skills live under
//!   `~/.gemini/antigravity-cli/builtin/skills/`).
//!
//! Split by concern: [`provision`] (official installer + detection),
//! [`plugin`] (explicit plugin delivery + `agy plugin list` inspection),
//! [`generate`] (generated plugin for canonical-MCP translation),
//! [`skills`] (managed global-skills reference, invocation-policy-aware)
//! and [`mcp`] (`agy mcp add` registration). This file is the composition
//! root.

use std::{collections::BTreeMap, ffi::OsString, fs, path::Path, path::PathBuf};

use uze_core::capability::agent::AgentDocument;
use uze_core::{
    Result, UzeError,
    capability::CapabilityKind,
    capability::Resource,
    exposure::{ExposureMechanism, ExposurePlan, PackageEnvelope, PackageExposurePlan},
    home::UzeHome,
    hook::HOOKS_FILE_NAME,
    integration::{
        AttachmentInspection, AttachmentReceipt, AttachmentState, ContextDelivery,
        HarnessDetection, IntegrationPort, ManagedArtifact, active_plugin_name,
        default_exposure_name_candidates, qualified_exposure_name_candidates,
    },
    provisioning::{ProcessRunner, ProcessSpec, ProvisioningResult},
    router::{CompatibilityRoute, HarnessCapabilities},
    state,
    store::StoredPackage,
};

mod agent_context;
pub(crate) mod earlier;
mod flags;
mod generate;
mod hooks;
mod inventory;
mod mcp;
mod plugin;
mod provision;
mod session;
mod skills;
mod usage;

pub(crate) use hooks::HOOKS;

/// This harness's vendor store: the one directory under `$UZE_HOME` it
/// reads, holding one build per package.
pub(crate) const STORE: crate::shared::build::VendorStore = crate::shared::build::VendorStore {
    vendor: "antigravity",
    // 2: what a build leaves out of the plugin root is carried in it.
    dialect: 2,
    build_name: generate::sanitize_for_agy_path,
    carried: generate::NOT_PORTABLE,
};

use crate::hooks::HookEntry;
use crate::shared::agent::{
    MarkdownAgent, PORTABLE_AGENT_FIELDS, agent_file_plan, fields_not_carried, markdown_agent,
    projection_route,
};
use crate::shared::arguments::DirectoryFlag;
use crate::shared::dialect::{AgentDialect, Shape, agent_block};
use crate::shared::mcp::McpEntry;
use crate::shared::plan::blocked;
use crate::shared::process::{is_cli_safe_token, real_executable};
use crate::shared::provision::{
    OfficialRoute, native_installer_destination, official_installer, provision_cli,
};
use mcp::attach_mcp_entry;
use plugin::{
    GENERATED_PLUGIN_KIND, PLUGIN_KIND, attach_generated_plugin, holders_of,
    inspect_installed_plugin, installed_plugins, plugin_manifest_name, run_agy, uninstall_refused,
};
use uze_core::capability::harness::Findings;
use uze_core::integration::{HarnessFact, ProjectResourceRoute};
use uze_core::project_context::AgentsDirectoryResource;

/// What a generated plugin carries beside its skills and MCP servers: its
/// root `hooks.json` entries, by name, and its `agents/` files, by file name.
struct PluginContents {
    hooks: serde_json::Map<String, serde_json::Value>,
    agents: Vec<(String, String)>,
}

/// Antigravity CLI's stable integration id. Never changes in receipts.
pub const ID: &str = "antigravity";

/// Official Unix installer, invoked exactly as the vendor documents:
/// `curl -fsSL https://antigravity.google/cli/install.sh | bash`.
///
/// Note: the script accepts only `-d/--dir` (`--skip-aliases`/`--skip-path`
/// are "Unknown parameter" to it, 1.2.17) and ends by running the binary's
/// own `agy install`, which does accept both. Reaching them would mean
/// downloading the binary and running `agy install --skip-path` ourselves,
/// which leaves the documented route; so the installer appends its PATH
/// export to the user's shell profiles (`~/.bashrc`/`~/.zshrc`/`~/.profile`)
/// — vendor behavior surfaced in its own output. Documented
/// destination: `~/.local/bin/agy`.
const INSTALLER_URL: &str = "https://antigravity.google/cli/install.sh";
/// The most of one rules file Antigravity reads (1.2.7).
const RULES_FILE_LIMIT: u64 = 24_000;
/// The PowerShell installer the vendor documents for Windows.
const WINDOWS_INSTALLER_URL: &str = "https://antigravity.google/cli/install.ps1";

#[derive(Clone)]
pub struct AntigravityIntegration {
    /// The CLI's own tree (`~/.gemini/antigravity-cli`), which carries the
    /// directory → conversation index its `--continue` reads.
    cli_root: PathBuf,
    /// CLI global skills root (`~/.gemini/antigravity-cli/skills`), where a
    /// UZE-managed reference is discovered natively.
    skills_dir: PathBuf,
    agents_dir: PathBuf,
    /// The shared configuration area (`~/.gemini/config`): the plugins, the
    /// MCP servers and the hooks Antigravity reads.
    config_dir: PathBuf,
    /// Global plugins directory (`~/.gemini/config/plugins`), where
    /// `agy plugin install` stages plugin byte copies.
    plugins_dir: PathBuf,
    /// Global MCP config (`~/.gemini/config/mcp_config.json`).
    mcp_config_path: PathBuf,
    /// `HOME` set explicitly for every shelled-out `agy` subcommand.
    /// Antigravity derives `~/.gemini` (its config area keeps this legacy
    /// directory name) from `$HOME` (confirmed against
    /// 1.1.19) and must never be pointed at the calling process's own
    /// environment by accident.
    command_home: PathBuf,
    uze_home: UzeHome,
}

impl AntigravityIntegration {
    pub fn new(agents_home: PathBuf, uze_home: UzeHome) -> Self {
        let command_home = agents_home
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| agents_home.clone());
        let gemini_root = command_home.join(".gemini");
        let cli_root = gemini_root.join("antigravity-cli");
        let config_dir = gemini_root.join("config");
        Self {
            skills_dir: cli_root.join("skills"),
            agents_dir: cli_root.join("agents"),
            cli_root,
            plugins_dir: config_dir.join("plugins"),
            mcp_config_path: config_dir.join("mcp_config.json"),
            config_dir,
            command_home,
            uze_home,
        }
    }

    /// Where this installation keeps what the machine Overview lists.
    fn inventory_locations(&self) -> inventory::Locations<'_> {
        inventory::Locations {
            cli_root: &self.cli_root,
            config_dir: &self.config_dir,
            gemini_root: self.cli_root.parent().unwrap_or(&self.cli_root),
        }
    }

    fn usage_locations(&self) -> usage::Usage<'_> {
        usage::Usage {
            cli_root: &self.cli_root,
            config_dir: &self.config_dir,
        }
    }

    /// Env-based constructor for the CLI composition root (`registry.rs`).
    pub fn from_env(uze_home: UzeHome) -> Result<Self> {
        let home = uze_core::user_home().ok_or(UzeError::MissingHomeDirectory)?;
        Ok(Self::new(home.join(".agents"), uze_home))
    }

    /// The UZE-managed `hooks.json` at Antigravity's shared customization
    /// root (`~/.gemini/config/hooks.json`). Its document root *is* the
    /// named-hook map, and UZE owns exactly the keys it namespaces; every
    /// foreign named hook in the same file is left untouched.
    ///
    /// Used only for a package delivered capability by capability: inside a
    /// generated plugin the same entries go to the plugin's own root
    /// `hooks.json`, which Antigravity loads since 1.3.4 (experiment
    /// `antigravity/plugin-hooks`, 1.3.5). Through 1.1.24 it read no plugin
    /// `hooks.json` at all (`loaded 0 named hooks from 0 hooks.json
    /// file(s)`), which is why this shared file was once the only route.
    fn hooks_config_path(&self) -> PathBuf {
        self.config_dir.join(HOOKS_FILE_NAME)
    }

    /// Falls back to the installer's documented destination
    /// (`~/.local/bin/agy`): a fresh official install lands there and should
    /// work before the user reopens their shell, since the installer's own
    /// rc-file PATH append only affects future shells.
    fn provisioning_executable(&self) -> String {
        real_executable(
            "agy",
            &self.uze_home.shims_dir(),
            native_installer_destination("agy"),
        )
    }
}

impl IntegrationPort for AntigravityIntegration {
    fn id(&self) -> &'static str {
        ID
    }

    /// No derived view to rebuild; what an earlier layout staged for this
    /// harness and nothing names any more goes.
    fn republish_packages(&self, _packages: &[uze_core::store::StoredPackage]) -> Result<()> {
        crate::shared::earlier::retire_unnamed_attachments(&self.uze_home, "antigravity", Vec::new)
    }

    fn install_locations(&self) -> Vec<std::path::PathBuf> {
        native_installer_destination("agy").into_iter().collect()
    }

    fn display_name(&self) -> &'static str {
        "Antigravity"
    }

    fn description(&self) -> &'static str {
        "Google's agentic coding CLI"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["agy", "antigravity-cli"]
    }

    fn machine_inventory(&self) -> Option<Vec<uze_core::inventory::FoundResource>> {
        self.cli_root
            .is_dir()
            .then(|| self.inventory_locations().inventory())
    }

    fn session_counts(&self) -> Option<uze_core::inventory::SessionCounts> {
        self.cli_root
            .is_dir()
            .then(|| self.inventory_locations().session_counts())
    }

    fn usage_records(
        &self,
        since: std::time::SystemTime,
    ) -> Option<Vec<uze_core::usage::UsageRecord>> {
        self.cli_root
            .is_dir()
            .then(|| self.usage_locations().records(since))
    }

    fn read_usage(
        &self,
        record: &uze_core::usage::UsageRecord,
        from: uze_core::usage::Resume,
    ) -> Option<uze_core::usage::UsageRead> {
        self.usage_locations().read(record, from)
    }

    /// Skills stay model-discoverable and slash-invocable (ADR-031) — same
    /// surface as Claude Code and OpenCode; only Codex differs (`$`).
    fn invocation_prefix(&self) -> &'static str {
        "/"
    }

    /// Google Antigravity's own apple-touch-icon, fetched directly from
    /// antigravity.google — not a third party's redistribution.
    fn icon_path(&self) -> Option<&'static str> {
        Some("/harnesses/antigravity.png")
    }

    fn homepage(&self) -> Option<&'static str> {
        Some("https://antigravity.google")
    }

    /// 1.3.4 is the first `agy plugin list --json` that prints the array
    /// the plugin census reads, with marketplace installs in it.
    fn minimum_version(&self) -> Option<&'static str> {
        Some("1.3.4")
    }

    /// Reads the shared `AGENTS.md` natively (official docs: identical
    /// workspace context rules) plus the legacy `GEMINI.md` global-rules
    /// file, which is observed for portability reporting only.
    /// Antigravity reads at most 24,000 bytes of a rules file and points at
    /// the rest by path (1.2.7 release notes; the built-in rules doc), so an
    /// `AGENTS.md` past that is only partly in front of the model.
    fn context_unread(&self, _project_root: &Path, instructions: &Path) -> Option<String> {
        let size = std::fs::metadata(instructions).ok()?.len();
        (size > RULES_FILE_LIMIT).then(|| {
            format!(
                "Antigravity reads the first {RULES_FILE_LIMIT} bytes of AGENTS.md ({size} here) \
                 and points at the rest by path"
            )
        })
    }

    fn context_delivery(&self) -> ContextDelivery {
        ContextDelivery::Native {
            files: &["GEMINI.md"],
        }
    }

    fn configuration_in_a_directory(&self) -> &'static [&'static str] {
        &[
            ".agents/agents",
            ".agents/agents.json",
            ".agents/agents.txt",
            ".agents/hooks.json",
            ".agents/mcp_config.json",
            ".agents/plugins",
            ".agents/plugins.json",
            ".agents/plugins.txt",
            ".agents/skills",
            ".agents/skills.json",
            ".agents/skills.txt",
            ".agents/workflows",
            // Its other names for `.agents`.
            ".agent",
            "_agent",
            "_agents",
            ".gemini/config.json",
            "codeium.yml",
            "codeium.yaml",
            ".codeium.yml",
            ".codeium.yaml",
        ]
    }

    fn directories_named_by(&self, arguments: &[OsString]) -> Vec<PathBuf> {
        DirectoryFlag {
            names: &["--add-dir", "-add-dir"],
            attached: None,
            takes_many: false,
        }
        .values(arguments)
    }

    /// Antigravity's own docs (antigravity.google/docs/cli/plugins, 2026)
    /// state Agent Skills are available "globally
    /// (~/.gemini/antigravity-cli/skills/) and per-workspace
    /// (.agents/skills/)" — the latter read directly by `agy` from the
    /// project, with no UZE involvement (superseding this crate's own
    /// earlier "not yet implemented/unverified" note, written before that
    /// documentation existed). Measured on 1.2.12 (Lab
    /// `context-project-skill-reaches-model`), which also reads
    /// `./.agents/agents`, `./.agents/mcp_config.json` and
    /// `./.agents/hooks.json` there.
    fn project_resource_route(&self, _resource: AgentsDirectoryResource) -> ProjectResourceRoute {
        ProjectResourceRoute::Native
    }

    fn withheld_paths(&self, package: &StoredPackage) -> Vec<uze_core::integration::WithheldPath> {
        crate::rules::withheld(package).into_iter().collect()
    }

    fn package_executions(
        &self,
        package_root: &Path,
    ) -> Result<Vec<uze_core::trust::ExecutableCapability>> {
        plugin::vendor_executions(package_root)
    }

    /// `agy` reads `.agents/rules/` of the checkout itself, in this format,
    /// with its own four triggers (1.2.17; the PoC of 2026-10-06), so machine
    /// setup delivers no engine here. What it does not apply comes with a
    /// launch ([`agent_context`]).
    fn rules_route(&self) -> uze_core::integration::RulesRoute {
        uze_core::integration::RulesRoute::native(if crate::rules::deliverable_here() {
            "Antigravity reads `.agents/rules/` of the checkout itself, except the glob rules; those, and every rule of a dots or a plugin, come only with an agent the workspace launches while Antigravity is signed in"
        } else {
            "Antigravity reads `.agents/rules/` of the checkout itself; the rules of a dots or a plugin come only with an agent the workspace launches while Antigravity is signed in, and no glob rule reaches one, since the rules engine has no build for this platform"
        })
    }

    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities {
            // Agent Skills and MCP servers are delivered natively through
            // the Antigravity plugin (explicit canonical package or
            // UZE-generated envelope) — the package-level route. The
            // capability-level shims (global skills reference, `agy mcp
            // add`) are the fallback for resources outside the envelope's
            // coverage, never the primary route.
            native: [
                CapabilityKind::AgentSkill,
                CapabilityKind::Mcp,
                CapabilityKind::Agent,
                CapabilityKind::Hook,
            ]
                .into_iter()
                .collect(),
            evidence: "Antigravity CLI consumes UZE's native plugins: a package whose plugin.json name is a valid plugin name is installed via `agy plugin install` from a plugin UZE generates into a UZE-owned derived directory, never the Store tree, carrying its skills, a translated mcp_config.json, its agents under `agents/` and its Portable Hooks in the plugin's own root hooks.json as named entries running the generated `hooks/exec` wrapper (Antigravity loads both from a plugin since 1.3.4). A non-default Skill invocation policy is carried natively by the Skill's own disable-model-invocation / disable-slash-command front matter (agy 1.1.27), so a package holding one is delivered capability by capability instead: managed skill directories, `agy mcp add` (global ~/.gemini/config/mcp_config.json) and named entries in the shared ~/.gemini/config/hooks.json. AGENTS.md is read natively (official docs: identical workspace context rules), so context needs no bridge."
                .to_owned(),
            ..HarnessCapabilities::default()
        }
    }

    fn hook_capabilities(&self) -> uze_core::hook::HookCapabilities {
        HOOKS.capabilities()
    }

    fn flag_catalog(&self) -> uze_core::flag_catalog::FlagCatalog {
        flags::CATALOG
    }

    fn session_continuity(&self) -> uze_core::integration::SessionContinuity {
        uze_core::integration::SessionContinuity::Observed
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
        uze_core::integration::ContextChannel::LaunchHook
    }

    fn context_accumulates(&self) -> bool {
        true
    }

    fn context_channel_unavailable(&self) -> Option<String> {
        agent_context::unavailable(&self.cli_root)
    }

    fn takes_rules_with_the_launch(&self) -> bool {
        true
    }

    fn deliver_context(
        &self,
        home: &UzeHome,
        ctx: &uze_core::integration::AgentContext,
    ) -> Result<uze_core::integration::ContextContribution> {
        agent_context::deliver(home, ctx)
    }

    fn session_recorded_for(&self, cwd: &Path) -> Option<uze_core::session::SessionId> {
        session::recorded_for(&self.cli_root, cwd)
    }

    fn observe_session(
        &self,
        ctx: &uze_core::integration::ObservationContext,
    ) -> Option<uze_core::session::SessionId> {
        session::observe(&self.cli_root, ctx)
    }

    fn session_exists(&self, session: &uze_core::session::SessionId, _cwd: &Path) -> bool {
        session::exists(&self.cli_root, session)
    }

    fn detect(&self) -> HarnessDetection {
        provision::detect_binary(&self.provisioning_executable())
    }

    fn detection_program_candidates(&self) -> Vec<&'static str> {
        vec!["agy"]
    }

    fn provision(&self, runner: &dyn ProcessRunner) -> Result<ProvisioningResult> {
        // Install: the documented official Unix installer (curl | bash).
        // The installer appends its own PATH export to the user's shell
        // profiles — vendor behavior; only the binary's own `agy install`
        // takes `--skip-path`, not the script (see INSTALLER_URL). Update: the installer exits early when the
        // binary already exists ("agy automatically self-updates in the
        // background"), so the update verb is the official `agy update`
        // subcommand (present in 1.1.19's `--help`).
        //
        // `executable` is the resolved real binary (PATH first, then the
        // installer's documented `~/.local/bin` destination), so the
        // post-install `--version` verification works even when the user's
        // current shell has not re-sourced its rc files yet.
        let executable = self.provisioning_executable();
        let route = OfficialRoute {
            label: "Antigravity CLI",
            program: "agy",
            install: official_installer(Some((INSTALLER_URL, "bash")), Some(WINDOWS_INSTALLER_URL)),
            update: ProcessSpec::new(&executable, ["update"]).with_inherited_output(),
            environment: &[],
            method: "official-native-installer",
            manual_route: "https://antigravity.google/docs/cli/install/",
        };
        provision_cli(
            runner,
            route,
            &executable,
            &self.uze_home.shims_dir(),
            self.detect(),
            provision::detect_binary,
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

    fn check_capability(&self, resource: &Resource) -> Findings {
        if resource.capability.kind != CapabilityKind::Agent {
            return crate::shared::skill::hand_written_controls(
                resource,
                &[&["disable-model-invocation"], &["disable-slash-command"]],
            );
        }
        let Some(document) = AgentDocument::parse(&resource.capability.payload) else {
            return Findings::default();
        };
        let (_, mut findings) =
            agent_block(&ANTIGRAVITY_AGENT_DIALECT, &self.harness_keys(), &document);
        // The common layer already speaks for `model` and `tools`.
        for field in fields_not_carried(&document, PORTABLE_AGENT_FIELDS)
            .into_iter()
            .filter(|field| {
                !uze_core::capability::harness::PER_HARNESS_FIELDS.contains(&field.as_str())
            })
        {
            findings.warnings.push(format!(
                "`{field}` at the root is not carried to Antigravity; write what it should get \
                 under `harness.antigravity`"
            ));
        }
        findings
    }

    fn facts(&self) -> &'static [HarnessFact] {
        FACTS
    }

    fn skill_discovery_root(&self) -> Option<PathBuf> {
        Some(self.skills_dir.clone())
    }

    /// Antigravity's naming decision: every UZE-projected Skill gets its
    /// stable namespaced invocation label (`flow:review`) as the single
    /// candidate — never a bare alias, never collision-dependent naming
    /// (ADR-026). `agy plugin validate` accepts `:` in skill names
    /// (verified against 1.1.19). MCP stays on the default fully-qualified
    /// policy — capability naming policies are never mixed. An agent
    /// keeps the same label: a subagent whose name holds a colon starts
    /// again since 1.4.8 (google-antigravity/antigravity-cli#1308,
    /// measured on 1.6.4).
    fn exposure_name_candidates(&self, resource: &Resource) -> Vec<String> {
        if resource.capability.kind.is_invoked_by_label() {
            let active_name = active_plugin_name(&self.uze_home, resource);
            return qualified_exposure_name_candidates(resource, &active_name);
        }
        default_exposure_name_candidates(resource)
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

    /// The canonical UZE `plugin.json` is itself a valid Antigravity plugin
    /// manifest (name pattern `^[a-zA-Z0-9-_]+$`; description optional;
    /// extra fields tolerated — verified against 1.1.19), so an
    /// envelope-less canonical package is delivered whole, straight from
    /// the Store, with NO synthesized envelope. The only surface the
    /// canonical layout does NOT satisfy is MCP: the plugin system reads
    /// `mcp_config.json`, not canonical `mcp.json`, so a package whose
    /// canonical MCP surface is discovered gets a deterministically
    /// synthesized plugin carrying the translated server declarations
    /// (ADR-013 discipline).
    fn package_exposure_plan(
        &self,
        package: &StoredPackage,
        resources: &[&Resource],
    ) -> Option<PackageExposurePlan> {
        // The canonical manifest's own name decides explicitness; a package
        // whose name is not a valid Antigravity plugin name has no native
        // package route at all (capability-level delivery only).
        plugin_manifest_name(package)?;
        // A plugin stages its entire skills/ tree unchanged. When any
        // Skill carries a non-default invocation policy, delivering that
        // tree would bypass the capability wrapper that translates the
        // policy. Decompose the package instead: each
        // capability then gets exactly one policy-aware delivery.
        if resources.iter().any(|resource| {
            resource.capability.kind == CapabilityKind::AgentSkill
                && !resource.skill_invocation().is_default()
        }) {
            return None;
        }
        let mut provided = generate::generated_exact_coverage(package, resources);
        provided.extend(
            resources
                .iter()
                .filter(|resource| {
                    self.plugin_hook_entry(resource).is_some()
                        || self.plugin_agent_file(resource).is_some()
                })
                .map(|resource| resource.identity()),
        );
        Some(PackageExposurePlan {
            package_id: package.id.clone(),
            route: CompatibilityRoute::Native,
            envelope: PackageEnvelope::Generated,
            provided_resource_identities: provided,
            evidence: "The canonical plugin.json is a valid Antigravity plugin manifest; UZE installs a plugin it generates from the package into a UZE-owned derived directory — never the Store tree, which agy would stage with `${PLUGIN_ROOT}` unresolved and with the package's agents under their bare names. The plugin carries the skills (package root resolved), the MCP servers in `mcp_config.json`, the hooks in its own root `hooks.json` (one named hook per group, running the generated wrapper) and the agents under `agents/`, declared by its root `agents.json`, each named by its label: Antigravity loads both from a plugin since 1.3.4."
                .to_owned(),
        })
    }

    /// Only a generated plugin serves the plan: a package an earlier build
    /// installed straight from the Store is replaced rather than kept
    /// (declared in [`earlier`]).
    fn package_receipt_serves(&self, receipt: &AttachmentReceipt) -> bool {
        !matches!(
            &receipt.artifact,
            ManagedArtifact::IntegrationOwned { kind, .. } if kind == plugin::PLUGIN_KIND
        )
    }

    // `republish_packages` deliberately remains its default no-op, exactly
    // like every no-catalogue integration: Antigravity needs no catalogue —
    // `plugin install` points straight at a package's build. Publication
    // stays optional, not a Codex-shaped concept.

    /// The build is the package mirrored for Antigravity and, when the
    /// package is delivered as a plugin, the plugin UZE generates around it:
    /// what `agy plugin install` copies, and the root `${PLUGIN_ROOT}` names
    /// on every route here.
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
            |dir, root| {
                crate::shared::build::mirror_package(
                    package,
                    dir,
                    generate::NOT_PORTABLE,
                    generate::NOT_PORTABLE,
                )?;
                let resources = uze_core::engine::package_resources_at(&package.id, &package.root)?;
                let resources: Vec<&Resource> = resources.iter().collect();
                let origin = if self.package_exposure_plan(package, &resources).is_some() {
                    let PluginContents { hooks, agents } = self.plugin_contents(package)?;
                    generate::render_plugin(package, dir, root, &hooks, &agents)?;
                    Some(crate::shared::build::Origin::Generated)
                } else {
                    None
                };
                crate::hooks::render_wrapper(HOOKS, package, dir)?;
                Ok(origin)
            },
        )
        .map(Some)
    }

    fn attach_package(
        &self,
        package: &StoredPackage,
        _plan: &PackageExposurePlan,
    ) -> Result<Option<AttachmentReceipt>> {
        let executable = self.provisioning_executable();
        attach_generated_plugin(&executable, self, package).map(Some)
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
                attach_mcp_entry(
                    &self.provisioning_executable(),
                    &self.command_home,
                    &self.mcp_config_path,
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
            artifact if crate::shared::build::is_build(artifact) => {
                crate::shared::build::inspect(&STORE, &self.uze_home, receipt)
            }
            ManagedArtifact::IntegrationOwned {
                kind,
                selector,
                detail,
            } if kind == PLUGIN_KIND || kind == GENERATED_PLUGIN_KIND => {
                let Some(expected_fingerprint) = detail_str(detail, "fingerprint") else {
                    return blocked("plugin receipt has no expected fingerprint");
                };
                let staged_dir = self.plugins_dir.join(selector);
                match installed_plugins(&self.provisioning_executable(), &self.command_home) {
                    Ok(listing) => inspect_installed_plugin(
                        &listing,
                        selector,
                        &staged_dir,
                        &expected_fingerprint,
                    ),
                    Err(message) => blocked(message),
                }
            }
            artifact @ ManagedArtifact::VendorConfigEntry { .. } => mcp::inspect_antigravity_mcp(
                &self.mcp_config_path,
                &McpEntry::recorded(artifact).expect("a vendor config entry"),
            ),
            artifact @ ManagedArtifact::HookConfigEntry { .. } => {
                HOOKS.inspect_entry(&HookEntry::recorded(artifact).expect("a hook config entry"))
            }
            _ => receipt.artifact.inspect_standard(),
        }
    }

    fn detach_receipt(&self, receipt: &AttachmentReceipt) -> Result<AttachmentInspection> {
        // Re-inspect immediately before the destructive call, per ADR-009.
        let inspection = self.inspect_receipt(receipt);
        if inspection.state != AttachmentState::Matched {
            return Ok(inspection);
        }
        match &receipt.artifact {
            artifact if crate::shared::build::is_build(artifact) => {
                return crate::shared::build::detach(&STORE, &self.uze_home, receipt);
            }
            ManagedArtifact::IntegrationOwned {
                kind,
                selector,
                detail,
            } if kind == PLUGIN_KIND || kind == GENERATED_PLUGIN_KIND => {
                // `uninstall` removes by name, and the manifest inspection
                // just read cannot see a marketplace plugin of the same
                // name: the CLI is asked, and a name held twice is left
                // alone rather than risk removing the other one.
                if let Some(held) = uninstall_refused(holders_of(
                    &self.provisioning_executable(),
                    &self.command_home,
                    selector,
                )) {
                    return Ok(held);
                }
                // Uninstalling removes only Antigravity's staged copy and
                // its registration; the stored package UZE owns stays
                // exactly where it is.
                run_agy(
                    &self.provisioning_executable(),
                    &self.command_home,
                    &["plugin", "uninstall", selector],
                    "agy plugin uninstall",
                )?;
                // What an earlier release generated under the runtime tree
                // goes with the plugin it was installed from; a build is its
                // own receipt's.
                if let Some(earlier) = detail_str(detail, "source_path").map(PathBuf::from) {
                    crate::shared::earlier::remove_runtime_leftover(&self.uze_home, &earlier)?;
                }
            }
            ManagedArtifact::VendorConfigEntry { entry_name, .. } => {
                if !is_cli_safe_token(entry_name) {
                    return Err(UzeError::ExposureUnavailable(format!(
                        "MCP server name `{entry_name}` would be parsed as a flag by `agy mcp remove`, not a name; refusing to detach."
                    )));
                }
                run_agy(
                    &self.provisioning_executable(),
                    &self.command_home,
                    &["mcp", "remove", entry_name],
                    "agy mcp remove",
                )?;
            }
            artifact @ ManagedArtifact::HookConfigEntry { .. } => {
                return HOOKS
                    .detach_entry(&HookEntry::recorded(artifact).expect("a hook config entry"));
            }
            _ => {
                return crate::shared::path::detach_skill_link(receipt, |target| {
                    self.cleanup_unused_wrapper(target)
                });
            }
        }
        Ok(AttachmentInspection {
            state: AttachmentState::Missing,
            reason: "Antigravity managed artifact detached".to_owned(),
        })
    }
}

fn detail_str(detail: &BTreeMap<String, serde_json::Value>, key: &str) -> Option<String> {
    detail
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

/// Antigravity's agent file: it reads the name from the frontmatter and
/// lists no agent without one, and it silently drops an agent whose
/// Claude-style `model: haiku` or string `tools:` it cannot read (measured
/// on 1.2.12), so only the label and the description are written.
const ANTIGRAVITY_AGENT: MarkdownAgent = MarkdownAgent {
    store: &STORE,
    name_in_frontmatter: true,
    set: &[],
    keep: |_| false,
    dialect: &ANTIGRAVITY_AGENT_DIALECT,
};

/// What Antigravity reads under `harness.antigravity` on an agent. Its
/// shipped docs (1.2.12) describe no agent fields, and an agent carrying
/// `model` is dropped silently whatever the value (measured on 1.2.12, with
/// an id outside its catalogue and with one from it), so `model` is left
/// out. Anything else is carried, unverified.
const ANTIGRAVITY_AGENT_DIALECT: AgentDialect = AgentDialect {
    known: &[(
        "model",
        Shape::Refused("Antigravity drops an agent that carries `model`, whatever the value"),
    )],
    carries_unknown: true,
};

impl AntigravityIntegration {
    fn agent_exposure_plan(&self, resource: &Resource) -> ExposurePlan {
        let not_carried = AgentDocument::parse(&resource.capability.payload)
            .map(|document| fields_not_carried(&document, PORTABLE_AGENT_FIELDS))
            .unwrap_or_default();
        let label = resource
            .resolved_exposure_name
            .clone()
            .or_else(|| self.exposure_name_candidates(resource).into_iter().next())
            .unwrap_or_else(|| resource.name());
        let content = markdown_agent(&label, resource, &ANTIGRAVITY_AGENT, &self.harness_keys());
        let route = projection_route(
            "Antigravity CLI natively discovers Markdown custom agents from its global agents directory and names each by its frontmatter `name`, and offers them to the agent a person starts on through `invoke_subagent`; UZE writes the definition there under the agent's label, receipt-owned by its content.",
            &not_carried,
        );
        agent_file_plan(&self.agents_dir, &label, "md", content, route)
    }

    /// The named entry a hook group takes inside the generated plugin's
    /// `hooks.json`: the one the shared file would hold, so both routes
    /// run the same wrapper with the same matcher. `None` for a group this
    /// harness cannot run.
    fn plugin_hook_entry(&self, resource: &Resource) -> Option<(String, serde_json::Value)> {
        if resource.capability.kind != CapabilityKind::Hook {
            return None;
        }
        match self.hook_exposure_plan(resource).mechanism {
            ExposureMechanism::Managed(ManagedArtifact::HookConfigEntry {
                entry_name,
                expected,
                ..
            }) => Some((entry_name, serde_json::from_str(&expected).ok()?)),
            _ => None,
        }
    }

    /// The file an agent takes inside the generated plugin's `agents/`: the
    /// definition the global agents directory would hold, under the same
    /// name. `None` for an agent this harness cannot run.
    fn plugin_agent_file(&self, resource: &Resource) -> Option<(String, String)> {
        if resource.capability.kind != CapabilityKind::Agent {
            return None;
        }
        let plan = self.agent_exposure_plan(resource);
        match plan.mechanism {
            ExposureMechanism::Managed(ManagedArtifact::GeneratedFile { path, content })
                if plan.route != CompatibilityRoute::Unsupported =>
            {
                Some((path.file_name()?.to_string_lossy().into_owned(), content))
            }
            _ => None,
        }
    }

    /// Every deliverable hook group and agent of `package`, as its
    /// generated plugin's `hooks.json` and `agents/` hold them.
    fn plugin_contents(&self, package: &StoredPackage) -> Result<PluginContents> {
        let resources = uze_core::engine::package_resources_at(&package.id, &package.root)?;
        Ok(PluginContents {
            hooks: resources
                .iter()
                .filter_map(|resource| self.plugin_hook_entry(resource))
                .collect(),
            agents: resources
                .iter()
                .filter_map(|resource| self.plugin_agent_file(resource))
                .collect(),
        })
    }

    /// A Hook resource's delivery on its own: one named entry merged into
    /// the shared `~/.gemini/config/hooks.json`, keyed `<package>:<group-id>`.
    /// The wrapper lives under UZE's own state rather than inside a plugin,
    /// and the harness runs a hook with its cwd set to the directory holding
    /// `hooks.json`, so every path in the entry is absolute — which is also
    /// what lets a generated plugin carry the same entry unchanged.
    fn hook_exposure_plan(&self, resource: &Resource) -> ExposurePlan {
        HOOKS.entry_plan(
            &self.uze_home,
            resource,
            self.hooks_config_path(),
            "Antigravity CLI reads named hooks from its shared `~/.gemini/config/hooks.json`: UZE merges one named entry per canonical hook (`<package>:<group-id>`, matcher and timeout preserved, grouped for the tool events and flat for Stop; its `SessionStart` key runs once for a new conversation, flat like Stop, so a group waiting only for a resume or a clear is reported Unsupported) whose command is the generated `hooks/exec` wrapper — the handlers run against the portable HOOK_* contract with no UZE binary on the execution path — and keeps that exact entry receipt-owned. Inside a generated plugin the same entries go to the plugin's own root hooks.json instead, which Antigravity loads since 1.3.4 (experiment `antigravity/plugin-hooks`, 1.3.5); the shared file carries a group only when the package is delivered capability by capability.",
        )
    }
}

/// What antigravity was measured to do, each fact with the Lab check proving it.
const FACTS: &[HarnessFact] = &[
    HarnessFact {
        subject: "agents",
        fact: "offers a delivered agent, by its frontmatter `name`, to the default agent \
               through `invoke_subagent`",
        measured_on: VERSION,
        proven_by: "contract/agent.py::_assert_dispatch",
    },
    HarnessFact {
        subject: "agents",
        fact: "drops an agent that carries `model`, whatever the value",
        measured_on: VERSION,
        proven_by: "contract/agent.py::_assert_block_model",
    },
    HarnessFact {
        subject: "placeholders",
        fact: "expands no plugin-root placeholder, so UZE resolves `${PLUGIN_ROOT}` itself",
        measured_on: VERSION,
        proven_by: "contract/skill.py::_assert_plugin_root",
    },
    HarnessFact {
        subject: "hooks",
        fact: "runs each group UZE merges into its shared `hooks.json`, relaying the \
               tool's own name and input",
        measured_on: VERSION,
        proven_by: "contract/hooks.py::_rows",
    },
    HarnessFact {
        subject: "hooks",
        fact: "runs a flat `SessionStart` entry once per new conversation at its \
               first model call, never on `--continue`",
        measured_on: VERSION,
        proven_by: "contract/hooks.py::_events",
    },
    HarnessFact {
        subject: "hooks",
        fact: "runs the args a PreToolUse hook hands back as `overwrite` beside `allow`, merged shallowly into the call's own",
        measured_on: VERSION,
        proven_by: "contract/hooks.py::_transform",
    },
    HarnessFact {
        subject: "plugins",
        fact: "copies `agy plugin install <dir>` into `~/.gemini/config/plugins/<name>`, which keeps it listed after the source moves away",
        measured_on: "1.4.12",
        proven_by: "experiments/antigravity/source-tie.py::_assert_install_copies",
    },
    HarnessFact {
        subject: "plugins",
        fact: "replaces an earlier installation of the same name on `agy plugin install`",
        measured_on: "1.4.12",
        proven_by: "experiments/antigravity/source-tie.py::_assert_same_name_install_replaces",
    },
];
/// The version the facts above were measured on.
const VERSION: &str = "1.6.7";

#[cfg(test)]
mod detach_tests {
    use super::*;

    /// `agy mcp remove` would read a name starting with `-` as a flag, so
    /// such a receipt is refused before any process is spawned; the vendor
    /// binary does not exist here.
    #[test]
    fn a_flag_shaped_mcp_name_is_refused_before_agy_runs() {
        let root = uze_testkit::temp::scratch("agy-detach-flag");
        let integration =
            AntigravityIntegration::new(root.join(".agents"), UzeHome::at(root.join("uze")));
        fs::create_dir_all(integration.mcp_config_path.parent().unwrap()).unwrap();
        fs::write(
            &integration.mcp_config_path,
            r#"{"mcpServers":{"--all":{"command":"/bin/server","args":[]}}}"#,
        )
        .unwrap();
        let receipt = AttachmentReceipt {
            package_id: "pkg@market".to_owned(),
            resource_identity: Some("mcp:server".to_owned()),
            integration: "antigravity".to_owned(),
            artifact: ManagedArtifact::VendorConfigEntry {
                entry_name: "--all".to_owned(),
                transport: "stdio".to_owned(),
                command: PathBuf::from("/bin/server"),
                args: Vec::new(),
                cwd: None,
                environment: Vec::new(),
                enabled: None,
            },
        };
        assert_eq!(
            integration.inspect_receipt(&receipt).state,
            AttachmentState::Matched
        );
        assert!(matches!(
            integration.detach_receipt(&receipt),
            Err(UzeError::ExposureUnavailable(_))
        ));
        let _ = fs::remove_dir_all(root);
    }
}

#[cfg(test)]
mod port_tests {
    use std::ffi::OsString;
    use std::time::UNIX_EPOCH;

    use uze_core::capability::Capability;
    use uze_core::integration::{AgentContext, ObservationContext};
    use uze_core::inventory::ResourceKind;
    use uze_core::session::SessionId;
    use uze_core::store::PackageId;
    use uze_core::usage::{Resume, Target};

    use super::*;

    const CONVERSATION: &str = "f85c1dbb-27bc-438b-9191-b007994e8f65";

    /// A machine of its own, with Antigravity's tree under
    /// `<scratch>/.gemini/antigravity-cli` once something is written there.
    fn world(label: &str) -> (uze_testkit::temp::TempDir, AntigravityIntegration) {
        let scratch = uze_testkit::temp::TempDir::new(label);
        let integration =
            AntigravityIntegration::new(scratch.join(".agents"), UzeHome::at(scratch.join("uze")));
        (scratch, integration)
    }

    fn set_up(integration: &AntigravityIntegration) {
        integration
            .install(
                &integration.uze_home,
                &HarnessDetection {
                    present: true,
                    version: Some(VERSION.to_owned()),
                },
            )
            .unwrap();
    }

    fn resource(scratch: &Path, kind: CapabilityKind, relative: &str, payload: &[u8]) -> Resource {
        let root = scratch.join("store/flow");
        Resource::from_package(
            PackageId::from_plugin_name("flow", &root.join("plugin.json")).unwrap(),
            root.clone(),
            Capability {
                kind,
                path: root.join(relative),
                payload: payload.to_vec(),
            },
        )
    }

    fn agent(scratch: &Path, frontmatter: &str) -> Resource {
        resource(
            scratch,
            CapabilityKind::Agent,
            "agents/auditor.md",
            format!("---\nname: auditor\ndescription: Audits.\n{frontmatter}---\nAudit.\n")
                .as_bytes(),
        )
    }

    fn write(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn plugin_receipt(kind: &str) -> AttachmentReceipt {
        AttachmentReceipt {
            package_id: "flow@market".to_owned(),
            resource_identity: None,
            integration: ID.to_owned(),
            artifact: ManagedArtifact::IntegrationOwned {
                kind: kind.to_owned(),
                selector: "flow".to_owned(),
                detail: BTreeMap::new(),
            },
        }
    }

    #[test]
    fn an_agent_delivered_on_its_own_is_written_where_antigravity_reads_agents() {
        let (scratch, integration) = world("agy-port-agent");
        let Some(ManagedArtifact::GeneratedFile { path, .. }) =
            integration.attach(&agent(scratch.path(), "")).unwrap()
        else {
            panic!("an agent is delivered as a generated file");
        };
        assert!(
            path.starts_with(integration.cli_root.join("agents")),
            "{path:?}"
        );
        let written = fs::read_to_string(&path).unwrap();
        assert!(written.contains("name: flow:auditor"), "{written}");
    }

    /// `agy mcp add` writes the server into `mcp_config.json`; one already
    /// there exactly as planned is this attach done, and is what the
    /// receipt records.
    #[test]
    fn an_mcp_server_delivered_on_its_own_is_attached_as_its_entry() {
        let (scratch, integration) = world("agy-port-mcp");
        set_up(&integration);
        let root = scratch.join("store/flow");
        let server = Resource::from_package_named(
            PackageId::from_plugin_name("flow", &root.join("plugin.json")).unwrap(),
            root.clone(),
            Capability {
                kind: CapabilityKind::Mcp,
                path: root.join("mcp.json"),
                payload: br#"{"command":"/bin/server","args":["--serve"]}"#.to_vec(),
            },
            "server".to_owned(),
        );
        let ExposureMechanism::Managed(planned) = integration.exposure_plan(&server).mechanism
        else {
            panic!("an MCP server is managed once setup has run");
        };
        let ManagedArtifact::VendorConfigEntry {
            entry_name,
            command,
            args,
            ..
        } = &planned
        else {
            panic!("an MCP server is an entry of Antigravity's own config");
        };
        write(
            &integration.mcp_config_path,
            &serde_json::json!({"mcpServers": {entry_name: {"command": command, "args": args}}})
                .to_string(),
        );
        assert_eq!(integration.attach(&server).unwrap(), Some(planned));
    }

    /// A plugin an earlier build installed straight from the Store is still
    /// a plugin, proven by its fingerprint like the ones UZE generates.
    #[test]
    fn a_plugin_an_earlier_build_installed_is_inspected_by_its_fingerprint() {
        let (_scratch, integration) = world("agy-port-earlier-plugin");
        let inspection = integration.inspect_receipt(&plugin_receipt(PLUGIN_KIND));
        assert_eq!(inspection.state, AttachmentState::Blocked);
        assert!(
            inspection.reason.contains("fingerprint"),
            "{}",
            inspection.reason
        );
    }

    #[test]
    fn only_a_generated_plugin_serves_the_package_plan() {
        let (_scratch, integration) = world("agy-port-serves");
        assert!(!integration.package_receipt_serves(&plugin_receipt(PLUGIN_KIND)));
        assert!(integration.package_receipt_serves(&plugin_receipt(GENERATED_PLUGIN_KIND)));
    }

    #[test]
    fn the_agent_context_channel_waits_for_a_sign_in() {
        let (_scratch, integration) = world("agy-port-sign-in");
        assert!(integration.context_channel_unavailable().is_some());
        write(
            &integration.cli_root.join("antigravity-oauth-token"),
            "token",
        );
        assert_eq!(integration.context_channel_unavailable(), None);
    }

    #[test]
    fn the_agent_context_is_added_after_the_checkout() {
        let (scratch, integration) = world("agy-port-context");
        let dir = scratch.join("agent");
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("context.md");
        let checkout = scratch.join("repo");
        let link = scratch.join("repo~uze");
        let contribution = integration
            .deliver_context(
                &integration.uze_home,
                &AgentContext {
                    dir: &dir,
                    file: &file,
                    checkout: &checkout,
                    text: "",
                    instructions: "",
                    notes: None,
                    link: &link,
                    launch: "launch-1",
                    session: None,
                    rules: None,
                },
            )
            .unwrap();
        assert_eq!(
            contribution.args.get(..2),
            Some(&[OsString::from("--add-dir"), checkout.into_os_string()][..])
        );
    }

    #[test]
    fn the_conversation_antigravity_indexed_for_a_checkout_is_its_session() {
        let (_scratch, integration) = world("agy-port-session");
        let cwd = Path::new("/work/slot");
        write(
            &integration.cli_root.join("cache/last_conversations.json"),
            &serde_json::json!({"/work/slot": CONVERSATION}).to_string(),
        );
        write(
            &integration
                .cli_root
                .join(format!("conversations/{CONVERSATION}.db")),
            "",
        );
        let session = SessionId::parse(CONVERSATION).unwrap();
        let elsewhere = SessionId::parse("f85c1dbb-27bc-438b-9191-b007994e8f63").unwrap();

        assert_eq!(integration.session_recorded_for(cwd), Some(session.clone()));
        assert!(integration.session_exists(&session, cwd));
        assert!(!integration.session_exists(&elsewhere, cwd));
        assert_eq!(
            integration.observe_session(&ObservationContext {
                cwd,
                since_unix: 0,
                preceded_by: None,
                claimed_elsewhere: &[],
            }),
            Some(session)
        );
    }

    /// No tree is no Antigravity on this machine, which is not the same
    /// answer as an Antigravity holding nothing.
    #[test]
    fn without_its_tree_antigravity_reports_no_machine_at_all() {
        let (_scratch, integration) = world("agy-port-absent");
        assert!(integration.machine_inventory().is_none());
        assert!(integration.session_counts().is_none());
        assert!(integration.usage_records(UNIX_EPOCH).is_none());
    }

    #[test]
    fn the_machine_antigravity_keeps_is_read_from_its_own_tree() {
        let (_scratch, integration) = world("agy-port-machine");
        let skill = integration.cli_root.join("skills/review/SKILL.md");
        write(&skill, "---\nname: review\ndescription: Review.\n---\n");
        write(
            &integration
                .cli_root
                .join(format!("conversations/{CONVERSATION}.db")),
            "",
        );
        let steps = [
            serde_json::json!({"step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE",
                "status": "DONE", "tool_calls": [{"name": "read_file", "args": {"Path": skill}}]}),
            serde_json::json!({"step_index": 2, "source": "MODEL", "type": "GENERIC",
                "status": "DONE"}),
        ];
        write(
            &integration.cli_root.join(format!(
                "brain/{CONVERSATION}/.system_generated/logs/transcript.jsonl"
            )),
            &format!("{}\n{}\n", steps[0], steps[1]),
        );

        let found = integration.machine_inventory().unwrap();
        assert!(
            found
                .iter()
                .any(|resource| resource.kind == ResourceKind::Skill && resource.name == "review"),
            "{found:?}"
        );
        assert_eq!(integration.session_counts().unwrap().total, 1);
        let records = integration.usage_records(UNIX_EPOCH).unwrap();
        assert_eq!(records.len(), 1);
        let read = integration.read_usage(&records[0], Resume::Start).unwrap();
        assert_eq!(
            read.uses
                .iter()
                .map(|found| &found.target)
                .collect::<Vec<_>>(),
            [&Target::Name("review".to_owned())]
        );
    }

    /// The plugin census needs `agy plugin list --json` as 1.3.4 prints it.
    #[test]
    fn an_agy_older_than_the_plugin_census_needs_is_below_the_floor() {
        let (_scratch, integration) = world("agy-port-floor");
        let floor = integration.minimum_version().expect("a floor");
        let detected = |version: &str| HarnessDetection {
            present: true,
            version: Some(version.to_owned()),
        };
        assert!(detected("1.3.3").is_below(floor));
        assert!(!detected("1.3.4").is_below(floor));
    }

    #[test]
    fn resuming_and_a_first_turn_carry_what_they_name() {
        let (_scratch, integration) = world("agy-port-launch");
        let session = SessionId::parse(CONVERSATION).unwrap();
        assert!(
            integration
                .resume_session_args(&session)
                .contains(&OsString::from(CONVERSATION))
        );
        assert!(
            integration
                .first_turn_args("read your briefing")
                .contains(&OsString::from("read your briefing"))
        );
    }

    /// The detection cache goes stale when the program the workspace
    /// launches changes, so that program is among the ones it watches.
    #[test]
    fn detection_watches_the_program_the_workspace_launches() {
        let (_scratch, integration) = world("agy-port-detection");
        let launched = integration.aliases().first().expect("a program to launch");
        assert!(
            integration
                .detection_program_candidates()
                .contains(launched)
        );
    }

    /// The official installer puts `agy` in `~/.local/bin`, which a shell
    /// opened before the install does not search.
    #[test]
    fn agy_is_looked_for_where_its_installer_puts_it() {
        let (_scratch, integration) = world("agy-port-install-locations");
        let destination = Path::new(".local")
            .join("bin")
            .join(uze_platform::executable::file_name("agy"));
        let locations = integration.install_locations();
        assert!(!locations.is_empty());
        assert!(
            locations
                .iter()
                .all(|location| location.ends_with(&destination)),
            "{locations:?}"
        );
    }

    #[test]
    fn republishing_retires_what_an_earlier_layout_staged_and_nothing_names() {
        let (_scratch, integration) = world("agy-port-retire");
        let root = crate::shared::earlier::attachment_root(&integration.uze_home, ID);
        let stale = root.join("stale");
        let named = root.join("named");
        write(&stale.join("plugin.json"), "{}");
        write(&named.join("auditor.md"), "agent");
        uze_core::state::record_receipt(
            &integration.uze_home,
            AttachmentReceipt {
                package_id: "flow@market".to_owned(),
                resource_identity: Some("agent:auditor".to_owned()),
                integration: ID.to_owned(),
                artifact: ManagedArtifact::GeneratedFile {
                    path: named.join("auditor.md"),
                    content: "agent".to_owned(),
                },
            },
        )
        .unwrap();

        integration.republish_packages(&[]).unwrap();

        assert!(!stale.exists());
        assert!(named.is_dir());
    }

    fn carried_warnings(findings: &Findings) -> Vec<&String> {
        findings
            .warnings
            .iter()
            .filter(|warning| warning.contains("not carried to Antigravity"))
            .collect()
    }

    /// The common layer speaks for `model` and `tools`; any other root field
    /// Antigravity does not read is this integration's to name.
    #[test]
    fn a_root_field_antigravity_drops_is_named_once() {
        let (scratch, integration) = world("agy-port-check-agent");
        let colored = integration.check_capability(&agent(scratch.path(), "color: blue\n"));
        let warnings = carried_warnings(&colored);
        assert_eq!(warnings.len(), 1, "{:?}", colored.warnings);
        assert!(warnings[0].contains("`color`"), "{}", warnings[0]);

        let modelled = integration.check_capability(&agent(scratch.path(), "model: x\n"));
        assert!(
            carried_warnings(&modelled).is_empty(),
            "{:?}",
            modelled.warnings
        );
    }

    #[test]
    fn a_skill_is_delivered_inside_the_root_doctor_scans() {
        let (scratch, integration) = world("agy-port-skill-root");
        set_up(&integration);
        let skill = resource(
            scratch.path(),
            CapabilityKind::AgentSkill,
            "skills/review/SKILL.md",
            b"---\nname: review\ndescription: Review.\n---\n",
        );
        let ExposureMechanism::Managed(ManagedArtifact::GeneratedTree { path, .. }) =
            integration.exposure_plan(&skill).mechanism
        else {
            panic!("a skill is a managed directory once setup has run");
        };
        assert_eq!(path.parent(), integration.skill_discovery_root().as_deref());
    }

    /// An earlier build linked a Skill entry to a wrapper it generated;
    /// detaching the entry takes the wrapper nothing links to any more.
    // A directory link needs no privilege on Unix alone.
    #[cfg(unix)]
    #[test]
    fn detaching_an_earlier_skill_link_takes_its_wrapper_too() {
        let (_scratch, integration) = world("agy-port-skill-link");
        let wrapper = crate::shared::earlier::skill_wrapper_root(&integration.uze_home, ID)
            .join("flow")
            .join("review");
        write(&wrapper.join("SKILL.md"), "---\nname: flow:review\n---\n");
        let link = integration.skills_dir.join("flow:review");
        fs::create_dir_all(&integration.skills_dir).unwrap();
        std::os::unix::fs::symlink(&wrapper, &link).unwrap();
        let receipt = AttachmentReceipt {
            package_id: "flow@market".to_owned(),
            resource_identity: Some("skill:review".to_owned()),
            integration: ID.to_owned(),
            artifact: ManagedArtifact::SymlinkReference {
                path: link.clone(),
                target: wrapper.clone(),
            },
        };

        let detached = integration.detach_receipt(&receipt).unwrap();

        assert_eq!(detached.state, AttachmentState::Missing);
        assert!(link.symlink_metadata().is_err());
        assert!(!wrapper.exists());
    }

    /// Skills reach Antigravity as slash commands, resolved by `/` and
    /// `/name` (see [`skills`]).
    #[test]
    fn a_skill_is_typed_after_a_slash() {
        let (_scratch, integration) = world("agy-port-prefix");
        assert_eq!(integration.invocation_prefix(), "/");
    }
}
