//! Producing the bytes a package is acquired *from* — the authoring surface
//! beside `acquisition`, which is the same question asked after those bytes
//! exist.
//!
//! - **Scaffold** — a marketplace (`marketplace.json`, `plugins/`, a Git
//!   repository with its initial commit) and a plugin inside one
//!   (`plugin.json`, a skill, the optional capability files). Every
//!   template carries commented field documentation, and every layout this
//!   module writes must pass `check` — the invariant guarded by the tests
//!   beside the templates, so the documentation cannot drift from what the
//!   parsers accept.
//! - **Check** — the validation an install would apply, delivered offline
//!   and before any install, through the same parsers the delivery engine
//!   uses. Never a second grammar.

use crate::path::Canonical as _;
use std::fs;
use std::path::{Component, Path, PathBuf};

use noyalib::{ParserConfig, compat::serde_yaml, from_str_with_config};

use crate::capability::CapabilityKind;
use crate::package::acquisition::marketplace::{self, Kind};
use crate::package::store;
use crate::{PackageId, Result, UzeError};

mod agent_plugins;
pub use agent_plugins::{
    MCP_SCHEMA, PLUGIN_SCHEMA, STANDARD as AGENT_PLUGINS, StandardConformance, UZE_NAMESPACE,
};

/// The optional capability files a scaffold writes, one flag each.
#[derive(Clone, Debug, Default)]
pub struct ScaffoldCapabilities {
    pub hook: bool,
    pub mcp: bool,
    pub agent: bool,
    pub rules: bool,
    /// The id of a declared extension to scaffold under `extensions/`: a
    /// manifest, a view and the fixture it draws.
    pub extension: Option<String>,
}

/// The manifest every marketplace carries.
const MARKETPLACE_MANIFEST: &str = "marketplace.json";

/// Where a marketplace's plugins live, by the convention the official
/// marketplace itself follows.
const PLUGINS_DIRECTORY: &str = "plugins";

/// The `marketplace.json` key a marketplace records a plugins directory
/// other than the conventional one under — the only place a born-empty
/// manifest can carry that choice to the plugin created after it.
const PLUGINS_DIRECTORY_KEY: &str = "pluginsDirectory";

/// The token a plugin's own files are referenced through from `hooks.json`
/// and `mcp.json`; every delivery resolves it to the installed root.
const PLUGIN_ROOT_TOKEN: &str = "${PLUGIN_ROOT}";

/// The file name of the rule `--rules` scaffolds.
const EXAMPLE_RULE: &str = "conventions.md";

/// The attributes file a marketplace's components are described in, at its
/// root so it covers every plugin's `.uze` files.
const GIT_ATTRIBUTES: &str = ".gitattributes";

/// The initial commit message a scaffolded marketplace is born with.
const INITIAL_COMMIT_MESSAGE: &str = "chore: scaffold marketplace";

/// Scaffolds a **local** marketplace: the named project is itself the
/// marketplace, the way this repository is one — `marketplace.json` at the
/// project root, the plugins in `plugins_dir` beside it (default
/// `plugins/`, renameable).
///
/// No Git is touched: the project's own repository *is* the marketplace's
/// repository, so its identity travels with the project the way every other
/// project file does, and the commit is the project's own flow's to make.
/// A project that already carries a `marketplace.json` is refused with that
/// fact — adding the plugin directly is the answer, not a second manifest.
pub fn scaffold_local_marketplace(
    name: &str,
    description: Option<&str>,
    project_root: &Path,
    plugins_dir: &str,
) -> Result<(PathBuf, PathBuf)> {
    if !store::is_valid_package_name(name) {
        return Err(UzeError::InvalidMarketplaceName(name.to_owned()));
    }
    if !is_plain_directory_name(plugins_dir) {
        return Err(UzeError::MarketplaceScaffold(format!(
            "`{plugins_dir}` is not a plugins directory — one path segment of letters, digits, \
             `-` and `_`, not starting with `-`"
        )));
    }
    let manifest_path = project_root.join(MARKETPLACE_MANIFEST);
    if manifest_path.is_file() {
        let existing = fs::read_to_string(&manifest_path)
            .ok()
            .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
            .and_then(|value| {
                value
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        return Err(UzeError::MarketplaceScaffold(format!(
            "`{}` already carries a marketplace.json (named `{}`) — this project is already a \
             marketplace; add the plugin directly with \
             `uze agent plugin create <name> --market <its name>`",
            project_root.display(),
            existing
        )));
    }
    let plugins = project_root.join(plugins_dir);
    create_dir(&plugins)?;
    let mut manifest = serde_json::json!({
        "name": name,
        "description": description.unwrap_or("This project's own plugins."),
        "plugins": [],
    });
    if plugins_dir != PLUGINS_DIRECTORY {
        manifest[PLUGINS_DIRECTORY_KEY] = serde_json::json!(plugins_dir);
    }
    write_json(&manifest_path, &manifest)?;
    Ok((project_root.to_path_buf(), plugins))
}

/// Scaffolds a marketplace at `at`: `marketplace.json` (name, description,
/// an empty `plugins` list), an empty `plugins/` tree, a README, and a Git
/// repository with an initial commit — the identity contract a marketplace
/// is held to.
///
/// The commit is made with the machine's own Git identity. When none is
/// configured, the answer names what to set — the same detect → explain →
/// hand-the-command shape the requirements check uses. UZE never fabricates
/// an author line in the author's repository.
pub fn scaffold_marketplace(name: &str, description: Option<&str>, at: &Path) -> Result<PathBuf> {
    if !store::is_valid_package_name(name) {
        return Err(UzeError::InvalidMarketplaceName(name.to_owned()));
    }
    if !is_absent_or_empty_directory(at) {
        return Err(UzeError::MarketplaceScaffold(format!(
            "`{}` already holds something — `--at` must name an absent or empty directory",
            at.display()
        )));
    }
    require_git_identity(at)?;
    create_dir(&at.join(PLUGINS_DIRECTORY))?;
    let manifest = serde_json::json!({
        "name": name,
        "description": description.unwrap_or("A marketplace of agent plugins."),
        "plugins": [],
    });
    write_json(&at.join(MARKETPLACE_MANIFEST), &manifest)?;
    write_file(
        &at.join("README.md"),
        include_str!("authoring/marketplace-readme.md"),
    )?;
    write_initial_commit(at)?;
    Ok(at.to_path_buf())
}

fn is_absent_or_empty_directory(at: &Path) -> bool {
    match fs::read_dir(at) {
        Ok(mut entries) => entries.next().is_none(),
        Err(_) => !at.exists(),
    }
}

/// Asked before the first byte is written: a scaffold that stopped at the
/// commit would leave a directory the next attempt refuses as occupied.
fn require_git_identity(at: &Path) -> Result<()> {
    let asked_from = at
        .ancestors()
        .find(|directory| directory.is_dir())
        .unwrap_or(at);
    if let Some(setting) = missing_git_identity(asked_from) {
        return Err(UzeError::MarketplaceScaffold(format!(
            "Git has no identity configured — set one before scaffolding:\n  git config --global \
             user.name \"Your Name\"\n  git config --global user.email {setting}"
        )));
    }
    Ok(())
}

/// The initial commit, through `uze-git` like every other Git write.
fn write_initial_commit(at: &Path) -> Result<()> {
    let init = match uze_git::write(at, &["init", "-q", "-b", "main"]) {
        Ok(output) => output,
        Err(error) => {
            return Err(UzeError::MarketplaceScaffold(format!(
                "`git init` failed: {error}"
            )));
        }
    };
    if !init.is_success() {
        return Err(UzeError::MarketplaceScaffold(format!(
            "`git init` failed: {}",
            init.successful().err().unwrap_or_default()
        )));
    }
    let commits: [&[&str]; 2] = [
        &["add", "-A"],
        &["commit", "-q", "-m", INITIAL_COMMIT_MESSAGE],
    ];
    for arguments in commits {
        let output = match uze_git::write(at, arguments) {
            Ok(output) => output,
            Err(error) => {
                return Err(UzeError::MarketplaceScaffold(format!(
                    "`git {}` failed: {error}",
                    arguments[0]
                )));
            }
        };
        if !output.is_success() {
            return Err(UzeError::MarketplaceScaffold(format!(
                "`git {}` failed: {}",
                arguments[0],
                output.successful().err().unwrap_or_default()
            )));
        }
    }
    Ok(())
}

/// The `user.email` the machine's own Git would commit with — what a
/// commit itself reads, not what a process environment happens to carry.
fn missing_git_identity(at: &Path) -> Option<&'static str> {
    let configured = |key: &str| {
        uze_git::read(at, &["config", "--get", key])
            .ok()
            .and_then(|output| output.successful().ok())
            .map(|stdout| stdout.trim().to_owned())
            .is_some_and(|value| !value.is_empty())
    };
    if !configured("user.email") {
        Some("you@example.invalid")
    } else {
        None
    }
}

/// Scaffolds one plugin inside a marketplace's checkout — `plugin.json`, a
/// skill carrying the canonical `invoke:` policy block, the optional
/// capability files for each flag — and adds the `plugins[]` entry that
/// makes it installable. Refuses to overwrite an existing plugin.
///
/// The description lands in `plugin.json` only, and `category` on the
/// marketplace entry only: each field has the one file that owns it.
pub fn scaffold_plugin(
    market_root: &Path,
    name: &str,
    description: Option<&str>,
    category: Option<&str>,
    caps: &ScaffoldCapabilities,
) -> Result<PathBuf> {
    if !store::is_valid_package_name(name) {
        return Err(UzeError::InvalidPackageName {
            name: name.to_owned(),
            path: market_root.to_path_buf(),
        });
    }
    if let Some(id) = &caps.extension {
        refuse_an_extension_id(id)?;
    }
    let manifest_path = market_root.join(MARKETPLACE_MANIFEST);
    if !manifest_path.is_file() {
        return Err(UzeError::MarketplaceScaffold(format!(
            "`{}` does not name a marketplace — no {MARKETPLACE_MANIFEST} is there",
            market_root.display()
        )));
    }
    let mut manifest = read_json(&manifest_path)?;
    let shaped = manifest.as_object().is_some_and(|object| {
        object
            .get("plugins")
            .is_none_or(serde_json::Value::is_array)
    });
    if !shaped {
        return Err(UzeError::MarketplaceScaffold(format!(
            "`{}` is not a marketplace manifest — it is an object whose `plugins` is a list",
            manifest_path.display()
        )));
    }
    if manifest_names_plugin(&manifest, name) {
        return Err(UzeError::MarketplaceScaffold(format!(
            "the marketplace already names `{name}` — scaffolding never overwrites"
        )));
    }
    let plugins_directory = plugins_directory(&manifest);
    let plugin_root = market_root.join(&plugins_directory).join(name);
    if plugin_root.exists() {
        return Err(UzeError::MarketplaceScaffold(format!(
            "`{}` already exists — scaffolding never overwrites",
            plugin_root.display()
        )));
    }

    write_plugin_files(&plugin_root, name, description, caps)?;
    if caps.extension.is_some() {
        describe_components(market_root)?;
    }

    // The entry locates and files the plugin; what describes it is
    // `plugin.json`'s, written above, and nowhere else.
    let mut entry = serde_json::json!({
        "name": name,
        "source": format!("./{plugins_directory}/{name}"),
    });
    if let Some(category) = category {
        entry["category"] = serde_json::json!(category);
    }
    manifest
        .as_object_mut()
        .expect("a marketplace manifest is an object")
        .entry("plugins")
        .or_insert_with(|| serde_json::json!([]))
        .as_array_mut()
        .expect("`plugins` is a list")
        .push(entry);
    write_json(&manifest_path, &manifest)?;
    Ok(plugin_root)
}

fn write_plugin_files(
    plugin_root: &Path,
    name: &str,
    description: Option<&str>,
    caps: &ScaffoldCapabilities,
) -> Result<()> {
    let skill_directory = plugin_root.join("skills").join(name);
    create_dir(&skill_directory)?;
    write_json(
        &plugin_root.join("plugin.json"),
        &serde_json::json!({
            "$schema": PLUGIN_SCHEMA,
            "name": name,
            "description": description.unwrap_or("What this plugin offers."),
        }),
    )?;
    write_file(
        &skill_directory.join("SKILL.md"),
        include_str!("authoring/SKILL.md.template")
            .replace("{SKILL_NAME}", name)
            .replace(
                "{SKILL_DESCRIPTION}",
                &yaml_double_quoted(description.unwrap_or(
                    "What this skill does. The long text is what the model matches an \
                     invocation against.",
                )),
            ),
    )?;

    if caps.hook {
        write_file(
            &plugin_root.join("hooks.json"),
            include_str!("authoring/hooks.json"),
        )?;
        let scripts = plugin_root.join("scripts");
        create_dir(&scripts)?;
        // One handler per shell, each declared as that shell's spelling in
        // hooks.json, so the stub group is delivered on every platform.
        let guard = scripts.join("guard");
        write_file(&guard, include_str!("authoring/guard.sh"))?;
        write_file(
            &scripts.join("guard.ps1"),
            include_str!("authoring/guard.ps1"),
        )?;
        // A hook command the harness cannot run is the 127 that fails the
        // group silently; the stub ships runnable.
        uze_platform::executable::make_runnable(&guard).map_err(|source| UzeError::Write {
            path: guard.clone(),
            source,
        })?;
    }
    if caps.mcp {
        write_file(
            &plugin_root.join("mcp.json"),
            include_str!("authoring/mcp.json"),
        )?;
        // The stub the manifest's example key runs: the reference is real
        // from the moment the scaffold exists, and check stays honest.
        let scripts = plugin_root.join("scripts");
        create_dir(&scripts)?;
        write_file(
            &scripts.join("example_server.py"),
            include_str!("authoring/example_server.py"),
        )?;
    }
    if caps.agent {
        let agents = plugin_root.join("agents");
        create_dir(&agents)?;
        write_file(
            &agents.join(format!("{name}.md")),
            include_str!("authoring/agent.md.template")
                .replace("{PLUGIN_NAME}", name)
                .replace("{AGENT_NAME}", name)
                .replace(
                    "{AGENT_DESCRIPTION}",
                    &yaml_double_quoted(
                        "When to hand work to this agent. The model reads this to decide.",
                    ),
                ),
        )?;
    }
    if caps.rules {
        let rules = plugin_root.join(crate::rules::plugin::PACKAGE_RULES_DIR);
        create_dir(&rules)?;
        write_file(
            &rules.join(EXAMPLE_RULE),
            include_str!("authoring/rule.md.template"),
        )?;
    }
    if let Some(id) = &caps.extension {
        write_extension_files(plugin_root, id)?;
    }
    Ok(())
}

/// An extension id the scaffold can write: the manifest's own id rule, and
/// none a built-in extension answers to. Asked before any file is written.
fn refuse_an_extension_id(id: &str) -> Result<()> {
    if !uze_contract::is_valid_id(id) {
        return Err(UzeError::MarketplaceScaffold(format!(
            "`{id}` is not an extension id — lowercase letters, digits and single hyphens, \
             starting with a letter"
        )));
    }
    if uze_contract::RESERVED_IDS.contains(&id) {
        return Err(UzeError::MarketplaceScaffold(format!(
            "`{id}` is reserved by a built-in extension — choose another id"
        )));
    }
    Ok(())
}

/// `extensions/<id>/`: a manifest declaring a view over a fixture and a
/// section over a script, the view both draw, the fixture, the script, and
/// tests of the view.
fn write_extension_files(plugin_root: &Path, id: &str) -> Result<()> {
    let extension = plugin_root
        .join(crate::capability::extension::EXTENSIONS_DIR)
        .join(id);
    let fixtures = extension.join("fixtures");
    create_dir(&fixtures)?;
    write_file(
        &extension.join(crate::capability::extension::MANIFEST_FILE),
        include_str!("authoring/extension.kdl.template").replace("{EXTENSION_ID}", id),
    )?;
    write_file(
        &extension.join("board.uze"),
        include_str!("authoring/board.uze.template"),
    )?;
    write_file(
        &fixtures.join("board.json"),
        include_str!("authoring/board.json"),
    )?;
    let tests = extension.join(crate::capability::extension::TESTS_DIR);
    create_dir(&tests)?;
    write_file(
        &tests.join("board.test.kdl"),
        include_str!("authoring/board.test.kdl.template"),
    )
}

/// Appends the `*.uze` attributes to the marketplace's `.gitattributes`
/// unless a line already names `*.uze`: the file may be the operator's
/// project's, so what is there is never rewritten, only added to.
fn describe_components(market_root: &Path) -> Result<()> {
    let path = market_root.join(GIT_ATTRIBUTES);
    let existing = match fs::read_to_string(&path) {
        Ok(existing) => existing,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(UzeError::read(&path)(error)),
    };
    let described = existing
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .any(|pattern| pattern.ends_with("*.uze"));
    if described {
        return Ok(());
    }
    let separator = match existing.as_str() {
        "" => "",
        text if text.ends_with('\n') => "\n",
        _ => "\n\n",
    };
    let attributes = include_str!("authoring/gitattributes");
    write_file(&path, format!("{existing}{separator}{attributes}"))
}

/// A description as a YAML double-quoted scalar. JSON's string escaping is
/// a subset of YAML's double-quoted style, so `: `, `#` and quotes in the
/// author's text cannot end the value early or start a comment.
fn yaml_double_quoted(text: &str) -> String {
    serde_json::to_string(text).expect("a string serializes")
}

fn manifest_names_plugin(manifest: &serde_json::Value, name: &str) -> bool {
    manifest
        .get("plugins")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|plugins| {
            plugins
                .iter()
                .any(|entry| entry.get("name").and_then(serde_json::Value::as_str) == Some(name))
        })
}

/// Where the next plugin goes: what the marketplace recorded when it was
/// scaffolded, else the directory its existing entries already live in,
/// else the convention. A name that would not be a valid directory of the
/// marketplace's own is ignored rather than followed out of it.
fn plugins_directory(manifest: &serde_json::Value) -> String {
    let recorded = manifest
        .get(PLUGINS_DIRECTORY_KEY)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let inhabited = || {
        manifest
            .get("plugins")
            .and_then(serde_json::Value::as_array)?
            .iter()
            .filter_map(|entry| entry.get("source").and_then(serde_json::Value::as_str))
            .find_map(|source| {
                let parts: Vec<_> = Path::new(source)
                    .components()
                    .filter(|component| *component != Component::CurDir)
                    .collect();
                match parts.as_slice() {
                    [Component::Normal(directory), Component::Normal(_)] => {
                        directory.to_str().map(str::to_owned)
                    }
                    _ => None,
                }
            })
    };
    recorded
        .or_else(inhabited)
        .filter(|directory| is_plain_directory_name(directory))
        .unwrap_or_else(|| PLUGINS_DIRECTORY.to_owned())
}

/// A directory the marketplace keeps its plugins in: one path segment that
/// cannot be read as a flag. It is a path, never an id a harness sees, so
/// the name rule's case and length do not apply to it.
fn is_plain_directory_name(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('-')
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '-' || character == '_'
        })
}

fn read_json(path: &Path) -> Result<serde_json::Value> {
    let bytes = fs::read(path).map_err(UzeError::read(path))?;
    crate::authored::json(&bytes).map_err(|source| UzeError::Json {
        path: path.to_path_buf(),
        source,
    })
}

fn write_json(path: &Path, value: &serde_json::Value) -> Result<()> {
    let body = serde_json::to_string_pretty(value).expect("a JSON value serializes");
    write_file(path, format!("{body}\n"))
}

fn write_file(path: &Path, contents: impl AsRef<[u8]>) -> Result<()> {
    fs::write(path, contents).map_err(UzeError::write(path))
}

fn create_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(UzeError::write(path))
}

/// What `check` found. Empty `findings` is a clean artifact; every finding
/// names where it is and why, in the same words the install-time parser
/// used, so check and install cannot disagree about what a file said.
#[derive(Clone, Debug, serde::Serialize)]
pub struct ValidationReport {
    /// What the artifact would deliver: one identity per capability — the
    /// engine's own answer about the bytes.
    pub delivers: Vec<String>,
    /// Where and why, one per finding. Empty is clean.
    pub findings: Vec<String>,
    /// What still installs but reaches a harness short of what the author
    /// wrote: located like a finding, never a reason to refuse.
    pub warnings: Vec<String>,
    /// Whether the artifact is also a valid Agent Plugins 1.0 plugin. Advice
    /// only: uze's own format is what decides whether it installs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_plugins: Option<StandardConformance>,
}

impl ValidationReport {
    pub fn is_clean(&self) -> bool {
        self.findings.is_empty()
    }
}

/// Validates an authored plugin directory offline — the same parsers the
/// install would run, before any install.
pub fn check_plugin(root: &Path) -> Result<ValidationReport> {
    let mut findings = Vec::new();
    // First, as on install: nothing below may read through a link that
    // leaves the plugin.
    let canonical = root.canonical().unwrap_or_else(|_| root.to_path_buf());
    if let Err(error) = store::assert_self_contained(&canonical) {
        findings.push(error.to_string());
        return Ok(ValidationReport {
            delivers: Vec::new(),
            findings,
            warnings: Vec::new(),
            agent_plugins: None,
        });
    }
    let (conformance, mut warnings) = agent_plugins::judge(root);
    let agent_plugins = Some(conformance);
    let manifest = match store::read_plugin_manifest(root) {
        Ok(manifest) => manifest,
        Err(error) => {
            findings.push(error.to_string());
            return Ok(ValidationReport {
                delivers: Vec::new(),
                findings,
                warnings,
                agent_plugins,
            });
        }
    };
    let id = match PackageId::from_plugin_name(&manifest.name, &root.join("plugin.json")) {
        Ok(id) => id,
        Err(error) => {
            findings.push(error.to_string());
            return Ok(ValidationReport {
                delivers: Vec::new(),
                findings,
                warnings,
                agent_plugins,
            });
        }
    };
    let mut delivers = Vec::new();
    match crate::engine::package_resources_at(&id, root) {
        Ok(resources) => {
            for resource in &resources {
                // A skill carrying a broken `invoke:` block is not delivered
                // at all; a check says so out loud instead of letting the
                // author find it in the TUI.
                if resource.capability.kind == CapabilityKind::AgentSkill {
                    let path = resource.capability.path.display();
                    if let Some(policy) =
                        crate::skill::parse_skill_invocation(&resource.capability.payload)
                        && policy.is_invalid()
                    {
                        findings.push(format!(
                            "{path}: `invoke:` block is malformed — the delivery refuses to \
                             project this skill"
                        ));
                    }
                    let directory = resource
                        .capability
                        .path
                        .parent()
                        .and_then(Path::file_name)
                        .and_then(|name| name.to_str())
                        .unwrap_or_default();
                    findings.extend(
                        skill_frontmatter_faults(&resource.capability.payload, directory)
                            .into_iter()
                            .map(|reason| format!("{path}: {reason}")),
                    );
                }
                if resource.capability.kind == CapabilityKind::Agent {
                    let path = resource.capability.path.display();
                    let relative = resource
                        .capability
                        .path
                        .strip_prefix(root.join("agents"))
                        .unwrap_or(&resource.capability.path);
                    findings.extend(
                        agent_faults(relative, &resource.capability.payload)
                            .into_iter()
                            .map(|reason| format!("{path}: {reason}")),
                    );
                }
                if matches!(
                    resource.capability.kind,
                    CapabilityKind::AgentSkill | CapabilityKind::Agent
                ) && let Some((frontmatter, _)) =
                    std::str::from_utf8(&resource.capability.payload)
                        .ok()
                        .and_then(crate::capability::harness::frontmatter_of)
                {
                    let path = resource.capability.path.display();
                    let common = crate::capability::harness::common_findings(&frontmatter);
                    findings.extend(common.errors.into_iter().map(|e| format!("{path}: {e}")));
                    if resource.capability.kind == CapabilityKind::Agent {
                        warnings
                            .extend(common.warnings.into_iter().map(|w| format!("{path}: {w}")));
                    }
                }
                if resource.capability.kind == CapabilityKind::Hook
                    && let Ok(hook) = serde_json::from_slice::<crate::hook::PortableHook>(
                        &resource.capability.payload,
                    )
                {
                    warnings.extend(spelling_warnings(&hook, root));
                }
                delivers.push(resource.identity());
            }
        }
        Err(error) => findings.push(error.to_string()),
    }
    check_rules(root, &id, &mut delivers, &mut findings, &mut warnings)?;
    warnings.extend(undelivered_agents_md(root));
    findings.extend(escaping_references(root));
    Ok(ValidationReport {
        delivers,
        findings,
        warnings,
        agent_plugins,
    })
}

/// The package's rules, read by the validator `uze agent rules check` runs
/// on a project's own: a file that is not a deliverable rule is a finding,
/// since every project declaring the plugin would carry a copy no harness
/// delivers. What under `rules/` is no rule file reaches no project, and is
/// a warning.
fn check_rules(
    root: &Path,
    id: &PackageId,
    delivers: &mut Vec<String>,
    findings: &mut Vec<String>,
    warnings: &mut Vec<String>,
) -> Result<()> {
    for shipped in crate::rules::plugin::shipped_rules(root)? {
        let path = shipped.package_path();
        match shipped.parse() {
            Ok(_) => delivers.push(format!("package:{}:{path}", id.as_str())),
            Err(reason) => findings.push(format!("{}: {reason}", root.join(&path).display())),
        }
    }
    warnings.extend(
        crate::rules::plugin::unread_entries(root)
            .into_iter()
            .map(|entry| {
                format!(
                    "{entry}: not a rule; a plugin's rules are the `*.md` files directly under \
                     `rules/`, so it reaches no project"
                )
            }),
    );
    Ok(())
}

/// A root `AGENTS.md`, which no release delivers any more: a warning, since
/// the plugin still installs and every other capability still reaches its
/// harnesses, but what the file says reaches no agent.
fn undelivered_agents_md(root: &Path) -> Option<String> {
    let file = root.join(crate::project_context::AGENTS_MD_FILE_NAME);
    file.is_file().then(|| {
        format!(
            "{}: not delivered; a plugin speaks to every agent of a project that declares it \
             through a rule with `trigger: always_on` under `rules/`",
            file.display()
        )
    })
}

/// What a hook group's handlers leave out of a platform: a line with no
/// `windows` spelling, or an exec-form script no launcher can start there.
fn spelling_warnings(hook: &crate::hook::PortableHook, root: &Path) -> Vec<String> {
    use crate::shell::Family;

    let consequence = if hook.effect.fails_closed() {
        "installing the package is refused there, since the guard could not run"
    } else {
        "the group is not delivered there"
    };
    let mut warnings = Vec::new();
    for handler in &hook.handlers {
        for (family, platform) in [(Family::PowerShell, "Windows"), (Family::Posix, "POSIX")] {
            if let crate::hook::Invocation::Unrunnable(reason) =
                handler.invocation(root, root, family, &|_| false)
            {
                warnings.push(format!(
                    "hook `{}`: {reason}, so it cannot run on {platform}; {consequence}",
                    hook.id
                ));
            }
        }
    }
    warnings.dedup();
    warnings
}

/// What a harness reading this `SKILL.md`, from the directory named
/// `directory`, would trip over in its frontmatter. The install-side reader
/// is deliberately lenient — it extracts only the `invoke:` booleans and
/// keeps the bytes verbatim — so this is the one place the frontmatter is
/// read as the YAML a harness parses it as.
fn skill_frontmatter_faults(payload: &[u8], directory: &str) -> Vec<String> {
    let Ok(text) = std::str::from_utf8(payload) else {
        return vec!["is not UTF-8".to_owned()];
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some((head, _)) = crate::skill::split_frontmatter(text) else {
        return vec![
            "has no frontmatter — it opens with a `---` line, carries `name:` and \
             `description:`, and closes with another `---` line"
                .to_owned(),
        ];
    };
    let frontmatter: serde_yaml::Value =
        match from_str_with_config(head, &ParserConfig::serde_yaml_compat()) {
            Ok(frontmatter) => frontmatter,
            Err(error) => {
                return vec![format!(
                    "frontmatter is not valid YAML ({error}) — quote a value that carries `: ` \
                     or starts with a special character"
                )];
            }
        };
    let mut faults = Vec::new();
    let described = frontmatter
        .get("description")
        .and_then(serde_yaml::Value::as_str)
        .is_some_and(|description| !description.trim().is_empty());
    if !described {
        faults.push(
            "frontmatter has no `description` — it is what the model matches an invocation \
             against"
                .to_owned(),
        );
    }
    faults.extend(skill_name_fault(&frontmatter, directory));
    faults
}

/// What a harness reading this agent definition would trip over. Every
/// harness offers it under `<plugin>:<subdirectories>:<name>`, so each part
/// of that label is held to the name rule, and the frontmatter is read as
/// the YAML a harness parses it as: one that does not parse loses the
/// agent on some harnesses and its name and description on the rest.
fn agent_faults(relative_to_agents: &Path, payload: &[u8]) -> Vec<String> {
    let Ok(text) = std::str::from_utf8(payload) else {
        return vec!["is not UTF-8".to_owned()];
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut faults = Vec::new();
    let Some((head, _)) = crate::skill::split_frontmatter(text) else {
        return vec![
            "has no frontmatter — it opens with a `---` line, carries `name:` and \
             `description:`, and closes with another `---` line"
                .to_owned(),
        ];
    };
    let frontmatter: serde_yaml::Value =
        match from_str_with_config(head, &ParserConfig::serde_yaml_compat()) {
            Ok(frontmatter) => frontmatter,
            Err(error) => {
                return vec![format!(
                    "frontmatter is not valid YAML ({error}) — quote a value that carries `: ` \
                     or starts with a special character"
                )];
            }
        };
    let described = frontmatter
        .get("description")
        .and_then(serde_yaml::Value::as_str)
        .is_some_and(|description| !description.trim().is_empty());
    if !described {
        faults.push(
            "frontmatter has no `description` — it is what the model reads to decide to \
             hand work to this agent"
                .to_owned(),
        );
    }
    if let Some(name) = frontmatter
        .get("name")
        .and_then(serde_yaml::Value::as_str)
        .map(str::trim)
        .filter(|name| crate::capability::agent::unsafe_name(name))
    {
        faults.push(format!(
            "`name: {name}` is a path, not a name — install refuses an agent whose name holds a \
             path separator, `.`/`..` or a control character"
        ));
    }
    if let Some(label) = crate::capability::agent::logical_name(relative_to_agents, payload) {
        for part in label.split(':') {
            if !store::is_valid_package_name(part) {
                faults.push(format!(
                    "`{part}` in the agent's label `{label}` is refused by harnesses: {}",
                    store::name_rule(part)
                ));
            }
        }
    }
    faults
}

/// The Agent Skills specification's rule for `name`, which every harness
/// enforces on delivery: the same lowercase kebab-case a plugin is held
/// to, and equal to the directory the skill lives in.
fn skill_name_fault(frontmatter: &serde_yaml::Value, directory: &str) -> Option<String> {
    let Some(name) = frontmatter.get("name").and_then(serde_yaml::Value::as_str) else {
        return Some(format!(
            "frontmatter has no `name` — the Agent Skills specification requires one, equal \
             to its directory: `name: {directory}`"
        ));
    };
    if !store::is_valid_package_name(name) {
        return Some(format!(
            "`name: {name}` is refused by every harness: {}",
            store::name_rule(name)
        ));
    }
    (name != directory).then(|| {
        format!(
            "`name: {name}` differs from its directory `{directory}` — harnesses require the \
             two to match; rename one"
        )
    })
}

/// Every command a `hooks.json` handler runs and every `command`/`args`
/// entry an `mcp.json` server starts with, when it names a path outside
/// the plugin: the installed copy is somewhere else, so a `..` or an
/// absolute path reaches something the plugin does not carry.
fn escaping_references(root: &Path) -> Vec<String> {
    let mut findings = Vec::new();
    let mut report = |file: &str, words: Vec<&str>| {
        for word in words {
            if let Some(token) = word
                .split_whitespace()
                .map(|token| token.trim_matches(|c| c == '"' || c == '\''))
                .find(|token| reaches_outside_the_plugin(token))
            {
                findings.push(format!(
                    "{}: `{token}` reaches outside the plugin — name its own files as \
                     `{PLUGIN_ROOT_TOKEN}/…`, and anything else through PATH",
                    root.join(file).display()
                ));
            }
        }
    };
    if let Ok(hooks) = read_json(&root.join(crate::hook::HOOKS_FILE_NAME)) {
        let commands = hooks
            .get("hooks")
            .and_then(serde_json::Value::as_object)
            .into_iter()
            .flat_map(|events| events.values())
            .filter_map(serde_json::Value::as_array)
            .flatten()
            .filter_map(|group| group.get("hooks").and_then(serde_json::Value::as_array))
            .flatten()
            .filter_map(|handler| handler.get("command").and_then(serde_json::Value::as_str))
            .collect();
        report(crate::hook::HOOKS_FILE_NAME, commands);
    }
    if let Ok(servers) = read_json(&root.join("mcp.json")) {
        let launched = servers
            .get("mcpServers")
            .and_then(serde_json::Value::as_object)
            .into_iter()
            .flat_map(|servers| servers.values())
            .flat_map(|server| {
                let command = server.get("command").into_iter();
                let args = server
                    .get("args")
                    .and_then(serde_json::Value::as_array)
                    .into_iter()
                    .flatten();
                command.chain(args)
            })
            .filter_map(serde_json::Value::as_str)
            .collect();
        report("mcp.json", launched);
    }
    findings
}

fn reaches_outside_the_plugin(token: &str) -> bool {
    let (inside_the_plugin, path) = match token.strip_prefix(PLUGIN_ROOT_TOKEN) {
        Some(rest) => (true, rest.trim_start_matches('/')),
        None => (false, token),
    };
    let path = Path::new(path);
    (!inside_the_plugin && crate::path::is_anchored(path))
        || path
            .components()
            .any(|component| component == Component::ParentDir)
}

/// Validates an authored marketplace: the manifest itself, every entry's
/// source resolving inside the marketplace, and each resolved plugin's own
/// check.
pub fn check_marketplace(root: &Path) -> Result<ValidationReport> {
    let mut findings = Vec::new();
    let mut delivers = Vec::new();
    let manifest_path = root.join(MARKETPLACE_MANIFEST);
    if !manifest_path.is_file() {
        findings.push(format!(
            "{MARKETPLACE_MANIFEST} is missing — this directory is not a marketplace"
        ));
        return Ok(ValidationReport {
            delivers,
            findings,
            warnings: Vec::new(),
            agent_plugins: None,
        });
    }
    let bytes = fs::read(&manifest_path).map_err(UzeError::read(&manifest_path))?;
    let manifest = match marketplace::parse_manifest(&bytes) {
        Ok(manifest) => manifest,
        Err(error) => {
            findings.push(error.to_string());
            return Ok(ValidationReport {
                delivers,
                findings,
                warnings: Vec::new(),
                agent_plugins: None,
            });
        }
    };
    let mut divergences = Vec::new();
    let warnings = describing_fields_on_entries(&bytes, &manifest, root);
    for entry in &manifest.plugins {
        if !store::is_valid_package_name(&entry.name) {
            findings.push(format!(
                "{}: not a valid plugin name: {}",
                entry.name,
                store::name_rule(&entry.name)
            ));
        }
        match marketplace::resolve_entry_source(&manifest, Kind::Plugin, &entry.name, root) {
            Ok(resolved) => {
                delivers.push(entry.name.clone());
                let plugin = check_plugin(&resolved)?;
                findings.extend(
                    plugin
                        .findings
                        .into_iter()
                        .map(|finding| format!("{}: {finding}", entry.name)),
                );
                divergences.extend(
                    plugin
                        .agent_plugins
                        .into_iter()
                        .flat_map(|conformance| conformance.divergences)
                        .map(|divergence| format!("{}: {divergence}", entry.name)),
                );
            }
            Err(error) => findings.push(format!("{}: {error}", entry.name)),
        }
    }
    Ok(ValidationReport {
        delivers,
        findings,
        warnings,
        agent_plugins: Some(StandardConformance::from_divergences(divergences)),
    })
}

/// The fields that describe a plugin, which its `plugin.json` owns and a
/// marketplace entry may still carry from before that was so.
const DESCRIBING_FIELDS: [&str; 2] = ["description", "keywords"];

/// One warning per describing field left on a `plugins[]` entry, each with
/// the one action that resolves it: move it to `plugin.json`, delete it
/// because `plugin.json` already says the same, or keep one of two values
/// that differ. Read from the raw manifest, since the parsed entry no
/// longer has the fields to report.
fn describing_fields_on_entries(
    bytes: &[u8],
    manifest: &marketplace::MarketplaceManifest,
    root: &Path,
) -> Vec<String> {
    let Ok(raw) = crate::authored::json::<serde_json::Value>(bytes) else {
        return Vec::new();
    };
    let entries = raw
        .get("plugins")
        .and_then(serde_json::Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut warnings = Vec::new();
    for entry in entries {
        let Some(name) = entry.get("name").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let plugin_manifest = marketplace::resolve_entry_source(manifest, Kind::Plugin, name, root)
            .map(|directory| directory.join("plugin.json"))
            .ok();
        let declared = plugin_manifest
            .as_deref()
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| crate::authored::json::<serde_json::Value>(&bytes).ok());
        let shown = plugin_manifest.as_deref().map_or_else(
            || "its `plugin.json`".to_owned(),
            |path| format!("`{}`", path.display()),
        );
        for field in DESCRIBING_FIELDS {
            let Some(on_entry) = entry.get(field) else {
                continue;
            };
            let action = match declared.as_ref().and_then(|declared| declared.get(field)) {
                None => format!("move it to {shown}, where it is read"),
                Some(owned) if owned == on_entry => {
                    format!("delete it from the entry: {shown} already says the same")
                }
                Some(owned) => format!(
                    "it differs from {shown}'s, which is the one shown ({on_entry} here, \
                     {owned} there); keep one of the two in {shown} and delete the entry's"
                ),
            };
            warnings.push(format!(
                "{name}: `{field}` on its marketplace entry is not read; {action}"
            ));
        }
    }
    warnings
}

#[cfg(test)]
mod tests;
