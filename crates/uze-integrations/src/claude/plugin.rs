//! Claude Code's native plugin marketplaces: the dialect UZE's derived
//! `.claude-plugin/marketplace.json` catalogues are written in, the
//! exact-coverage computation that tells UZE which resources a package's
//! own envelope already accounts for, and the `claude plugin` verbs.

use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    fs,
    path::Path,
    path::PathBuf,
};

use uze_core::{
    Result,
    capability::{CapabilityKind, Resource},
    integration::{AttachmentInspection, AttachmentState, UnreadableDelivery},
    skill::SkillInvocationPolicy,
    store::StoredPackage,
};

use crate::shared::marketplace::{MarketplaceDialect, manifest_fields, marketplace_entries};
use crate::shared::path::normalize_declared_relative_path;
use crate::shared::plan::blocked;
use crate::shared::process::{json, run_quiet};

/// The owner every catalogue UZE writes into Claude's marketplace UI
/// declares. Named once so the two documents that carry it cannot drift
/// into attributing UZE's local marketplace to someone else.
const MARKETPLACE_OWNER_URL: &str = "https://github.com/uze-sh/uze";

pub(super) struct ClaudeMarketplace;

impl MarketplaceDialect for ClaudeMarketplace {
    const STORE: &'static crate::shared::build::VendorStore = &super::STORE;
    const HOOKS: crate::hooks::HookTarget = super::HOOKS;
    const SETUP_NAME: &'static str = "claude";
    const CATALOGUE_NOUN: &'static str = "Claude marketplace";
    const ENVELOPE_DIR: &'static str = ".claude-plugin";
    const CATALOGUE_PATH: &'static str = ".claude-plugin/marketplace.json";
    const EXPLICIT_KIND: &'static str = "claude-plugin";
    const GENERATED_KIND: &'static str = "claude-plugin-generated";
    const EXPLICIT_EVIDENCE: &'static str = "The preserved external .claude-plugin/plugin.json is exposed through UZE's Claude marketplace, the vendor store. Claude Code owns Skill and MCP loading for this plugin, so UZE must not attach them a second time.";
    const GENERATED_EVIDENCE: &'static str = "No .claude-plugin/plugin.json was provided. UZE synthesizes one deterministically into the package's build in Claude Code's vendor store (never the package sources): a copy of the package carrying its skills, agents and mcp.json-declared servers, published through UZE's one Claude marketplace, so Claude names every skill and agent under the plugin.";
    const ENVELOPE_CARRIES_AGENTS: bool = true;
    // A same-name `marketplace add` from another root repoints it and keeps
    // its plugins (measured on 2.1.316, `experiments/claude/source-tie.py`).
    const ADD_REPOINTS: bool = true;

    fn catalogue_document(
        name: &str,
        display_name: &str,
        plugins: Vec<serde_json::Value>,
    ) -> serde_json::Value {
        serde_json::json!({
            "name": name,
            "owner": { "name": display_name, "url": MARKETPLACE_OWNER_URL },
            "plugins": plugins
        })
    }

    fn catalogue_entry(name: &str, source: String, build: &Path) -> serde_json::Value {
        let (description, version) = manifest_fields(
            &build.join(".claude-plugin/plugin.json"),
            "UZE-managed Claude plugin",
        );
        serde_json::json!({
            "name": name,
            "source": source,
            "description": description,
            "version": version
        })
    }

    fn explicit_coverage(package: &StoredPackage, resources: &[&Resource]) -> BTreeSet<String> {
        claude_exact_coverage(package, resources)
    }

    /// Claude's own frontmatter markers carry every valid combination, so
    /// only the invalid policy is left out.
    fn envelope_preserves(policy: SkillInvocationPolicy) -> bool {
        !policy.is_invalid()
    }

    fn render_envelope(package: &StoredPackage, dir: &Path, root: &Path) -> Result<()> {
        super::generate::render_envelope(package, dir, root)
    }

    fn registered_root(executable: &Path, home: &Path, name: &str) -> Option<PathBuf> {
        let located = |entry: &serde_json::Value, keys: &[&str]| {
            keys.iter()
                .find_map(|key| {
                    key.split('.')
                        .try_fold(entry, |value, part| value.get(part))
                        .and_then(serde_json::Value::as_str)
                })
                .map(PathBuf::from)
        };
        if let Some(recorded) = Self::recorded_root(home, name) {
            return recorded;
        }
        let listing = json(
            executable,
            home,
            &["plugin", "marketplace", "list", "--json"],
            "claude",
        )
        .ok()?;
        marketplace_entries(&listing)?
            .iter()
            .find(|entry| entry.get("name").and_then(serde_json::Value::as_str) == Some(name))
            .and_then(|entry| located(entry, &["path", "installLocation"]))
    }

    fn recorded_root(home: &Path, name: &str) -> Option<Option<PathBuf>> {
        let known = recorded_marketplaces(home)?;
        Some(
            known
                .iter()
                .find(|(known_name, _)| known_name == name)
                .and_then(|(_, entry)| {
                    ["source.path", "installLocation"].iter().find_map(|key| {
                        key.split('.')
                            .try_fold(entry, |value, part| value.get(part))
                            .and_then(serde_json::Value::as_str)
                            .map(PathBuf::from)
                    })
                }),
        )
    }

    fn add_marketplace(executable: &Path, home: &Path, root: &Path) -> Result<()> {
        let label = format!("claude plugin marketplace add {}", root.display());
        let args: Vec<&OsStr> = vec![
            OsStr::new("plugin"),
            OsStr::new("marketplace"),
            OsStr::new("add"),
            root.as_os_str(),
        ];
        run_quiet(executable, home, &label, &args)
    }

    /// Installed only when absent: Claude's behavior for re-installing an
    /// installed plugin is not relied on.
    fn plugin_installed(executable: &Path, home: &Path, selector: &str) -> bool {
        if let Some(installed) = recorded_user_install(home, selector) {
            return installed;
        }
        json(executable, home, &["plugin", "list", "--json"], "claude")
            .is_ok_and(|listing| installed_entry(&listing, selector).is_some())
    }

    fn install_plugin(executable: &Path, home: &Path, selector: &str) -> Result<()> {
        run_quiet(
            executable,
            home,
            &format!("claude plugin install `{selector}`"),
            &["plugin", "install", selector],
        )
    }

    fn inspect_plugin(
        executable: &Path,
        home: &Path,
        selector: &str,
        marketplace_root: &Path,
        _detail: &BTreeMap<String, serde_json::Value>,
    ) -> AttachmentInspection {
        inspect_claude_plugin(executable, home, selector, marketplace_root)
    }

    fn remove_plugin(executable: &Path, home: &Path, selector: &str) -> Result<()> {
        run_quiet(
            executable,
            home,
            &format!("claude plugin uninstall {selector}"),
            &["plugin", "uninstall", selector],
        )
    }

    fn remove_marketplace(executable: &Path, home: &Path, name: &str) -> Result<()> {
        run_quiet(
            executable,
            home,
            &format!("claude plugin marketplace remove {name}"),
            &["plugin", "marketplace", "remove", name],
        )
    }
}

/// What Claude would not load of a plugin UZE delivered and its receipt
/// still matches: the plugin the marketplace points at gone from where UZE
/// wrote it, or Claude's cached copy (the `installPath` its record names,
/// which is what a session actually reads) missing a skill or an agent the
/// package carries. A hollow cache is what an install that raced Claude's
/// copy, or a copy made before the files existed, leaves behind.
pub(super) fn plugin_unreadable(
    command_home: &Path,
    source: PathBuf,
    selector: &str,
    served: &[&Resource],
) -> Vec<UnreadableDelivery> {
    let every = |reason: String| {
        served
            .iter()
            .map(|resource| UnreadableDelivery {
                capability: resource.identity(),
                reason: reason.clone(),
            })
            .collect::<Vec<_>>()
    };
    if !source.join(".claude-plugin/plugin.json").is_file() {
        return every(format!(
            "the plugin Claude's marketplace points at is gone from {}",
            source.display()
        ));
    }
    let Some(install_path) = recorded_install_path(command_home, selector) else {
        return Vec::new();
    };
    if !install_path.is_dir() {
        return every(format!(
            "Claude's cached copy of the plugin at {} does not exist",
            install_path.display()
        ));
    }
    let mut files = Vec::new();
    collect_files(&install_path, 0, &mut files);
    served
        .iter()
        .filter_map(|resource| {
            let found = match resource.capability.kind {
                CapabilityKind::AgentSkill => {
                    let skill = resource.capability.path.parent()?.file_name()?;
                    files.iter().any(|file| {
                        file.file_name() == Some(OsStr::new("SKILL.md"))
                            && file.parent().and_then(Path::file_name) == Some(skill)
                    })
                }
                CapabilityKind::Agent => {
                    let agent = resource.capability.path.file_name()?;
                    files.iter().any(|file| {
                        file.file_name() == Some(agent)
                            && file.components().any(|part| part.as_os_str() == "agents")
                    })
                }
                _ => return None,
            };
            (!found).then(|| UnreadableDelivery {
                capability: resource.identity(),
                reason: format!(
                    "not in Claude's cached copy of the plugin at {}",
                    install_path.display()
                ),
            })
        })
        .collect()
}

/// Where Claude's record says its user-scope copy of `selector` lives.
fn recorded_install_path(home: &Path, selector: &str) -> Option<PathBuf> {
    let installed = recorded(home, "installed_plugins.json")?;
    installed
        .get("plugins")?
        .get(selector)?
        .as_array()?
        .iter()
        .find(|install| install.get("scope").and_then(serde_json::Value::as_str) == Some("user"))?
        .get("installPath")?
        .as_str()
        .map(PathBuf::from)
}

/// Every file under `dir`, to a depth no plugin layout reaches.
fn collect_files(dir: &Path, depth: usize, files: &mut Vec<PathBuf>) {
    const DEEPEST: usize = 8;
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth < DEEPEST {
                collect_files(&path, depth + 1, files);
            }
        } else if path.is_file() {
            files.push(path);
        }
    }
}

/// One of Claude's own plugin records, read where it keeps them.
///
/// A `claude` process start costs a quarter of a second — more with every
/// other harness starting beside it — to answer what these files already
/// say. So they are read first, and trusted only in the shape this knows:
/// a file that is missing, unreadable or shaped otherwise answers nothing,
/// and the CLI is asked as before.
fn recorded(home: &Path, file: &str) -> Option<serde_json::Value> {
    let config = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".claude"));
    serde_json::from_slice(&fs::read(config.join("plugins").join(file)).ok()?).ok()
}

/// The inspection [`inspect_claude_plugin`] would give, answered from
/// Claude's own records — `None` whenever one of them is missing or shaped
/// otherwise, or the plugin has no explicit enablement, so the CLI is asked.
/// Removing a plugin inspects every receipt before, during and after; three
/// times two `claude` starts was three seconds of a five-second removal.
fn inspect_from_records(
    home: &Path,
    selector: &str,
    marketplace_root: &Path,
) -> Option<AttachmentInspection> {
    let (plugin, marketplace_name) = selector.rsplit_once('@')?;
    let known = recorded(home, "known_marketplaces.json")?;
    let known = known.as_object()?;
    let installed = recorded_user_install(home, selector)?;
    let found = |state: AttachmentState, reason: &str| {
        Some(AttachmentInspection {
            state,
            reason: reason.to_owned(),
        })
    };
    let Some(marketplace) = known.get(marketplace_name) else {
        return found(AttachmentState::Missing, "Claude marketplace is absent");
    };
    let root = marketplace
        .get("installLocation")
        .or_else(|| {
            marketplace
                .get("source")
                .and_then(|source| source.get("path"))
        })
        .and_then(serde_json::Value::as_str)?;
    if Path::new(root) != marketplace_root {
        return found(
            AttachmentState::Drifted,
            "Claude marketplace root differs from receipt",
        );
    }
    if !installed {
        return found(AttachmentState::Missing, "Claude plugin is not installed");
    }
    let enabled = recorded_enablement(home, &format!("{plugin}@{marketplace_name}"))?;
    Some(installed_plugin_inspection(enabled))
}

/// What an installed plugin whose marketplace still points where the
/// receipt says inspects as. Switched off or not, the plugin is the one UZE
/// delivered: switching it off in Claude Code is the person's choice, made
/// in the harness, and touches nothing UZE wrote. So it is never drift — an
/// update keeps it off and a removal takes it away like any other.
fn installed_plugin_inspection(enabled: bool) -> AttachmentInspection {
    AttachmentInspection {
        state: AttachmentState::Matched,
        reason: if enabled {
            "Claude native plugin matches receipt"
        } else {
            SWITCHED_OFF
        }
        .to_owned(),
    }
}

const SWITCHED_OFF: &str = "Claude native plugin matches receipt; switched off in Claude Code";

/// Whether Claude's user settings say `selector` is enabled — `None` when
/// they say nothing explicit, which leaves the CLI to answer.
fn recorded_enablement(home: &Path, selector: &str) -> Option<bool> {
    recorded_settings(home)?
        .get("enabledPlugins")?
        .get(selector)?
        .as_bool()
}

/// Whether the person switched `selector` off in Claude Code. Answered from
/// Claude's records when they are explicit, else from its CLI; a question
/// neither can answer reads as not switched off.
pub(super) fn plugin_switched_off(executable: &Path, home: &Path, selector: &str) -> bool {
    if recorded_user_install(home, selector) == Some(false) {
        return false;
    }
    if let Some(enabled) = recorded_enablement(home, selector) {
        return !enabled;
    }
    json(executable, home, &["plugin", "list", "--json"], "claude").is_ok_and(|listing| {
        installed_entry(&listing, selector)
            .and_then(|plugin| plugin.get("enabled"))
            .and_then(serde_json::Value::as_bool)
            == Some(false)
    })
}

/// Switches `selector` off in Claude Code, as the person had it before UZE
/// installed it again.
pub(super) fn switch_off_plugin(executable: &Path, home: &Path, selector: &str) -> Result<()> {
    run_quiet(
        executable,
        home,
        &format!("claude plugin disable {selector}"),
        &["plugin", "disable", selector],
    )
}

/// Claude's user settings, where it records which plugins are enabled.
fn recorded_settings(home: &Path) -> Option<serde_json::Value> {
    let config = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".claude"));
    serde_json::from_slice(&fs::read(config.join("settings.json")).ok()?).ok()
}

/// Every marketplace Claude has registered, when its record reads as one
/// entry per marketplace, each with a source.
fn recorded_marketplaces(home: &Path) -> Option<Vec<(String, serde_json::Value)>> {
    let known = recorded(home, "known_marketplaces.json")?;
    let entries: Vec<(String, serde_json::Value)> = known
        .as_object()?
        .iter()
        .map(|(name, entry)| (name.clone(), entry.clone()))
        .collect();
    entries
        .iter()
        .all(|(_, entry)| {
            entry
                .get("source")
                .is_some_and(serde_json::Value::is_object)
        })
        .then_some(entries)
}

/// Whether Claude records `selector` installed at user scope — the scope
/// UZE installs at — when its record is the version-2 shape.
fn recorded_user_install(home: &Path, selector: &str) -> Option<bool> {
    let installed = recorded(home, "installed_plugins.json")?;
    if installed.get("version").and_then(serde_json::Value::as_u64) != Some(2) {
        return None;
    }
    let plugins = installed.get("plugins")?.as_object()?;
    Some(
        plugins
            .get(selector)
            .and_then(serde_json::Value::as_array)
            .is_some_and(|installs| {
                installs.iter().any(|install| {
                    install.get("scope").and_then(serde_json::Value::as_str) == Some("user")
                })
            }),
    )
}

fn installed_entry<'a>(
    listing: &'a serde_json::Value,
    selector: &str,
) -> Option<&'a serde_json::Value> {
    listing.as_array()?.iter().find(|entry| {
        entry
            .get("id")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|id| id == selector)
    })
}

/// What the package's own `.claude-plugin/plugin.json` makes Claude load,
/// by Claude's documented discovery (plugins reference, "How each key
/// combines with its default location"), so nothing it loads is delivered
/// a second time beside it:
///
/// - Skills: `skills/` is always scanned; a `skills` field only adds
///   directories to it.
/// - Agents: `agents/`, recursively, unless an `agents` field lists the
///   files to load instead.
/// - MCP servers: `.mcp.json`, merged with `mcpServers` given inline, as a
///   path to a JSON file, or as a list of either.
/// - Hooks: an envelope that declares hooks of its own (`hooks/hooks.json`
///   or a `hooks` field) is the author's Claude hook surface, and the
///   canonical `hooks.json` is not delivered beside it.
///
/// A Skill is covered only when the bytes Claude reads already carry its
/// canonical invocation policy, since UZE never rewrites an author's
/// envelope (ADR-030 §13).
pub(super) fn claude_exact_coverage(
    package: &StoredPackage,
    resources: &[&Resource],
) -> BTreeSet<String> {
    let Some(manifest) = read_json(&package.root.join(".claude-plugin/plugin.json")) else {
        return BTreeSet::new();
    };
    let skill_dirs = declared_paths(manifest.get("skills"));
    let listed_agents = manifest
        .get("agents")
        .map(|agents| declared_paths(Some(agents)));
    let mcp_servers = envelope_mcp_servers(&package.root, &manifest);
    let has_hooks =
        manifest.get("hooks").is_some() || package.root.join("hooks/hooks.json").is_file();

    resources
        .iter()
        .filter(|resource| {
            let relative = resource
                .capability
                .path
                .strip_prefix(&package.root)
                .unwrap_or(&resource.capability.path);
            match resource.capability.kind {
                CapabilityKind::AgentSkill => {
                    let parent = relative.parent().unwrap_or(Path::new(""));
                    let loaded = parent.parent() == Some(Path::new("skills"))
                        || skill_dirs
                            .iter()
                            .any(|dir| parent == dir || parent.parent() == Some(dir));
                    loaded && skill_policy_preserved(resource)
                }
                CapabilityKind::Agent => match &listed_agents {
                    None => relative.starts_with("agents"),
                    Some(files) => files.iter().any(|file| file == relative),
                },
                CapabilityKind::Mcp => resource
                    .resource_name
                    .as_ref()
                    .is_some_and(|name| mcp_servers.contains(name)),
                CapabilityKind::Hook => has_hooks,
            }
        })
        .map(|resource| resource.identity())
        .collect()
}

/// What Claude runs from a package that ships its own envelope, beyond the
/// canonical sources: the package is mirrored to it whole
/// (`materialize_explicit_package`), so every hook, server and component
/// the envelope declares or Claude discovers beside it is listed for the
/// trust question, and a manifest key nobody taught UZE is listed as it is.
pub(super) fn envelope_executions(
    root: &Path,
) -> Result<Vec<uze_core::trust::ExecutableCapability>> {
    use crate::shared::envelope::{Executions, METADATA_KEYS, unknown_keys};
    const MANIFEST: &str = ".claude-plugin/plugin.json";
    if !root.join(MANIFEST).is_file() {
        return Ok(Vec::new());
    }
    let mut executions = Executions::new(root);
    if let Some(manifest) = executions.document(MANIFEST) {
        unknown_keys(
            &mut executions,
            MANIFEST,
            &manifest,
            &[METADATA_KEYS, &["outputStyles"]].concat(),
            &["skills", "agents", "hooks", "mcpServers", "lspServers"],
        );
        executions.paths_outside(manifest.get("skills"), "skills", "skills UZE does not read");
        executions.paths_outside(manifest.get("agents"), "agents", "agents UZE does not read");
        if let Some(hooks) = manifest.get("hooks") {
            executions.hooks_field(&format!("{MANIFEST} hooks"), hooks);
        }
        if let Some(servers) = manifest.get("mcpServers") {
            executions.mcp_field(&format!("{MANIFEST} mcpServers"), servers)?;
        }
        if let Some(servers) = manifest.get("lspServers") {
            executions.language_servers(&format!("{MANIFEST} lspServers"), servers);
        }
    }
    executions.hooks_file("hooks/hooks.json");
    executions.mcp_file(".mcp.json")?;
    executions.language_server_file(".lsp.json");
    for (path, what) in [
        ("commands", "commands, which can run shell lines"),
        ("bin", "executables put on the shell path"),
        ("monitors", "monitors, which run commands"),
        ("workflows", "workflows"),
        ("settings.json", "plugin settings"),
    ] {
        executions.component(path, what);
    }
    Ok(executions.into_inner())
}

fn skill_policy_preserved(resource: &Resource) -> bool {
    let policy = resource.skill_invocation();
    if policy.is_invalid() {
        false
    } else if !policy.model {
        crate::shared::skill::has_disable_model_invocation(&resource.capability.payload)
    } else if !policy.user {
        crate::shared::skill::has_user_invocable_false(&resource.capability.payload)
    } else {
        true
    }
}

fn read_json(path: &Path) -> Option<serde_json::Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// A path field's declarations — one path or a list of them — normalized,
/// with anything absolute or escaping the plugin dropped (see
/// `crate::shared::path`: such a path never loads in Claude either).
fn declared_paths(field: Option<&serde_json::Value>) -> Vec<std::path::PathBuf> {
    let raw: Vec<&str> = match field {
        Some(serde_json::Value::String(path)) => vec![path.as_str()],
        Some(serde_json::Value::Array(items)) => {
            items.iter().filter_map(serde_json::Value::as_str).collect()
        }
        _ => Vec::new(),
    };
    raw.into_iter()
        .filter_map(normalize_declared_relative_path)
        .collect()
}

/// Every server name Claude loads from the envelope.
fn envelope_mcp_servers(root: &Path, manifest: &serde_json::Value) -> BTreeSet<String> {
    fn add_document(names: &mut BTreeSet<String>, document: &serde_json::Value) {
        if let Some(servers) = document
            .get("mcpServers")
            .and_then(serde_json::Value::as_object)
        {
            names.extend(servers.keys().cloned());
        }
    }
    let mut names = BTreeSet::new();
    if let Some(document) = read_json(&root.join(".mcp.json")) {
        add_document(&mut names, &document);
    }
    let declared = match manifest.get("mcpServers") {
        Some(serde_json::Value::Array(items)) => items.iter().collect(),
        Some(single) => vec![single],
        None => Vec::new(),
    };
    for entry in declared {
        match entry {
            serde_json::Value::Object(servers) => names.extend(servers.keys().cloned()),
            serde_json::Value::String(path) => {
                if let Some(document) = normalize_declared_relative_path(path)
                    .and_then(|relative| read_json(&root.join(relative)))
                {
                    add_document(&mut names, &document);
                }
            }
            _ => {}
        }
    }
    names
}

fn inspect_claude_plugin(
    executable: &Path,
    command_home: &Path,
    selector: &str,
    marketplace_root: &Path,
) -> AttachmentInspection {
    if let Some(inspection) = inspect_from_records(command_home, selector, marketplace_root) {
        return inspection;
    }
    // Verify marketplace still points at expected root.
    let marketplace_list = match json(
        executable,
        command_home,
        &["plugin", "marketplace", "list", "--json"],
        "claude",
    ) {
        Ok(value) => value,
        Err(reason) => return blocked(reason),
    };
    let marketplace_name = selector.rsplit_once('@').map(|(_, name)| name);
    let Some(marketplace_name) = marketplace_name else {
        return blocked("plugin receipt selector has no marketplace identity");
    };
    let Some(entries) = marketplace_entries(&marketplace_list) else {
        return blocked("Claude marketplace JSON has no marketplaces array");
    };
    let matching = entries.iter().find(|entry| {
        entry
            .get("name")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|name| name == marketplace_name)
    });
    let Some(matching) = matching else {
        return AttachmentInspection {
            state: AttachmentState::Missing,
            reason: "Claude marketplace is absent".to_owned(),
        };
    };
    let actual_root = matching
        .get("path")
        .or_else(|| matching.get("installLocation"))
        .or_else(|| matching.get("root"))
        .and_then(serde_json::Value::as_str);
    if actual_root.is_none_or(|root| Path::new(root) != marketplace_root) {
        return AttachmentInspection {
            state: AttachmentState::Drifted,
            reason: "Claude marketplace root differs from receipt".to_owned(),
        };
    }
    // Verify plugin installed.
    let plugins = match json(
        executable,
        command_home,
        &["plugin", "list", "--json"],
        "claude",
    ) {
        Ok(value) => value,
        Err(reason) => return blocked(reason),
    };
    if !plugins.is_array() {
        return blocked("Claude plugin JSON is not an array");
    }
    let Some(plugin) = installed_entry(&plugins, selector) else {
        return AttachmentInspection {
            state: AttachmentState::Missing,
            reason: "Claude plugin is not installed".to_owned(),
        };
    };
    // Existence of the cached installPath is deliberately not checked: the
    // cache is a Derived Artifact, not a source of truth. Marketplace root
    // identity + selector is sufficient for Matched; any marketplace/selector
    // mismatch already returned Drifted above.
    let enabled = plugin.get("enabled").and_then(serde_json::Value::as_bool);
    installed_plugin_inspection(enabled != Some(false))
}

#[cfg(test)]
mod claude_native_coverage_tests {
    use crate::shared::test_support::temp_root;
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::PathBuf;

    use uze_core::capability::Resource;
    use uze_core::capability::{Capability, CapabilityKind};
    use uze_core::home::UzeHome;
    use uze_core::integration::IntegrationPort;

    use super::ClaudeMarketplace;
    use crate::claude::ClaudeIntegration;
    use crate::shared::marketplace::{catalogue_document, publish_for_test};

    /// The catalogue `packages`' builds make, each published on a home of
    /// its own.
    fn claude_catalogue_document(packages: &[uze_core::store::StoredPackage]) -> serde_json::Value {
        let home = UzeHome::at(temp_root("catalogue-home"));
        for package in packages {
            publish_for_test::<ClaudeMarketplace>(&home, "claude", package);
        }
        catalogue_document::<ClaudeMarketplace>(&home, "claude", packages)
    }
    use super::claude_exact_coverage;

    fn make_package_with_plugin(
        label: &str,
        plugin_json: &str,
    ) -> (PathBuf, uze_core::store::StoredPackage) {
        let root = temp_root(label);
        let pkg_root = root.join("pkg");
        fs::create_dir_all(pkg_root.join(".claude-plugin")).unwrap();
        fs::write(pkg_root.join(".claude-plugin/plugin.json"), plugin_json).unwrap();
        fs::write(pkg_root.join("plugin.json"), r#"{"name":"test-pkg"}"#).unwrap();
        let id =
            uze_core::store::PackageId::from_plugin_name("test-pkg", &pkg_root.join("plugin.json"))
                .unwrap();
        let pkg = uze_core::store::StoredPackage {
            active_name: id.plugin_name().to_owned(),
            id,
            root: pkg_root.clone(),
            manifest: pkg_root.join("plugin.json"),
            provenance: uze_core::acquisition::Provenance {
                requested: uze_core::acquisition::PackageSource::Local {
                    path: PathBuf::from("/tmp/fake"),
                },
                resolved: uze_core::acquisition::ResolvedSource::Local {
                    path: PathBuf::from("/tmp/fake"),
                },
                declared_ref: None,
            },
            asked_by_person: false,
        };
        (root, pkg)
    }

    fn skill_resource(pkg: &uze_core::store::StoredPackage, skill: &str) -> Resource {
        skill_resource_with(pkg, skill, &format!("---\nname: {skill}\n---\n"))
    }

    fn skill_resource_with(
        pkg: &uze_core::store::StoredPackage,
        skill: &str,
        body: &str,
    ) -> Resource {
        let path = pkg.root.join(format!("skills/{skill}/SKILL.md"));
        skill_at(pkg, path, body)
    }

    fn skill_at(pkg: &uze_core::store::StoredPackage, path: PathBuf, body: &str) -> Resource {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, body).unwrap();
        Resource::from_package(
            pkg.id.clone(),
            pkg.root.clone(),
            Capability {
                kind: CapabilityKind::AgentSkill,
                path,
                payload: body.as_bytes().to_vec(),
            },
        )
    }

    fn mcp_resource(pkg: &uze_core::store::StoredPackage, name: &str) -> Resource {
        let path = pkg.root.join("mcp.json");
        let payload = serde_json::json!({"command":"node","args":[name]})
            .to_string()
            .into_bytes();
        Resource::from_package_named(
            pkg.id.clone(),
            pkg.root.clone(),
            Capability {
                kind: CapabilityKind::Mcp,
                path,
                payload,
            },
            name.to_owned(),
        )
    }

    /// ADR-030 §13: an explicit envelope Skill is only claimed as covered
    /// when the canonical `invoke:` policy is actually preserved by the
    /// vendor bytes the author shipped — UZE never rewrites
    /// explicit-envelope content, and Claude's defaults are model+user.
    #[test]
    fn explicit_user_only_skill_with_the_vendor_marker_is_covered() {
        let (_root, pkg) = make_package_with_plugin(
            "policy-marker",
            r#"{"name":"test-pkg","skills":["./skills/review"]}"#,
        );
        let r = skill_resource_with(
            &pkg,
            "review",
            "---\ndescription: Review\ndisable-model-invocation: true\ninvoke:\n  model: false\n  user: true\n---\nBody.\n",
        );
        let covered = claude_exact_coverage(&pkg, &[&r]);
        assert_eq!(covered, BTreeSet::from([r.identity()]));
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn explicit_user_only_skill_without_the_vendor_marker_is_not_covered() {
        let (_root, pkg) = make_package_with_plugin(
            "policy-no-marker",
            r#"{"name":"test-pkg","skills":["./skills/review"]}"#,
        );
        let r = skill_resource_with(
            &pkg,
            "review",
            "---\ndescription: Review\ninvoke:\n  model: false\n  user: true\n---\nBody.\n",
        );
        let covered = claude_exact_coverage(&pkg, &[&r]);
        assert!(
            covered.is_empty(),
            "a path-matched user-only Skill must not be claimed as covered without its own disable-model-invocation marker"
        );
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn explicit_model_only_skill_requires_user_invocable_false() {
        let (_root, pkg) = make_package_with_plugin(
            "policy-model-only",
            r#"{"name":"test-pkg","skills":["./skills/legacy"]}"#,
        );
        let covered_with = skill_resource_with(
            &pkg,
            "legacy",
            "---\nuser-invocable: false\ninvoke:\n  model: true\n  user: false\n---\nBody.\n",
        );
        assert_eq!(
            claude_exact_coverage(&pkg, &[&covered_with]),
            BTreeSet::from([covered_with.identity()])
        );
        let covered_without = skill_resource_with(
            &pkg,
            "legacy",
            "---\ninvoke:\n  model: true\n  user: false\n---\nBody.\n",
        );
        assert!(
            claude_exact_coverage(&pkg, &[&covered_without]).is_empty(),
            "model-only semantics degrade without the vendor's own user-invocable: false marker"
        );
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn explicit_invalid_policy_skill_is_never_covered() {
        let (_root, pkg) = make_package_with_plugin(
            "policy-invalid",
            r#"{"name":"test-pkg","skills":["./skills/dead"]}"#,
        );
        let r = skill_resource_with(
            &pkg,
            "dead",
            "---\ninvoke:\n  model: false\n  user: false\n---\nBody.\n",
        );
        let covered = claude_exact_coverage(&pkg, &[&r]);
        assert!(covered.is_empty());
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn envelope_declares_all_is_fully_covered() {
        let (_root, pkg) = make_package_with_plugin(
            "all",
            r#"{"name":"test-pkg","version":"0.1.0","skills":["./skills/a","./skills/b"],"mcpServers":{"mcp-x":{"command":"x"}}}"#,
        );
        let r_a = skill_resource(&pkg, "a");
        let r_b = skill_resource(&pkg, "b");
        let r_m = mcp_resource(&pkg, "mcp-x");
        let resources = vec![&r_a, &r_b, &r_m];
        let covered = claude_exact_coverage(&pkg, &resources);
        let expected: BTreeSet<String> = resources.iter().map(|r| r.identity()).collect();
        assert_eq!(covered, expected);
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn every_skill_under_skills_is_loaded_whatever_the_skills_field_lists() {
        let (_root, pkg) = make_package_with_plugin(
            "subset",
            r#"{"name":"test-pkg","version":"0.1.0","skills":["./skills/a"]}"#,
        );
        let r_a = skill_resource(&pkg, "a");
        let r_b = skill_resource(&pkg, "b");
        let r_m = mcp_resource(&pkg, "mcp-x");
        let resources = vec![&r_a, &r_b, &r_m];
        let covered = claude_exact_coverage(&pkg, &resources);
        // Claude always scans `skills/`; the field only adds directories.
        assert_eq!(covered, BTreeSet::from([r_a.identity(), r_b.identity()]));
        assert!(!covered.contains(&r_m.identity()), "no server was declared");
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn a_declared_directory_that_does_not_exist_changes_nothing() {
        let (_root, pkg) = make_package_with_plugin(
            "ghost",
            r#"{"name":"test-pkg","skills":["./skills/ghost"]}"#,
        );
        let r_a = skill_resource(&pkg, "a");
        let covered = claude_exact_coverage(&pkg, &[&r_a]);
        assert_eq!(covered, BTreeSet::from([r_a.identity()]));
        let _ = fs::remove_dir_all(_root);
    }

    /// A path field may name one path as a string rather than a list.
    #[test]
    fn a_skills_field_written_as_one_path_adds_that_directory() {
        let (_root, pkg) =
            make_package_with_plugin("single-path", r#"{"name":"test-pkg","skills":"./extra"}"#);
        let declared = skill_at(
            &pkg,
            pkg.root.join("extra/deep/SKILL.md"),
            "---\nname: deep\n---\n",
        );
        let covered = claude_exact_coverage(&pkg, &[&declared]);
        assert_eq!(covered, BTreeSet::from([declared.identity()]));
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn a_nested_skill_is_loaded_only_when_its_directory_is_declared() {
        let (_root, pkg) = make_package_with_plugin(
            "nested",
            r#"{"name":"test-pkg","skills":["./skills/extra"]}"#,
        );
        let declared = skill_at(
            &pkg,
            pkg.root.join("skills/extra/deploy/SKILL.md"),
            "---\nname: deploy\n---\n",
        );
        let undeclared = skill_at(
            &pkg,
            pkg.root.join("skills/other/audit/SKILL.md"),
            "---\nname: audit\n---\n",
        );
        let covered = claude_exact_coverage(&pkg, &[&declared, &undeclared]);
        assert_eq!(covered, BTreeSet::from([declared.identity()]));
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn malformed_envelope_yields_empty_coverage_but_package_still_deliverable() {
        let (_root, pkg) = make_package_with_plugin("malformed", r#"{"name":"bad", "skills": [}"#);
        let r_a = skill_resource(&pkg, "a");
        let resources = vec![&r_a];
        let covered = claude_exact_coverage(&pkg, &resources);
        assert!(covered.is_empty());
        // package_exposure_plan still returns Some even with empty coverage
        let integration =
            ClaudeIntegration::new(_root.join("claude"), UzeHome::at(_root.join("uze")));
        let plan = integration.package_exposure_plan(&pkg, &resources);
        assert!(plan.is_some());
        assert!(plan.unwrap().provided_resource_identities.is_empty());
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn an_envelope_without_fields_still_loads_its_default_skills() {
        let (_root, pkg) =
            make_package_with_plugin("empty", r#"{"name":"test-pkg","version":"0.1.0"}"#);
        let r_a = skill_resource(&pkg, "a");
        let covered = claude_exact_coverage(&pkg, &[&r_a]);
        // This is the report's duplicate delivery: every skill was also
        // linked loose because an envelope with no `skills` field was read
        // as covering nothing.
        assert_eq!(covered, BTreeSet::from([r_a.identity()]));
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn agents_are_loaded_from_agents_unless_the_field_lists_files() {
        let agent = |pkg: &uze_core::store::StoredPackage, relative: &str| {
            let path = pkg.root.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "---\ndescription: d\n---\nbody\n").unwrap();
            Resource::from_package(
                pkg.id.clone(),
                pkg.root.clone(),
                Capability {
                    kind: CapabilityKind::Agent,
                    path,
                    payload: Vec::new(),
                },
            )
        };
        let (_root, pkg) = make_package_with_plugin("agents-default", r#"{"name":"test-pkg"}"#);
        let flat = agent(&pkg, "agents/reviewer.md");
        let nested = agent(&pkg, "agents/review/security.md");
        assert_eq!(
            claude_exact_coverage(&pkg, &[&flat, &nested]),
            BTreeSet::from([flat.identity(), nested.identity()])
        );
        let _ = fs::remove_dir_all(_root);

        let (_root, pkg) = make_package_with_plugin(
            "agents-listed",
            r#"{"name":"test-pkg","agents":["./agents/reviewer.md"]}"#,
        );
        let flat = agent(&pkg, "agents/reviewer.md");
        let nested = agent(&pkg, "agents/review/security.md");
        assert_eq!(
            claude_exact_coverage(&pkg, &[&flat, &nested]),
            BTreeSet::from([flat.identity()])
        );
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn servers_are_read_from_mcp_json_and_from_a_declared_file() {
        let (_root, pkg) = make_package_with_plugin(
            "mcp-files",
            r#"{"name":"test-pkg","mcpServers":"./mcp/servers.json"}"#,
        );
        fs::write(
            pkg.root.join(".mcp.json"),
            r#"{"mcpServers":{"rtc":{"command":"x"}}}"#,
        )
        .unwrap();
        fs::create_dir_all(pkg.root.join("mcp")).unwrap();
        fs::write(
            pkg.root.join("mcp/servers.json"),
            r#"{"mcpServers":{"gitlab":{"command":"y"}}}"#,
        )
        .unwrap();
        let rtc = mcp_resource(&pkg, "rtc");
        let gitlab = mcp_resource(&pkg, "gitlab");
        let other = mcp_resource(&pkg, "other");
        assert_eq!(
            claude_exact_coverage(&pkg, &[&rtc, &gitlab, &other]),
            BTreeSet::from([rtc.identity(), gitlab.identity()])
        );
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn an_envelope_with_hooks_of_its_own_shadows_the_canonical_ones() {
        let hook = |pkg: &uze_core::store::StoredPackage| {
            Resource::from_package_named(
                pkg.id.clone(),
                pkg.root.clone(),
                Capability {
                    kind: CapabilityKind::Hook,
                    path: pkg.root.join("hooks.json"),
                    payload: Vec::new(),
                },
                "guard".to_owned(),
            )
        };
        let (_root, pkg) = make_package_with_plugin("no-hooks", r#"{"name":"test-pkg"}"#);
        assert!(claude_exact_coverage(&pkg, &[&hook(&pkg)]).is_empty());
        let _ = fs::remove_dir_all(_root);

        let (_root, pkg) = make_package_with_plugin("own-hooks", r#"{"name":"test-pkg"}"#);
        fs::create_dir_all(pkg.root.join("hooks")).unwrap();
        fs::write(pkg.root.join("hooks/hooks.json"), r#"{"hooks":{}}"#).unwrap();
        let guard = hook(&pkg);
        assert_eq!(
            claude_exact_coverage(&pkg, &[&guard]),
            BTreeSet::from([guard.identity()])
        );
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn duplicate_declarations_are_deduplicated() {
        let (_root, pkg) = make_package_with_plugin(
            "dup",
            r#"{"name":"test-pkg","skills":["./skills/a","./skills/a","./skills/a"]}"#,
        );
        let r_a = skill_resource(&pkg, "a");
        let resources = vec![&r_a];
        let covered = claude_exact_coverage(&pkg, &resources);
        assert_eq!(covered.len(), 1);
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn path_normalization_and_escape_attempts_are_ignored() {
        let (_root, pkg) = make_package_with_plugin(
            "escape",
            r#"{"name":"test-pkg","skills":["./skills/a","../escape","/absolute","./skills/b/../c"]}"#,
        );
        let r_a = skill_resource(&pkg, "a");
        let resources = vec![&r_a];
        let covered = claude_exact_coverage(&pkg, &resources);
        // Only ./skills/a is valid; others contain .. or absolute or are normalized with ..
        assert_eq!(covered, BTreeSet::from([r_a.identity()]));
        let _ = fs::remove_dir_all(_root);
    }

    /// Regression test for a real bug (see `crate::shared::path`'s own doc
    /// comment): the previous per-entry normalization stripped a leading
    /// `/` before checking `is_absolute()`, so `/skills/extra` silently
    /// became the relative declaration `skills/extra` and was ACCEPTED —
    /// wrongly covering a real skill that lives at exactly that path.
    #[test]
    fn leading_slash_declaration_is_rejected_even_when_it_would_collide_with_a_real_skill() {
        let (_root, pkg) = make_package_with_plugin(
            "leading-slash-collision",
            r#"{"name":"test-pkg","skills":["/skills/extra"]}"#,
        );
        let nested = skill_at(
            &pkg,
            pkg.root.join("skills/extra/commit/SKILL.md"),
            "---\nname: commit\n---\n",
        );
        let covered = claude_exact_coverage(&pkg, &[&nested]);
        assert!(
            covered.is_empty(),
            "`/skills/extra` is an absolute declaration and must never be silently \
             relativized into covering the real `skills/extra` directory: got {covered:?}"
        );
        let _ = fs::remove_dir_all(_root);
    }

    /// Same regression, guarding against whitespace padding defeating the
    /// absolute check the same way a bare leading `/` would.
    #[test]
    fn whitespace_padded_absolute_declaration_is_also_rejected() {
        let (_root, pkg) = make_package_with_plugin(
            "whitespace-padded-absolute",
            r#"{"name":"test-pkg","skills":["  /skills/extra  "]}"#,
        );
        let nested = skill_at(
            &pkg,
            pkg.root.join("skills/extra/commit/SKILL.md"),
            "---\nname: commit\n---\n",
        );
        let covered = claude_exact_coverage(&pkg, &[&nested]);
        assert!(covered.is_empty(), "got {covered:?}");
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn mcp_coverage_exact_by_name() {
        let (_root, pkg) = make_package_with_plugin(
            "mcp",
            r#"{"name":"test-pkg","mcpServers":{"mcp-a":{"command":"a"},"mcp-b":{"command":"b"}}}"#,
        );
        let r_a = mcp_resource(&pkg, "mcp-a");
        let r_b = mcp_resource(&pkg, "mcp-b");
        let r_c = mcp_resource(&pkg, "mcp-c");
        let resources = vec![&r_a, &r_b, &r_c];
        let covered = claude_exact_coverage(&pkg, &resources);
        assert_eq!(covered, BTreeSet::from([r_a.identity(), r_b.identity()]));
        let _ = fs::remove_dir_all(_root);
    }

    #[test]
    fn marketplace_republish_is_deterministic() {
        let (_root, pkg1) = make_package_with_plugin(
            "pub1",
            r#"{"name":"test-pkg","version":"1.2.3","description":"desc"}"#,
        );
        // Need distinct package ids for two packages
        let pkg1_id = pkg1.id.clone();
        let pkg1_root = pkg1.root.clone();
        // Second package
        let root2 = temp_root("pub2");
        let pkg2_root = root2.join("pkg2");
        fs::create_dir_all(pkg2_root.join(".claude-plugin")).unwrap();
        fs::write(
            pkg2_root.join(".claude-plugin/plugin.json"),
            r#"{"name":"pkg-two","version":"0.1.0"}"#,
        )
        .unwrap();
        fs::write(pkg2_root.join("plugin.json"), r#"{"name":"pkg-two"}"#).unwrap();
        let pkg2 = uze_core::store::StoredPackage {
            id: uze_core::store::PackageId::from_plugin_name(
                "pkg-two",
                &pkg2_root.join("plugin.json"),
            )
            .unwrap(),
            active_name: "pkg-two".to_owned(),
            root: pkg2_root.clone(),
            manifest: pkg2_root.join("plugin.json"),
            provenance: uze_core::acquisition::Provenance {
                requested: uze_core::acquisition::PackageSource::Local {
                    path: PathBuf::from("/tmp/fake2"),
                },
                resolved: uze_core::acquisition::ResolvedSource::Local {
                    path: PathBuf::from("/tmp/fake2"),
                },
                declared_ref: None,
            },
            asked_by_person: false,
        };
        let doc1 = claude_catalogue_document(&[pkg1.clone(), pkg2.clone()]);
        let doc1_again = claude_catalogue_document(&[pkg1, pkg2]);
        assert_eq!(doc1, doc1_again);
        assert_eq!(doc1["name"], "uze-store");
        assert_eq!(
            doc1["owner"]["url"], "https://github.com/uze-sh/uze",
            "the owner Claude's marketplace UI shows is this project, not another"
        );
        assert_eq!(doc1["plugins"].as_array().unwrap().len(), 2);
        let _ = fs::remove_dir_all(_root);
        let _ = fs::remove_dir_all(root2);
        let _ = pkg1_id;
        let _ = pkg1_root;
    }

    #[test]
    fn fallback_without_envelope_returns_none() {
        let root = temp_root("fallback");
        let pkg_root = root.join("pkg");
        fs::create_dir_all(&pkg_root).unwrap();
        fs::write(pkg_root.join("plugin.json"), r#"{"name":"no-claude"}"#).unwrap();
        let pkg = uze_core::store::StoredPackage {
            id: uze_core::store::PackageId::from_plugin_name(
                "no-claude",
                &pkg_root.join("plugin.json"),
            )
            .unwrap(),
            active_name: "no-claude".to_owned(),
            root: pkg_root.clone(),
            manifest: pkg_root.join("plugin.json"),
            provenance: uze_core::acquisition::Provenance {
                requested: uze_core::acquisition::PackageSource::Local {
                    path: PathBuf::from("/tmp/fake"),
                },
                resolved: uze_core::acquisition::ResolvedSource::Local {
                    path: PathBuf::from("/tmp/fake"),
                },
                declared_ref: None,
            },
            asked_by_person: false,
        };
        let integration =
            ClaudeIntegration::new(root.join("claude"), UzeHome::at(root.join("uze")));
        let resources: Vec<&Resource> = vec![];
        assert!(
            integration
                .package_exposure_plan(&pkg, &resources)
                .is_none()
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn package_receipt_is_integration_owned_and_uncovered_fallback_remains() {
        let (_root, pkg) =
            make_package_with_plugin("receipt", r#"{"name":"test-pkg","skills":["./skills/a"]}"#);
        let r_a = skill_resource(&pkg, "a");
        // A server the envelope does not load stays with capability-level
        // delivery.
        let r_b = mcp_resource(&pkg, "undeclared");
        let resources = vec![&r_a, &r_b];
        let integration =
            ClaudeIntegration::new(_root.join("claude"), UzeHome::at(_root.join("uze")));
        let plan = integration
            .package_exposure_plan(&pkg, &resources)
            .expect("should have plan");
        assert_eq!(plan.provided_resource_identities.len(), 1);
        assert!(plan.provided_resource_identities.contains(&r_a.identity()));
        assert!(!plan.provided_resource_identities.contains(&r_b.identity()));
        // r_b should still be attachable via capability fallback
        uze_core::state::record(
            &UzeHome::at(_root.join("uze")),
            integration.id(),
            uze_core::state::IntegrationRecord::default(),
        )
        .unwrap();
        let plan_b = integration.exposure_plan(&r_b);
        assert!(!matches!(
            plan_b.mechanism,
            uze_core::exposure::ExposureMechanism::Unsupported { .. }
        ));
        let _ = fs::remove_dir_all(_root);
    }
}

#[cfg(test)]
mod explicit_marketplace_tests {
    use std::{
        collections::BTreeMap,
        fs,
        path::{Path, PathBuf},
    };

    use uze_core::{
        home::UzeHome,
        integration::{AttachmentReceipt, IntegrationPort, ManagedArtifact},
        store::{PackageId, StoredPackage},
    };

    use super::ClaudeMarketplace;
    use crate::shared::marketplace::{self, MarketplaceDialect};

    fn explicit_package(root: &std::path::Path) -> StoredPackage {
        let pkg_root = root.join("store/plugins/local/kit");
        fs::create_dir_all(pkg_root.join(".claude-plugin")).unwrap();
        fs::create_dir_all(pkg_root.join("skills/a/scripts")).unwrap();
        fs::write(
            pkg_root.join(".claude-plugin/plugin.json"),
            r#"{"name":"kit"}"#,
        )
        .unwrap();
        fs::write(pkg_root.join("plugin.json"), r#"{"name":"kit"}"#).unwrap();
        fs::write(pkg_root.join("skills/a/SKILL.md"), "---\nname: a\n---\n").unwrap();
        fs::write(pkg_root.join("skills/a/scripts/run.sh"), "#!/bin/sh\n").unwrap();
        let id = PackageId::from_plugin_name("kit", &pkg_root.join("plugin.json")).unwrap();
        StoredPackage {
            active_name: id.plugin_name().to_owned(),
            id,
            root: pkg_root.clone(),
            manifest: pkg_root.join("plugin.json"),
            provenance: uze_core::acquisition::Provenance {
                requested: uze_core::acquisition::PackageSource::Local {
                    path: PathBuf::from("/tmp/fake"),
                },
                resolved: uze_core::acquisition::ResolvedSource::Local {
                    path: PathBuf::from("/tmp/fake"),
                },
                declared_ref: None,
            },
            asked_by_person: false,
        }
    }

    fn explicit_receipt(package: &StoredPackage, marketplace_root: PathBuf) -> AttachmentReceipt {
        let detail: BTreeMap<String, serde_json::Value> = [(
            "marketplace_root".to_owned(),
            serde_json::json!(marketplace_root),
        )]
        .into_iter()
        .collect();
        AttachmentReceipt {
            package_id: package.id.as_str().to_owned(),
            resource_identity: None,
            integration: "claude-code".to_owned(),
            artifact: ManagedArtifact::IntegrationOwned {
                kind: ClaudeMarketplace::EXPLICIT_KIND.to_owned(),
                selector: "kit@uze-local".to_owned(),
                detail,
            },
        }
    }

    #[test]
    fn an_explicit_envelope_is_built_into_the_vendor_store() {
        let root = uze_testkit::temp::scratch("explicit-mirror");
        let home = UzeHome::at(root.join("uze"));
        let package = explicit_package(&root);
        marketplace::publish_for_test::<ClaudeMarketplace>(&home, "claude", &package);
        marketplace::republish::<ClaudeMarketplace>(
            Path::new("claude-absent"),
            &root,
            &home,
            "claude",
            std::slice::from_ref(&package),
        )
        .unwrap();

        let build = home.build_dir("claude", package.id.as_str());
        assert!(build.starts_with(home.vendor_store_dir("claude")));
        assert!(build.join(".claude-plugin/plugin.json").is_file());
        assert!(build.join("skills/a/scripts/run.sh").is_file());
        assert!(!build.join("skills").is_symlink());
        let catalogue = marketplace::marketplace_root::<ClaudeMarketplace>(&home)
            .join(ClaudeMarketplace::CATALOGUE_PATH);
        let document: serde_json::Value =
            serde_json::from_slice(&fs::read(catalogue).unwrap()).unwrap();
        assert_eq!(document["name"], "uze-store");
        assert_eq!(
            document["plugins"][0]["source"],
            format!("./{}", package.id.as_str())
        );
    }

    /// A receipt is matched by the marketplace it names, never its root:
    /// one whose root moved is repointed, one installed through the
    /// retired `uze-local` is retired and installed again.
    #[test]
    fn only_a_receipt_through_the_retired_marketplace_no_longer_serves() {
        let root = uze_testkit::temp::scratch("explicit-serves");
        let package = explicit_package(&root);
        let retired = explicit_receipt(&package, root.join("runtime/explicit"));
        let mut moved = explicit_receipt(&package, root.join("runtime/generated"));
        if let ManagedArtifact::IntegrationOwned { selector, .. } = &mut moved.artifact {
            *selector = "kit@uze-store".to_owned();
        }
        assert!(!marketplace::receipt_serves::<ClaudeMarketplace>(&retired));
        assert!(marketplace::receipt_serves::<ClaudeMarketplace>(&moved));
        let claude = crate::claude::ClaudeIntegration::new(
            root.join("claude"),
            UzeHome::at(root.join("uze")),
        );
        assert!(!claude.package_receipt_serves(&retired));
        assert!(claude.package_receipt_serves(&moved));
    }

    /// A package with its own envelope and one without are two plugins of
    /// the one marketplace, each build recording which it is.
    #[test]
    fn both_origins_are_builds_of_one_marketplace() {
        let root = uze_testkit::temp::scratch("both-origins");
        let home = UzeHome::at(root.join("uze"));
        let explicit = explicit_package(&root);
        let generated_root = root.join("store/plugins/local/flow");
        fs::create_dir_all(generated_root.join("skills/commit")).unwrap();
        fs::write(
            generated_root.join("skills/commit/SKILL.md"),
            "---\nname: commit\ndescription: Commit.\n---\n",
        )
        .unwrap();
        fs::write(generated_root.join("plugin.json"), r#"{"name":"flow"}"#).unwrap();
        let generated = crate::shared::test_support::stored_at(&generated_root, "flow");

        let origins: Vec<_> = [&explicit, &generated]
            .into_iter()
            .map(|package| {
                let receipt =
                    marketplace::publish_for_test::<ClaudeMarketplace>(&home, "claude", package);
                crate::shared::build::RecordedBuild::of(&receipt)
                    .unwrap()
                    .origin
            })
            .collect();
        assert_eq!(
            origins,
            [
                Some(marketplace::Origin::Explicit),
                Some(marketplace::Origin::Generated)
            ]
        );
        marketplace::republish::<ClaudeMarketplace>(
            Path::new("claude-absent"),
            &root,
            &home,
            "claude",
            &[explicit.clone(), generated.clone()],
        )
        .unwrap();
        let catalogue: serde_json::Value = serde_json::from_slice(
            &fs::read(
                marketplace::marketplace_root::<ClaudeMarketplace>(&home)
                    .join(ClaudeMarketplace::CATALOGUE_PATH),
            )
            .unwrap(),
        )
        .unwrap();
        let names: Vec<&str> = catalogue["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|entry| entry["name"].as_str())
            .collect();
        assert_eq!(names, ["flow", "kit"]);
    }
}

#[cfg(test)]
mod catalogue_tests {
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    use uze_core::{home::UzeHome, integration::PublicationStatus, store::StoredPackage};

    use super::ClaudeMarketplace;
    use crate::shared::marketplace::{self, MarketplaceDialect};

    /// A package of one Skill and no envelope of its own, named `name`.
    fn package(root: &Path, name: &str) -> StoredPackage {
        let package_root = root.join("store/plugins/local").join(name);
        fs::create_dir_all(package_root.join("skills/commit")).unwrap();
        fs::write(
            package_root.join("skills/commit/SKILL.md"),
            "---\nname: commit\ndescription: Commit.\n---\n",
        )
        .unwrap();
        fs::write(
            package_root.join("plugin.json"),
            format!(r#"{{"name":"{name}"}}"#),
        )
        .unwrap();
        crate::shared::test_support::stored_at(&package_root, name)
    }

    fn catalogue_path(home: &UzeHome) -> PathBuf {
        marketplace::marketplace_root::<ClaudeMarketplace>(home)
            .join(ClaudeMarketplace::CATALOGUE_PATH)
    }

    fn listed(home: &UzeHome) -> Vec<String> {
        let catalogue: serde_json::Value =
            serde_json::from_slice(&fs::read(catalogue_path(home)).unwrap()).unwrap();
        catalogue["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|entry| entry["name"].as_str().map(str::to_owned))
            .collect()
    }

    fn republish(root: &Path, home: &UzeHome, packages: &[StoredPackage]) {
        marketplace::republish::<ClaudeMarketplace>(
            Path::new("claude-absent"),
            root,
            home,
            "claude",
            packages,
        )
        .unwrap();
    }

    fn publication(home: &UzeHome, packages: &[StoredPackage]) -> PublicationStatus {
        marketplace::publication::<ClaudeMarketplace>(home, "claude", packages)
    }

    fn unpublished(status: PublicationStatus) -> String {
        match status {
            PublicationStatus::Unpublished(reason) => reason,
            other => panic!("expected Unpublished, got {other:?}"),
        }
    }

    /// The catalogue lists the builds of the packages it is handed and no
    /// other, down to none: a package being removed leaves it.
    #[test]
    fn the_catalogue_lists_exactly_the_packages_it_is_handed() {
        let scratch = uze_testkit::temp::TempDir::new("catalogue-set");
        let root = scratch.path();
        let home = UzeHome::at(root.join("uze"));
        let (kept, leaving) = (package(root, "kept"), package(root, "leaving"));
        for package in [&kept, &leaving] {
            marketplace::publish_for_test::<ClaudeMarketplace>(&home, "claude", package);
        }
        republish(root, &home, &[kept.clone(), leaving.clone()]);
        assert_eq!(listed(&home), ["kept", "leaving"]);

        republish(root, &home, std::slice::from_ref(&kept));
        assert_eq!(listed(&home), ["kept"]);
        assert_eq!(
            publication(&home, std::slice::from_ref(&kept)),
            PublicationStatus::Published
        );

        republish(root, &home, &[]);
        assert!(listed(&home).is_empty(), "the last package stayed listed");
    }

    /// Published means the catalogue lists exactly the installed set and
    /// every build it lists is there; anything else names what is off.
    #[test]
    fn publication_holds_the_catalogue_to_the_installed_set() {
        let scratch = uze_testkit::temp::TempDir::new("catalogue-publication");
        let root = scratch.path();
        let home = UzeHome::at(root.join("uze"));
        assert_eq!(publication(&home, &[]), PublicationStatus::Published);
        fs::create_dir_all(catalogue_path(&home)).unwrap();
        assert!(matches!(
            publication(&home, &[]),
            PublicationStatus::Unpublished(_)
        ));
        fs::remove_dir(catalogue_path(&home)).unwrap();

        // Its own envelope, of metadata only: the catalogue entry reads the
        // same with the build's manifest gone, so only the build is off.
        let kit = package(root, "kit");
        fs::create_dir_all(kit.root.join(".claude-plugin")).unwrap();
        fs::write(
            kit.root.join(".claude-plugin/plugin.json"),
            r#"{"name":"kit"}"#,
        )
        .unwrap();
        let receipt = marketplace::publish_for_test::<ClaudeMarketplace>(&home, "claude", &kit);
        let installed = std::slice::from_ref(&kit);
        assert!(
            unpublished(publication(&home, installed)).contains("has been written"),
            "a build with no catalogue yet"
        );
        republish(root, &home, installed);
        assert_eq!(publication(&home, installed), PublicationStatus::Published);

        let written = fs::read(catalogue_path(&home)).unwrap();
        let mut catalogue: serde_json::Value = serde_json::from_slice(&written).unwrap();
        catalogue["plugins"].as_array_mut().unwrap().clear();
        fs::write(catalogue_path(&home), catalogue.to_string()).unwrap();
        assert!(unpublished(publication(&home, installed)).contains("does not match"));
        fs::write(catalogue_path(&home), &written).unwrap();

        let build = crate::shared::build::RecordedBuild::of(&receipt)
            .unwrap()
            .root;
        fs::remove_file(
            build
                .join(ClaudeMarketplace::ENVELOPE_DIR)
                .join("plugin.json"),
        )
        .unwrap();
        let reason = unpublished(publication(&home, installed));
        assert!(reason.contains("whose build is gone"), "{reason}");
    }

    /// A vendor that records every command it is asked to run.
    // It is a POSIX shell script.
    #[cfg(unix)]
    fn recording_vendor(root: &Path) -> (PathBuf, PathBuf) {
        let log = root.join("asked.log");
        let program = root.join("claude");
        uze_testkit::process::install_executable(
            &program,
            format!("#!/bin/sh\necho \"$*\" >> '{}'\n", log.display()).as_bytes(),
        );
        (program, log)
    }

    // Read only by the test below, whose vendor is a POSIX shell script.
    #[cfg(unix)]
    fn plugin_receipt(selector: &str) -> uze_core::integration::AttachmentReceipt {
        uze_core::integration::AttachmentReceipt {
            package_id: "kit@local".to_owned(),
            resource_identity: None,
            integration: "claude".to_owned(),
            artifact: uze_core::integration::ManagedArtifact::IntegrationOwned {
                kind: ClaudeMarketplace::EXPLICIT_KIND.to_owned(),
                selector: selector.to_owned(),
                detail: Default::default(),
            },
        }
    }

    /// Removing a plugin never unregisters the marketplace it came from,
    /// except the retired one, once nothing else was installed through it.
    // The recording vendor is a POSIX shell script.
    #[cfg(unix)]
    #[test]
    fn only_the_last_plugin_through_the_retired_marketplace_unregisters_it() {
        let scratch = uze_testkit::temp::TempDir::new("detach-retired");
        let root = scratch.path();
        let home = UzeHome::at(root.join("uze"));
        let (program, log) = recording_vendor(root);
        let asked = || fs::read_to_string(&log).unwrap_or_default();

        let current = plugin_receipt("kit@uze-store");
        marketplace::detach_package::<ClaudeMarketplace>(
            &program,
            root,
            &home,
            &current,
            "kit@uze-store",
        )
        .unwrap();
        assert_eq!(asked(), "plugin uninstall kit@uze-store\n");

        fs::remove_file(&log).unwrap();
        let retired = plugin_receipt("kit@uze-local");
        marketplace::detach_package::<ClaudeMarketplace>(
            &program,
            root,
            &home,
            &retired,
            "kit@uze-local",
        )
        .unwrap();
        assert_eq!(
            asked(),
            "plugin uninstall kit@uze-local\nplugin marketplace remove uze-local\n"
        );
    }
}

#[cfg(test)]
mod recorded_state_tests {
    use std::{fs, path::Path};

    use super::{ClaudeMarketplace, recorded_marketplaces, recorded_user_install};
    use crate::shared::marketplace::MarketplaceDialect;

    fn home_with(label: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let home = uze_testkit::temp::scratch(label);
        let plugins = home.join(".claude/plugins");
        fs::create_dir_all(&plugins).unwrap();
        for (name, body) in files {
            fs::write(plugins.join(name), body).unwrap();
        }
        home
    }

    /// Answered from Claude's own records, without starting it: the program
    /// named here does not exist, so any answer came from the files.
    #[test]
    fn claudes_records_answer_without_its_cli() {
        let mut env = uze_testkit::env::scope();
        env.remove("CLAUDE_CONFIG_DIR");
        let home = home_with(
            "claude-recorded",
            &[
                (
                    "known_marketplaces.json",
                    r#"{"uze-store":{"source":{"source":"directory","path":"/uze/generated"},"installLocation":"/uze/generated"}}"#,
                ),
                (
                    "installed_plugins.json",
                    r#"{"version":2,"plugins":{"git@uze-store":[{"scope":"user"}],"other@uze-store":[{"scope":"project"}]}}"#,
                ),
            ],
        );
        let absent = Path::new("/nonexistent/claude");

        assert_eq!(
            ClaudeMarketplace::registered_root(absent, &home, "uze-store").as_deref(),
            Some(Path::new("/uze/generated"))
        );
        assert_eq!(
            ClaudeMarketplace::registered_root(absent, &home, "uze-local"),
            None
        );
        assert!(ClaudeMarketplace::plugin_installed(
            absent,
            &home,
            "git@uze-store"
        ));
        assert!(
            !ClaudeMarketplace::plugin_installed(absent, &home, "other@uze-store"),
            "an install at project scope is not the user-scope one UZE makes"
        );
        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn an_installed_enabled_plugin_inspects_as_matched_from_the_records() {
        let mut env = uze_testkit::env::scope();
        env.remove("CLAUDE_CONFIG_DIR");
        let home = home_with(
            "claude-recorded-inspect",
            &[
                (
                    "known_marketplaces.json",
                    r#"{"uze-store":{"source":{"source":"directory","path":"/uze/generated"},"installLocation":"/uze/generated"}}"#,
                ),
                (
                    "installed_plugins.json",
                    r#"{"version":2,"plugins":{"git@uze-store":[{"scope":"user"}]}}"#,
                ),
            ],
        );
        let settings = home.join(".claude/settings.json");
        let absent = Path::new("/nonexistent/claude");
        let inspect = |selector: &str| {
            super::inspect_claude_plugin(absent, &home, selector, Path::new("/uze/generated")).state
        };

        fs::write(&settings, r#"{"enabledPlugins":{"git@uze-store":true}}"#).unwrap();
        assert_eq!(
            inspect("git@uze-store"),
            uze_core::integration::AttachmentState::Matched
        );
        assert_eq!(
            inspect("other@uze-store"),
            uze_core::integration::AttachmentState::Missing
        );

        let _ = fs::remove_dir_all(home);
    }

    /// Switching UZE's plugin off in Claude Code is the person's choice, not
    /// a change to what UZE wrote: it inspects as matched, so neither an
    /// update nor a removal is refused over it, and it is known to be off so
    /// an update can leave it off. A marketplace that points elsewhere is
    /// still drift.
    #[test]
    fn a_plugin_switched_off_in_claude_is_matched_and_a_moved_marketplace_is_drift() {
        let mut env = uze_testkit::env::scope();
        env.remove("CLAUDE_CONFIG_DIR");
        let home = home_with(
            "claude-recorded-switched-off",
            &[
                (
                    "known_marketplaces.json",
                    r#"{"uze-store":{"source":{"source":"directory","path":"/uze/generated"},"installLocation":"/uze/generated"}}"#,
                ),
                (
                    "installed_plugins.json",
                    r#"{"version":2,"plugins":{"git@uze-store":[{"scope":"user"}]}}"#,
                ),
            ],
        );
        let settings = home.join(".claude/settings.json");
        let absent = Path::new("/nonexistent/claude");
        let inspect = |root: &str| {
            super::inspect_claude_plugin(absent, &home, "git@uze-store", Path::new(root))
        };

        fs::write(&settings, r#"{"enabledPlugins":{"git@uze-store":false}}"#).unwrap();
        let off = inspect("/uze/generated");
        assert_eq!(off.state, uze_core::integration::AttachmentState::Matched);
        assert!(off.reason.contains("switched off"), "{}", off.reason);
        assert!(super::plugin_switched_off(absent, &home, "git@uze-store"));
        assert_eq!(
            inspect("/uze/elsewhere").state,
            uze_core::integration::AttachmentState::Drifted
        );

        fs::write(&settings, r#"{"enabledPlugins":{"git@uze-store":true}}"#).unwrap();
        assert!(!super::plugin_switched_off(absent, &home, "git@uze-store"));
        let _ = fs::remove_dir_all(home);
    }

    /// Where Claude's settings say nothing explicit, its CLI answers — and
    /// a plugin it lists as disabled is the same choice of the person's as
    /// one the settings list as off.
    // The stand-in for Claude's CLI is a POSIX shell script, which only Unix runs as a program.
    #[cfg(unix)]
    #[test]
    fn a_plugin_claudes_cli_lists_as_disabled_is_matched_and_known_to_be_off() {
        let mut env = uze_testkit::env::scope();
        env.remove("CLAUDE_CONFIG_DIR");
        let home = home_with("claude-cli-switched-off", &[]);
        let claude = home.join("claude");
        uze_testkit::process::install_executable(
            &claude,
            b"#!/bin/sh\ncase \"$2\" in\n  marketplace) echo '[{\"name\":\"uze-store\",\"path\":\"/uze/generated\"}]' ;;\n  list) echo '[{\"id\":\"git@uze-store\",\"enabled\":false}]' ;;\nesac\n",
        );

        let inspection = super::inspect_claude_plugin(
            &claude,
            &home,
            "git@uze-store",
            Path::new("/uze/generated"),
        );

        assert_eq!(
            inspection.state,
            uze_core::integration::AttachmentState::Matched,
            "{}",
            inspection.reason
        );
        assert!(super::plugin_switched_off(&claude, &home, "git@uze-store"));
        let _ = fs::remove_dir_all(home);
    }

    /// A plugin Claude's CLI lists as enabled is matched without a word
    /// about being switched off.
    // The stand-in for Claude's CLI is a POSIX shell script, which only Unix runs as a program.
    #[cfg(unix)]
    #[test]
    fn a_plugin_claudes_cli_lists_as_enabled_is_not_called_switched_off() {
        let mut env = uze_testkit::env::scope();
        env.remove("CLAUDE_CONFIG_DIR");
        let home = home_with("claude-cli-enabled", &[]);
        let claude = home.join("claude");
        uze_testkit::process::install_executable(
            &claude,
            b"#!/bin/sh\ncase \"$2\" in\n  marketplace) echo '[{\"name\":\"uze-store\",\"path\":\"/uze/generated\"}]' ;;\n  list) echo '[{\"id\":\"git@uze-store\",\"enabled\":true}]' ;;\nesac\n",
        );

        let inspection = super::inspect_claude_plugin(
            &claude,
            &home,
            "git@uze-store",
            Path::new("/uze/generated"),
        );

        assert_eq!(
            inspection.state,
            uze_core::integration::AttachmentState::Matched
        );
        assert!(
            !inspection.reason.contains("switched off"),
            "{}",
            inspection.reason
        );
        assert!(!super::plugin_switched_off(&claude, &home, "git@uze-store"));
        let _ = fs::remove_dir_all(home);
    }

    /// Switching a plugin off is Claude's own `plugin disable`.
    // The stand-in for Claude's CLI is a POSIX shell script, which only Unix runs as a program.
    #[cfg(unix)]
    #[test]
    fn switching_a_plugin_off_asks_claude_to_disable_it() {
        let home = home_with("claude-cli-disable", &[]);
        let claude = home.join("claude");
        let log = home.join("argv.log");
        uze_testkit::process::install_executable(
            &claude,
            format!("#!/bin/sh\necho \"$@\" >> '{}'\n", log.display()).as_bytes(),
        );

        super::switch_off_plugin(&claude, &home, "git@uze-store").unwrap();

        assert_eq!(
            fs::read_to_string(&log).unwrap().trim(),
            "plugin disable git@uze-store"
        );
        let _ = fs::remove_dir_all(home);
    }

    /// A record in a shape this does not know answers nothing, so the CLI
    /// is asked as before.
    #[test]
    fn an_unknown_shape_is_not_trusted() {
        let mut env = uze_testkit::env::scope();
        env.remove("CLAUDE_CONFIG_DIR");
        let home = home_with(
            "claude-recorded-unknown",
            &[
                ("known_marketplaces.json", r#"{"uze-store":{"where":"/x"}}"#),
                ("installed_plugins.json", r#"{"version":3,"plugins":{}}"#),
            ],
        );
        assert!(recorded_marketplaces(&home).is_none());
        assert!(recorded_user_install(&home, "git@uze-store").is_none());
        let _ = fs::remove_dir_all(home);
    }
}

#[cfg(test)]
mod unreadable_tests {
    use std::fs;
    use std::path::PathBuf;

    use uze_core::capability::{Capability, CapabilityKind, Resource};

    use super::plugin_unreadable;

    struct Fixture {
        root: PathBuf,
        home: PathBuf,
        source: PathBuf,
        cache: PathBuf,
        skill: Resource,
        agent: Resource,
    }

    /// Claude records `kit@uze-store` installed at user scope with its
    /// cached copy at `cache`; the plugin UZE delivered serves the skill
    /// `review` and the agent `reviewer`.
    fn fixture(label: &str) -> Fixture {
        let root = uze_testkit::temp::scratch(label);
        let home = root.join("home");
        let cache = root.join("cache/kit");
        let source = root.join("source/kit");
        fs::create_dir_all(home.join(".claude/plugins")).unwrap();
        fs::create_dir_all(&cache).unwrap();
        fs::create_dir_all(source.join(".claude-plugin")).unwrap();
        fs::write(
            source.join(".claude-plugin/plugin.json"),
            r#"{"name":"kit"}"#,
        )
        .unwrap();
        fs::write(
            home.join(".claude/plugins/installed_plugins.json"),
            serde_json::json!({
                "version": 2,
                "plugins": {"kit@uze-store": [{"scope": "user", "installPath": cache}]},
            })
            .to_string(),
        )
        .unwrap();
        let package = crate::shared::test_support::stored_at(&source, "kit");
        let resource = |kind, relative: &str| {
            Resource::from_package(
                package.id.clone(),
                package.root.clone(),
                Capability {
                    kind,
                    path: package.root.join(relative),
                    payload: Vec::new(),
                },
            )
        };
        let skill = resource(CapabilityKind::AgentSkill, "skills/review/SKILL.md");
        let agent = resource(CapabilityKind::Agent, "agents/reviewer.md");
        Fixture {
            root,
            home,
            source,
            cache,
            skill,
            agent,
        }
    }

    impl Fixture {
        fn cached(&self, relative: &str) {
            let path = self.cache.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "cached").unwrap();
        }

        fn unreadable(&self) -> Vec<String> {
            let mut flagged: Vec<String> = plugin_unreadable(
                &self.home,
                self.source.clone(),
                "kit@uze-store",
                &[&self.skill, &self.agent],
            )
            .into_iter()
            .map(|finding| finding.capability)
            .collect();
            flagged.sort();
            flagged
        }

        fn both(&self) -> Vec<String> {
            let mut both = vec![self.skill.identity(), self.agent.identity()];
            both.sort();
            both
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn a_cached_copy_holding_every_served_resource_is_readable() {
        let mut env = uze_testkit::env::scope();
        env.remove("CLAUDE_CONFIG_DIR");
        let fixture = fixture("claude-unreadable-whole");
        fixture.cached("skills/review/SKILL.md");
        fixture.cached("agents/reviewer.md");

        assert_eq!(fixture.unreadable(), Vec::<String>::new());
    }

    /// A skill is its `SKILL.md` in a directory of its name, and an agent
    /// its file under `agents/`: a neighbour's or a stray file of the same
    /// name is not them.
    #[test]
    fn a_cached_copy_missing_what_was_served_flags_it() {
        let mut env = uze_testkit::env::scope();
        env.remove("CLAUDE_CONFIG_DIR");
        let fixture = fixture("claude-unreadable-hollow");
        fixture.cached("skills/other/SKILL.md");
        fixture.cached("review/notes.txt");
        fixture.cached("agents/other.md");

        assert_eq!(fixture.unreadable(), fixture.both());
    }

    #[test]
    fn an_agent_file_outside_agents_is_not_the_agent() {
        let mut env = uze_testkit::env::scope();
        env.remove("CLAUDE_CONFIG_DIR");
        let fixture = fixture("claude-unreadable-stray-agent");
        fixture.cached("skills/review/SKILL.md");
        fixture.cached("reviewer.md");

        assert_eq!(fixture.unreadable(), vec![fixture.agent.identity()]);
    }

    /// Without Claude's record of an install there is no cached copy to
    /// judge, so nothing is said.
    #[test]
    fn no_record_of_the_install_says_nothing() {
        let mut env = uze_testkit::env::scope();
        env.remove("CLAUDE_CONFIG_DIR");
        let fixture = fixture("claude-unreadable-unrecorded");
        fs::remove_file(fixture.home.join(".claude/plugins/installed_plugins.json")).unwrap();

        assert_eq!(fixture.unreadable(), Vec::<String>::new());
    }

    #[test]
    fn a_plugin_gone_from_its_source_flags_everything_it_served() {
        let mut env = uze_testkit::env::scope();
        env.remove("CLAUDE_CONFIG_DIR");
        let fixture = fixture("claude-unreadable-gone");
        fixture.cached("skills/review/SKILL.md");
        fixture.cached("agents/reviewer.md");
        fs::remove_file(fixture.source.join(".claude-plugin/plugin.json")).unwrap();

        assert_eq!(fixture.unreadable(), fixture.both());
    }

    /// The cached copy is the plugin author's content, and links in it may
    /// lead back into itself: the walk still ends, and soon.
    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn links_looping_back_into_the_cached_copy_still_end_the_walk() {
        let mut env = uze_testkit::env::scope();
        env.remove("CLAUDE_CONFIG_DIR");
        let fixture = fixture("claude-unreadable-loop");
        fixture.cached("skills/review/SKILL.md");
        fixture.cached("agents/reviewer.md");
        std::os::unix::fs::symlink(".", fixture.cache.join("again")).unwrap();
        std::os::unix::fs::symlink(".", fixture.cache.join("and-again")).unwrap();

        let started = std::time::Instant::now();
        assert_eq!(fixture.unreadable(), Vec::<String>::new());
        assert!(
            started.elapsed() < std::time::Duration::from_secs(60),
            "the walk took {:?}",
            started.elapsed()
        );
    }
}
