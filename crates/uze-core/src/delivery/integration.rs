//! Harness-agnostic integration and managed-attachment contracts.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    error::Result,
    exposure::{ExposureMechanism, ExposurePlan, PackageExposurePlan},
    flag_catalog::FlagCatalog,
    harness_runtime::{HarnessRuntimeContribution, RuntimeContext},
    home::UzeHome,
    project_context::AgentsDirectoryResource,
    provisioning::ProvisionStatus,
    router::HarnessCapabilities,
    session::{ConversationDigest, SessionId},
    state,
    store::StoredPackage,
};

pub use crate::exposure::ManagedArtifact;

/// The resource identity of a package's build receipt: one per package and
/// harness, owning the build directory in that harness's vendor store. Its
/// own identity, so it is never read as the receipt of the vendor install
/// (which carries none) nor as a capability's.
pub const BUILD_IDENTITY: &str = "build";

/// The `IntegrationOwned` kind of a build receipt.
pub const BUILD_KIND: &str = "build";

/// What a package's build is rendered from besides its bytes.
#[derive(Clone, Copy, Debug)]
pub struct BuildInputs<'a> {
    /// The package's recorded digest: part of the build key.
    pub digest: &'a str,
    /// Whether its bytes came from a checkout the operator develops in
    /// (`uze market link`) rather than the commit its marketplace resolved to.
    pub linked: bool,
}

/// Whether `receipt` owns a package's build rather than something a harness
/// was handed from it. A build is attached before everything that names it
/// and detached after.
pub fn is_build_receipt(receipt: &AttachmentReceipt) -> bool {
    receipt.resource_identity.as_deref() == Some(BUILD_IDENTITY)
}

/// Stable receipt for one harness-owned side effect. The ledger persists this
/// intent; every destructive operation still asks the integration to inspect
/// the real harness state first.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AttachmentReceipt {
    pub package_id: String,
    pub resource_identity: Option<String>,
    pub integration: String,
    pub artifact: ManagedArtifact,
}

impl AttachmentReceipt {
    /// A name for this attachment, for something that has to key on one.
    ///
    /// Derived rather than stored. The ledger used to key its receipts by
    /// this very string, which made it a second copy of three fields — and
    /// an unsplittable one, since a resource identity carries colons of its
    /// own. As a cache key none of that matters: nothing parses it, and it
    /// only has to differ when the attachment does.
    pub fn cache_key(&self) -> String {
        match &self.resource_identity {
            Some(identity) => format!("{}:{}:{identity}", self.package_id, self.integration),
            None => format!("{}:{}:package", self.package_id, self.integration),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AttachmentState {
    Matched,
    Missing,
    Drifted,
    Conflict,
    Blocked,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AttachmentInspection {
    pub state: AttachmentState,
    pub reason: String,
}

/// One capability a harness would not load although UZE delivered it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct UnreadableDelivery {
    /// The capability's resource identity.
    pub capability: String,
    pub reason: String,
}

/// One capability the harness holds back until the operator acts in it — a
/// review, a trust decision — although UZE delivered it and its receipt
/// inspects as matched. The receipt answers whether UZE owns the artifact;
/// this answers whether the harness will use it yet.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct HeldBack {
    /// The capability's resource identity.
    pub capability: String,
    /// What the operator does in the harness for it to be used.
    pub action: String,
}

/// Where a harness keeps worktrees of its own.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorktreePlace {
    /// A directory relative to any checkout of the project.
    InCheckout(&'static str),
    /// A directory of the harness's own, outside every project.
    Outside(std::path::PathBuf),
}

/// Read-only detection of a harness binary. No side effects.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct HarnessDetection {
    pub present: bool,
    pub version: Option<String>,
}

impl HarnessDetection {
    /// Whether the detected version is older than `minimum`. A version that
    /// cannot be read as dotted numbers meets the floor: a vendor changing
    /// its `--version` line must never block anyone.
    pub fn is_below(&self, minimum: &str) -> bool {
        match (self.version.as_deref().and_then(dotted), dotted(minimum)) {
            (Some(found), Some(minimum)) => {
                let width = found.len().max(minimum.len());
                let pad = |parts: Vec<u64>| {
                    let mut parts = parts;
                    parts.resize(width, 0);
                    parts
                };
                pad(found) < pad(minimum)
            }
            _ => false,
        }
    }
}

/// `v2.0.24`, `0.162.1`, `1.3.4-beta` → their leading dotted numbers.
fn dotted(version: &str) -> Option<Vec<u64>> {
    let numeric: String = version
        .trim_start_matches('v')
        .chars()
        .take_while(|character| character.is_ascii_digit() || *character == '.')
        .collect();
    let parts = numeric
        .split('.')
        .map(str::parse)
        .collect::<std::result::Result<Vec<u64>, _>>()
        .ok()?;
    (!parts.is_empty()).then_some(parts)
}

/// Diagnosable, machine-level integration status for `uze doctor`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IntegrationStatus {
    NotConfigured,
    InstalledUnverified,
    InstalledVerified,
}

/// Whether an integration's derived view of the installed package set is
/// currently in place. `NotApplicable` is the honest default: most
/// integrations publish no such view at all.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE", tag = "state", content = "reason")]
pub enum PublicationStatus {
    NotApplicable,
    Published,
    /// The package set is installed but the harness cannot see it. Actionable
    /// by re-running the publication, never by reinstalling the package.
    Unpublished(String),
}

/// A kind of registration UZE asks a harness to keep on its behalf, about
/// UZE itself rather than about one package. Every kind has a health check
/// (`every_owned_path_has_a_health_check`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VendorRegistrationKind {
    /// The marketplace a harness installs UZE's plugins from: its vendor
    /// store.
    Marketplace,
}

impl VendorRegistrationKind {
    pub const ALL: [VendorRegistrationKind; 1] = [VendorRegistrationKind::Marketplace];
}

/// How a registration may be read: what the cost of the read allows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegistrationRead {
    /// The harness's own record, read as a file and never by starting the
    /// harness: what a plain `doctor` may afford. A harness whose record
    /// says nothing readable answers nothing.
    Recorded,
    /// What the harness answers now, its CLI included: what a repair plans
    /// from.
    Live,
}

/// One registration UZE asked a harness to keep, as the harness has it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct VendorRegistration {
    pub kind: VendorRegistrationKind,
    pub name: String,
    /// Where UZE keeps what the registration names.
    pub expected: std::path::PathBuf,
    /// Where the harness has it registered; `None` when it has no
    /// registration of that name.
    pub registered: Option<std::path::PathBuf>,
}

impl VendorRegistration {
    /// Registered, and somewhere other than where UZE keeps it.
    pub fn misplaced(&self) -> bool {
        self.registered
            .as_ref()
            .is_some_and(|registered| registered != &self.expected)
    }
}

/// How an integration's harness consumes a project's shared `AGENTS.md`
/// context — the delivery half of the Context Manager's per-harness model
/// (`agent context inspect|plan|reconcile`). The Core only defines the
/// vocabulary; which harness has which delivery is each integration's own
/// declaration, never the Application's.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContextDelivery {
    /// Reads the shared `AGENTS.md` directly; UZE maintains no artifact and
    /// writes nothing for this harness. `files` names any *additional*
    /// native context files the harness reads (e.g. a hand-written vendor
    /// instructions file), observed for portability reporting only — never
    /// written by UZE.
    Native { files: &'static [&'static str] },
    /// Reads the shared `AGENTS.md` itself, beside its own native file
    /// `file_name`. Earlier releases wrote an `@AGENTS.md` bridge region
    /// into that file while a package contributed to `AGENTS.md`; nothing
    /// writes one any more, and the retired-regions cleanup takes a
    /// leftover one out.
    Bridge { file_name: &'static str },
    /// No project-context delivery is modeled for this harness; `context`
    /// commands never report it.
    None,
}

/// How a harness lets a conversation be picked up again.
///
/// Declared, never assumed: a harness UZE has no mechanism for says so, and
/// its agents start fresh with the reason stated, rather than quietly
/// looking like they carried something over.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionContinuity {
    /// UZE names the conversation at launch and resumes by the same name.
    /// The identifier is known before the process starts, so nothing has to
    /// be read back and no vendor record is ever parsed.
    Assigned,
    /// The harness names its own conversation; UZE reads the name back from
    /// that harness's records afterwards.
    Observed,
    /// No mechanism UZE can drive.
    Unsupported,
}

/// How an agent UZE launched receives the context UZE composed for it:
/// placed before the model the way `AGENTS.md` is, never shown as a turn
/// the operator did not type, and given again on a resume.
///
/// Declared per integration from what the Lab measured against the real
/// binary (`experiments/<vendor>/agent-context`), never assumed: the
/// default is the visible first turn, which only a briefing ever takes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContextChannel {
    /// An instructions file in a directory the launch adds, read again by
    /// the harness on every launch.
    Directory,
    /// A hook given to this process only, whose handler prints the
    /// composed document.
    LaunchHook,
    /// A plugin installed once, which finds the document by the
    /// conversation UZE assigned the launch.
    SessionPlugin,
    /// No invisible channel: a briefing is pointed at by one first turn,
    /// and nothing else is delivered.
    FirstTurn,
}

impl ContextChannel {
    /// Whether this is the visible fallback rather than a channel.
    pub fn is_degraded(self) -> bool {
        self == Self::FirstTurn
    }
}

/// One launch's composed context, as a channel delivers it.
pub struct AgentContext<'a> {
    /// The agent's own context directory, which the channel may write into
    /// and add to the launch.
    pub dir: &'a Path,
    /// The composed document inside `dir`.
    pub file: &'a Path,
    /// What the document holds.
    pub text: &'a str,
    /// The document's opening part: the workspace's instructions for this
    /// launch, with their lead, or empty. For a channel that carries
    /// instructions apart from notes.
    pub instructions: &'a str,
    /// The rest of the document: the notes under their own preamble, or
    /// `None` when there are none.
    pub notes: Option<&'a str>,
    /// The root of the checkout the agent was launched in, spelled as the
    /// launch's working directory spells it.
    pub checkout: &'a Path,
    /// A path in space UZE owns that sorts after the checkout's own path,
    /// which a channel may make a link to `dir`: what it names when its
    /// harness takes the first of its workspace paths, in sorted order, as
    /// the directory the agent works in. Nothing is there until a channel
    /// links it.
    pub link: &'a Path,
    /// Unique to this launch, for a channel that must give the document
    /// once per process rather than once per model call.
    pub launch: &'a str,
    /// The conversation this launch starts or resumes, when UZE knows it
    /// before the process does.
    pub session: Option<&'a SessionId>,
    /// The rules the launch carries, for a harness that answers
    /// [`IntegrationPort::takes_rules_with_the_launch`]; `None` when there
    /// are none to carry.
    pub rules: Option<&'a LaunchRules>,
}

/// The rules one launch carries to a harness that asks the rules engine for
/// none.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LaunchRules {
    /// The always-on and on-demand rules the checkout is handed from outside
    /// it, in order.
    pub carried: Vec<CarriedRule>,
    /// Whether a rule applies by glob there, the checkout's own included.
    pub by_glob: bool,
}

/// One rule kept outside the checkout.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CarriedRule {
    /// The dots or the plugin it is from, by name.
    pub from: String,
    pub file: std::path::PathBuf,
}

/// What a reporter is built from.
pub struct ReporterContext<'a> {
    /// The `uze` the harness's events run, by its absolute path.
    pub uze: &'a Path,
    /// The agent's own context directory, where a reporter may write what
    /// the launch then names.
    pub dir: &'a Path,
}

/// What a channel adds to one launch. Never the document's text: only paths
/// reach the process's arguments or environment.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ContextContribution {
    pub args: Vec<OsString>,
    pub env: Vec<(OsString, OsString)>,
}

/// What a read-back is allowed to accept, gathered at the launch it answers
/// for.
pub struct ObservationContext<'a> {
    /// The checkout the agent was launched in — the only directory whose
    /// conversations belong to this task.
    pub cwd: &'a Path,
    /// Nothing older than this launch is a candidate.
    pub since_unix: u64,
    /// What this harness's records already pointed at for `cwd` when the
    /// launch started, for a harness that keeps one entry per directory
    /// rather than timestamping conversations: reading that same value back
    /// means nothing new was started.
    pub preceded_by: Option<&'a SessionId>,
    /// Conversations other agents already hold. A directory is shared by
    /// every agent standing in it, so "the newest conversation here" is
    /// only this agent's once the others' are set aside — without this,
    /// every agent in one directory adopts whichever of them spoke last.
    pub claimed_elsewhere: &'a [SessionId],
}

impl ObservationContext<'_> {
    /// Whether `session` may be answered for this agent.
    pub fn is_unclaimed(&self, session: &SessionId) -> bool {
        !self.claimed_elsewhere.contains(session)
    }
}

pub trait IntegrationPort: Send + Sync {
    fn id(&self) -> &'static str;

    /// The name a person recognizes — shown anywhere a harness is displayed
    /// to a human (`uze doctor`, the TUI). Defaults to `id()`; an
    /// integration overrides this when its stable id carries a disambiguator
    /// (`id()` and state/receipts must stay keyed on that id regardless —
    /// this is display-only and never used for lookup or matching).
    fn display_name(&self) -> &'static str {
        self.id()
    }

    /// A one-line, human-facing description (`uze doctor`, the TUI
    /// Harnesses list) — never hardcoded outside `uze-integrations`
    /// (`cli_and_tui_never_name_a_vendor_harness`/
    /// `application_never_names_a_vendor_harness` enforce this). Defaults
    /// to empty; an integration overrides it with its own short blurb.
    fn description(&self) -> &'static str {
        ""
    }

    /// The oldest harness version this integration's deliveries are written
    /// for. Below it nothing is worked around: `doctor` and `status` name the
    /// version needed instead. `None` declares no floor.
    fn minimum_version(&self) -> Option<&'static str> {
        None
    }

    fn capabilities(&self) -> HarnessCapabilities;

    /// The hook semantics this harness can preserve (ADR-033): the semantic
    /// events, effects, matcher translation, input transformation,
    /// ordering, and handler types an integration can honestly deliver.
    /// The Core composes per-resource compatibility from this declaration
    /// (`crate::hook::assess`) instead of overloading the coarse
    /// `HarnessCapabilities` kind sets, because a Hook route varies per
    /// event/effect axis. The vendor-neutral default is the empty profile
    /// — no Hook semantics preservable — which each integration overrides
    /// exactly as far as its observed contract reaches.
    fn hook_capabilities(&self) -> crate::hook::HookCapabilities {
        crate::hook::HookCapabilities::default()
    }

    /// This integration's opt-in contribution to a shim-mediated harness
    /// launch (`RUNTIME INFRASTRUCTURE`, see `harness_runtime`) — entirely
    /// separate from `exposure_plan`, which governs package/skill delivery.
    /// The default is a pure passthrough. Never fallible — see
    /// `HarnessRuntimeContribution`'s own documentation for why fail-open
    /// is structural here.
    fn runtime_contribution(&self, _ctx: &RuntimeContext) -> HarnessRuntimeContribution {
        HarnessRuntimeContribution::passthrough()
    }

    /// Read-only twin of [`Self::runtime_contribution`]: whether a
    /// shim-mediated launch for `ctx` would project anything, *without
    /// performing the contribution itself*. Status views (the agent-support
    /// popup) must use this so rendering a row never mutates state; the
    /// default mirrors the real contribution, which is correct for
    /// integrations whose contribution is cheap and side-effect-free, and
    /// is overridden with a pure predicate by integrations whose
    /// contribution performs writes.
    fn runtime_contribution_would_activate(&self, ctx: &RuntimeContext) -> bool {
        !self.runtime_contribution(ctx).is_passthrough()
    }

    // ── The workspace's half ───────────────────────────────────────────
    // Asked only by the workspace (`uze-workspace`): where a harness keeps
    // worktrees of its own, and how a conversation is named, started,
    // recognized and resumed across a launch. A vertical that only delivers
    // plugins keeps the defaults, which say "not supported" and contribute
    // nothing. One trait rather than two by decision (AGENTS.md); the
    // grouping is what says which module asks.

    /// Where this harness keeps worktrees of its own isolation, including
    /// the ones it makes when the model calls a worktree tool it provides.
    /// A worktree found there is accounted for as that harness's: shown,
    /// never driven, never removed. Defaults to none.
    fn own_worktree_places(&self) -> Vec<WorktreePlace> {
        Vec::new()
    }

    /// How this harness lets an agent's conversation be picked up again.
    /// The vendor-neutral default is that it does not: an integration that
    /// says nothing here contributes no argument and reports no
    /// conversation, which is what makes a fifth harness safe before anyone
    /// has looked into its mechanism.
    fn session_continuity(&self) -> SessionContinuity {
        SessionContinuity::Unsupported
    }

    /// The name UZE gives a conversation it is about to start, in the shape
    /// this harness accepts. Only [`SessionContinuity::Assigned`] asks; the
    /// default is a UUID.
    fn new_session_id(&self) -> SessionId {
        SessionId::generate()
    }

    /// Arguments that start a conversation UZE has named. Only
    /// [`SessionContinuity::Assigned`] answers this.
    fn start_session_args(&self, _session: &SessionId) -> Vec<OsString> {
        Vec::new()
    }

    /// Arguments that continue a conversation already recorded.
    fn resume_session_args(&self, _session: &SessionId) -> Vec<OsString> {
        Vec::new()
    }

    /// What this harness's own records already point at for `cwd`, read at
    /// launch so a later read-back can tell a new conversation from the one
    /// that was already there. `None` where the launch time is guard enough.
    fn session_recorded_for(&self, _cwd: &Path) -> Option<SessionId> {
        None
    }

    /// The conversation this harness started for `ctx`, read from its own
    /// records. Only [`SessionContinuity::Observed`] answers this, and
    /// `None` — nothing started yet, records unreadable, nothing new since
    /// the launch — is always a valid answer: the caller waits rather than
    /// guesses.
    fn observe_session(&self, _ctx: &ObservationContext) -> Option<SessionId> {
        None
    }

    /// Whether the harness still holds `session`, asked before resuming
    /// into it. The default is `true`: `exec` cannot retry, so a harness
    /// that cannot answer cheaply is taken at its word, and a resume that
    /// then fails is the harness's own error rather than a pane UZE killed
    /// by guessing.
    fn session_exists(&self, _session: &SessionId, _cwd: &Path) -> bool {
        true
    }

    /// Arguments that open a launch with `turn` as the operator's first
    /// message, appended after every other argument the launch carries —
    /// a positional prompt has to come last, and behind a resume spelled as
    /// a subcommand. Asked only when an agent continues on this harness
    /// after another one. The default is none: the agent starts without the
    /// turn, and its briefing is written all the same.
    fn first_turn_args(&self, _turn: &str) -> Vec<OsString> {
        Vec::new()
    }

    /// The channel this harness's agents receive their context through.
    /// The default is the visible first turn: a harness nobody has measured
    /// is told nothing it would show.
    fn context_channel(&self) -> ContextChannel {
        ContextChannel::FirstTurn
    }

    /// Whether the channel leaves each launch's copy in the conversation,
    /// so a resumed one holds the earlier copies beside the current one.
    fn context_accumulates(&self) -> bool {
        false
    }

    /// Why the channel cannot reach the model on this machine right now,
    /// asked before a launch relies on it: a harness-side switch its hooks
    /// depend on, for example. `None` when nothing stands in its way.
    fn context_channel_unavailable(&self) -> Option<String> {
        None
    }

    /// Whether a launch carries rules to this harness, which reads the
    /// checkout's own itself and asks the rules engine for none: those from
    /// outside the checkout, and whatever applies by glob.
    fn takes_rules_with_the_launch(&self) -> bool {
        false
    }

    /// Writes what the channel needs for `ctx` and answers with what the
    /// launch carries. Only asked of a channel that is not
    /// [`ContextChannel::FirstTurn`].
    fn deliver_context(&self, _home: &UzeHome, _ctx: &AgentContext) -> Result<ContextContribution> {
        Ok(ContextContribution::default())
    }

    /// What this one launch carries so its harness tells the workspace
    /// what the agent is doing, by running `uze agent report` from the
    /// harness's own events: never a hook delivered to every session of
    /// the harness, only this launch's (ADR-040, amended by extension-agent-bridge).
    /// `None` where the harness has no such event to run it from; the
    /// workspace then reads turns from what the pane paints.
    fn reporter(&self, _ctx: &ReporterContext) -> Option<ContextContribution> {
        None
    }

    /// The agent events this harness can report through [`Self::reporter`],
    /// as `uze agent report` names them: what an extension can count on.
    fn reported_events(&self) -> &'static [&'static str] {
        &[]
    }

    /// The facts this harness keeps for `project_root` (and for the
    /// machine) that UZE reads into every agent's memory index, never
    /// copying, moving or changing them. Each is read-only, and `origin` is
    /// this integration's id. The default is none.
    fn memory_source(&self, _project_root: &Path) -> Vec<crate::memory::MemoryEntry> {
        Vec::new()
    }

    /// Whether this harness's agents write their facts into its own memory,
    /// following its own instruction. Such an agent is given no
    /// instruction to write through UZE: one model told two ways to
    /// remember follows whichever it weighs more, and splits the memory.
    fn writes_own_memory(&self) -> bool {
        false
    }

    /// What one launch carries to turn this harness's own memory off,
    /// where it can be turned off per launch and is not how its agents
    /// write. `None` where there is nothing to turn off, or no way to.
    fn memory_off(&self) -> Option<ContextContribution> {
        None
    }

    /// Takes back what an earlier launch's delivery left where the harness
    /// keeps reading it, when this launch has nothing to give. Only a
    /// channel that reads outside the launch's own arguments needs it: one
    /// given per launch is simply not given again.
    fn withdraw_context(&self, _home: &UzeHome, _session: Option<&SessionId>) {}

    /// Removes what this integration generated inside its own runtime
    /// projections (`UzeHome::runtime_projection_dir`) that nothing needs
    /// any more, by its own rule, and answers what it removed. A launch
    /// refreshes a projection and keeps what it wrote; this is what clears
    /// what a project stopped asking for between launches.
    fn collect_runtime(&self, _home: &UzeHome) -> Vec<std::path::PathBuf> {
        Vec::new()
    }

    /// What `session`'s transcript says the conversation was about, read
    /// from this harness's own records, keeping only what was said at or
    /// after `since_unix` when it is given. `None` — no transcript, a shape
    /// this build cannot read — is always a valid answer: the briefing is
    /// then made from Git alone.
    fn conversation_digest(
        &self,
        _session: &SessionId,
        _cwd: &Path,
        _since_unix: Option<u64>,
    ) -> Option<ConversationDigest> {
        None
    }

    /// What this harness reads at machine level — skills, agents, MCP
    /// servers, hooks, instruction files — whoever put them there, as the
    /// harness's own files and configuration say. Read only: nothing is
    /// written, run or started to answer. `None` is "this harness cannot
    /// list what it carries", and the Overview says so for it alone.
    fn machine_inventory(&self) -> Option<Vec<crate::inventory::FoundResource>> {
        None
    }

    /// How many sessions this harness still keeps records of, subagents
    /// excluded, from its records' metadata or its published statistics —
    /// never from what a session said. `None` is unknown.
    fn session_counts(&self) -> Option<crate::inventory::SessionCounts> {
        None
    }

    /// The records this harness kept of sessions active since `since`,
    /// subagents' included, from their metadata alone: nothing is opened to
    /// answer. `None` is "this harness's uses are not known".
    fn usage_records(
        &self,
        _since: std::time::SystemTime,
    ) -> Option<Vec<crate::usage::UsageRecord>> {
        None
    }

    /// The skills, agents and MCP servers used in `record`, read from
    /// `from` on, each named the way this harness's inventory names it, and
    /// where the next reading resumes. Only which resource, by whom and
    /// when is taken. `None`: a shape this build cannot read.
    fn read_usage(
        &self,
        _record: &crate::usage::UsageRecord,
        _from: crate::usage::Resume,
    ) -> Option<crate::usage::UsageRead> {
        None
    }

    /// The flags this harness's launch takes that are worth offering an
    /// operator, which of them UZE composes itself, and the grammar the
    /// harness reads them in. Kept to the
    /// harness's latest release and proven against its `--help`. The
    /// default is none: a harness nobody has catalogued is completed with
    /// nothing, and every flag typed for it passes as unknown.
    fn flag_catalog(&self) -> FlagCatalog {
        FlagCatalog::default()
    }

    /// The environment variables this integration sets or reads to deliver
    /// and resume, which an override may not set. Only this harness's own:
    /// what every harness shares (`UZE_*`, `PATH`, `HOME`) is the
    /// workspace's rule. The default is none.
    fn managed_environment(&self) -> &'static [&'static str] {
        &[]
    }

    // ── Back to delivery ───────────────────────────────────────────────

    /// Whether this harness's [`Self::runtime_contribution`] is the
    /// mechanism carrying a project's portable context (`AGENTS.md`,
    /// `.agents/`) into a launch. A declaration about the harness, not an
    /// observation about any directory — the machine-level answer to "how
    /// would this harness receive project context", where
    /// [`Self::runtime_contribution_would_activate`] answers it for one
    /// cwd. Default `false`: the passthrough contribution projects nothing.
    fn runtime_projects_project_context(&self) -> bool {
        false
    }

    /// Whether `uze setup <harness>` should also create the PATH shim
    /// (`UzeHome::shims_dir`) for this harness, as an ordinary part of that
    /// one command — no separate flag or persisted enabled/disabled state.
    /// The shim symlink's own presence is the entire "is this on" answer:
    /// removing it is how one turns it back off. Default `true`: every
    /// registered harness receives the same transparent, generic launch
    /// boundary after explicit setup. Integrations only override
    /// `runtime_contribution` when they have extra runtime behavior.
    fn supports_runtime_integration(&self) -> bool {
        true
    }

    /// Alternate names the real binary behind this harness's shim may be
    /// installed under, tried in order after the shim's own invoked name
    /// when resolving which executable to `exec`. Default: none — the
    /// invoked name is the only candidate. Exists for a harness whose
    /// installer names the binary differently from the name users type
    /// (e.g. OpenCode's v2 installer produces `opencode2`, not `opencode`):
    /// the shim can dispatch straight to the real name without a physical
    /// alias file ever being created outside `$UZE_HOME`.
    fn runtime_executable_aliases(&self) -> &'static [&'static str] {
        &[]
    }

    /// Where this harness's official installer documents putting its
    /// executable, looked in after `PATH` and the path a new shell searches
    /// (see [`crate::harness_runtime::resolve_harness_executable`]): an
    /// installer that edits no search path at all (Claude Code's on
    /// Windows) leaves its program reachable only here. Default: nowhere.
    fn install_locations(&self) -> Vec<std::path::PathBuf> {
        Vec::new()
    }

    /// The physical name this harness's PATH shim symlink is created under
    /// (`shims_dir/<shim_name>`) — the name a user actually types. Defaults
    /// to the first alias, else the id. Shared by `ensure_runtime_shim`
    /// (creation) and the shim's own invocation detection (dispatch).
    fn shim_name(&self) -> &'static str {
        self.aliases().first().copied().unwrap_or_else(|| self.id())
    }

    /// How this harness consumes a project's shared `AGENTS.md` context
    /// (see [`ContextDelivery`]). Drives `agent context inspect|plan|reconcile`;
    /// the default `None` keeps an integration that has not declared a
    /// delivery unreported rather than inheriting another harness's.
    fn context_delivery(&self) -> ContextDelivery {
        ContextDelivery::None
    }

    /// How one kind of a project's own `.agents/` reaches this harness:
    /// read by its binary straight out of the project (a convention some
    /// harnesses converged on, distinct from any UZE-managed global
    /// `~/.agents/skills` delivery, which is a `CapabilityKind::AgentSkill`
    /// route), handed to it by its runtime projection from outside the
    /// repository, handed over by what setup delivered into the harness's
    /// own configuration, or not at all. UZE never writes into `.agents/`.
    /// The kinds are asked apart because harnesses read them apart. Default
    /// `Unsupported`: an integration answers only from its own vendor's
    /// measured behavior.
    fn project_resource_route(&self, _resource: AgentsDirectoryResource) -> ProjectResourceRoute {
        ProjectResourceRoute::Unsupported
    }

    /// What this harness loads from a directory it is started in, or from one
    /// above it in the repository, that can run something or lift a question:
    /// hooks, servers, plugins, permissions, and what declares any of them.
    /// Files and directories, relative to that directory. Instructions are
    /// not among them. What a harness loads and does not say here is loaded
    /// unseen from a repository a person was sent, so every registered one
    /// answers, and the Lab proves each answer.
    fn configuration_in_a_directory(&self) -> &'static [&'static str] {
        &[]
    }

    /// What of the same kind this harness loads from a directory below the one
    /// it is started in, once it works on a file there. Nothing by default:
    /// the Lab fails on a harness that loads some and does not say so.
    fn configuration_below_a_directory(&self) -> &'static [&'static str] {
        &[]
    }

    /// The directories `arguments` has this harness load its configuration
    /// from besides the one it is started in, as they are written there. One
    /// that turns out to name no directory is passed over.
    fn directories_named_by(&self, _arguments: &[OsString]) -> Vec<PathBuf> {
        Vec::new()
    }

    /// Why what setup delivered for a [`ProjectResourceRoute::SetupDelivered`]
    /// resource does not reach the harness now; `None` when it does.
    fn project_resource_shortfall(
        &self,
        _resource: AgentsDirectoryResource,
    ) -> Option<SetupShortfall> {
        None
    }

    /// How a project's rules reach this harness. Default `Unsupported`: an
    /// integration answers only from its own vendor's measured behavior.
    fn rules_route(&self) -> RulesRoute {
        RulesRoute::unsupported("no route for a project's rules has been measured for this harness")
    }

    /// Delivers the rules engine into this harness's own configuration, for
    /// a route that [needs one](RulesRoute::needs_engine), and returns the
    /// artifacts it now owns; each is recorded under
    /// [`state::SETUP_OWNER`] and later inspected and detached through
    /// [`Self::inspect_receipt`] and [`Self::detach_receipt`] like any
    /// other. Idempotent. Nothing by default.
    fn attach_rules_engine(&self) -> Result<Vec<ManagedArtifact>> {
        Ok(Vec::new())
    }

    /// The prefix a human types to explicitly invoke an exposed capability
    /// on this harness (e.g. `/` for slash commands, `$` for Codex's
    /// explicit skill invocation, nothing for a bare-name harness).
    /// Rendered by docs/matrix tooling, and the spelling the workspace
    /// types when an extension's `agent-prompt` names a skill
    /// (`AgentIdentity::skill_invocation`); never used for lookup or
    /// matching.
    fn invocation_prefix(&self) -> &'static str {
        ""
    }

    /// Public icon path (under the docs site's `public/`) for this harness's
    /// logo, or `None` where no distinct mark exists yet. Presentation-only,
    /// rendered by docs/matrix tooling; never used for lookup or matching.
    fn icon_path(&self) -> Option<&'static str> {
        None
    }

    /// The vendor's own page for this harness — where a reader who has just
    /// met the name goes to find out what it is. `None` where the harness
    /// has no public home. Presentation-only, rendered by docs/matrix
    /// tooling; never fetched, and never used for lookup or matching.
    fn homepage(&self) -> Option<&'static str> {
        None
    }

    /// The integration, not the resource representation, selects how the
    /// harness receives a capability from a composed UZE environment.
    fn exposure_plan(&self, resource: &crate::capability::Resource) -> ExposurePlan;

    /// Ordered, harness-appropriate candidates for `resource`'s physical
    /// exposure name — most preferred first. This method only *proposes*:
    /// it reads no filesystem, reads no ledger, decides no ownership, and
    /// mutates nothing. Resolving a candidate against what's already
    /// claimed by other UZE-managed resources (via the ledger) and against
    /// what already exists on disk (via `attach`'s own structural checks)
    /// happens entirely outside this method — see
    /// `UzeApplication`'s naming resolution and `ExposureMechanism::attach`.
    ///
    /// The default suits every integration that has no naming policy of
    /// its own: one candidate, fully package-qualified, with **no**
    /// collision-avoidance prefix — the prefix was never part of ownership
    /// (see `AttachmentReceipt`'s doc comment) and this default drops it.
    /// An integration overrides this only when its own harness's UX
    /// genuinely depends on the physical name (Claude Code's decomposed
    /// Skill delivery is the one case today).
    fn exposure_name_candidates(&self, resource: &crate::capability::Resource) -> Vec<String> {
        default_exposure_name_candidates(resource)
    }

    /// The directory this integration delivers loose Agent Skills into, one
    /// owner per directory. Diagnosis sweeps it for references an earlier
    /// build left pointing into `$UZE_HOME` at something gone; `None` for an
    /// integration with no loose Skill route.
    fn skill_discovery_root(&self) -> Option<std::path::PathBuf> {
        None
    }

    /// Optional preferred delivery of an external package as a whole. The
    /// returned plan owns only the listed resources; remaining resources are
    /// still routed capability-by-capability.
    fn package_exposure_plan(
        &self,
        _package: &StoredPackage,
        _resources: &[&crate::capability::Resource],
    ) -> Option<PackageExposurePlan> {
        None
    }

    /// Whether a package-level receipt still delivers what this build's plan
    /// delivers. One from a route this build no longer takes (the Store tree
    /// installed where a generated plugin is now installed) is replaced
    /// rather than kept because it still inspects as matched.
    fn package_receipt_serves(&self, _receipt: &AttachmentReceipt) -> bool {
        true
    }

    /// How a resource a package plan provides reaches the harness, when that
    /// is less than native: the harness loads it from the package, but not
    /// all of what the author wrote (ADR-031: route evidence rather than
    /// hidden loss). `None` when the package delivers it whole.
    fn packaged_shortfall(
        &self,
        _package: &StoredPackage,
        _resource: &crate::capability::Resource,
    ) -> Option<(crate::router::CompatibilityRoute, String)> {
        None
    }

    /// The name a session sees `resource` under when the harness loads it
    /// from a package rather than from a delivery of its own. The neutral
    /// answer is the plugin namespace every plugin mechanism modelled today
    /// applies to what it invokes by label; anything else keeps its own
    /// name. Presentation only: nothing is looked up or owned by it.
    fn packaged_exposure_name(
        &self,
        package: &StoredPackage,
        resource: &crate::capability::Resource,
    ) -> Option<String> {
        let logical = resource.logical_capability_name()?;
        if resource.capability.kind.is_invoked_by_label() {
            Some(format!("{}:{logical}", package.active_name))
        } else {
            Some(logical)
        }
    }

    /// What the harness would not load of a delivery whose receipt still
    /// inspects as matched: facts about the harness's own reading of the
    /// artifact that only the owning integration knows (a plugin cache
    /// left without the files, a definition whose fields the harness
    /// refuses). `served` is every resource the receipt delivers. Empty by
    /// default, and never a reason to detach anything: `doctor` reports it.
    fn unreadable(
        &self,
        _package: &StoredPackage,
        _receipt: &AttachmentReceipt,
        _served: &[&crate::capability::Resource],
    ) -> Vec<UnreadableDelivery> {
        Vec::new()
    }

    /// Why the harness will not read the project context in `project_root`
    /// — `instructions` is its `AGENTS.md` — although it reads that file
    /// natively or through a bridge: a project the person marked untrusted,
    /// a file past the size the harness reads. Read from the harness's own
    /// state and the file, never written. `None` by default.
    fn context_unread(&self, _project_root: &Path, _instructions: &Path) -> Option<String> {
        None
    }

    /// What the artifacts this integration generates for `package` need
    /// from the machine, each attributed to what needs it: the program a
    /// generated hook wrapper reads its payload with, an interpreter a
    /// hook's launcher starts. Joins what the package declares to make its
    /// effective requirements. Empty by default.
    fn generated_requirements(
        &self,
        _package: &StoredPackage,
        _resources: &[&crate::capability::Resource],
    ) -> Vec<(
        crate::requirement::Requirement,
        crate::requirement::RequirementSource,
    )> {
        Vec::new()
    }

    /// What the harness holds back of a delivery whose receipt still
    /// inspects as matched, until the operator acts in the harness: a hook
    /// awaiting the harness's review, read from the harness's own record of
    /// that decision and never written to it. `served` is every resource
    /// the receipt delivers. Empty by default, and never a reason to detach
    /// anything: status, inspect and doctor report it with the action.
    fn held_back(
        &self,
        _package: &StoredPackage,
        _receipt: &AttachmentReceipt,
        _served: &[&crate::capability::Resource],
    ) -> Vec<HeldBack> {
        Vec::new()
    }

    /// Paths of `package`, relative to its root, that this harness's
    /// delivery leaves out though the harness would load them — a component
    /// the canonical format does not define, or one that must not reach it
    /// machine-wide — each with why. Only paths the package actually
    /// contains. Empty by default: a harness that mirrors nothing withholds
    /// nothing. Presentation only, so `inspect` can say what did not travel.
    fn withheld_paths(&self, _package: &StoredPackage) -> Vec<WithheldPath> {
        Vec::new()
    }

    /// What this harness would run from the package at `package_root` that
    /// its canonical sources do not declare: the hooks, servers and other
    /// components of a vendor envelope it is handed whole, or of a vendor
    /// file its delivery copies. A key or file it cannot read is one
    /// execution naming it, never none. Asked of every integration before a
    /// package crosses the trust boundary, detected or not: a harness
    /// installed later receives the package without anyone asking again.
    /// Empty by default, which is true only of a harness whose delivery
    /// carries canonical sources alone. An `Err` refuses the package.
    fn package_executions(
        &self,
        _package_root: &Path,
    ) -> Result<Vec<crate::trust::ExecutableCapability>> {
        Ok(Vec::new())
    }

    /// Detects whether the harness binary is present and, if cheaply
    /// obtainable, its version. Read-only; performs no filesystem writes.
    ///
    /// Callers on a path that should stay fast (nearly every command —
    /// see `specs/cli-performance/spec.md`) should prefer
    /// `UzeApplication::detect_cached`, which wraps this method in a
    /// cross-invocation cache (`detection_cache::DetectionCache`, ADR
    /// 018) instead of calling this directly and re-paying a live probe's
    /// cost on every command.
    fn detect(&self) -> HarnessDetection {
        HarnessDetection::default()
    }

    /// Program name(s) `detect()` may resolve to on `PATH`, most preferred
    /// first. Used only by `DetectionCache` to compute the cache's
    /// freshness fingerprint — never to decide presence itself, which
    /// remains `detect()`'s job alone. Defaults to `[id()]`, correct for
    /// every integration whose executable name matches its id; an
    /// integration whose id differs from its binary name (or that may
    /// resolve to more than one name) overrides this.
    fn detection_program_candidates(&self) -> Vec<&'static str> {
        vec![self.id()]
    }

    /// Explicitly provisions or updates the vendor executable through a
    /// route owned by this integration. The default is conservative: an
    /// integration that has not documented a route remains blocked rather
    /// than inheriting another harness's installer.
    fn provision(
        &self,
        _runner: &dyn crate::provisioning::ProcessRunner,
    ) -> Result<crate::provisioning::ProvisioningResult> {
        let detection = self.detect();
        if detection.present {
            return Ok(crate::provisioning::ProvisioningResult::verified(
                crate::provisioning::ProvisionAction::None,
                "existing-executable",
                detection,
            ));
        }
        Ok(crate::provisioning::ProvisioningResult::blocked(
            "this harness has no supported official provisioning route",
        ))
    }

    /// Idempotently ensures this integration's machine-level prerequisites
    /// exist (e.g. its user-scope discovery directory) and records setup
    /// state. Safe to call more than once; a second call refreshes recorded
    /// facts rather than duplicating state or artifacts.
    ///
    /// `detection` is the caller's already-obtained result (normally via
    /// `UzeApplication::detect_cached`) — an implementation records it
    /// (e.g. the version, into `state::IntegrationRecord`) rather than
    /// calling `detect()` again itself. `install` runs on nearly every
    /// command (see `specs/cli-performance/spec.md`), so a fresh,
    /// uncached probe here would silently reintroduce the exact cost this
    /// cache exists to remove.
    fn install(&self, home: &UzeHome, detection: &HarnessDetection) -> Result<()> {
        let _ = (home, detection);
        Ok(())
    }

    /// Current installed/managed status, for `uze doctor`. The default reads
    /// whatever `install` recorded through the shared `state` module for
    /// "configured at all", then upgrades that to `InstalledVerified` when
    /// the most recent `uze setup` provisioning attempt actually confirmed
    /// the binary works (`ProvisionStatus::Verified`, recorded separately by
    /// `provision_and_prepare` via `state::record_provisioning`) — without
    /// this, a harness whose setup was genuinely verified would read back as
    /// merely "unverified" forever, since `install`'s own record says only
    /// that it ran.
    fn status(&self, home: &UzeHome) -> IntegrationStatus {
        if !state::is_installed(home, self.id()) {
            return IntegrationStatus::NotConfigured;
        }
        let verified = state::provisioning(home, self.id())
            .ok()
            .flatten()
            .is_some_and(|provisioning| provisioning.status == ProvisionStatus::Verified);
        if verified {
            IntegrationStatus::InstalledVerified
        } else {
            IntegrationStatus::InstalledUnverified
        }
    }

    /// Idempotently creates or refreshes this harness's managed attachment
    /// for one resource and returns the artifact it now owns. `None` when
    /// the plan has nothing to attach (e.g. setup has not completed).
    fn attach(&self, resource: &crate::capability::Resource) -> Result<Option<ManagedArtifact>> {
        let ExposureMechanism::Managed(artifact) = self.exposure_plan(resource).mechanism else {
            return Ok(None);
        };
        if !matches!(
            artifact,
            ManagedArtifact::SymlinkReference { .. } | ManagedArtifact::ManagedTextRegion { .. }
        ) {
            return Ok(None);
        }
        artifact.attach_standard()?;
        Ok(Some(artifact))
    }

    /// Performs a package-level native delivery and returns its own ownership
    /// receipt. Deliberately one method: a native delivery may cover several
    /// resources and must not manufacture one receipt per capability, and
    /// only the integration can describe the artifact it just created. The
    /// Core supplies no default because it has no vocabulary for one.
    fn attach_package(
        &self,
        _package: &StoredPackage,
        _plan: &PackageExposurePlan,
    ) -> Result<Option<AttachmentReceipt>> {
        Ok(None)
    }

    /// Renders `package`'s build into this harness's vendor store and returns
    /// the receipt owning it, or `None` for a harness that reads no build.
    /// `recorded` is the build receipt already in the ledger, if any. A
    /// build whose key is unchanged is left exactly as it is (a file a hook
    /// added survives), and one somebody edited is kept and its receipt
    /// handed back: the edit is reported by inspection, never overwritten.
    fn publish_build(
        &self,
        _package: &StoredPackage,
        _inputs: &BuildInputs<'_>,
        _recorded: Option<&AttachmentReceipt>,
    ) -> Result<Option<AttachmentReceipt>> {
        Ok(None)
    }

    /// What machine setup has delivered to this harness on no package's
    /// account, beyond the rules engine: one artifact each, which setup
    /// records under `state::SETUP_OWNER` so an uninstall that purges finds
    /// it by its receipt. Empty for a harness that has none.
    fn setup_artifacts(&self) -> Vec<ManagedArtifact> {
        Vec::new()
    }

    /// Whether the person switched off, inside the harness itself, what this
    /// receipt delivered. Their choice, not a change to anything UZE wrote:
    /// the receipt still inspects as matched, and delivering the package
    /// again must not undo it.
    fn switched_off(&self, _receipt: &AttachmentReceipt) -> bool {
        false
    }

    /// Switches off again what this receipt delivered, for a delivery that
    /// replaced one the person had switched off.
    fn switch_off(&self, _receipt: &AttachmentReceipt) -> Result<()> {
        Ok(())
    }

    /// This harness's own layer of `plugin check`, above the rules every
    /// harness shares: what it would refuse, drop or not recognise in
    /// `resource` as authored, including its `harness.<id>` block. Offline
    /// and read-only, answered from what the integration knows of the
    /// harness's format, never from its binary; the same knowledge its
    /// delivery applies, so the check says what the install would do.
    fn check_capability(
        &self,
        _resource: &crate::capability::Resource,
    ) -> crate::capability::harness::Findings {
        crate::capability::harness::Findings::default()
    }

    /// What this harness was measured to do, fact by fact: the delivery
    /// depends on each, and each names the Lab check that proves it, so a
    /// harness release that breaks one fails a check rather than a user.
    fn facts(&self) -> &'static [HarnessFact] {
        &[]
    }

    /// The keys a `harness:` block names this integration by: its id and
    /// every alias.
    fn harness_keys(&self) -> Vec<&'static str> {
        std::iter::once(self.id())
            .chain(self.aliases().iter().copied())
            .collect()
    }

    /// Additional names `uze setup <harness>` accepts for this integration.
    /// Kept beside the integration so the Application never holds a manual
    /// catalogue of vendors.
    fn aliases(&self) -> &'static [&'static str] {
        &[]
    }

    /// Rebuilds any derived, harness-owned view of the installed package set
    /// that this integration maintains — for example a catalogue a harness
    /// reads to discover locally installable packages.
    ///
    /// **This is not part of package ownership.** The Store stays the sole
    /// authority for which packages exist; whatever this writes must be
    /// reconstructible from `packages` alone, must hold nothing that exists
    /// only there, and must be safe to delete and regenerate at any moment.
    /// No receipt is produced and nothing here is reconciled: a derived view
    /// cannot drift, it can only be stale, and staleness is repaired by
    /// calling this again.
    ///
    /// A failure here never invalidates an installation. The package stays
    /// installed and the integration reports itself unpublished through
    /// [`IntegrationPort::publication`].
    fn republish_packages(&self, packages: &[StoredPackage]) -> Result<()> {
        let _ = packages;
        Ok(())
    }

    /// Observed health of the derived view [`republish_packages`] maintains.
    ///
    /// Read at diagnosis time rather than recorded at write time, precisely
    /// because the view is derived: remembering its state would create the
    /// second source of truth the derivation exists to avoid.
    fn publication(&self, packages: &[StoredPackage]) -> PublicationStatus {
        let _ = packages;
        PublicationStatus::NotApplicable
    }

    /// Returns a typed ownership receipt after a successful resource attach.
    fn attach_receipt(
        &self,
        resource: &crate::capability::Resource,
    ) -> Result<Option<AttachmentReceipt>> {
        let Some(artifact) = self.attach(resource)? else {
            return Ok(None);
        };
        Ok(Some(AttachmentReceipt {
            package_id: resource.package_id.as_str().to_owned(),
            resource_identity: Some(resource.identity()),
            integration: self.id().to_owned(),
            artifact,
        }))
    }

    fn inspect_receipt(&self, receipt: &AttachmentReceipt) -> AttachmentInspection {
        receipt.artifact.inspect_standard()
    }

    fn detach_receipt(&self, receipt: &AttachmentReceipt) -> Result<AttachmentInspection> {
        receipt.artifact.detach_standard()
    }

    /// Withdraws what this harness was told about UZE itself rather than
    /// about one package: the marketplaces UZE registered with it. Asked
    /// only by a purge, once every receipt this harness holds has been
    /// detached, so nothing installed through them is left to break.
    /// Answers the registrations withdrawn; one already gone is not named.
    fn withdraw_registrations(&self) -> Result<Vec<String>> {
        Ok(Vec::new())
    }

    /// The registrations UZE asked this harness to keep for it, read as
    /// `read` allows. One the read cannot observe is left out rather than
    /// guessed at.
    fn registrations(&self, read: RegistrationRead) -> Vec<VendorRegistration> {
        let _ = read;
        Vec::new()
    }

    /// Registers `registration` again where UZE keeps what it names, the
    /// way the harness's own CLI moves one (`uze doctor --repair`).
    fn repoint_registration(&self, registration: &VendorRegistration) -> Result<()> {
        Err(crate::error::UzeError::ExposureUnavailable(format!(
            "{} keeps no registration called `{}` for uze",
            self.id(),
            registration.name
        )))
    }

    /// Restores a receipt that has been inspected as `Missing`, but only for
    /// standard artifacts whose full desired state is carried by the receipt
    /// itself. Integrations must opt in explicitly for every other artifact:
    /// a missing vendor registration is not proof that re-running a vendor
    /// command cannot replace user-owned state.
    ///
    /// Callers must inspect again after this method returns. A race that puts
    /// a foreign entry at the target is rejected by the normal attachment
    /// primitives rather than overwritten.
    fn repair_missing_receipt(&self, receipt: &AttachmentReceipt) -> Result<bool> {
        match &receipt.artifact {
            ManagedArtifact::SymlinkReference { .. }
            | ManagedArtifact::ManagedTextRegion { .. }
            | ManagedArtifact::GeneratedFile { .. } => {
                receipt.artifact.attach_standard()?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

/// How one kind of a project's `.agents/` reaches a harness
/// (`IntegrationPort::project_resource_route`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectResourceRoute {
    /// The harness's binary reads it out of the project itself.
    Native,
    /// The harness's runtime projection hands it over at launch, from
    /// outside the repository.
    RuntimeProjection,
    /// What setup delivered into the harness's own configuration hands it
    /// over, in every session, inside the workspace or outside it.
    SetupDelivered,
    /// Neither; the integration's facts say why.
    Unsupported,
}

/// Why a [`ProjectResourceRoute::SetupDelivered`] resource does not reach
/// the harness now.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SetupShortfall {
    /// Setup has not delivered it yet.
    Missing,
    /// A file UZE did not write holds the path it would be delivered to.
    Blocked(std::path::PathBuf),
}

/// One path of a package a harness's delivery leaves out
/// (`IntegrationPort::withheld_paths`).
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct WithheldPath {
    /// Relative to the package root.
    pub path: String,
    pub reason: String,
}

/// How a project's rules (`.agents/rules/` of the checkout) reach a harness
/// (`IntegrationPort::rules_route`), and why.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct RulesRoute {
    /// `Native` where the harness reads the rules itself, `Adaptable` where
    /// the rules engine machine setup delivers hands them over, and
    /// `Unsupported` where neither reaches it.
    pub route: crate::router::CompatibilityRoute,
    pub reason: String,
}

impl RulesRoute {
    pub fn native(reason: impl Into<String>) -> Self {
        Self {
            route: crate::router::CompatibilityRoute::Native,
            reason: reason.into(),
        }
    }

    pub fn adapted(reason: impl Into<String>) -> Self {
        Self {
            route: crate::router::CompatibilityRoute::Adaptable,
            reason: reason.into(),
        }
    }

    pub fn unsupported(reason: impl Into<String>) -> Self {
        Self {
            route: crate::router::CompatibilityRoute::Unsupported,
            reason: reason.into(),
        }
    }

    /// Whether machine setup delivers something for this route.
    pub fn needs_engine(&self) -> bool {
        self.route == crate::router::CompatibilityRoute::Adaptable
    }
}

/// One measured fact about a harness that a delivery depends on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HarnessFact {
    /// What it is about: `agents`, `skills`, `placeholders`, `hooks`.
    pub subject: &'static str,
    pub fact: &'static str,
    /// The harness version it was measured on.
    pub measured_on: &'static str,
    /// The Lab function that proves it, as `<path under conformance/>::<fn>`.
    pub proven_by: &'static str,
}

/// The naming default every integration inherits unless it overrides
/// `exposure_name_candidates`: one candidate, fully package-qualified,
/// with no collision-avoidance prefix. A free function (not inlined into
/// the trait default) so an integration that overrides the method for one
/// capability kind can still fall through to this exact same computation
/// for another (e.g. MCP, which deliberately stays on this policy while
/// Skills/Commands move to stable namespaced labels — capability naming
/// policies are never mixed just because all are `Resource`s).
pub fn default_exposure_name_candidates(resource: &crate::capability::Resource) -> Vec<String> {
    let Some(logical) = resource.logical_capability_name() else {
        return Vec::new();
    };
    vec![format!("{}-{}", resource.package_id.as_str(), logical)]
}

/// The stable, plugin-qualified invocation label (ADR-026):
/// `<plugin>:<capability>`. This is a **presentation** label — it never
/// replaces the canonical resource identity, the package layout, or the
/// capability body. `plugin` is the package's *active* local name
/// (ADR-036) — its own bare name unless an install-time alias resolved a
/// collision — never the marketplace-qualified identity. Deterministic and
/// independent of which other plugins are installed.
pub fn qualified_capability_name(active_plugin_name: &str, logical_name: &str) -> String {
    format!("{active_plugin_name}:{logical_name}")
}

/// Resolves the resource's package to the local invocation name it is
/// currently active under (`UzeStore::active_name_for`) — its own bare
/// plugin name unless an install-time alias resolved a collision with
/// another marketplace's same-named plugin (ADR-036).
pub fn active_plugin_name(
    home: &crate::home::UzeHome,
    resource: &crate::capability::Resource,
) -> String {
    crate::store::UzeStore::new(home.clone()).active_name_for(&resource.package_id)
}

/// The single candidate for every UZE-projected Skill and Agent: its own
/// stable namespaced label (`flow:review`), never a bare alias and
/// never a collision-dependent qualification (ADR-026). One candidate by
/// construction, so installation order and the presence of other plugins
/// cannot change it. Other capabilities (MCP) deliberately stay on
/// [`default_exposure_name_candidates`]. `active_plugin_name` is the
/// resolved local name from [`active_plugin_name()`] — callers with `&self`
/// access to a `UzeHome` resolve it once and pass it in, rather than this
/// pure label-formatting function doing its own state read.
pub fn qualified_exposure_name_candidates(
    resource: &crate::capability::Resource,
    active_plugin_name: &str,
) -> Vec<String> {
    if !resource.capability.kind.is_invoked_by_label() {
        return Vec::new();
    }
    let Some(logical) = resource.logical_capability_name() else {
        return Vec::new();
    };
    vec![qualified_capability_name(active_plugin_name, &logical)]
}

#[cfg(test)]
mod version_floor_tests {
    use super::HarnessDetection;

    fn detected(version: &str) -> HarnessDetection {
        HarnessDetection {
            present: true,
            version: Some(version.to_owned()),
        }
    }

    #[test]
    fn a_version_is_compared_by_its_numbers() {
        assert!(detected("1.3.3").is_below("1.3.4"));
        assert!(detected("1.2.17").is_below("1.3.4"));
        assert!(!detected("1.3.4").is_below("1.3.4"));
        assert!(!detected("1.10.0").is_below("1.3.4"));
        assert!(!detected("2.1.296").is_below("2.1.295"));
    }

    #[test]
    fn vendor_spellings_are_read() {
        assert!(detected("v2.0.18").is_below("2.0.19"));
        assert!(!detected("v2.0.28").is_below("2.0.19"));
        assert!(!detected("1.3.4-beta.2").is_below("1.3.4"));
        assert!(detected("1.3").is_below("1.3.1"));
        assert!(!detected("1.3").is_below("1.3.0"));
    }

    #[test]
    fn an_unreadable_version_meets_the_floor() {
        assert!(!detected("unknown").is_below("1.3.4"));
        assert!(!HarnessDetection::default().is_below("1.3.4"));
    }
}

#[cfg(test)]
mod artifact_representation_tests {
    use super::*;
    use std::collections::BTreeMap;

    /// The ledger carries one representation for an integration-owned
    /// artifact, and a write emits exactly it.
    #[test]
    fn a_write_uses_only_the_current_representation() {
        let receipt = AttachmentReceipt {
            package_id: "plugin-a".to_owned(),
            resource_identity: None,
            integration: "codex".to_owned(),
            artifact: ManagedArtifact::IntegrationOwned {
                kind: "marketplace-plugin".to_owned(),
                selector: "plugin-a@uze-local".to_owned(),
                detail: BTreeMap::new(),
            },
        };
        let encoded = serde_json::to_string(&receipt).unwrap();
        assert!(encoded.contains("INTEGRATION_OWNED"));
    }

    /// The Core routes an integration-owned artifact by `receipt.integration`
    /// and must never guess at its ownership itself.
    #[test]
    fn an_integration_owned_receipt_is_never_inspected_generically() {
        let receipt = AttachmentReceipt {
            package_id: "plugin-a".to_owned(),
            resource_identity: None,
            integration: "codex".to_owned(),
            artifact: ManagedArtifact::IntegrationOwned {
                kind: "marketplace-plugin".to_owned(),
                selector: "plugin-a@uze-local".to_owned(),
                detail: BTreeMap::new(),
            },
        };
        assert_eq!(
            receipt.artifact.inspect_standard().state,
            AttachmentState::Blocked
        );
        // And a blocked inspection can never become a destructive operation.
        assert_eq!(
            receipt.artifact.detach_standard().unwrap().state,
            AttachmentState::Blocked
        );
    }
}

/// Both cases are receipt-owned symlinks.
// A symbolic link, which Windows lets an ordinary account make only in developer mode.
#[cfg(all(test, unix))]
mod lifecycle_tests {
    use super::*;
    use std::{fs, path::PathBuf};

    fn receipt(path: PathBuf, target: PathBuf) -> AttachmentReceipt {
        AttachmentReceipt {
            package_id: "plugin".to_owned(),
            resource_identity: Some("skill:example".to_owned()),
            integration: "test".to_owned(),
            artifact: ManagedArtifact::SymlinkReference { path, target },
        }
    }

    #[test]
    fn symlink_receipt_is_safe_only_when_ownership_still_matches() {
        use std::os::unix::fs::symlink;

        let root = uze_testkit::temp::scratch("symlink");
        fs::create_dir_all(&root).unwrap();
        let expected = root.join("expected");
        let other = root.join("other");
        fs::create_dir_all(&expected).unwrap();
        fs::create_dir_all(&other).unwrap();
        let path = root.join("managed");
        let receipt = receipt(path.clone(), expected.clone());

        assert_eq!(
            receipt.artifact.inspect_standard().state,
            AttachmentState::Missing
        );
        symlink(&expected, &path).unwrap();
        assert_eq!(
            receipt.artifact.inspect_standard().state,
            AttachmentState::Matched
        );
        assert_eq!(
            receipt.artifact.detach_standard().unwrap().state,
            AttachmentState::Missing
        );
        assert!(!path.exists());

        symlink(&other, &path).unwrap();
        assert_eq!(
            receipt.artifact.inspect_standard().state,
            AttachmentState::Drifted
        );
        assert_eq!(
            receipt.artifact.detach_standard().unwrap().state,
            AttachmentState::Drifted
        );
        assert_eq!(fs::read_link(&path).unwrap(), other);

        fs::remove_file(&path).unwrap();
        fs::write(&path, "foreign").unwrap();
        assert_eq!(
            receipt.artifact.inspect_standard().state,
            AttachmentState::Conflict
        );
        assert_eq!(
            receipt.artifact.detach_standard().unwrap().state,
            AttachmentState::Conflict
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "foreign");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unreadable_symlink_state_is_blocked() {
        use std::os::unix::fs::PermissionsExt;

        let root = uze_testkit::temp::scratch("unreadable");
        let locked = root.join("locked");
        fs::create_dir_all(&locked).unwrap();
        let receipt = receipt(locked.join("managed"), root.join("expected"));
        let mut permissions = fs::metadata(&locked).unwrap().permissions();
        permissions.set_mode(0o000);
        fs::set_permissions(&locked, permissions).unwrap();
        assert_eq!(
            receipt.artifact.inspect_standard().state,
            AttachmentState::Blocked
        );
        let mut permissions = fs::metadata(&locked).unwrap().permissions();
        permissions.set_mode(0o700);
        fs::set_permissions(&locked, permissions).unwrap();
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::router::HarnessCapabilities;

    /// A harness nobody has looked into yet.
    struct UndeclaredIntegration;
    impl IntegrationPort for UndeclaredIntegration {
        fn id(&self) -> &'static str {
            "undeclared"
        }
        fn capabilities(&self) -> HarnessCapabilities {
            HarnessCapabilities::default()
        }
        fn exposure_plan(&self, _resource: &crate::Resource) -> ExposurePlan {
            panic!("not used")
        }
        fn detect(&self) -> HarnessDetection {
            HarnessDetection::default()
        }
    }

    /// The whole point of the default: a fifth harness is safe before
    /// anyone has answered the continuity questions for it.
    #[test]
    fn an_integration_that_declares_nothing_contributes_no_session_argument() {
        let integration = UndeclaredIntegration;
        let session = SessionId::parse("whatever").unwrap();
        let cwd = std::path::Path::new("/tmp");

        assert_eq!(
            integration.session_continuity(),
            SessionContinuity::Unsupported
        );
        assert!(integration.start_session_args(&session).is_empty());
        assert!(integration.resume_session_args(&session).is_empty());
        assert_eq!(integration.session_recorded_for(cwd), None);
        assert_eq!(
            integration.observe_session(&ObservationContext {
                cwd,
                since_unix: 0,
                preceded_by: None,
                claimed_elsewhere: &[],
            }),
            None
        );
    }

    /// A fifth harness appears in the Overview before anyone has taught it
    /// to list anything: as a harness that cannot say, never as an empty one.
    #[test]
    fn an_integration_that_declares_nothing_reports_no_inventory_and_no_sessions() {
        assert!(UndeclaredIntegration.machine_inventory().is_none());
        assert!(UndeclaredIntegration.session_counts().is_none());
    }

    /// An override for a harness nobody has catalogued is the operator's
    /// as typed: nothing completes it, and nothing claims it is UZE's.
    #[test]
    fn an_integration_that_declares_nothing_catalogues_no_flag_and_manages_no_variable() {
        assert!(UndeclaredIntegration.flag_catalog().is_empty());
        assert!(UndeclaredIntegration.managed_environment().is_empty());
    }

    /// `exec` cannot retry, so "I cannot tell you cheaply" must not read as
    /// "it is gone" — that would start a fresh conversation over a resume
    /// that would have worked.
    #[test]
    fn a_harness_that_cannot_answer_cheaply_is_taken_at_its_word() {
        assert!(UndeclaredIntegration.session_exists(
            &SessionId::parse("s").unwrap(),
            std::path::Path::new("/tmp")
        ));
    }

    /// What a harness nobody has looked into says about itself: its id
    /// where a name is asked for, and nothing it would have to have been
    /// measured to claim.
    #[test]
    fn an_integration_that_declares_nothing_claims_nothing_about_its_harness() {
        let integration = UndeclaredIntegration;

        assert_eq!(integration.display_name(), "undeclared");
        assert_eq!(integration.description(), "");
        assert_eq!(integration.minimum_version(), None);
        assert_eq!(integration.invocation_prefix(), "");
        assert_eq!(integration.icon_path(), None);
        assert_eq!(integration.homepage(), None);
        assert!(integration.aliases().is_empty());
        assert_eq!(integration.harness_keys(), ["undeclared"]);
        assert_eq!(integration.shim_name(), "undeclared");
        assert_eq!(integration.detection_program_candidates(), ["undeclared"]);
        assert!(integration.runtime_executable_aliases().is_empty());
        assert!(integration.install_locations().is_empty());
        assert!(integration.reported_events().is_empty());
        assert!(!integration.runtime_projects_project_context());
        assert!(integration.supports_runtime_integration());
        assert_eq!(integration.skill_discovery_root(), None);
    }

    /// A harness nobody has measured is told nothing it would show and
    /// given nothing it would have to be able to read.
    #[test]
    fn an_integration_that_declares_nothing_carries_nothing_into_a_launch() {
        let integration = UndeclaredIntegration;
        let home = UzeHome::at(uze_testkit::temp::scratch("undeclared-launch"));
        let session = SessionId::parse("s").unwrap();
        let dir = home.root().join("context");
        let file = dir.join("context.md");
        let reporter = ReporterContext {
            uze: Path::new("uze"),
            dir: &dir,
        };

        assert!(integration.first_turn_args("continue").is_empty());
        assert!(integration.context_channel().is_degraded());
        assert!(!integration.context_accumulates());
        assert_eq!(integration.context_channel_unavailable(), None);
        assert_eq!(integration.reporter(&reporter), None);
        assert!(!integration.writes_own_memory());
        assert_eq!(integration.memory_off(), None);
        assert!(integration.collect_runtime(&home).is_empty());
        assert_eq!(
            integration.conversation_digest(&session, home.root(), None),
            None
        );
        assert_eq!(
            integration.usage_records(std::time::SystemTime::UNIX_EPOCH),
            None
        );
        assert_eq!(integration.context_unread(home.root(), &file), None);
        let record = crate::usage::UsageRecord {
            id: "record".to_owned(),
            stamp: crate::usage::Stamp::default(),
        };
        assert_eq!(
            integration.read_usage(&record, crate::usage::Resume::Start),
            None
        );
        assert!(integration.withdraw_registrations().unwrap().is_empty());
        assert!(
            !integration.runtime_contribution_would_activate(&RuntimeContext {
                cwd: home.root(),
                home: &home,
            })
        );
    }

    /// Nothing a person switched off in the harness is assumed, and a
    /// package-level receipt this build did not replace still serves.
    #[test]
    fn an_integration_that_declares_nothing_leaves_every_receipt_as_delivered() {
        let receipt = receipt_for(ManagedArtifact::IntegrationOwned {
            kind: "kind".to_owned(),
            selector: "selector".to_owned(),
            detail: std::collections::BTreeMap::new(),
        });

        assert!(!UndeclaredIntegration.switched_off(&receipt));
        assert!(UndeclaredIntegration.package_receipt_serves(&receipt));
        assert!(
            !UndeclaredIntegration
                .repair_missing_receipt(&receipt)
                .unwrap()
        );
    }

    /// A harness that keeps no registration for UZE has none to move.
    #[test]
    fn a_registration_the_harness_does_not_keep_is_never_repointed() {
        let registration = VendorRegistration {
            kind: VendorRegistrationKind::Marketplace,
            name: "market".to_owned(),
            expected: std::path::PathBuf::from("expected"),
            registered: None,
        };
        assert!(
            UndeclaredIntegration
                .repoint_registration(&registration)
                .is_err()
        );
    }

    /// A harness with an alias is named by it on the command line and in a
    /// `harness:` block, beside its id.
    #[test]
    fn a_harness_is_named_by_its_id_and_every_alias() {
        let integration = Planned {
            artifact: None,
            aliases: &["alias-one", "alias-two"],
        };
        assert_eq!(
            integration.harness_keys(),
            ["planned", "alias-one", "alias-two"]
        );
        assert_eq!(integration.shim_name(), "alias-one");
    }

    /// Whether a launch would project anything follows what the
    /// contribution itself would carry.
    #[test]
    fn a_contribution_that_carries_something_would_activate() {
        let home = UzeHome::at(uze_testkit::temp::scratch("contributing-launch"));
        let ctx = RuntimeContext {
            cwd: home.root(),
            home: &home,
        };
        assert!(Contributing.runtime_contribution_would_activate(&ctx));
    }

    #[test]
    fn doctor_reads_whether_setup_ran_and_whether_it_was_verified() {
        let home = UzeHome::at(uze_testkit::temp::scratch("integration-status"));
        assert_eq!(
            UndeclaredIntegration.status(&home),
            IntegrationStatus::NotConfigured
        );

        state::record(
            &home,
            "undeclared",
            state::IntegrationRecord {
                version: None,
                strategy: "test".to_owned(),
            },
        )
        .unwrap();
        assert_eq!(
            UndeclaredIntegration.status(&home),
            IntegrationStatus::InstalledUnverified
        );

        state::record_provisioning(
            &home,
            "undeclared",
            &crate::provisioning::ProvisioningResult::blocked("no route"),
        )
        .unwrap();
        assert_eq!(
            UndeclaredIntegration.status(&home),
            IntegrationStatus::InstalledUnverified
        );

        state::record_provisioning(
            &home,
            "undeclared",
            &crate::provisioning::ProvisioningResult::verified(
                crate::provisioning::ProvisionAction::None,
                "existing-executable",
                HarnessDetection {
                    present: true,
                    version: None,
                },
            ),
        )
        .unwrap();
        assert_eq!(
            UndeclaredIntegration.status(&home),
            IntegrationStatus::InstalledVerified
        );
    }

    /// The default attach handles only what carries its whole desired state
    /// and reaches a harness through no schema: a text region here.
    #[test]
    fn a_planned_text_region_is_attached_and_receipted_for_its_resource() {
        let root = uze_testkit::temp::scratch("planned-region");
        let target = root.join("NOTES.md");
        let integration = Planned {
            artifact: Some(ManagedArtifact::ManagedTextRegion {
                target_file: target.clone(),
                region_identity: "uze-test".to_owned(),
                expected_content: "delivered".to_owned(),
            }),
            aliases: &[],
        };
        let resource = skill(&root, "review");

        let receipt = integration.attach_receipt(&resource).unwrap().unwrap();

        assert_eq!(receipt.package_id, resource.package_id.as_str());
        assert_eq!(receipt.resource_identity, Some(resource.identity()));
        assert_eq!(receipt.integration, "planned");
        assert_eq!(
            receipt.artifact.inspect_standard().state,
            AttachmentState::Matched
        );
        assert!(
            std::fs::read_to_string(&target)
                .unwrap()
                .contains("delivered")
        );
    }

    /// A generated file is the owning integration's to attach: the default
    /// leaves it alone.
    #[test]
    fn a_planned_generated_file_is_not_attached_by_the_default() {
        let root = uze_testkit::temp::scratch("planned-file");
        let path = root.join("agents").join("reviewer.md");
        let integration = Planned {
            artifact: Some(ManagedArtifact::GeneratedFile {
                path: path.clone(),
                content: "reviewer".to_owned(),
            }),
            aliases: &[],
        };

        assert_eq!(integration.attach(&skill(&root, "review")).unwrap(), None);
        assert!(!path.exists());
    }

    #[test]
    fn a_resource_with_no_managed_plan_is_not_attached() {
        let root = uze_testkit::temp::scratch("planned-nothing");
        let integration = Planned {
            artifact: None,
            aliases: &[],
        };
        assert_eq!(integration.attach(&skill(&root, "review")).unwrap(), None);
        assert_eq!(
            integration.attach_receipt(&skill(&root, "review")).unwrap(),
            None
        );
    }

    /// A missing text region carries its whole desired state in the
    /// receipt, so the default restores it.
    #[test]
    fn a_missing_standard_receipt_is_restored_from_the_receipt_alone() {
        let root = uze_testkit::temp::scratch("repair-region");
        let target = root.join("NOTES.md");
        let receipt = receipt_for(ManagedArtifact::ManagedTextRegion {
            target_file: target.clone(),
            region_identity: "uze-test".to_owned(),
            expected_content: "restored".to_owned(),
        });
        assert_eq!(
            receipt.artifact.inspect_standard().state,
            AttachmentState::Missing
        );

        assert!(
            UndeclaredIntegration
                .repair_missing_receipt(&receipt)
                .unwrap()
        );
        assert_eq!(
            receipt.artifact.inspect_standard().state,
            AttachmentState::Matched
        );
    }

    #[test]
    fn a_build_receipt_is_told_apart_by_its_identity() {
        let mut receipt = receipt_for(ManagedArtifact::IntegrationOwned {
            kind: BUILD_KIND.to_owned(),
            selector: "selector".to_owned(),
            detail: std::collections::BTreeMap::new(),
        });
        receipt.resource_identity = Some(BUILD_IDENTITY.to_owned());
        assert!(is_build_receipt(&receipt));

        receipt.resource_identity = Some("skill:review".to_owned());
        assert!(!is_build_receipt(&receipt));
        receipt.resource_identity = None;
        assert!(!is_build_receipt(&receipt));
    }

    /// A cache key differs whenever the attachment does, and is the same
    /// for the same one.
    #[test]
    fn a_cache_key_tells_attachments_apart() {
        let artifact = ManagedArtifact::IntegrationOwned {
            kind: "kind".to_owned(),
            selector: "selector".to_owned(),
            detail: std::collections::BTreeMap::new(),
        };
        let receipt = receipt_for(artifact.clone());
        let package_level = AttachmentReceipt {
            resource_identity: None,
            ..receipt.clone()
        };
        let other_package = AttachmentReceipt {
            package_id: "other@market".to_owned(),
            ..receipt.clone()
        };
        let other_harness = AttachmentReceipt {
            integration: "elsewhere".to_owned(),
            ..receipt.clone()
        };

        assert_eq!(receipt.cache_key(), receipt.clone().cache_key());
        let keys: std::collections::BTreeSet<String> =
            [&receipt, &package_level, &other_package, &other_harness]
                .iter()
                .map(|receipt| receipt.cache_key())
                .collect();
        assert_eq!(keys.len(), 4);
        assert!(keys.iter().all(|key| !key.is_empty()));
    }

    #[test]
    fn a_registration_is_misplaced_only_when_registered_elsewhere() {
        let at = |registered: Option<&str>| VendorRegistration {
            kind: VendorRegistrationKind::Marketplace,
            name: "market".to_owned(),
            expected: std::path::PathBuf::from("expected"),
            registered: registered.map(std::path::PathBuf::from),
        };
        assert!(!at(None).misplaced());
        assert!(!at(Some("expected")).misplaced());
        assert!(at(Some("elsewhere")).misplaced());
    }

    #[test]
    fn only_the_first_turn_is_the_degraded_channel() {
        assert!(ContextChannel::FirstTurn.is_degraded());
        for channel in [
            ContextChannel::Directory,
            ContextChannel::LaunchHook,
            ContextChannel::SessionPlugin,
        ] {
            assert!(!channel.is_degraded(), "channel: {channel:?}");
        }
    }

    #[test]
    fn a_conversation_another_agent_holds_is_not_answered() {
        let mine = SessionId::parse("mine").unwrap();
        let theirs = SessionId::parse("theirs").unwrap();
        let claimed = [theirs.clone()];
        let ctx = ObservationContext {
            cwd: Path::new("checkout"),
            since_unix: 0,
            preceded_by: None,
            claimed_elsewhere: &claimed,
        };
        assert!(ctx.is_unclaimed(&mine));
        assert!(!ctx.is_unclaimed(&theirs));
    }

    #[test]
    fn only_an_adapted_rules_route_needs_the_engine() {
        assert!(RulesRoute::adapted("engine").needs_engine());
        assert!(!RulesRoute::native("reads them").needs_engine());
        assert!(!RulesRoute::unsupported("nothing").needs_engine());
    }

    /// ADR-026: a capability invoked by label is invoked as
    /// `<plugin>:<capability>`.
    #[test]
    fn a_qualified_label_is_the_plugin_then_the_capability() {
        assert_eq!(qualified_capability_name("flow", "review"), "flow:review");

        let root = uze_testkit::temp::scratch("qualified-names");
        assert_eq!(
            qualified_exposure_name_candidates(&skill(&root, "review"), "flow"),
            ["flow:review"]
        );
        assert!(qualified_exposure_name_candidates(&mcp(&root, "server"), "flow").is_empty());
    }

    /// One candidate, qualified by the package so two plugins' same-named
    /// capabilities never propose the same name; none for a resource that
    /// has no name of its own.
    #[test]
    fn the_default_name_is_one_package_qualified_candidate() {
        let root = uze_testkit::temp::scratch("default-names");
        let resource = mcp(&root, "server");

        let candidates = default_exposure_name_candidates(&resource);
        assert_eq!(candidates.len(), 1, "{candidates:?}");
        assert!(candidates[0].starts_with(resource.package_id.as_str()));
        assert!(candidates[0].ends_with("server"));
        assert_eq!(
            UndeclaredIntegration.exposure_name_candidates(&resource),
            candidates
        );

        let unnamed = Resource::from_package(
            package_id(&root),
            root.clone(),
            Capability {
                kind: CapabilityKind::Mcp,
                path: root.join(".mcp.json"),
                payload: Vec::new(),
            },
        );
        assert!(default_exposure_name_candidates(&unnamed).is_empty());
    }

    /// A package's resource is seen under the plugin namespace when it is
    /// invoked by label, and under its own name otherwise.
    #[test]
    fn a_packaged_resource_is_named_by_the_plugin_it_is_active_under() {
        let root = uze_testkit::temp::scratch("packaged-names");
        let package = stored(&root, "alias");

        assert_eq!(
            UndeclaredIntegration
                .packaged_exposure_name(&package, &skill(&root, "review"))
                .as_deref(),
            Some("alias:review")
        );
        assert_eq!(
            UndeclaredIntegration
                .packaged_exposure_name(&package, &mcp(&root, "server"))
                .as_deref(),
            Some("server")
        );
    }

    /// ADR-036: a plugin is active under its own bare name unless an
    /// install-time alias resolved a collision.
    #[test]
    fn a_plugin_is_active_under_its_alias_or_else_its_own_name() {
        let root = uze_testkit::temp::scratch("active-name");
        let home = UzeHome::at(root.join("home"));
        let source = root.join("flow");
        std::fs::create_dir_all(source.join("skills").join("review")).unwrap();
        std::fs::write(
            source.join("plugin.json"),
            serde_json::json!({ "name": "flow" }).to_string(),
        )
        .unwrap();
        std::fs::write(
            source.join("skills").join("review").join("SKILL.md"),
            "# Review\n",
        )
        .unwrap();

        let bare = Resource::from_package(
            PackageId::from_marketplace_plugin("market", "flow", &source.join("plugin.json"))
                .unwrap(),
            source.clone(),
            Capability {
                kind: CapabilityKind::AgentSkill,
                path: source.join("skills").join("review").join("SKILL.md"),
                payload: Vec::new(),
            },
        );
        assert_eq!(active_plugin_name(&home, &bare), "flow");

        let stored = crate::UzeStore::new(home.clone())
            .ingest(
                &crate::MaterializedPackage::borrowed(
                    source.clone(),
                    crate::Provenance::of_local_path(&source),
                ),
                "market",
                Some("flow-two"),
            )
            .unwrap();
        let aliased = Resource::from_package(
            stored.id.clone(),
            stored.root.clone(),
            Capability {
                kind: CapabilityKind::AgentSkill,
                path: stored.root.join("skills").join("review").join("SKILL.md"),
                payload: Vec::new(),
            },
        );
        assert_eq!(active_plugin_name(&home, &aliased), "flow-two");
    }

    /// A harness whose plan delivers a managed artifact, or nothing.
    struct Planned {
        artifact: Option<ManagedArtifact>,
        aliases: &'static [&'static str],
    }
    impl IntegrationPort for Planned {
        fn id(&self) -> &'static str {
            "planned"
        }
        fn capabilities(&self) -> HarnessCapabilities {
            HarnessCapabilities::default()
        }
        fn exposure_plan(&self, _resource: &crate::Resource) -> ExposurePlan {
            let mechanism = match &self.artifact {
                Some(artifact) => ExposureMechanism::Managed(artifact.clone()),
                None => ExposureMechanism::Unsupported {
                    rationale: "nothing".to_owned(),
                },
            };
            ExposurePlan {
                route: crate::router::CompatibilityRoute::Native,
                mechanism,
                evidence: String::new(),
            }
        }
        fn aliases(&self) -> &'static [&'static str] {
            self.aliases
        }
    }

    /// A harness whose launch always carries an argument.
    struct Contributing;
    impl IntegrationPort for Contributing {
        fn id(&self) -> &'static str {
            "contributing"
        }
        fn capabilities(&self) -> HarnessCapabilities {
            HarnessCapabilities::default()
        }
        fn exposure_plan(&self, _resource: &crate::Resource) -> ExposurePlan {
            panic!("not used")
        }
        fn runtime_contribution(&self, _ctx: &RuntimeContext) -> HarnessRuntimeContribution {
            HarnessRuntimeContribution {
                extra_args: vec![OsString::from("--projected")],
                ..HarnessRuntimeContribution::passthrough()
            }
        }
    }

    use crate::capability::{Capability, CapabilityKind, Resource};
    use crate::store::PackageId;

    fn package_id(root: &Path) -> PackageId {
        PackageId::from_marketplace_plugin("market", "flow", &root.join("plugin.json")).unwrap()
    }

    fn skill(root: &Path, name: &str) -> Resource {
        Resource::from_package(
            package_id(root),
            root.to_path_buf(),
            Capability {
                kind: CapabilityKind::AgentSkill,
                path: root.join("skills").join(name).join("SKILL.md"),
                payload: Vec::new(),
            },
        )
    }

    fn mcp(root: &Path, name: &str) -> Resource {
        Resource::from_package_named(
            package_id(root),
            root.to_path_buf(),
            Capability {
                kind: CapabilityKind::Mcp,
                path: root.join(".mcp.json"),
                payload: Vec::new(),
            },
            name.to_owned(),
        )
    }

    fn stored(root: &Path, active_name: &str) -> StoredPackage {
        StoredPackage {
            id: package_id(root),
            root: root.to_path_buf(),
            manifest: root.join("plugin.json"),
            provenance: crate::Provenance::of_local_path(root),
            active_name: active_name.to_owned(),
            asked_by_person: false,
        }
    }

    fn receipt_for(artifact: ManagedArtifact) -> AttachmentReceipt {
        AttachmentReceipt {
            package_id: "flow@market".to_owned(),
            resource_identity: Some("skill:review".to_owned()),
            integration: "undeclared".to_owned(),
            artifact,
        }
    }
}
