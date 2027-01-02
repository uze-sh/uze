//! The command line's grammar: every command, flag and argument clap parses.

use crate::*;

#[derive(Debug, Parser)]
#[command(
    name = "uze",
    version = uze::version::displayed(),
    about = env!("CARGO_PKG_DESCRIPTION"),
    after_help = "Scope: a project is the nearest agents.yaml, repository root or AGENTS.md. \
                  Project verbs maintain this project's agents.yaml when one is here, and \
                  act on this machine only when there is none — they always say which they \
                  touched. -m states machine scope on the verbs that have two.\n\n\
                  Documentation: https://uze.sh/docs",
    styles = progress::clap_styles()
)]
pub(crate) struct Cli {
    /// Show everything a report leaves out by default
    #[arg(long, global = true)]
    pub(crate) verbose: bool,
    /// Print nothing but warnings and errors
    #[arg(short, long, global = true, conflicts_with = "verbose")]
    pub(crate) quiet: bool,
    /// When to colour the output
    #[arg(long, global = true, value_enum, default_value_t = progress::ColorChoice::Auto, value_name = "WHEN")]
    pub(crate) color: progress::ColorChoice,
    #[command(subcommand)]
    pub(crate) command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Add a plugin from its marketplace
    ///
    /// The package is installed on this machine and, inside a project,
    /// declared in agents.yaml — `-m` installs and declares nothing. A
    /// package is never added from a direct path or Git URL — the
    /// marketplace is the product's provenance contract (see ADR-019).
    /// `uze <plugin>@<market>` is the same command.
    Add(AddArgs),
    /// Install what this project declares
    ///
    /// Every plugin agents.yaml declares and this machine lacks is
    /// installed, at the `ref:` declared — for the project here, or the one
    /// whose root directory is given. A plugin already here is left at the
    /// revision it is: `uze update` moves it, and `uze add` adds one.
    #[command(visible_alias = "i")]
    Install {
        /// A project's root directory; omitted, the project here
        #[arg(value_name = "PATH")]
        project: Option<String>,
        /// Authorize executable capabilities
        #[arg(long)]
        trust: bool,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Move this project's plugins to where its declared refs point now
    ///
    /// The plugins agents.yaml declares move to what their `ref:` names: the
    /// end of a branch, or the tag or commit it holds them at. Outside a project — or with `-m` — every package
    /// installed on this machine is re-resolved from its own source.
    Update {
        /// One package. Omit to update what the manifest declares.
        #[arg(value_parser = typed_name)]
        plugin: Option<String>,
        path: Option<PathBuf>,
        /// Authorize executable capabilities
        #[arg(long)]
        trust: bool,
        /// Machine scope: re-resolve installed packages, touching no
        /// project file
        #[arg(short = 'm', long)]
        machine: bool,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Undeclare a package from this project, or remove it from this
    /// machine with `-m`
    ///
    /// Removing undeclares: the bytes stay, because other projects share
    /// them. `-m` is the machine removal, subject to the same lifecycle and
    /// drift safety. Neither is implied by the other.
    Remove {
        #[arg(value_parser = typed_name)]
        plugin: String,
        /// Remove from this machine instead of undeclaring
        #[arg(short = 'm', long)]
        machine: bool,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Inspect one installed package's delivery
    ///
    /// What each harness receives of it: the route, the name every
    /// capability is exposed under, where it lands, and what it loses.
    /// Computed from local state alone, attaching nothing.
    Inspect {
        #[arg(value_parser = typed_name)]
        plugin: String,
        /// Only this harness, by the name `uze doctor` shows or its id
        #[arg(long)]
        harness: Option<String>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Show this project's environment, or this machine's with `-m`
    Status {
        path: Option<PathBuf>,
        /// The machine read model: packages installed, from where, and
        /// their freshness — the project's own report otherwise
        #[arg(short = 'm', long)]
        machine: bool,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Configure this machine: appearance, icons, notifications
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Manage where plugins and extensions come from
    Market {
        #[command(subcommand)]
        action: MarketAction,
    },
    /// Share a team's plugins and projects, and have them here
    ///
    /// A dots is a Git repository in ~/.uze/dots that declares the plugins
    /// and the projects a team has in common, in dots.yaml. Committing,
    /// pulling and pushing it is Git's. In its directory `uze add`,
    /// `remove`, `install`, `update` and `status` act on it.
    Dots {
        #[command(subcommand)]
        action: DotsAction,
    },
    /// Run diagnostics
    ///
    /// Every check of uze's own state on this machine, and what it already
    /// put back on its own. `--repair` also puts back what needs more than
    /// that: package bytes from where they came from, a marketplace
    /// registered elsewhere, a stale workspace endpoint and the agents'
    /// launchers. It never writes over what you changed, and never deletes
    /// what it does not know: a record it set aside is kept until you pass
    /// `--discard-leftovers`. It exits 1 when something is left for you,
    /// and 2 when only the network is missing.
    Doctor {
        /// Put back what uze can of its own state, then check again
        #[arg(long)]
        repair: bool,
        /// With --repair, also delete the records set aside and the
        /// versions a failed restore kept
        #[arg(long, requires = "repair")]
        discard_leftovers: bool,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Show what uze uses on this machine
    ///
    /// The CPU, memory and processes of everything the workspace runs, the
    /// disk the checkouts uze made and its home hold, and how long the
    /// workspace has been up. CPU is the machine's share, sampled over one
    /// second.
    Usage {
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Replace the uze binary with the latest release (not plugins)
    ///
    /// Only a uze placed by the install script is replaced; any other says
    /// how it was installed and is left to that.
    Upgrade {
        /// Internal: the release check a CLI command hands to a detached
        /// process of its own once the last answer has gone stale (see
        /// `uze::self_update`). Silent, and bound by `UZE_AUTOUPDATE`.
        #[arg(long, hide = true)]
        background: bool,
    },
    /// Take uze off this machine
    ///
    /// By default the program goes: the binary, the workspace's links and
    /// what uze generated, while every plugin it delivered keeps working
    /// and a reinstall picks up where it stopped. `--purge` also uninstalls
    /// every plugin it delivered and removes ~/.uze. The plan is shown
    /// first, and nothing changes until it is confirmed. A purge stops when
    /// a dots holds work that was not committed or not pushed.
    Uninstall {
        /// Act without asking
        #[arg(long)]
        yes: bool,
        /// Remove every trace, the delivered plugins included
        #[arg(long)]
        purge: bool,
        /// Lose what your dots hold and nobody else has
        #[arg(long, requires = "purge")]
        force: bool,
    },
    /// Provision harness integrations, or inspect their readiness
    Setup {
        /// Harness ids to provision. Omit to provision every registered harness.
        #[arg(value_name = "HARNESS", num_args = 0..)]
        arguments: Vec<String>,
    },
    /// Open the terminal workspace where your agents run
    ///
    /// Its sessions belong to a local server, so closing the workspace stops
    /// no agent. Run inside one of its own panes, it opens a space for this
    /// directory in the workspace already running.
    Workspace {
        #[command(subcommand)]
        action: Option<WorkspaceAction>,
        /// Internal: a client restarted into an installed release, which
        /// lands where the one it replaced left off rather than in a space
        /// for its directory. Written by the release being replaced, so
        /// every later release must keep reading it.
        #[arg(long, hide = true)]
        resumed: bool,
    },
    /// The workspace's local server, spelled apart from `workspace` because
    /// the client that spawns it may be an older build than the binary now
    /// on disk: a running client that self-updated still starts its server
    /// with the words it was built with.
    #[command(hide = true)]
    Terminal {
        #[command(subcommand)]
        action: TerminalAction,
    },
    /// Runs a project's plain setup or gate line in the portable shell, the
    /// same on every platform; started only by the workspace, under its
    /// own timeout and process group.
    #[command(hide = true)]
    Shell {
        /// The line, as `agents.yaml` spells it
        #[arg(short = 'c', allow_hyphen_values = true)]
        command: String,
    },
    /// Applies a confinement to this process and becomes the program after
    /// `--`; the helper a confined program runs through, answered in `main`
    /// before anything else (`cli::confine`).
    #[command(name = "__confine", hide = true)]
    Confine {
        /// The confinement, as JSON
        confinement: String,
        #[arg(last = true, required = true)]
        program: Vec<std::ffi::OsString>,
    },
    /// The agent's own surface: what an agent calls to take part in the
    /// project it works in. Only `work` needs an agent `uze workspace`
    /// launched; `context`, `market`, `plugin`, `artifacts` and `rules` answer any
    /// agent, however it was started. Hidden from this help on purpose — its
    /// audience reads the instruction text UZE projects into the project,
    /// not `uze --help`.
    #[command(hide = true)]
    Agent {
        #[command(subcommand)]
        action: AgentAction,
    },
    /// Reached only when the first argument matches none of the built-ins
    /// above — `clap`'s own generated matcher tries every named variant
    /// first, so this is the *sole* place `<plugin>@<market>` project
    /// shorthand is recognized, with one formal precedence rule (see
    /// `docs/adr/019-explicit-project-machine-boundary-in-cli-command-grammar.md`):
    /// no built-in name anywhere in this tree contains `@`, and the
    /// shorthand grammar requires it, so a first argument's
    /// shorthand-or-not classification is a single lexical fact, not a
    /// hand-maintained priority list.
    #[command(external_subcommand)]
    External(Vec<String>),
}

#[derive(Debug, Subcommand)]
pub(crate) enum AgentAction {
    /// The work this agent is doing — the checkout under .worktrees/, the
    /// branch a reviewer sees, the label an operator reads. Only for an
    /// agent `uze workspace` launched
    Work {
        #[command(subcommand)]
        action: AgentWorkAction,
    },
    /// The facts kept for later agents, on any harness: this project's,
    /// and with `-m` the machine's
    Memory {
        #[command(subcommand)]
        action: AgentMemoryAction,
    },
    /// The diagrams this project declares under `workspace.artifacts`
    Artifacts {
        #[command(subcommand)]
        action: AgentArtifactsAction,
    },
    /// The rules this checkout keeps under .agents/rules, and whether each
    /// one is deliverable
    Rules {
        #[command(subcommand)]
        action: AgentRulesAction,
    },
    /// This project's context (AGENTS.md) — what it declares, what
    /// reconciling it would write, and writing it
    Context {
        #[command(subcommand)]
        action: ContextAction,
    },
    /// Authoring: a marketplace, a plugin inside one, and the offline
    /// check that answers before any install does. Machine-scoped
    /// throughout.
    Market {
        #[command(subcommand)]
        action: AgentMarketAction,
    },
    /// Authoring: a plugin inside a marketplace, and its offline check
    Plugin {
        #[command(subcommand)]
        action: AgentPluginAction,
    },
    /// Authoring: an extension inside a marketplace, its offline check and
    /// its language server
    Extension {
        #[command(subcommand)]
        action: AgentExtensionAction,
    },
    /// Say what this agent is doing, for the workspace to draw: a turn
    /// started or finished, a tool called, an approval asked. Only for an
    /// agent `uze workspace` launched; it never fails a harness's hook
    Report {
        /// One of session.started, turn.started, turn.finished,
        /// tool.started, tool.finished, approval.asked, approval.resolved
        event: String,
        /// The tool called, for a tool event
        #[arg(long)]
        tool: Option<String>,
        /// The path the tool worked on, when it has one
        #[arg(long)]
        path: Option<String>,
        /// The harness's id for the call, pairing its start and end
        #[arg(long)]
        call: Option<String>,
        /// How it ended: ok, error, denied
        #[arg(long)]
        outcome: Option<String>,
        /// Read the harness's own description of the event, as JSON, from
        /// standard input: the tool's name, path and call id are taken from
        /// it
        #[arg(long)]
        hook_input: bool,
        /// The harness's description of the event, as JSON, when it passes
        /// one as an argument rather than on standard input
        payload: Option<String>,
    },
    /// The review the operator sent you: read its comments, and answer
    /// each one where it was asked
    Review {
        #[command(subcommand)]
        action: AgentReviewAction,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum AgentReviewAction {
    /// Print every review comment sent to you and not yet answered: its
    /// file and lines, the lines quoted, and what the operator wrote
    Show,
    /// Answer one comment, by the `<send>/<n>` `show` printed for it
    Reply {
        /// The comment, as `<send>/<n>`
        comment: String,
        /// What you did about it, or why not
        answer: String,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum AgentMarketAction {
    /// Create a marketplace — the project's own with `--local`, or one
    /// with a checkout of its own via `--at`
    ///
    /// With `--local`, the project is itself the marketplace:
    /// `marketplace.json` at its root, plugins in `--plugins-dir` (default
    /// `plugins/`) — no Git touched, no commit made, the project's own
    /// flow carries them. With `--at <dir>`, the marketplace is a Git
    /// repository born there, committed with the machine's Git identity,
    /// and registered linked so installs read its working tree.
    Create {
        name: String,
        /// The project's own marketplace: the project the command runs in
        /// is it
        #[arg(long, conflicts_with = "at")]
        local: bool,
        /// Where a standalone marketplace lives — its own Git repository
        #[arg(long)]
        at: Option<PathBuf>,
        /// The project's plugins directory (local only)
        #[arg(long, default_value = "plugins", conflicts_with = "at")]
        plugins_dir: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Validate an authored marketplace and every plugin it names
    Check {
        path: PathBuf,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum AgentPluginAction {
    /// Create one plugin inside a linked marketplace
    Create {
        name: String,
        /// The marketplace the plugin is authored into; linked, or
        /// registered from a local path
        #[arg(long, value_parser = typed_name)]
        market: String,
        #[arg(long)]
        description: Option<String>,
        /// What kind of work the plugin is for (productivity, development,
        /// security, ...), written to its marketplace entry
        #[arg(long)]
        category: Option<String>,
        /// Also scaffold a portable hooks.json and its handler stub
        #[arg(long)]
        hook: bool,
        /// Also scaffold an mcp.json with one server stub
        #[arg(long)]
        mcp: bool,
        /// Also scaffold an agents/<name>.md definition stub
        #[arg(long)]
        agent: bool,
        /// Retired: refused with the way a plugin speaks to every agent now,
        /// an `always_on` rule under `--rules`
        #[arg(long, hide = true)]
        instructions: bool,
        /// Also scaffold rules/ with one example rule, copied into the
        /// checkout of every project that declares the plugin
        #[arg(long)]
        rules: bool,
        /// Retired: refused with the verb that scaffolds one
        #[arg(long, hide = true, value_name = "ID")]
        extension: Option<String>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Validate an authored plugin offline — the same parsers the install
    /// would run
    Check {
        path: PathBuf,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum AgentExtensionAction {
    /// Create one extension inside a linked marketplace: a manifest
    /// declaring a view and a sidebar section, the view they draw, its
    /// fixture and a test
    Create {
        id: String,
        /// The marketplace the extension is authored into; linked, or
        /// registered from a local path
        #[arg(long, value_parser = typed_name)]
        market: String,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Validate an authored extension offline — compiled as the install
    /// would, bound to its fixtures and put through its tests
    Check {
        path: PathBuf,
        /// Write each snapshot that is missing or differs, instead of
        /// failing on it
        #[arg(long)]
        update_snapshots: bool,
        /// Run its scripts in the engine against a checkout, and draw its
        /// tests from what they answer
        #[arg(long)]
        run: bool,
        /// The checkout `--run` reads; the one this is run in by default
        #[arg(long, value_name = "PATH", requires = "run")]
        checkout: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Serve an editor completion, hover and the check's diagnostics for
    /// extension files, over stdio (the Language Server Protocol)
    Lsp,
}

#[derive(Debug, Subcommand)]
pub(crate) enum AgentWorkAction {
    /// Name the work being done, as `<type>/<subject>`
    Name {
        /// The proposed name, judged against the project's vocabulary
        name: String,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Give a subagent a checkout of its own, cut from this agent's commit;
    /// prints its path alone
    Split {
        /// One word naming what the subagent works on
        topic: String,
    },
    /// Bring a subagent's commits onto this agent's branch, and give its
    /// checkout back
    Join {
        /// The topic the subagent's checkout was split for
        topic: String,
    },
    /// This agent's subagents' checkouts: topic, path, branch, state, and
    /// commits this agent's branch lacks
    List {
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum AgentMemoryAction {
    /// Keep a fact, or replace one of the same name; the fact itself is
    /// read from stdin
    Remember {
        /// A short kebab-case name, unique in its scope
        name: String,
        /// feedback, user, project or reference
        #[arg(long = "type", value_parser = ["feedback", "user", "project", "reference"])]
        kind: String,
        /// One line saying what the fact is about, which every agent's
        /// index lists
        #[arg(long)]
        description: String,
        /// A fact that holds in every project: from an agent, a proposal
        /// the operator accepts first
        #[arg(short = 'm', long)]
        machine: bool,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Remove a fact
    Forget {
        name: String,
        #[arg(short = 'm', long)]
        machine: bool,
    },
    /// Every fact kept here, with where it lives and who wrote it; given
    /// words, the facts holding any of them, with where each was found
    List {
        /// Words to look for in each fact's name, description and body
        words: Vec<String>,
        /// Only facts of this kind
        #[arg(long, value_parser = ["feedback", "user", "project", "reference"])]
        kind: Option<String>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// One fact in full, with the facts it links to and those linking to it
    Show {
        name: String,
        #[arg(short = 'm', long)]
        machine: bool,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum AgentArtifactsAction {
    /// Draw every declared diagram and say what that found
    Check {
        /// The project to check; the working directory by default
        path: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum AgentRulesAction {
    /// Validate every file under .agents/rules, offline
    Check {
        /// Any path inside the checkout to check; the working directory by
        /// default
        path: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum WorkspaceAction {
    /// Stop this workspace's server and every process in it
    Stop,
    /// Approve the commands this project's agents.yaml runs
    ///
    /// `setup` runs in every checkout the workspace prepares and `gate`
    /// before any work is delivered, with your permissions. Until you have
    /// read them and said yes, checkouts are placed without setup and
    /// nothing is delivered. Shows the exact lines and asks; an edit to any
    /// of them asks again. Only a person at a terminal can answer.
    Allow {
        /// Project directory. Defaults to the current directory.
        path: Option<PathBuf>,
    },
    /// Withdraw this project's approval of its commands
    Revoke {
        /// Project directory. Defaults to the current directory.
        path: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum TerminalAction {
    /// Local server entry point; started only by the workspace runtime
    Serve {
        /// The project the first space's shell stands in, when nothing is
        /// persisted
        #[arg(long)]
        project: PathBuf,
        /// The colours a pane's program is told until a client attaches,
        /// as the client starting this server draws them
        #[arg(long)]
        palette: Option<String>,
    },
    /// A pane's program, run inside its group; started only by the server
    HostPane {
        /// The group the program joins before it starts
        group: String,
        /// The program and its arguments
        #[arg(last = true, required = true)]
        program: Vec<std::ffi::OsString>,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum ContextAction {
    /// Read the current context without writing.
    ///
    /// Read-only: what does this project's context currently look like?
    /// Never writes anything, in any state.
    Inspect {
        /// Project directory. Defaults to the current directory.
        path: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Preview reconciliation without writing.
    ///
    /// Read-only: exactly what would `reconcile` change here? Never writes
    /// anything.
    Plan {
        path: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Apply the project context plan.
    ///
    /// Writes: composes every installed package's contribution into this
    /// project's AGENTS.md, and reconciles the harness bridges it implies.
    Reconcile {
        path: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum DotsAction {
    /// Make a dots, declaring the project here if there is one
    ///
    /// Nothing is committed, and the project is left as it is.
    Init {
        name: String,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Bring a dots somebody shared
    ///
    /// Clones it into ~/.uze/dots, installs the plugins it declares and
    /// clones its projects into FOLDER. A clone you have already is used
    /// where it is.
    Add {
        /// Its Git address
        git: String,
        /// Where its projects are cloned; omitted, a folder named after it
        folder: Option<PathBuf>,
        /// Call it something else on this machine
        #[arg(long)]
        name: Option<String>,
        /// Authorize executable capabilities
        #[arg(long)]
        trust: bool,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// List the dots of this machine and where their projects are
    List {
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Declare the projects of a dots
    Project {
        #[command(subcommand)]
        action: DotsProjectAction,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum DotsProjectAction {
    /// Declare one more project
    ///
    /// A directory is a clone you have, used where it is. An address is
    /// cloned beside the other projects.
    Add {
        /// A clone's directory, or a Git address
        #[arg(value_name = "GIT|DIRECTORY")]
        what: String,
        /// The dots; omitted, the one this directory belongs to
        #[arg(long, value_name = "NAME")]
        dots: Option<String>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum MarketAction {
    /// Add a marketplace discovery source (local path or https://...).
    Add { source: String },
    /// List registered marketplaces (including embedded uze).
    List {
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Take a marketplace and everything it delivered off this machine
    ///
    /// Every package the Store holds from it is removed first, each through
    /// the same teardown a per-package removal runs; a package whose
    /// teardown is blocked keeps the marketplace registered, named in the
    /// answer.
    Remove {
        #[arg(value_parser = typed_name)]
        name: String,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Read a marketplace from a checkout on this machine you develop.
    ///
    /// Machine scope: nothing is written into any project's files, and the
    /// project keeps declaring the remote. While a marketplace is linked
    /// its plugins follow your working tree — ignored files excluded — and
    /// only this machine reads it there: a project goes on naming the
    /// marketplace's source, which is what a collaborator can reach.
    Link {
        #[arg(value_parser = typed_name)]
        name: String,
        checkout: PathBuf,
    },
    /// Stop reading a marketplace from a checkout.
    Unlink {
        #[arg(value_parser = typed_name)]
        name: String,
    },
    /// The hosts `owner/repo` and `alias:owner/repo` resolve against.
    ///
    /// With no argument, lists them. With an alias, makes it the default.
    /// With an alias and an https:// URL, defines it. With `--remove`,
    /// removes an alias you defined. Only what you type is resolved through
    /// these: a project records full URLs, so no project needs your aliases.
    Host {
        alias: Option<String>,
        base: Option<String>,
        #[arg(long, requires = "alias", conflicts_with = "base")]
        remove: bool,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Inspect one marketplace's own source, and how much it offers.
    ///
    /// Distinct from inspecting one plugin within a marketplace
    /// (`uze inspect <plugin>`).
    Inspect {
        #[arg(value_parser = typed_name)]
        name: String,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum ConfigAction {
    /// The themes this machine draws with
    Theme {
        /// Omitted, the themes this machine can draw with
        #[command(subcommand)]
        action: Option<ConfigThemeAction>,
    },
    /// The glyph sets UZE carries, or the one to draw with. Chosen apart
    /// from the palette: which marks your terminal can draw is a fact about
    /// the font you installed, not about which colours you like today.
    Icons {
        set: Option<String>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Workspace: its built-in extensions and whether each is offered, or
    /// `<id> on|off` to switch one
    Extension {
        /// `review`, `code`, `architect`, `spec` or `bits`; omitted,
        /// every extension
        id: Option<String>,
        /// `on` or `off`; omitted, the choice in force
        state: Option<String>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Workspace: which finished agent turns ring, or `test` to hear one now
    Notification {
        /// `on`, `off` or `silent`; omitted, the choice in force
        state: Option<String>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum ConfigThemeAction {
    /// List the themes this machine can draw with, marking the active one
    List {
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Draw in this theme, from now on, in both the CLI and the TUI.
    /// `adaptive` follows the system: light or dark, as the desktop is set
    Set {
        id: String,
        /// With `adaptive`: the theme to draw in while the system is light
        #[arg(long, value_name = "THEME")]
        light: Option<String>,
        /// With `adaptive`: the theme to draw in while the system is dark
        #[arg(long, value_name = "THEME")]
        dark: Option<String>,
    },
    /// Show a theme's resolved colours and glyphs, and anything its file
    /// got wrong. The active one by default.
    Show {
        id: Option<String>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum OutputFormat {
    Text,
    Json,
}

/// One plugin and how it is added: what `uze add` and the
/// `uze <plugin>@<market>` shorthand both take.
#[derive(Debug, clap::Args)]
pub(crate) struct AddArgs {
    /// `<plugin>@<market>`
    #[arg(value_name = "PLUGIN@MARKET")]
    pub(crate) spec: String,
    /// Authorize executable capabilities
    #[arg(long)]
    pub(crate) trust: bool,
    /// Machine scope: install the package and declare nothing, project or
    /// not. Either way, the rules it ships apply in every project outside a
    /// dots
    #[arg(short = 'm', long)]
    pub(crate) machine: bool,
    /// If the package's bare name is already active from a different
    /// marketplace, install this one under `NAME` instead, so both stay
    /// active side by side. Conflicts with `--replace`.
    #[arg(long, conflicts_with = "replace", value_parser = typed_name)]
    pub(crate) alias: Option<String>,
    /// If the package's bare name is already active from a different
    /// marketplace, remove that one first (once safe to) and let this
    /// install claim the name.
    #[arg(long)]
    pub(crate) replace: bool,
    #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
    pub(crate) format: OutputFormat,
}

/// `uze <plugin>@<market>` — `uze add` without its verb, and the sole
/// consumer of `Command::External`. A real `clap::Parser`, not a
/// hand-rolled loop: an unrecognized flag here is rejected by `clap`
/// itself (`try_parse_from` returns an `Err` this binary's caller turns
/// into `clap`'s own formatted error + exit), not silently ignored, and
/// `uze <plugin>@<market> --help` works for free.
#[derive(Debug, Parser)]
#[command(name = "uze", about = "Add a plugin from its marketplace")]
pub(crate) struct ShorthandArgs {
    #[command(flatten)]
    pub(crate) add: AddArgs,
    /// Show delivery evidence and full attachment details
    #[arg(long)]
    pub(crate) verbose: bool,
}
