//! UZE-owned local paths.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use crate::{
    capability::extension::Identity,
    error::{Result, UzeError},
    store::PackageId,
};

mod owned;

pub use owned::{Form, OwnedPath, Standing, Tier};

/// The sole authority for UZE-owned filesystem locations.
///
/// The CLI resolves `UZE_HOME` once through `from_env`. Tests and embedded
/// callers should prefer `at` so they never mutate a process-global variable.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UzeHome {
    root: PathBuf,
    /// Set on the copy the owned map composes with: it reads what each
    /// builder is named, never where a record happens to be on this disk.
    names_only: bool,
}

/// The previous layout of one project's records: see
/// [`UzeHome::scattered_project_records`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScatteredProjectRecords {
    pub agents: PathBuf,
    pub agents_lock: PathBuf,
    pub conversations: PathBuf,
    pub prompt_history: PathBuf,
    /// The directories the three were kept in, shared by every project.
    pub directories: [PathBuf; 3],
}

impl UzeHome {
    pub fn from_env() -> Result<Self> {
        Self::from_values(
            env::var_os("UZE_HOME"),
            user_home().map(std::path::PathBuf::into_os_string),
        )
    }

    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            names_only: false,
        }
    }

    /// This home, its builders answering only with today's names.
    pub(crate) fn names_only(&self) -> Self {
        Self {
            root: self.root.clone(),
            names_only: true,
        }
    }

    /// `current`, unless the record is still under the name the floor
    /// release gave it. A client of that release may be open until the
    /// restart, and it reads no other name, so the record stays there until
    /// `earlier::carry_all` moves it, and every build reads and writes it
    /// where it is.
    fn where_it_is(&self, current: PathBuf, earlier: PathBuf) -> PathBuf {
        if !self.names_only && !current.exists() && earlier.is_file() {
            earlier
        } else {
            current
        }
    }

    /// `current`, unless `record` is at `earlier_record`: a record's writers
    /// exclude each other only under one lock, so a build beside the floor
    /// release takes the lock that release takes.
    fn its_lock(
        record: &Path,
        earlier_record: &Path,
        current: PathBuf,
        earlier: PathBuf,
    ) -> PathBuf {
        if record == earlier_record {
            earlier
        } else {
            current
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Root of the installed packages' bytes, and of nothing else: no
    /// harness reads from here. Losing it costs the packages until they are
    /// acquired again, never a delivery: what a harness reads is its own
    /// vendor store ([`Self::vendor_store_dir`]).
    pub fn sources_dir(&self) -> PathBuf {
        self.root.join("sources")
    }

    pub fn plugins_dir(&self) -> PathBuf {
        self.sources_dir().join("plugins")
    }

    /// The parent of every vendor store: what the harnesses read, one
    /// directory per vendor. Deleting it uninstalls their plugins.
    pub fn store_dir(&self) -> PathBuf {
        self.root.join("store")
    }

    /// What one harness reads: the one marketplace UZE registers with it,
    /// holding one build per package. Named by the integration's vendor
    /// word, the same one [`Self::generated_attachments_dir`] takes.
    pub fn vendor_store_dir(&self, vendor: &str) -> PathBuf {
        self.store_dir().join(vendor)
    }

    /// Where the package bytes lived before they had a directory of their
    /// own, `store/plugins` and `store/superseded`: read by the move that
    /// carries them to [`Self::sources_dir`], and by nothing else.
    /// Removable once no machine can be on that layout.
    pub fn pre_sources_layout(&self) -> [(PathBuf, PathBuf); 2] {
        [
            (self.store_dir().join("plugins"), self.plugins_dir()),
            (
                self.store_dir().join("superseded"),
                self.sources_dir().join("superseded"),
            ),
        ]
    }

    pub fn plugin_dir(&self, id: &PackageId) -> PathBuf {
        self.plugins_dir()
            .join(id.marketplace())
            .join(id.plugin_name())
    }

    /// The installed extensions' bytes, apart from the plugins': an
    /// extension runs in the workspace, and no harness is ever handed one.
    pub fn extensions_dir(&self) -> PathBuf {
        self.sources_dir().join("extensions")
    }

    pub fn extension_dir(&self, extension: &Identity) -> PathBuf {
        self.extensions_dir()
            .join(&extension.marketplace)
            .join(&extension.id)
    }

    /// Where an extension's bytes are written before they replace those at
    /// [`Self::extension_dir`] in one rename.
    pub fn installing_dir(&self, extension: &Identity) -> PathBuf {
        self.sources_dir()
            .join("installing")
            .join(extension.to_string())
    }

    pub fn state_dir(&self) -> PathBuf {
        self.root.join("state")
    }

    pub fn registry_path(&self) -> PathBuf {
        self.state_dir().join("packages.json")
    }

    /// Everything UZE records about one project, in one directory.
    ///
    /// It used to be four: `state/tasks/<id>.json`,
    /// `state/conversations/<id>/`, `state/prompt-history/<id>.json` and
    /// `runtime/projects/<id>/`, each keyed by the same
    /// `harness_runtime::project_id_for` — a one-way hash — and only the
    /// last of them recording what the hash *meant*. So the records could
    /// be enumerated and none of them resolved: a sweep of the machine
    /// could see every project's agents and locate not one checkout.
    ///
    /// One directory answers that by holding
    /// [`Self::project_marker_path`], and it pays twice more: forgetting a
    /// project becomes a single removal, and this mirrors
    /// [`Self::runtime_project_dir`] under the same id, so which of the two
    /// is safe to delete is legible from the layout alone.
    pub fn project_dir(&self, project_id: &str) -> PathBuf {
        self.state_dir().join("projects").join(project_id)
    }

    /// The canonical root a project's records were written for — what
    /// makes the id reversible, and the whole input to a sweep of every
    /// project UZE knows.
    ///
    /// The same answer `harness_runtime::PROJECTION_MARKER` already gives
    /// the generated tree: name the root, so a sweep is a `readdir` rather
    /// than an exercise in inverting a hash.
    pub fn project_marker_path(&self, project_id: &str) -> PathBuf {
        self.project_dir(project_id).join("project.json")
    }

    /// Every project UZE has recorded an agent for, one directory each —
    /// the whole input to a machine-wide sweep.
    pub fn projects_dir(&self) -> PathBuf {
        self.state_dir().join("projects")
    }

    /// A project's agents — every launch UZE has made in it, isolated or
    /// not — keyed on the project id so removing a checkout can never
    /// remove history.
    pub fn tasks_path(&self, project_id: &str) -> PathBuf {
        self.where_it_is(
            self.project_dir(project_id).join("tasks.json"),
            self.retired_tasks_path(project_id),
        )
    }

    /// The project commands the operator approved for one project: the
    /// digest of the exact `setup` and `gate` lines they read and agreed
    /// to run. A record, because nothing else on the machine knows a
    /// person said yes, and kept beside the project's other records so
    /// forgetting the project forgets the approval with it.
    pub fn approvals_path(&self, project_id: &str) -> PathBuf {
        self.where_it_is(
            self.project_dir(project_id).join("approvals.json"),
            self.retired_approvals_path(project_id),
        )
    }

    /// One agent's recorded conversations, beside the agents that name it.
    /// A file per agent rather than one document for the project, so a
    /// launch is one write and forgetting a project is still one removal.
    pub fn conversation_path(&self, project_id: &str, task_id: &str) -> PathBuf {
        self.conversations_dir(project_id)
            .join(format!("{task_id}.json"))
    }

    /// What the operator wrote reviewing one agent's work: comments, the
    /// agent's answers to them and which files were viewed. A record, per
    /// agent rather than per branch, because naming the work renames the
    /// branch and the review must outlive that.
    pub fn review_path(&self, project_id: &str, task_id: &str) -> PathBuf {
        self.project_dir(project_id)
            .join("reviews")
            .join(format!("{task_id}.json"))
    }

    /// Every agent's recorded conversations in one project.
    pub fn conversations_dir(&self, project_id: &str) -> PathBuf {
        self.project_dir(project_id).join("conversations")
    }

    /// What the remembered tier's files were named before this build
    /// renamed them: observed again under the new name, so the old ones
    /// are only removed.
    pub fn retired_detection_cache_path(&self) -> PathBuf {
        self.cache_dir().join("harness_detection.json")
    }

    /// See [`Self::retired_detection_cache_path`].
    pub fn retired_overview_cache_path(&self) -> PathBuf {
        self.cache_dir().join("machine-overview.json")
    }

    /// See [`Self::retired_detection_cache_path`].
    pub fn retired_transcripts_cache_path(&self) -> PathBuf {
        self.cache_dir().join("machine-usage.json")
    }

    /// See [`Self::retired_detection_cache_path`].
    pub fn retired_changelog_cache_path(&self) -> PathBuf {
        self.cache_dir().join("release-notes.md")
    }

    /// What a record was named before this build renamed it (see the
    /// owned map's retired entries, each naming the builder it became):
    /// where a record stays, and every build uses it, until it is carried.
    pub fn retired_tasks_path(&self, project_id: &str) -> PathBuf {
        self.project_dir(project_id).join("agents.json")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_tasks_lock_path(&self, project_id: &str) -> PathBuf {
        self.project_dir(project_id).join("agents.lock")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_approvals_path(&self, project_id: &str) -> PathBuf {
        self.project_dir(project_id).join("approved-commands.json")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_prompts_path(&self, project_id: &str) -> PathBuf {
        self.project_dir(project_id).join("prompt-history.json")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_prompts_lock_path(&self, project_id: &str) -> PathBuf {
        self.project_dir(project_id).join("prompt-history.lock")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_release_path(&self) -> PathBuf {
        self.state_dir().join("update.json")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_release_lock_path(&self) -> PathBuf {
        self.state_dir().join("update.lock")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_launches_path(&self) -> PathBuf {
        self.state_dir().join("launch-overrides.json")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_launches_lock_path(&self) -> PathBuf {
        self.state_dir().join("launch-overrides.lock")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_usage_path(&self) -> PathBuf {
        self.state_dir().join("machine-usage.json")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_usage_lock_path(&self) -> PathBuf {
        self.state_dir().join("machine-usage.lock")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_consent_path(&self) -> PathBuf {
        self.state_dir().join("extensions.json")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_consent_lock_path(&self) -> PathBuf {
        self.state_dir().join("extensions.lock")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_fetch_lock_path(&self) -> PathBuf {
        self.state_dir().join("marketplace-fetch.lock")
    }

    /// See [`Self::retired_tasks_path`].
    pub fn retired_mirror_lock_path(&self, entry: &str) -> PathBuf {
        self.state_dir()
            .join("marketplace-mirrors")
            .join(format!("{entry}.lock"))
    }

    /// Where one project's records lived before [`Self::project_dir`]
    /// gathered them. Named here only so the rung carrying them across
    /// composes no path of its own; it goes when that rung does.
    pub fn scattered_project_records(&self, project_id: &str) -> ScatteredProjectRecords {
        let state = self.state_dir();
        let tasks = state.join("tasks");
        let conversations = state.join("conversations");
        let prompt_history = state.join("prompt-history");
        ScatteredProjectRecords {
            agents: tasks.join(format!("{project_id}.json")),
            agents_lock: tasks.join(format!("{project_id}.lock")),
            conversations: conversations.join(project_id),
            prompt_history: prompt_history.join(format!("{project_id}.json")),
            directories: [tasks, conversations, prompt_history],
        }
    }

    /// What UZE last observed about each harness's machine-level setup:
    /// the version it answered with, and the strategy UZE delivers to it
    /// by.
    ///
    /// Remembered, not recorded. Every field comes back from probing the
    /// harness again — every command records each detected harness on its
    /// way in — so deleting it costs a probe and nothing else. Ownership of
    /// individual package attachments is a different question entirely, and
    /// lives in `attachments.json`, which nothing re-derives.
    pub fn harnesses_cache_path(&self) -> PathBuf {
        self.cache_dir().join("harnesses.json")
    }

    /// Secret-free record of an explicit vendor executable provisioning
    /// attempt. It is deliberately separate from integration preparation and
    /// package attachment ownership.
    ///
    /// A record, unlike [`Self::harnesses_cache_path`] beside it, and the
    /// difference is worth stating because the two look alike: this is the
    /// *history* of an attempt UZE made — what it did, whether it worked,
    /// when — and no probe brings history back. The two `version` fields
    /// are not one fact twice: that one is what is installed now, this one
    /// is what this attempt put there.
    pub fn provisioning_state_path(&self) -> PathBuf {
        self.state_dir().join("provisioning.json")
    }

    pub fn marketplaces_path(&self) -> PathBuf {
        self.state_dir().join("marketplaces.json")
    }

    /// The dots on this machine, where their projects are cloned and
    /// where the plugins whose rules they are handed are installed. JSON
    /// because the rules engine, a shell script, reads it with `jq`. A
    /// record: a dots' own file names remotes and never a path, so
    /// nothing else knows where a clone is.
    pub fn clones_path(&self) -> PathBuf {
        self.state_dir().join("clones.json")
    }

    /// The lock a change of that record holds, beside it.
    pub fn clones_lock_path(&self) -> PathBuf {
        self.state_dir().join("clones.lock")
    }

    /// Held by whatever changes one dots or clones for it, for as long as
    /// that takes. Not inside the dots, which is a repository the person
    /// commits from. A lock, not a record.
    pub fn dots_lock_path(&self, name: &str) -> PathBuf {
        self.state_dir().join("dots").join(format!("{name}.lock"))
    }

    /// The host aliases the operator added, and which one a bare
    /// `owner/repo` resolves against. A record: nothing else knows which
    /// forge a person meant by `work:`.
    pub fn hosts_path(&self) -> PathBuf {
        self.state_dir().join("hosts.json")
    }

    /// The overrides each agent was launched with, per harness, and the
    /// sets of them the operator used lately. A record: only what the
    /// operator typed says it. Owner-only, since a value may be a secret.
    pub fn launches_path(&self) -> PathBuf {
        self.where_it_is(
            self.state_dir().join("launches.json"),
            self.retired_launches_path(),
        )
    }

    /// The guard every read-modify-write of the launch overrides takes: the
    /// workspace records them and a relaunching shim may be reading. A
    /// lock, not a record.
    pub fn launches_lock_path(&self) -> PathBuf {
        Self::its_lock(
            &self.launches_path(),
            &self.retired_launches_path(),
            self.state_dir().join("launches.lock"),
            self.retired_launches_lock_path(),
        )
    }

    /// What the workspace records about extensions: which are installed, what
    /// was accepted for each, and a directory of what each keeps.
    pub fn extensions_state_dir(&self) -> PathBuf {
        self.state_dir().join("extensions")
    }

    /// The operator's consent to each declared extension, by identity:
    /// the grants accepted, the digest of the code they were accepted for
    /// and the projects it is enabled in. A record: only a person's answer
    /// says it, and nothing on the machine derives it again.
    pub fn consent_path(&self) -> PathBuf {
        self.where_it_is(
            self.extensions_state_dir().join("consent.json"),
            self.retired_consent_path(),
        )
    }

    /// Which extensions are installed and where each came from, by identity.
    /// A record: the bytes say neither. Bytes it does not name are inert.
    pub fn installed_extensions_path(&self) -> PathBuf {
        self.extensions_state_dir().join("installed.json")
    }

    /// The lock a change of that record holds, beside it.
    pub fn installed_extensions_lock_path(&self) -> PathBuf {
        self.installed_extensions_path().with_extension("lock")
    }

    /// What one extension keeps on this machine: its stores and its
    /// secrets. A record, removed with the extension.
    pub fn extension_state_dir(&self, extension: &Identity) -> PathBuf {
        self.extensions_state_dir().join(extension.to_string())
    }

    /// The stores of `extension`, one per project and one for the machine.
    pub fn extension_store_dir(&self, extension: &Identity) -> PathBuf {
        self.extension_state_dir(extension).join("store")
    }

    /// What `extension` keeps between answers for the project whose id is
    /// `project`, or for the machine without it. A record: what an
    /// extension remembered is not observed again.
    pub fn extension_store_path(&self, extension: &Identity, project: Option<&str>) -> PathBuf {
        self.extension_store_dir(extension)
            .join(format!("{}.json", project.unwrap_or("global")))
    }

    /// The lock a patch of that store holds, beside it.
    pub fn extension_store_lock_path(
        &self,
        extension: &Identity,
        project: Option<&str>,
    ) -> PathBuf {
        self.extension_store_path(extension, project)
            .with_extension("lock")
    }

    /// Which secrets of `extension` are set, never their values: a record,
    /// so its drawer says "set" without asking the keychain.
    pub fn extension_secrets_set_path(&self, extension: &Identity) -> PathBuf {
        self.extension_state_dir(extension).join("set.json")
    }

    /// The lock a change of that record holds, beside it.
    pub fn extension_secrets_set_lock_path(&self, extension: &Identity) -> PathBuf {
        self.extension_secrets_set_path(extension)
            .with_extension("lock")
    }

    /// Where a secret preference of `extension` is kept on a machine with
    /// no keychain: a `0600` file holding the value alone. A record, since
    /// only the operator's typing says it, and apart from the preferences
    /// in `config.toml`, so nothing that reads those reads it.
    pub fn extension_secret_path(&self, extension: &Identity, name: &str) -> PathBuf {
        self.extension_state_dir(extension)
            .join("secrets")
            .join(name)
    }

    /// The operator's sign-ins to the remote MCP servers of `plugin`, one
    /// directory each: records, since only the operator signs in, and gone
    /// with the plugin.
    pub fn plugin_connections_dir(&self, plugin: &PackageId) -> PathBuf {
        self.state_dir().join("connections").join(plugin.as_str())
    }

    /// The sign-in to one server: where it came from and when it ends, and
    /// never a token. `server` names the server as its directory does.
    pub fn connection_path(&self, plugin: &PackageId, server: &str) -> PathBuf {
        self.plugin_connections_dir(plugin)
            .join(server)
            .join("signin.json")
    }

    /// The lock held while that sign-in is made, renewed or ended, beside
    /// it.
    pub fn connection_lock_path(&self, plugin: &PackageId, server: &str) -> PathBuf {
        self.connection_path(plugin, server).with_extension("lock")
    }

    /// One part of a token of that sign-in, on a machine with no keychain:
    /// a `0600` file holding the value alone.
    pub fn connection_secret_path(&self, plugin: &PackageId, server: &str, entry: &str) -> PathBuf {
        self.plugin_connections_dir(plugin)
            .join(server)
            .join("tokens")
            .join(entry)
    }

    /// The stores of extensions when each belonged to a plugin, by
    /// `plugin@marketplace/id`: read by the step that carries them, and by
    /// nothing else.
    pub fn retired_extension_stores_dir(&self) -> PathBuf {
        self.extensions_state_dir().join("store")
    }

    /// Of those, what could not be carried to the identity each extension has
    /// now, in the place it had. A record nothing reads: what is there is the
    /// operator's, and no release writes it again.
    pub fn uncarried_extensions_dir(&self) -> PathBuf {
        self.extensions_state_dir().join("uncarried")
    }

    /// Their secrets, as [`Self::retired_extension_stores_dir`].
    pub fn retired_extension_secrets_dir(&self) -> PathBuf {
        self.extensions_state_dir().join("secrets")
    }

    /// Every agent's corner of the runtime tree: a tenant, so the runtime
    /// sweep leaves it to its own collector, which keeps an agent's corner
    /// while a project still records the agent.
    pub fn runtime_agents_dir(&self) -> PathBuf {
        self.runtime_dir().join("agents")
    }

    /// What the runtime keeps for agent `agent`.
    pub fn agent_runtime_dir(&self, agent: &str) -> PathBuf {
        self.runtime_agents_dir().join(agent)
    }

    /// What the agent `agent` reported about itself through `uze agent
    /// report`, newest last, bounded: generated, since a report is a claim
    /// about now and losing it costs nothing.
    pub fn agent_reports_path(&self, agent: &str) -> PathBuf {
        self.agent_runtime_dir(agent).join("reports.jsonl")
    }

    /// The lock every append to an agent's journal holds, so a cut down to
    /// its newest half never drops a report appended meanwhile. One for
    /// every agent: an append is short, and one per agent would outlive
    /// each. In `state/` rather than beside the journals, because the
    /// runtime tree is swept, and unlinking a lock another process holds
    /// hands the next caller a fresh file and the exclusion is gone.
    pub fn agent_reports_lock_path(&self) -> PathBuf {
        self.state_dir().join("reports.lock")
    }

    /// The scratch directory one program run of an extension may write,
    /// created before it and removed after it: generated, since losing it
    /// costs nothing, and named here so the run's `TMPDIR` is never the
    /// operator's shared tmp, where a pinned program may not live.
    pub fn extension_scratch_dir(&self, run: &str) -> PathBuf {
        self.extension_scratch_root().join(run)
    }

    /// Where every run's scratch directory is made. A run removes its own;
    /// one a killed UZE left behind is swept by the next process's first
    /// run, once older than any run could be.
    pub fn extension_scratch_root(&self) -> PathBuf {
        self.runtime_extensions_dir().join("scratch")
    }

    /// The pictures the programs of `extension` wrote into their scratch,
    /// kept when the run ends so an `Image` can show one as
    /// `scratch:<file>`: generated, since its program writes them again on
    /// its next run.
    pub fn extension_pictures_dir(&self, extension: &Identity) -> PathBuf {
        self.extension_pictures_root().join(extension.to_string())
    }

    /// Every extension's [`Self::extension_pictures_dir`].
    pub fn extension_pictures_root(&self) -> PathBuf {
        self.runtime_extensions_dir().join("pictures")
    }

    /// What each declared extension cost the workspace that last measured
    /// it: runs per minute, p95 and memory, which `uze doctor` reads.
    /// Generated: the next workspace measures them again.
    pub fn extension_costs_path(&self) -> PathBuf {
        self.runtime_extensions_dir().join("costs.json")
    }

    /// The guard every read-modify-write of the extensions record takes:
    /// the workspace and a terminal both answer for it. A lock, not a
    /// record.
    pub fn consent_lock_path(&self) -> PathBuf {
        Self::its_lock(
            &self.consent_path(),
            &self.retired_consent_path(),
            self.extensions_state_dir().join("consent.lock"),
            self.retired_consent_lock_path(),
        )
    }

    /// What the TUI was left looking like, in both of its modes (see
    /// `client_layout`).
    pub fn client_layout_path(&self) -> PathBuf {
        self.state_dir().join("layout.json")
    }

    /// Where a user's own themes live, one file per theme, named by the
    /// theme's own id. Durable user intent like the layout is — a theme is
    /// something someone wrote, never something UZE can rebuild — so
    /// `state_dir()`'s sibling under the root rather than a cache.
    pub fn themes_dir(&self) -> PathBuf {
        self.root.join("themes")
    }

    /// Where the dots live, one Git repository each, named by the
    /// dots. What is in one is the team's and the person's, and nothing
    /// of UZE's sweeps or walks it.
    pub fn dots_dir(&self) -> PathBuf {
        self.root.join("dots")
    }

    /// The operator's settings — theme, glyphs, notifications — one
    /// section per concern (see `config`).
    ///
    /// At the root beside `keys.json` rather than under `state/`, for the
    /// same reason: it is something someone chooses and may write by hand,
    /// never something UZE can rebuild.
    pub fn config_path(&self) -> PathBuf {
        self.root.join("config.toml")
    }

    /// Where earlier releases kept the operator's overrides of the active
    /// theme, now `[appearance.colors|symbols|syntax]` in `config.toml`:
    /// read once by the step that writes them there.
    pub fn retired_theme_overrides_path(&self) -> PathBuf {
        self.root.join("theme-overrides.json")
    }

    /// The operator's own keyboard, applied over the built-in keymap.
    ///
    /// Beside `config.toml` rather than under `state/` for the
    /// same reason: it is something someone wrote, never something UZE can
    /// rebuild. It holds only what differs from the default, so a chord
    /// nobody had an opinion about still moves when a later release moves
    /// it.
    pub fn keymap_path(&self) -> PathBuf {
        self.root.join("keys.json")
    }

    /// The ledger of which package UZE attached where, per integration.
    ///
    /// The one record ownership lives in: an artifact on a harness's disk
    /// says what it is, never who put it there, so nothing else on the
    /// machine can answer this and nothing re-derives it.
    pub fn attachments_path(&self) -> PathBuf {
        self.state_dir().join("attachments.json")
    }

    /// Which harnesses an installed package could not be delivered to, and
    /// what each said. A record: the failure is known only to the command
    /// that met it, and every listing has to go on saying so until a later
    /// delivery succeeds.
    pub fn undelivered_path(&self) -> PathBuf {
        self.state_dir().join("undelivered.json")
    }

    /// The process-wide mutation guard for this home (see
    /// [`crate::persistence::MutationLock`]). A lock, not a record: it
    /// carries no shape and nothing reads it across versions.
    pub fn mutation_lock_path(&self) -> PathBuf {
        self.state_dir().join("mutation.lock")
    }

    /// The guard every rewrite of `config.toml` takes: the workspace client
    /// and a CLI command each change one key of the whole file, and without
    /// it the later write drops the earlier one's key. A lock, not a record.
    pub fn config_lock_path(&self) -> PathBuf {
        self.state_dir().join("config.lock")
    }

    /// The guard every rewrite of a project's agents takes, beside the
    /// document it guards.
    ///
    /// Every per-project lock sits in [`Self::project_dir`] rather than in
    /// a directory of their own: forgetting a project then takes its locks
    /// with it, where a shared directory kept one file per project UZE had
    /// ever touched. It stays in `state/`, never under the runtime tree,
    /// because that tree is swept, and unlinking a lock another process
    /// holds hands the next caller a fresh file and the exclusion is gone.
    pub fn tasks_lock_path(&self, project_id: &str) -> PathBuf {
        Self::its_lock(
            &self.tasks_path(project_id),
            &self.retired_tasks_path(project_id),
            self.project_dir(project_id).join("tasks.lock"),
            self.retired_tasks_lock_path(project_id),
        )
    }

    /// Held by a delivery from the moment it claims a task until it has
    /// written down what came of it. A task recorded `integrating` while
    /// nobody holds this names a delivery that died, and the record is the
    /// only thing left saying otherwise. A lock, not a record.
    pub fn delivery_lock_path(&self, project_id: &str) -> PathBuf {
        self.project_dir(project_id).join("delivery.lock")
    }

    /// The guard both owners of a project's `AGENTS.md` take before they
    /// rewrite it (see [`crate::project_context::AgentsMdGuard`]). A lock,
    /// not a record, keyed on the project so two projects never wait on
    /// each other.
    pub fn agents_md_lock_path(&self, project_id: &str) -> PathBuf {
        self.project_dir(project_id).join("agents-md.lock")
    }

    /// The guard every read-modify-write of a project's conversation
    /// records takes: the launched process and the workspace client both
    /// rewrite an agent's record. A lock, not a record; one per project
    /// rather than per agent, so agents that come and go leave nothing
    /// behind here.
    pub fn conversations_lock_path(&self, project_id: &str) -> PathBuf {
        self.project_dir(project_id).join("conversations.lock")
    }

    /// The guard every read-modify-write of a project's reviews takes: the
    /// workspace client writes what the operator did, and the agent writes
    /// its answers from its own process. A lock, not a record.
    pub fn review_lock_path(&self, project_id: &str) -> PathBuf {
        self.project_dir(project_id).join("reviews.lock")
    }

    /// The guard a project's prompt history is appended and compacted
    /// under, so a compaction never drops a line another client appended
    /// while it read. A lock, not a record.
    pub fn prompts_lock_path(&self, project_id: &str) -> PathBuf {
        Self::its_lock(
            &self.prompts_path(project_id),
            &self.retired_prompts_path(project_id),
            self.project_dir(project_id).join("prompts.lock"),
            self.retired_prompts_lock_path(project_id),
        )
    }

    /// What UZE remembers about its own binary between runs: when it last
    /// asked for the latest release, and what the operator was told.
    pub fn release_path(&self) -> PathBuf {
        self.where_it_is(
            self.state_dir().join("release.json"),
            self.retired_release_path(),
        )
    }

    /// Held by the one process asking for the latest release, so clients
    /// that wake together ask once. A lock, not a record.
    pub fn release_lock_path(&self) -> PathBuf {
        Self::its_lock(
            &self.release_path(),
            &self.retired_release_path(),
            self.state_dir().join("release.lock"),
            self.retired_release_lock_path(),
        )
    }

    /// Held by the one process fetching marketplaces in the background,
    /// so clients that wake together fetch once. In `state/` rather than
    /// beside the mirrors, because the cache tier may be deleted under its
    /// holder. A lock, not a record.
    pub fn fetch_lock_path(&self) -> PathBuf {
        self.state_dir().join("fetch.lock")
    }

    /// Held by whatever writes the mirror of the marketplace whose cache
    /// entry is `entry` (the directory name under
    /// [`Self::marketplace_cache_dir`]): a fetch, a clone, its removal. Two
    /// processes fetching one bare repository at once fight over its ref
    /// locks and its `origin`. In `state/`, beside the other locks, for the
    /// reason [`Self::fetch_lock_path`] gives. A lock, not a
    /// record.
    pub fn mirror_lock_path(&self, entry: &str) -> PathBuf {
        self.state_dir()
            .join("mirrors")
            .join(format!("{entry}.lock"))
    }

    /// The receipt `install.sh` leaves: the file it placed and the release
    /// it was. Inbound — UZE reads it and never writes it — which is why it
    /// is a document of its own rather than part of [`Self::release_path`].
    pub fn install_receipt_path(&self) -> PathBuf {
        self.state_dir().join("install.json")
    }

    /// Where an update keeps the revision of `id` it is replacing: with the
    /// sources, because a restore that failed leaves the only copy of that
    /// revision here, and that is bytes, not a record; beside
    /// [`Self::plugins_dir`] rather than in it, so nothing that reads the
    /// installed packages may mistake it for one.
    ///
    /// One per package, so an update of another package is never what
    /// sweeps it away.
    pub fn superseded_dir(&self, id: &PackageId) -> PathBuf {
        self.sources_dir().join("superseded").join(id.as_str())
    }

    /// Where a repair puts the bytes of `id` it acquired again while their
    /// digest is compared with the one recorded at ingest: beside the
    /// sources rather than in [`Self::plugins_dir`], so nothing that reads
    /// the installed packages takes them for one before they are kept.
    pub fn restoring_dir(&self, id: &PackageId) -> PathBuf {
        self.sources_dir().join("restoring").join(id.as_str())
    }

    /// One project's prompt history, beside its other records.
    pub fn prompts_path(&self, project_id: &str) -> PathBuf {
        self.where_it_is(
            self.project_dir(project_id).join("prompts.json"),
            self.retired_prompts_path(project_id),
        )
    }

    /// Where UZE writes its own log when asked to. Disposable, which is
    /// why it sits with the caches rather than with the records.
    pub fn logs_dir(&self) -> PathBuf {
        self.cache_dir().join("logs")
    }

    /// The whole output of the last gate that refused an agent's work —
    /// what the agent is pointed at instead of having it typed into its
    /// pane. One per agent, replaced by the next refusal.
    pub fn gate_log_path(&self, agent: &str) -> PathBuf {
        self.logs_dir().join("gate").join(format!("{agent}.log"))
    }

    /// What `uze setup` last printed while it set `harness` up, buffered
    /// so the screen keeps the summary; replaced by the next setup.
    pub fn setup_log_path(&self, harness: &str) -> PathBuf {
        self.logs_dir().join("setup").join(format!("{harness}.log"))
    }

    /// Where earlier releases kept a gate's and a setup's output: loose in
    /// the logs, by a prefix. Removed by the logs' collector.
    pub fn loose_gate_log_path(&self, agent: &str) -> PathBuf {
        self.logs_dir().join(format!("gate-{agent}.log"))
    }

    /// See [`Self::loose_gate_log_path`].
    pub fn loose_setup_log_path(&self, harness: &str) -> PathBuf {
        self.logs_dir().join(format!("setup-{harness}.log"))
    }

    /// Where earlier releases kept what harnesses read: a generated
    /// marketplace, a hook wrapper, the rules engine. Retired: no harness
    /// reads from here any more ([`Self::vendor_store_dir`] is what they
    /// read), and what an earlier release left is removed once no receipt
    /// names it.
    pub fn generated_attachments_dir(&self, vendor: &str) -> PathBuf {
        self.runtime_attachments_dir().join(vendor)
    }

    /// The parent of every [`Self::generated_attachments_dir`]: retired.
    pub fn runtime_attachments_dir(&self) -> PathBuf {
        self.runtime_dir().join("attachments")
    }

    /// One package's build for one harness: everything that package needs
    /// there, the plugin and the root `${PLUGIN_ROOT}` names alike, inside
    /// that harness's vendor store. `name` is the directory the
    /// integration names the build by (the package id, spelled as its
    /// harness can take it).
    pub fn build_dir(&self, vendor: &str, name: &str) -> PathBuf {
        self.vendor_store_dir(vendor).join(name)
    }

    /// One installed package, whole, for UZE's own extension MCP launcher:
    /// the root `${PLUGIN_ROOT}` names for a server UZE starts itself.
    /// UZE-internal: no harness is ever pointed here (each reads its own
    /// build, [`Self::build_dir`]), so deleting it costs one copy on the
    /// next launch.
    pub fn delivered_package_dir(&self, id: &PackageId) -> PathBuf {
        self.delivered_packages_dir().join(id.as_str())
    }

    /// The parent of every [`Self::delivered_package_dir`]: UZE-internal.
    pub fn delivered_packages_dir(&self) -> PathBuf {
        self.runtime_dir().join("servers")
    }

    /// Where earlier releases kept a copy of every installed package and
    /// pointed every harness at it. Retired: kept while a receipt names a
    /// copy, as one an earlier release made still does.
    pub fn retired_packages_dir(&self) -> PathBuf {
        self.runtime_dir().join("packages")
    }

    /// One package's copy in [`Self::retired_packages_dir`].
    pub fn retired_package_dir(&self, id: &PackageId) -> PathBuf {
        self.retired_packages_dir().join(id.as_str())
    }

    /// The home and package whose bytes are `plugin_dir`, read back from the
    /// sources' own layout ([`Self::plugin_dir`]); `None` for a directory
    /// that is not one.
    ///
    /// Everything that resolves `${PLUGIN_ROOT}` is handed a package's
    /// sources root, and a harness must be handed its build instead; this
    /// is the one place the two layouts meet.
    pub fn installed_package_of(plugin_dir: &Path) -> Option<(UzeHome, PackageId)> {
        let name = plugin_dir.file_name()?.to_str()?;
        let marketplace_dir = plugin_dir.parent()?;
        let marketplace = marketplace_dir.file_name()?.to_str()?;
        let plugins = marketplace_dir.parent()?;
        let home = Self::at(plugins.parent()?.parent()?);
        if home.plugins_dir() != plugins {
            return None;
        }
        let id =
            PackageId::from_marketplace_plugin(marketplace, name, &plugin_dir.join("plugin.json"))
                .ok()?;
        (home.plugin_dir(&id) == plugin_dir).then_some((home, id))
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.root.join("cache")
    }

    /// What the last measure of the home found: its size per tier, and
    /// what the collectors last freed. Remembered: `uze doctor --repair`
    /// measures it again, and plain `doctor` only shows what it says, so
    /// it never walks the home to answer.
    pub fn collection_record_path(&self) -> PathBuf {
        self.cache_dir().join("collection.json")
    }

    /// The terminal runtime's own workspace: its record, lock, operator key
    /// and endpoint. `uze-terminal` composes this path itself (the one
    /// sanctioned exception to the map); it is named here only so the map
    /// can declare it opaque, a subtree nothing else collects, walks or
    /// compares, since what it holds is live while a workspace runs.
    pub fn terminal_runtime_dir(&self) -> PathBuf {
        self.state_dir().join("terminal")
    }

    /// Cross-invocation cache of `IntegrationPort::detect()` results (see
    /// `detection_cache`). Reconstructable at any time from a live probe —
    /// never authoritative, hence `cache_dir()` rather than `state_dir()`.
    pub fn detection_cache_path(&self) -> PathBuf {
        self.cache_dir().join("detection.json")
    }

    /// What each requirement's executable answered when it was last asked
    /// its version (see `requirement_check`), keyed by the file it
    /// resolved to: observed again once that file changes or goes.
    pub fn requirement_probe_cache_path(&self) -> PathBuf {
        self.cache_dir().join("requirements.json")
    }

    /// What this machine's shell was last observed to refuse (see
    /// `shell::refusal`): observed again when gone or stale.
    pub fn shell_observation_cache_path(&self) -> PathBuf {
        self.cache_dir().join("shell.json")
    }

    /// The last machine Overview collected (see `machine::inventory`):
    /// observed again whenever it is missing or cannot be read.
    pub fn overview_cache_path(&self) -> PathBuf {
        self.cache_dir().join("overview.json")
    }

    /// The uses the machine Overview read from records a harness has since
    /// deleted (see `machine::usage::Archive`): a record, the only place
    /// they are left.
    pub fn usage_path(&self) -> PathBuf {
        self.where_it_is(
            self.state_dir().join("usage.json"),
            self.retired_usage_path(),
        )
    }

    /// The guard one reading of the harnesses' records takes, so two
    /// workspaces never read and move the same records at once. A lock, not
    /// a record.
    pub fn usage_lock_path(&self) -> PathBuf {
        Self::its_lock(
            &self.usage_path(),
            &self.retired_usage_path(),
            self.state_dir().join("usage.lock"),
            self.retired_usage_lock_path(),
        )
    }

    /// What the machine Overview kept of each harness's session records
    /// between readings (see `machine::usage`): read again from the start
    /// whenever it is missing or cannot be read.
    pub fn transcripts_cache_path(&self) -> PathBuf {
        self.cache_dir().join("transcripts.json")
    }

    /// Cross-invocation cache of per-receipt attachment *read* results
    /// (see `application::inspection_cache` and ADR 018). Same
    /// reconstructable-optimization caveat as the detection cache: never
    /// authoritative, and mutating paths always re-inspect live.
    pub fn inspection_cache_path(&self) -> PathBuf {
        self.cache_dir().join("inspection.json")
    }

    /// Whether the person last wanted light or dark, as the workspace saw
    /// it: from the desktop's setting, or the terminal's background where
    /// the desktop says nothing. Observed again while the workspace runs, so
    /// a cache; it is what the CLI, which never asks, draws an adaptive
    /// theme by.
    pub fn appearance_cache_path(&self) -> PathBuf {
        self.cache_dir().join("appearance")
    }

    /// The changelog of the release the updater last installed, as published
    /// at that release's tag. Observed again whenever it is missing, so it is
    /// a cache and never a record.
    pub fn changelog_cache_path(&self) -> PathBuf {
        self.cache_dir().join("changelog.md")
    }

    /// Cross-invocation cache of registered marketplaces' catalogues (see
    /// `application::marketplace_catalogue`): one checkout per Git
    /// marketplace, so listing what it offers reads a directory instead of
    /// cloning a remote. Reconstructable from the registered source at any
    /// time — never authoritative, hence under `cache_dir()`.
    pub fn marketplace_cache_dir(&self) -> PathBuf {
        self.cache_dir().join("marketplaces")
    }

    /// The runtime tree. Its tenants — `projects/`, which dies with each
    /// project root, and `attachments/` and `packages/`, which die with
    /// what was delivered — outlive every invocation; anything else beneath
    /// it is swept.
    pub fn runtime_dir(&self) -> PathBuf {
        self.root.join("runtime")
    }

    /// Every project UZE has ever projected into, one directory each —
    /// which is also the whole input to `harness_runtime::prune_projections`.
    pub fn runtime_projects_dir(&self) -> PathBuf {
        self.runtime_dir().join("projects")
    }

    /// Everything that may live directly under [`Self::runtime_dir`]; what
    /// is not one of these is unowned, and
    /// `harness_runtime::prune_projections` sweeps it. Built from the same
    /// builders, so a new tenant cannot be swept by being forgotten here.
    ///
    /// `projects` holds one directory per project UZE has projected into,
    /// each swept when its root goes. `attachments` is where integrations
    /// stage, and where earlier releases kept what a harness read, which
    /// their receipts still name until the next delivery retires them;
    /// `packages` is UZE's own extension launcher's copy. No harness reads
    /// either any more, but sweeping them under a receipt that names them
    /// would make that receipt read as missing.
    /// `sessions` holds the context of conversations still running, which a
    /// harness reads on every request: sweeping it took that context away
    /// seconds after the launch that wrote it. `rules` holds which rules
    /// each running session was already given: sweeping it would deliver
    /// them all again on the session's next tool call. `extensions` holds
    /// compiled extension views, programs' scratch and pictures and their
    /// costs, each with its own collector: sweeping the views costs a
    /// compile on the next open. `agents`
    /// holds what each agent reported while it runs: its own collector
    /// keeps it while a project records the agent.
    pub fn runtime_tenants(&self) -> [PathBuf; 8] {
        [
            self.runtime_projects_dir(),
            self.runtime_agents_dir(),
            self.runtime_attachments_dir(),
            self.delivered_packages_dir(),
            self.retired_packages_dir(),
            self.runtime_sessions_dir(),
            self.runtime_rules_dir(),
            self.runtime_extensions_dir(),
        ]
    }

    /// The extensions' corner of the runtime tree: their compiled views,
    /// their programs' scratch and pictures, and what they cost.
    pub fn runtime_extensions_dir(&self) -> PathBuf {
        self.runtime_dir().join("extensions")
    }

    /// Declared extensions as last compiled, one file per digest of an
    /// extension's files. Generated: deleting it costs a compile the next
    /// time the extension is opened, and an entry no extension's files
    /// digest to any more is simply never read again.
    pub fn compiled_extensions_dir(&self) -> PathBuf {
        self.runtime_extensions_dir().join("compiled")
    }

    /// Where an earlier release kept one compiled extension: loose in the
    /// extensions' corner, beside what is not a view.
    pub fn loose_compiled_extension_path(&self, digest: &str) -> PathBuf {
        self.runtime_extensions_dir().join(format!("{digest}.json"))
    }

    /// One compiled extension, by the digest of the files it was compiled
    /// from.
    pub fn compiled_extension_path(&self, digest: &str) -> PathBuf {
        self.compiled_extensions_dir()
            .join(format!("{digest}.json"))
    }

    /// The rules engine's corner of the runtime tree.
    pub fn runtime_rules_dir(&self) -> PathBuf {
        self.runtime_dir().join("rules")
    }

    /// One file per harness session naming the rules the engine already
    /// delivered in it. Generated: deleting it costs at most a rule
    /// delivered twice.
    pub fn rules_sessions_dir(&self) -> PathBuf {
        self.runtime_rules_dir().join("sessions")
    }

    /// Where the PATH shim (`claude`, `codex`, `opencode`, `antigravity`,
    /// …) lives. Never on `PATH` unless the operator has explicitly enabled
    /// runtime integration and added it themselves — UZE does not edit
    /// shell rc files.
    pub fn shims_dir(&self) -> PathBuf {
        self.root.join("shims")
    }

    /// The launcher a harness called `name` is started through, as this
    /// platform names an executable (`claude`, `claude.exe`).
    pub fn shim_path(&self, name: &str) -> PathBuf {
        self.shims_dir()
            .join(uze_platform::executable::file_name(name))
    }

    /// One project's own corner of the runtime tree, keyed by
    /// `harness_runtime::project_id_for` — the parent of every integration's
    /// projection for it, and of the marker naming the root they were all
    /// built for.
    ///
    /// Project-first rather than integration-first because the lifetime is
    /// the project's: everything below shares one answer to "does the root
    /// still exist", so a dead project is one `remove_dir_all` and one
    /// marker to read, not one of each per harness.
    pub fn runtime_project_dir(&self, project_id: &str) -> PathBuf {
        self.runtime_projects_dir().join(project_id)
    }

    /// One agent's context directory: the document composed for its
    /// launch, and whatever its harness's channel needs beside it.
    /// Generated, because every launch composes it again from records.
    pub fn agent_context_dir(&self, project_id: &str, agent: &str) -> PathBuf {
        self.runtime_project_dir(project_id)
            .join("agents")
            .join(agent)
    }

    /// The facts agents and the operator recorded for every project: one
    /// Markdown document each. A record, because a fact deleted is lost.
    pub fn machine_memory_dir(&self) -> PathBuf {
        self.state_dir().join("memory")
    }

    /// Machine facts an agent proposed, kept out of every index until the
    /// operator accepts them.
    pub fn proposed_memory_dir(&self) -> PathBuf {
        self.machine_memory_dir().join("proposed")
    }

    /// The facts recorded for one project, shared by every checkout of it.
    pub fn project_memory_dir(&self, project_id: &str) -> PathBuf {
        self.project_dir(project_id).join("memory")
    }

    /// The lock every write to the memory kept in `dir` holds.
    pub fn memory_lock_path(&self, dir: &Path) -> PathBuf {
        dir.with_extension("lock")
    }

    /// Where an integration whose channel finds the document by
    /// conversation keeps one per conversation, and the pointers to one
    /// (`session::POINTER_EXTENSION`). Machine-wide rather than
    /// per project, because such a harness serves every project from one
    /// process.
    pub fn session_context_dir(&self, integration: &str) -> PathBuf {
        self.runtime_sessions_dir().join(integration)
    }

    /// Every integration's [`Self::session_context_dir`].
    pub fn runtime_sessions_dir(&self) -> PathBuf {
        self.runtime_dir().join("sessions")
    }

    /// Where a project-scoped runtime projection lives for one integration:
    /// a derived, rebuildable cache meant to persist and be safely shared by
    /// concurrent sessions on the same project — never torn down at session
    /// end.
    pub fn runtime_projection_dir(&self, integration: &str, project_id: &str) -> PathBuf {
        self.runtime_project_dir(project_id).join(integration)
    }

    /// Narrows an existing root to this user alone (`0700`; a protected ACL
    /// on Windows). What is under it names every project, branch and agent
    /// on the machine, and the terminal runtime's records carry the
    /// commands and environment its tabs were launched with. A root that is
    /// not there yet is left for [`UzeHome::ensure_layout`] to create.
    pub fn keep_private(&self) -> Result<()> {
        if !self.root.is_dir() {
            return Ok(());
        }
        uze_platform::fs::create_private_dir_all(&self.root).map_err(UzeError::write(&self.root))
    }

    pub fn ensure_layout(&self) -> Result<()> {
        uze_platform::fs::create_private_dir_all(&self.root)
            .map_err(UzeError::write(&self.root))?;
        for directory in [
            self.plugins_dir(),
            self.state_dir(),
            self.cache_dir(),
            self.runtime_dir(),
        ] {
            fs::create_dir_all(&directory).map_err(UzeError::write(directory))?;
        }
        Ok(())
    }

    /// Resolves the root from the environment, refusing the two spellings
    /// that silently make every UZE path relative to the current directory.
    ///
    /// `env::var_os` answers `Some("")` for a variable set to the empty
    /// string — the ordinary result of `export UZE_HOME="$SOMETHING_UNSET"`
    /// in a wrapper script or a CI step — and an empty root makes
    /// `store_dir()` the bare name `store`. A relative value is the same
    /// failure spread over time: the Store, the ledger and the receipts fork
    /// per working directory, each command finding a different machine. An
    /// empty value is read as "not set" because that is what the shell meant
    /// by it; a relative one is an error, because nothing else it could have
    /// meant is plausible. [`UzeHome::at`] stays permissive: a caller naming
    /// a root in code has already decided.
    fn from_values(
        uze_home: Option<std::ffi::OsString>,
        home: Option<std::ffi::OsString>,
    ) -> Result<Self> {
        if let Some(path) = uze_home.filter(|value| !value.is_empty()) {
            return Ok(Self::at(absolute_or_refuse("UZE_HOME", path)?));
        }
        let home = home
            .filter(|value| !value.is_empty())
            .ok_or(UzeError::MissingHomeDirectory)?;
        Ok(Self::at(
            absolute_or_refuse(uze_platform::home::VARIABLE, home)?.join(".uze"),
        ))
    }
}

pub use uze_platform::home::{expand, shorten, user_home};

fn absolute_or_refuse(variable: &'static str, value: std::ffi::OsString) -> Result<PathBuf> {
    let path = PathBuf::from(value);
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(UzeError::RelativeHomeDirectory {
            variable,
            value: path.to_string_lossy().into_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What UZE names to a harness as writable for an agent (its context
    /// directory, its runtime projection) lies outside `state/`, so a
    /// harness sandbox that confines writes keeps the agent from forging
    /// an approval or a task record there (audit WKS-4).
    #[test]
    fn nothing_named_writable_to_a_harness_lies_under_state() {
        let home = UzeHome::at("/uze-home");
        let state = home.state_dir();
        for writable in [
            home.agent_context_dir("project", "agent"),
            home.runtime_projection_dir("claude-code", "project"),
            home.session_context_dir("opencode"),
        ] {
            assert!(!writable.starts_with(&state), "{}", writable.display());
        }
    }

    /// The home is created for this user alone, and one an older build
    /// or a permissive umask left open is narrowed the next time UZE runs.
    // Unix file modes, which Windows does not keep.
    #[cfg(unix)]
    #[test]
    fn the_home_is_this_users_alone() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let scratch = uze_testkit::temp::scratch("home-private");

        let fresh = UzeHome::at(scratch.join("fresh"));
        fresh.ensure_layout().unwrap();
        assert_eq!(mode(fresh.root()), 0o700);

        let open = UzeHome::at(scratch.join("open"));
        fs::create_dir_all(open.root()).unwrap();
        fs::set_permissions(open.root(), fs::Permissions::from_mode(0o755)).unwrap();
        open.keep_private().unwrap();
        assert_eq!(mode(open.root()), 0o700);

        let absent = UzeHome::at(scratch.join("absent"));
        absent.keep_private().unwrap();
        assert!(
            !absent.root().exists(),
            "keeping a home private never creates one"
        );

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn a_packages_sources_name_the_home_and_the_package_they_belong_to() {
        let home = UzeHome::at(absolute("sources-of-a-package"));
        let id = PackageId::from_qualified("flow@ai", Path::new("plugin.json")).unwrap();

        let (found, found_id) = UzeHome::installed_package_of(&home.plugin_dir(&id)).unwrap();

        assert_eq!(found.root(), home.root());
        assert_eq!(found_id, id);
        assert_eq!(
            UzeHome::installed_package_of(&home.root().join("elsewhere").join("ai").join("flow"))
                .map(|(home, _)| home.root().to_path_buf()),
            None
        );
    }

    /// A directory every platform reads as absolute.
    fn absolute(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(name)
    }

    #[test]
    fn explicit_uze_home_wins_over_default_home() {
        let home = UzeHome::from_values(
            Some(absolute("explicit-uze").into()),
            Some(absolute("user-home").into()),
        )
        .unwrap();
        assert_eq!(home.root(), absolute("explicit-uze"));
    }

    #[test]
    fn default_home_is_derived_only_when_uze_home_is_missing() {
        let home = UzeHome::from_values(None, Some(absolute("user-home").into())).unwrap();
        assert_eq!(home.root(), absolute("user-home").join(".uze"));
    }

    /// `export UZE_HOME="$SOMETHING_UNSET"` is how a wrapper script sets a
    /// variable to nothing. It means "not set", never "the directory I
    /// happen to be standing in".
    #[test]
    fn an_empty_uze_home_is_read_as_unset() {
        let home =
            UzeHome::from_values(Some("".into()), Some(absolute("user-home").into())).unwrap();
        assert_eq!(home.root(), absolute("user-home").join(".uze"));
    }

    #[test]
    fn an_empty_home_leaves_no_default_to_derive() {
        assert!(matches!(
            UzeHome::from_values(None, Some("".into())),
            Err(UzeError::MissingHomeDirectory)
        ));
    }

    /// The tier a thing sits in is a promise about what deleting it costs,
    /// and the promise is only worth making if the layout keeps it: every
    /// path UZE owns lands in exactly one tier, and the two rebuildable
    /// ones hold nothing a record needs.
    #[test]
    fn nothing_a_record_needs_sits_in_a_tier_that_can_be_deleted() {
        let home = UzeHome::at("/tmp/uze-tiers");
        // Everything UZE generates for another program to read, and
        // everything it remembered from observing: the two tiers whose
        // deletion costs nothing.
        let rebuildable = [home.runtime_dir(), home.cache_dir()];

        let gsd = uze_contract::Identity::parse("gsd-band@market").unwrap();
        let package = PackageId::from_qualified("forge@market", Path::new("plugin.json")).unwrap();
        let records = [
            home.registry_path(),
            home.marketplaces_path(),
            home.attachments_path(),
            home.undelivered_path(),
            home.client_layout_path(),
            home.provisioning_state_path(),
            home.release_path(),
            home.tasks_path("abc"),
            home.conversation_path("abc", "def"),
            home.prompts_path("abc"),
            home.consent_path(),
            home.launches_path(),
            home.installed_extensions_path(),
            home.extension_store_path(&gsd, Some("abc")),
            home.extension_secrets_set_path(&gsd),
            home.connection_path(&package, "abc"),
            home.connection_secret_path(&package, "abc", "1-access-0"),
        ];
        for record in records {
            assert!(
                record.starts_with(home.state_dir()),
                "a record belongs with the records: {}",
                record.display()
            );
            for tier in &rebuildable {
                assert!(
                    !record.starts_with(tier),
                    "{} is a record and must not sit where deleting costs nothing",
                    record.display()
                );
            }
        }

        // And the things that *are* rebuildable say so by where they are.
        for rebuilt in [
            home.harnesses_cache_path(),
            home.detection_cache_path(),
            home.inspection_cache_path(),
            home.marketplace_cache_dir(),
            home.changelog_cache_path(),
            home.appearance_cache_path(),
            home.logs_dir(),
            home.generated_attachments_dir("claude"),
            home.runtime_project_dir("abc"),
            home.extension_scratch_dir("1"),
            home.agent_reports_path("abc"),
        ] {
            assert!(
                rebuildable.iter().any(|tier| rebuilt.starts_with(tier)),
                "{} is produced or observed again, so it belongs in a tier \
                 that says deleting it costs nothing",
                rebuilt.display()
            );
        }

        // The shims are the one exception, and it is about `PATH`, not
        // about cost: `which claude` reading `~/.uze/shims/claude` says
        // what it is where `~/.uze/runtime/shims/claude` says less.
        assert_eq!(home.shims_dir(), home.root().join("shims"));
    }

    /// A relative root is the same failure spread over time: the same home
    /// resolves to a different tree per working directory.
    #[test]
    fn a_relative_root_is_refused_by_name() {
        assert!(matches!(
            UzeHome::from_values(Some("relative/uze".into()), None),
            Err(UzeError::RelativeHomeDirectory {
                variable: "UZE_HOME",
                ..
            })
        ));
        assert!(matches!(
            UzeHome::from_values(None, Some("user-home".into())),
            Err(UzeError::RelativeHomeDirectory {
                variable: uze_platform::home::VARIABLE,
                ..
            })
        ));
    }
}
