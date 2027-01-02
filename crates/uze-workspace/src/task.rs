//! A task: one agent launch UZE made in a project, from the moment it
//! started to the moment its work reached the target.
//!
//! # Identity is not the label
//!
//! An agent's identifier is generated once and never changes; for a task
//! it keys the branch (`agent/<id>`), the checkout it runs in, and its
//! persisted state. The label is derived from the prompt and names the
//! tab. Keeping them apart is what makes a name free to change and a
//! collision impossible. The identifier is an *agent's*, not a task's:
//! an agent that never left the project's own root carries one too, and
//! it is what a reader holds before it knows which kind it has.
//!
//! # Storage
//!
//! One JSON document per project at `UzeHome::tasks_path`, outside every
//! checkout by construction, so removing a worktree can never remove
//! history. Written atomically, and carrying its shape: one a newer build
//! wrote is refused, never guessed at; an older one this build has a rung
//! for is carried across, and one it cannot read at all is set aside and
//! the project recorded again ([`locked_reporting`]).
//!
//! Atomic is not the same as serialized: every change goes through
//! [`locked`], which holds the document for the whole read-modify-write so
//! two of the client's threads cannot each write back the version they
//! read.

use std::{
    cell::RefCell,
    collections::BTreeSet,
    fmt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use uze_core::path::Canonical as _;

use serde::{Deserialize, Serialize};

use crate::{
    Result, checkout::CheckoutId, digest, harness_runtime::project_id_for, home::UzeHome,
    persistence::write_atomic, worktree::BRANCH_PREFIX,
};

pub const SCHEMA_VERSION: u32 = 5;

/// Long enough to read, short enough for a sidebar.
const LABEL_MAX_CHARS: usize = 40;

/// How long the record of an agent that ended holding nothing is kept:
/// what lets a conversation be found and continued weeks later, and the
/// one place deciding when an agent stops being listed — a surface shows
/// every record there is, and only the record's age takes one away.
pub const RECORD_KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);
pub(crate) const IDENTIFIER_CHARS: usize = 6;

/// A generated, immutable identifier for an agent UZE launched — what a
/// launch carries, what a conversation is keyed by, and what an agent
/// keeps whether or not it is isolated.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct AgentId(String);

impl AgentId {
    pub fn generate() -> Self {
        Self(generated_identifier(b"agent"))
    }

    /// An identifier recorded somewhere else first — a shelf names the task
    /// it was made for, and a task adopted from it keeps that name.
    pub fn adopted(id: &str) -> Self {
        Self(id.to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The branch a task's work lives on while it stays local and nobody has
/// named it: the identifier under UZE's own prefix.
fn generated_branch(id: &AgentId) -> String {
    format!("{BRANCH_PREFIX}{}", id.as_str())
}

impl fmt::Display for AgentId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Six lowercase alphanumerics from a digest of time, process and a
/// per-process counter. Not a security token: it only has to be unique
/// among the identifiers one machine generates, and readable in a path.
pub(crate) fn generated_identifier(kind: &[u8]) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = uze_platform::clock::since_epoch().as_nanos();
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut material = Vec::with_capacity(48);
    material.extend_from_slice(kind);
    material.extend_from_slice(&nanos.to_le_bytes());
    material.extend_from_slice(&std::process::id().to_le_bytes());
    material.extend_from_slice(&counter.to_le_bytes());
    let mut value = digest::fnv1a64(&material);
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    (0..IDENTIFIER_CHARS)
        .map(|_| {
            let index = (value % ALPHABET.len() as u64) as usize;
            value /= ALPHABET.len() as u64;
            ALPHABET[index] as char
        })
        .collect()
}

/// Where a task's branch starts: a ref, normally the target.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Base {
    Ref(String),
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum WorkState {
    /// The agent is live and nothing has been observed yet.
    Running,
    /// The last evaluation found uncommitted changes in the checkout.
    Uncommitted,
    /// Commits ahead of the base on a clean tree: delivery may be offered.
    Ready,
    /// Delivery is in progress.
    Integrating,
    /// A rebase stopped on these files; the rebase is paused in the checkout.
    Conflicted { files: Vec<PathBuf> },
    /// The gate failed on the rebased commits.
    GateFailed,
    /// The work is in the target.
    Integrated,
    /// The agent is gone and its work is kept: commits on its branch the
    /// target lacks, or a shelf (`checkout::shelf`).
    Shelved,
    /// The agent is gone and its branch held nothing to deliver. Ended,
    /// like `Integrated` and `Shelved`, but the only one of the three that
    /// never had work: saying "delivered" of it would claim a delivery
    /// nobody made.
    Closed,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Agent {
    pub id: AgentId,
    /// The harness of this agent's latest launch, recorded by the placement
    /// that keyed it — an agent continued on another harness runs that one
    /// from then on, and every harness it ran is a key of its conversation
    /// record. A fact rather than an inference: the process a pane is running answers "what is
    /// alive there now", which is a different question and stops being
    /// answerable the moment the harness exits.
    pub harness: String,
    /// The name a person reads for this agent. Derived from the branch
    /// once the work is named (`worktree::label_of`), and the identifier
    /// until then.
    pub label: String,
    pub created_at_unix: u64,
    /// When no live pane carried this agent any more. `None` while live.
    pub ended_at_unix: Option<u64>,
    /// Where the work stands in the checkout this agent sits in.
    ///
    /// The *checkout's*, not this agent's alone. An isolated agent has a
    /// checkout to itself, so the two coincide and always did. An agent in
    /// the project's own root shares one with the operator and with any
    /// sibling agent, and they all read the same answer — which is the
    /// truth about where they are, and a better answer than the nothing
    /// this used to give them.
    ///
    /// It lived inside [`Isolation`] until this shape, on the argument
    /// that `Ready` is not representable without a checkout to be ready
    /// in. Every agent has a checkout to be ready in; only an isolated one
    /// has a checkout *of its own*. That is a fact about ownership, and
    /// this is a fact about work.
    pub state: WorkState,
    /// The checkout of its own, once it has one. `None` is an agent
    /// working in the project's root, on whatever branch the operator is
    /// on: it has no branch of its own to deliver and nothing to preserve,
    /// which is why those facts live inside this and not beside it.
    pub isolation: Option<Isolation>,
    /// For a subagent's checkout, the agent it was split from. A child is
    /// held until it is joined or its agent ends, and nothing else about
    /// an agent's lifecycle — readiness, naming, delivery, following the
    /// target — applies to it. Additive rather than a new shape: an older
    /// build that drops it is corrected from the checkout's own record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<AgentId>,
    /// The digest of the secret this agent's latest launch was issued
    /// ([`Agent::issue_launch_key`]): what a process proves it is this
    /// agent with, since the identifier and the directory it claims are
    /// both its own to choose. Additive rather than a new shape. `None` is
    /// a record from before launches were issued one, and it admits no
    /// claim (see [`Agent::admits_launch`]); the next placement issues it
    /// a key. A subagent is issued one when it is split, which no process
    /// holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch_key: Option<String>,
}

/// What an isolated agent has that an agent in the root does not: a
/// branch of its own, a checkout to work in, and the whole vocabulary of
/// readiness and delivery that only means anything against them.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Isolation {
    pub base: Base,
    /// The base's tip when the branch was last rebased onto it — what a
    /// restack would use as the old base, so the parent's commits are never
    /// replayed into a child.
    pub base_commit: String,
    pub target: String,
    pub branch: String,
    pub checkout: Option<CheckoutId>,
    /// The checkout this task held before it was released, so resuming it
    /// prefers the directory its harness left its conversation in.
    /// Additive: an older build that drops it costs a resume somewhere else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_checkout: Option<CheckoutId>,
    /// The readable name UZE published the branch under, when that is not
    /// the branch's own name. The one half of publication that Git cannot
    /// be asked for: an unnamed agent's branch leaves under a name derived
    /// for it, and nothing on the machine ties the two together but this.
    /// Everything else about publication — whether the branch is on the
    /// remote at all, and what the remote holds — is read from the
    /// repository's remote-tracking refs, so a push somebody else made
    /// counts exactly as much as one UZE made.
    pub published_as: Option<String>,
    /// The commit UZE last pushed under `published_as`, or found there and
    /// held by the branch before rebasing it: the only remote tip a
    /// delivery may overwrite. A branch whose remote tip is anything else
    /// is somebody's — a colleague's of the same name, or commits pushed
    /// by hand — and is pushed to only by fast-forward. Additive rather
    /// than a new shape: an older build that drops it costs one force a
    /// delivery will not make, never one it should not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_tip: Option<String>,
    /// The number of the request open on the forge for the published
    /// branch, once one was found. Read off the remote like every other
    /// readiness fact, never announced by the agent that opened it.
    pub published_request: Option<u32>,
    /// The branch `published_request` was found for. A number answers for
    /// one branch, and the agent outlives it: the agent that delivered keeps
    /// working, often on a new branch with a request of its own.
    pub request_branch: Option<String>,
    /// When the remote was last asked whether a request exists for this
    /// branch, so the question is asked on a clock instead of on every
    /// evaluation: it is the one publication fact that costs a network
    /// round trip, and it stops being asked the moment it is answered.
    pub request_asked_at_unix: Option<u64>,
}

impl Agent {
    /// The agent's own isolation, when it has one.
    pub fn isolation(&self) -> Option<&Isolation> {
        self.isolation.as_ref()
    }

    pub fn isolation_mut(&mut self) -> Option<&mut Isolation> {
        self.isolation.as_mut()
    }

    pub fn is_isolated(&self) -> bool {
        self.isolation.is_some()
    }

    pub fn is_live(&self) -> bool {
        self.ended_at_unix.is_none()
    }

    /// Records that the agent's last pane is gone. Idempotent: the first
    /// ending stands.
    pub fn end(&mut self) {
        if self.ended_at_unix.is_none() {
            self.ended_at_unix = Some(now_unix());
        }
    }

    /// Records that a pane carries the agent again, so the age its record
    /// is kept for counts from its next ending rather than its first.
    pub fn revive(&mut self) {
        self.ended_at_unix = None;
    }

    /// The directory this agent may stand in, under the project root the
    /// store is keyed by: its own slot, or the project's root. `None` for
    /// an isolated agent whose checkout is gone — nowhere is its own any
    /// more.
    pub(crate) fn own_directory(&self, project_root: &Path) -> Option<PathBuf> {
        match &self.isolation {
            Some(isolation) => isolation
                .checkout
                .as_ref()
                .map(|checkout| checkout.directory(project_root)),
            None => Some(project_root.to_path_buf()),
        }
    }

    /// Whether this work carries a name somebody chose, rather than one
    /// UZE is still holding for it.
    ///
    /// The test is the namespace, not the identifier: `agent/` is UZE's
    /// own, and a branch inside it — the generated identifier, or one a
    /// checkout was adopted on — is still UZE's to name. Putting a name
    /// outside the namespace is exactly what naming does, so "outside the
    /// prefix" and "somebody chose this" are the same fact.
    ///
    /// One predicate for the whole codebase: a name anybody chose — the
    /// agent, the operator, an earlier automatic step — is final, and every
    /// later mechanism asks this same question rather than inventing its
    /// own notion of "unnamed". An agent with no branch has nothing to
    /// name, and answers `false` to a question nobody should be asking it.
    pub fn is_named(&self) -> bool {
        self.isolation
            .as_ref()
            .is_some_and(|isolation| !isolation.branch.starts_with(BRANCH_PREFIX))
    }

    /// Whether the label is one somebody typed, rather than one UZE
    /// derived: neither the generated identifier nor what the branch says.
    /// A branch named later leaves such a label as it is.
    pub fn has_chosen_label(&self) -> bool {
        self.label != self.id.as_str()
            && self
                .isolation
                .as_ref()
                .is_none_or(|isolation| self.label != crate::worktree::label_of(&isolation.branch))
    }

    /// Takes `branch` as this agent's name, deriving the visible label
    /// from it. The caller owns the Git rename and the validation; this is
    /// the record of it, and only an isolated agent has a branch to be
    /// named by — naming any other is refused before this is reached.
    pub fn take_name(&mut self, branch: String) {
        debug_assert!(
            self.is_isolated(),
            "an agent with no branch has no name to take"
        );
        self.label = crate::worktree::label_of(&branch);
        if let Some(isolation) = &mut self.isolation {
            isolation.branch = branch;
        }
    }

    /// Takes `name` as the visible label of an agent with no branch of
    /// its own. The name is judged by the caller, exactly as a branch
    /// would be, so a label reads the same wherever the agent was placed.
    pub fn take_label(&mut self, name: &str) {
        debug_assert!(
            !self.is_isolated(),
            "an isolated agent is named by its branch"
        );
        self.label = crate::worktree::label_of(name);
    }

    /// An agent launched into the project's own root: no branch, no
    /// checkout, nothing to deliver.
    pub fn in_the_root(harness: &str) -> Self {
        let id = AgentId::generate();
        Self {
            label: id.as_str().to_owned(),
            id,
            harness: harness.to_owned(),
            created_at_unix: now_unix(),
            ended_at_unix: None,
            state: WorkState::Running,
            isolation: None,
            parent: None,
            launch_key: None,
        }
    }

    /// Issues the secret a launch of this agent carries, keeping only its
    /// digest: every earlier launch's secret stops being this agent's.
    pub fn issue_launch_key(&mut self) -> std::io::Result<String> {
        let secret = uze_platform::secret::token()?;
        self.launch_key = Some(uze_core::digest::secret_sha256(&secret));
        Ok(secret)
    }

    /// Whether `secret` is the one this agent's latest launch was issued.
    ///
    /// A record issued no key admits nothing: absent proof is no proof,
    /// and a record that admitted any secret let any process act as that
    /// agent (audit WKS-5). A record from before keys were issued is
    /// refused until its next placement issues it one; until then its
    /// relaunched tab starts its harness fresh rather than resuming.
    pub(crate) fn admits_launch(&self, secret: &str) -> bool {
        self.launch_key.as_deref().is_some_and(|recorded| {
            uze_platform::secret::matches(
                uze_core::digest::secret_sha256(secret).as_bytes(),
                recorded.as_bytes(),
            )
        })
    }

    /// An agent launched straight into a checkout of its own, as a
    /// project that declares isolation by default does it.
    pub fn isolated(
        harness: &str,
        prompt: Option<&str>,
        base: Base,
        base_commit: String,
        target: String,
    ) -> Self {
        let mut agent = Self::in_the_root(harness);
        if let Some(prompt) = prompt {
            agent.label = label_from_prompt(prompt, &agent.id);
        }
        agent.isolation = Some(Isolation::cut(&agent.id, base, base_commit, target));
        agent
    }
}

impl Isolation {
    /// A branch of this agent's own, cut from `base_commit`.
    pub fn cut(id: &AgentId, base: Base, base_commit: String, target: String) -> Self {
        Self {
            base,
            base_commit,
            target,
            branch: generated_branch(id),
            checkout: None,
            last_checkout: None,
            published_as: None,
            published_tip: None,
            published_request: None,
            request_branch: None,
            request_asked_at_unix: None,
        }
    }

    /// Drops the request this agent had, so the next evaluation asks the
    /// remote afresh.
    pub fn forget_request(&mut self) {
        self.published_request = None;
        self.request_branch = None;
        self.request_asked_at_unix = None;
    }

    /// Drops the request unless it was found for `branch` — the name the
    /// work is published under now, or `None` while it is not published.
    pub(crate) fn forget_request_unless_for(&mut self, branch: Option<&str>) {
        if self.published_request.is_some() && self.request_branch.as_deref() != branch {
            self.forget_request();
        }
    }
}

/// Seconds since the epoch — how every time this record keeps is written.
pub fn now_unix() -> u64 {
    uze_platform::clock::since_epoch().as_secs()
}

/// The first non-empty line of `prompt`, lower-cased, non-alphanumerics
/// collapsed to single hyphens, cut at a word boundary; the identifier when
/// nothing usable remains.
pub(crate) fn label_from_prompt(prompt: &str, fallback: &AgentId) -> String {
    let Some(line) = prompt.lines().map(str::trim).find(|line| !line.is_empty()) else {
        return fallback.as_str().to_owned();
    };
    let mut slug = String::new();
    let mut pending_separator = false;
    for character in line.chars() {
        if character.is_alphanumeric() {
            if pending_separator && !slug.is_empty() {
                slug.push('-');
            }
            pending_separator = false;
            slug.extend(character.to_lowercase());
        } else {
            pending_separator = true;
        }
    }
    if slug.is_empty() {
        return fallback.as_str().to_owned();
    }
    crate::worktree::cut_at_word_boundary(&slug, LABEL_MAX_CHARS)
}

/// Every agent a project's launches recorded, isolated in a slot of its
/// own or running in the project's own directory. One document, one lock,
/// one sweep, because a launch is the same event either way and a reader
/// handed an identifier does not know yet which it names.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AgentStore {
    pub schema_version: u32,
    /// Every agent this project's launches recorded, isolated or not.
    /// One collection, because one identifier names one agent: a reader
    /// handed an id used to have to ask which of two lists it came from,
    /// and isolating an agent used to mean moving it between them while
    /// a sweep could see it twice.
    pub agents: Vec<Agent>,
}

impl Default for AgentStore {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            agents: Vec::new(),
        }
    }
}

impl AgentStore {
    pub fn get(&self, id: &AgentId) -> Option<&Agent> {
        self.agents.iter().find(|agent| &agent.id == id)
    }

    pub fn get_mut(&mut self, id: &AgentId) -> Option<&mut Agent> {
        self.agents.iter_mut().find(|agent| &agent.id == id)
    }

    /// The agent an identifier names.
    pub fn agent(&self, id: &str) -> Option<&Agent> {
        self.agents.iter().find(|agent| agent.id.as_str() == id)
    }

    pub fn agent_mut(&mut self, id: &str) -> Option<&mut Agent> {
        self.agents.iter_mut().find(|agent| agent.id.as_str() == id)
    }

    /// Every isolated agent, in the order they were recorded.
    pub fn isolated(&self) -> impl Iterator<Item = &Agent> {
        self.agents.iter().filter(|agent| agent.is_isolated())
    }

    /// The agent standing in `checkout` now. A released agent lets go of
    /// its checkout, so normally only one names it; a store an earlier build
    /// wrote can still have several, and then the one recorded last was the
    /// last placed there. Never decided by creation time: a clock that
    /// steps back would hand the slot of an agent at work to one long gone.
    pub fn slot_owner(&self, checkout: &CheckoutId) -> Option<&Agent> {
        self.agents.iter().rfind(|agent| {
            agent
                .isolation
                .as_ref()
                .is_some_and(|isolation| isolation.checkout.as_ref() == Some(checkout))
        })
    }

    /// Points every subagent at its agent's branch as it is now. A
    /// subagent delivers into its agent's branch by definition, and that
    /// branch is renamed by more than one pass — asked by name, named from
    /// the first commit, renamed by hand. A child left naming the old one
    /// was judged against a ref that no longer exists: its work counted as
    /// unjoined however empty it was, refusing its agent's delivery and
    /// shelving both on release.
    pub fn follow_parent_branches(&mut self) {
        let branches: Vec<(AgentId, String)> = self
            .agents
            .iter()
            .filter_map(|agent| Some((agent.id.clone(), agent.isolation()?.branch.clone())))
            .collect();
        for child in &mut self.agents {
            let Some(parent) = child.parent.clone() else {
                continue;
            };
            if let Some((_, branch)) = branches.iter().find(|(id, _)| *id == parent)
                && let Some(isolation) = child.isolation_mut()
                && isolation.target != *branch
            {
                isolation.target = branch.clone();
            }
        }
    }

    /// Every agent that is the [`slot_owner`](Self::slot_owner) of its own
    /// checkout.
    pub fn slot_owners(&self) -> BTreeSet<AgentId> {
        self.agents
            .iter()
            .filter_map(|agent| self.slot_owner(agent.isolation.as_ref()?.checkout.as_ref()?))
            .map(|owner| owner.id.clone())
            .collect()
    }

    /// Adds or replaces by identifier.
    pub fn upsert(&mut self, agent: Agent) {
        match self.get_mut(&agent.id) {
            Some(existing) => *existing = agent,
            None => self.agents.push(agent),
        }
    }
}

/// The document for `project_root`, keyed on the canonical root.
pub fn store_path(home: &UzeHome, project_root: &Path) -> PathBuf {
    home.tasks_path(&project_id(project_root))
}

/// Whether `project_root` has tasks recorded.
pub fn is_recorded(home: &UzeHome, project_root: &Path) -> bool {
    store_path(home, project_root).exists()
}

fn project_id(project_root: &Path) -> String {
    let canonical = project_root
        .canonical()
        .unwrap_or_else(|_| project_root.to_path_buf());
    project_id_for(&canonical)
}

/// The project's tasks; empty when nothing was ever recorded.
pub fn load(home: &UzeHome, project_root: &Path) -> Result<AgentStore> {
    Ok(read_document(&store_path(home, project_root))?.unwrap_or_default())
}

/// The document at `path`, or `None` when nothing was ever recorded
/// there. A shape this build knows is carried across; an error says this
/// build cannot read what is there.
///
/// The shape is read before the document, and a document with no shape at
/// all is shape 1 — both of which `uze-document` now holds for every
/// record, having first been learnt here: every field of an [`Agent`] is
/// required, so a document written under an older schema failed to
/// deserialize — `missing field ...` — long before a guard comparing
/// versions could look at it. The guard was dead for exactly the case it
/// exists for, and what the operator saw was a parse error about a file
/// they never wrote.
fn read_document(path: &Path) -> Result<Option<AgentStore>> {
    Ok(uze_document::read::<AgentStore>(path)?.record())
}

/// A record: which agent worked where, on what branch, under what label.
/// Git still has the branches and the checkouts — which is what makes the
/// floor beneath the ladder worth having — but the labels, the publication
/// and the base a branch was cut from are only ever here.
impl uze_document::Shaped for AgentStore {
    const SHAPE: u32 = SCHEMA_VERSION;
    const KIND: &'static str = "agents";

    /// Shape 3 kept where the work stood *inside* the isolation, on the
    /// argument that `Ready` is not representable without a checkout to be
    /// ready in. Every agent has a checkout to be ready in; only an
    /// isolated one has a checkout of its own. So the state moved beside
    /// the isolation rather than inside it, and an agent in the project's
    /// own root — which had no state at all, and therefore no mark on any
    /// surface — now reads the one the checkout it sits in has.
    ///
    /// The rung lifts it. An agent that had none was in the root and had
    /// nothing observed of it yet, which is exactly `Running`.
    ///
    /// Shape 5 renames `parked` to `shelved`.
    fn ladder() -> uze_document::Ladder {
        &[
            uze_document::Step {
                from: 3,
                to: 4,
                lasts: uze_document::earlier::Lasts::Unbounded,
                climb: |mut document| {
                    if let Some(agents) = document
                        .get_mut("agents")
                        .and_then(serde_json::Value::as_array_mut)
                    {
                        for agent in agents {
                            let Some(agent) = agent.as_object_mut() else {
                                continue;
                            };
                            let lifted = agent
                                .get_mut("isolation")
                                .and_then(serde_json::Value::as_object_mut)
                                .and_then(|isolation| isolation.remove("state"))
                                .unwrap_or_else(|| serde_json::json!({ "state": "running" }));
                            agent.insert("state".to_owned(), lifted);
                        }
                    }
                    Ok(document)
                },
            },
            // Shape 4 called an ended agent holding work `parked`, after the
            // checkout it kept. The work is kept on its branch and its shelf
            // now, never in a checkout, and the state says so.
            uze_document::Step {
                from: 4,
                to: 5,
                lasts: uze_document::earlier::Lasts::Unbounded,
                climb: |mut document| {
                    if let Some(agents) = document
                        .get_mut("agents")
                        .and_then(serde_json::Value::as_array_mut)
                    {
                        for state in agents
                            .iter_mut()
                            .filter_map(|agent| agent.get_mut("state"))
                            .filter_map(|state| state.get_mut("state"))
                            .filter(|tag| *tag == "parked")
                        {
                            *state = serde_json::json!("shelved");
                        }
                    }
                    Ok(document)
                },
            },
        ]
    }
}

/// What reading the document had to do before it could answer.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Recovery {
    /// The document this build could not carry across, moved out of the
    /// way with the reason it could not be read.
    pub set_aside: Option<SetAside>,
}

/// A document UZE could not read, kept rather than overwritten.
pub type SetAside = uze_document::SetAside;

/// Moves the document aside so the project can be recorded again, and
/// says what was moved.
///
/// The floor beneath the ladder, reached only by a shape with no rung.
/// Only ever under the mutation lock: with the lock held no other pass is
/// publishing the file, so bytes that do not read are genuinely unreadable
/// rather than a write caught halfway. What the project loses is UZE's own
/// labels and publication records — `checkout::reconcile` adopts every
/// checkout Git still registers on the same pass, and the work itself was
/// never in this file to begin with.
fn set_aside(path: &Path, reason: &uze_document::DocumentError) -> Result<Recovery> {
    let moved = uze_document::set_aside(path, <AgentStore as uze_document::Shaped>::KIND, reason)?;
    Ok(Recovery {
        set_aside: Some(moved),
    })
}

/// Replaces the document atomically: readers see the previous version or
/// this one, never a truncated file.
pub fn save(home: &UzeHome, project_root: &Path, store: &AgentStore) -> Result<()> {
    // Marked before it is written, so a project that has records always
    // has the marker that says which repository they are about. A sweep
    // meeting one without the other could enumerate agents it could not
    // locate, which is the state this replaced.
    crate::record::ensure(home, project_root)?;
    let payload = serde_json::to_vec_pretty(store).expect("task store serialization is infallible");
    write_atomic(&store_path(home, project_root), &payload)
}

/// How long a mutation waits for another one to finish. Longer than
/// `uze_git::DEFAULT_WRITE_TIMEOUT` on purpose: this lock is the outer
/// one, and what it guards may itself wait that long for Git.
const MUTATION_TIMEOUT: Duration = Duration::from_secs(120);
const MUTATION_RETRY: Duration = Duration::from_millis(20);

/// Reads, changes and writes back the project's tasks as one operation.
///
/// [`load`] → mutate → [`save`] is not one operation without this. The
/// client evaluates, delivers, places and reconciles occupancy on four
/// threads against the same document, so two overlapping passes each write
/// back the version they read and the later one erases the other: a
/// delivered task comes back `Ready` and is delivered a second time, or a
/// placed agent's record is dropped and nothing knows its slot is taken.
///
/// A mutation that answers `Err` is not saved, so a pass that gave up
/// leaves the document exactly as it found it.
///
/// # Lock order
///
/// This is always the **outer** lock. Everything it guards speaks to Git,
/// and Git serializes itself under `uze_git`'s repository write lock;
/// taking the two the other way round anywhere would be an inversion.
/// Keep what runs inside to the read-modify-write and the Git it needs —
/// a project's `setup` command, or anything else unbounded, belongs
/// outside.
///
/// Unbounded is the word, not slow: a project's gate has half an hour and
/// the `git fetch` and `git push` a delivery makes have no bound at all.
/// Both of the passes that run one — placing an agent, delivering a task
/// — take this twice around it rather than once through it: once to write
/// down what they are about to do, once to write down what happened. The
/// state they write in between (`Integrating`, for a delivery) is what
/// every other pass reads to leave the task alone while it runs.
pub fn locked<T>(
    home: &UzeHome,
    project_root: &Path,
    mutate: impl FnOnce(&mut AgentStore) -> Result<T>,
) -> Result<T> {
    locked_reporting(home, project_root, mutate).map(|(outcome, _)| outcome)
}

/// [`locked`], saying what reading the document had to set aside first.
///
/// A document this build cannot read is not a reason to refuse the work:
/// it is how every agent in the project stops being placeable at once,
/// over a file the operator never wrote — an older UZE's schema, a hand
/// edit, corruption. The document is set aside, the project is recorded
/// again from an empty one, and the caller is handed the fact so it can
/// be said once rather than inferred from a sidebar that emptied.
///
/// Reading and setting aside both happen under the lock, which is what
/// makes the judgement safe: a reader without it can catch a write
/// halfway and would move a document that was never broken.
pub fn locked_reporting<T>(
    home: &UzeHome,
    project_root: &Path,
    mutate: impl FnOnce(&mut AgentStore) -> Result<T>,
) -> Result<(T, Recovery)> {
    // Before the lock, whose file is what would otherwise create the
    // project's directory: `ensure` carries the previous layout's records
    // in only while that directory is new, and a lock taken first left a
    // release's agents behind at the old name while this build recorded
    // its own beside nothing.
    crate::record::ensure(home, project_root)?;
    let _held = guard_at_the_records_lock(home, project_root)?;
    let path = store_path(home, project_root);
    // Read in the document crate's own vocabulary rather than through
    // `read_document`, so the direction rule — which shape may be set
    // aside and which may never be — is asked of the one place that holds
    // it instead of being restated here.
    let (mut store, recovery) = match uze_document::read::<AgentStore>(&path) {
        Ok(carried) => (carried.or_default(), Recovery::default()),
        Err(reason) if uze_document::may_be_set_aside(&reason) => {
            (AgentStore::default(), set_aside(&path, &reason)?)
        }
        Err(error) => return Err(error.into()),
    };
    let read = store.clone();
    let outcome = mutate(&mut store)?;
    // Most passes change nothing, and each write is a synced replacement
    // of the whole document: written only when there is something to say,
    // or when what was there had to be set aside and is gone.
    if store != read || recovery.set_aside.is_some() || !path.exists() {
        save(home, project_root, &store)?;
    }
    Ok((outcome, recovery))
}

/// The record's mutation lock, taken again if the record moved to today's
/// name during the wait: the lock it waited on guards nothing any more, and
/// a path composed before the wait names a file that is gone, which would
/// read as no agents and replace the record that moved.
fn guard_at_the_records_lock(home: &UzeHome, project_root: &Path) -> Result<MutationGuard> {
    let id = project_id(project_root);
    loop {
        let lock = home.tasks_lock_path(&id);
        let guard = MutationGuard::acquire(&lock)?;
        if home.tasks_lock_path(&id) == lock {
            return Ok(guard);
        }
    }
}

/// Proof that no other delivery in the project is running: held from the
/// claim that marks a task [`WorkState::Integrating`] until the outcome is
/// written over it, and released by the kernel however its holder ends.
///
/// The record alone cannot say whether a delivery is still alive. A
/// process killed during a gate of half an hour, a panic, or an outcome
/// that could not be written each leave the task `Integrating` with
/// nothing behind it, and every pass leaves such a task alone — its
/// checkout was never given back. This is what tells the two apart.
///
/// Acquired before [`locked`], never inside it: inside, it is only probed
/// with [`DeliveryLock::idle`], which never waits, so no order of the two
/// can deadlock.
pub struct DeliveryLock {
    _held: crate::file_lock::Held,
}

impl DeliveryLock {
    /// Waits for the delivery running in the project to finish, as long as
    /// the repository write lock every delivery takes next: a second one
    /// already waited that long for the first, only after claiming its task.
    pub fn acquire(home: &UzeHome, project_root: &Path) -> Result<Self> {
        Self::waiting(home, project_root, uze_git::DEFAULT_WRITE_TIMEOUT)
    }

    /// The lock when no delivery holds it, `None` when one does — or when
    /// the platform could not say, which must never read as "nobody".
    pub fn idle(home: &UzeHome, project_root: &Path) -> Option<Self> {
        Self::waiting(home, project_root, Duration::ZERO).ok()
    }

    fn waiting(home: &UzeHome, project_root: &Path, patience: Duration) -> Result<Self> {
        Ok(Self {
            _held: crate::file_lock::Held::acquire(
                &home.delivery_lock_path(&project_id(project_root)),
                patience,
            )?,
        })
    }
}

/// Gives a task back to evaluation when the delivery its record names is
/// gone: `lock` is the proof that none is running. Returns the tasks that
/// were given back.
pub fn reclaim_orphaned_deliveries(store: &mut AgentStore, _lock: &DeliveryLock) -> Vec<AgentId> {
    store
        .agents
        .iter_mut()
        .filter(|agent| agent.state == WorkState::Integrating)
        .map(|agent| {
            // `Ready` is only where the evaluation starts from: it is
            // the state every delivery claims, and the pass that follows
            // reads where the work actually stands — delivered on the
            // forge, rebased, or still to go.
            agent.state = WorkState::Ready;
            agent.id.clone()
        })
        .collect()
}

thread_local! {
    /// Lock files this thread already holds, so a nested mutation degrades
    /// to a lost update rather than to a deadlock against itself. No path
    /// nests today and the assertion below fails a test build over one.
    static HELD: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

/// Proof the document is this thread's to rewrite; releasing it is
/// dropping this.
struct MutationGuard {
    /// `None` when this thread already held the lock.
    owned: Option<(PathBuf, crate::persistence::FileLock)>,
}

impl MutationGuard {
    fn acquire(lock: &Path) -> Result<Self> {
        let path = lock.to_path_buf();
        if HELD.with(|held| held.borrow().contains(&path)) {
            debug_assert!(
                false,
                "a task mutation nested inside another: the inner one reads a document the \
                 outer has not written yet"
            );
            return Ok(Self { owned: None });
        }
        let file = crate::persistence::FileLock::acquire(&path, MUTATION_TIMEOUT, MUTATION_RETRY)?;
        HELD.with(|held| held.borrow_mut().push(path.clone()));
        Ok(Self {
            owned: Some((path, file)),
        })
    }
}

impl Drop for MutationGuard {
    fn drop(&mut self) {
        if let Some((path, _file)) = self.owned.take() {
            HELD.with(|held| held.borrow_mut().retain(|held| held != &path));
            // Dropping the lock releases the `flock`.
        }
    }
}

/// The rungs of this module's record's ladder, for the crate's
/// [`earlier`](crate::earlier) registry.
pub(crate) fn rungs() -> Vec<uze_document::earlier::Earlier> {
    uze_document::earlier::rungs::<AgentStore>(file!())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UzeError;
    use std::{
        collections::HashSet,
        fs,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };

    fn home(label: &str) -> UzeHome {
        UzeHome::at(uze_testkit::temp::scratch(label))
    }

    fn task(prompt: &str) -> Agent {
        Agent::isolated(
            "claude",
            Some(prompt),
            Base::Ref("main".into()),
            "0123abcd".into(),
            "main".into(),
        )
    }

    /// The branch half of an agent the test built isolated.
    fn isolation(agent: &Agent) -> &Isolation {
        agent.isolation().expect("the agent was built isolated")
    }

    #[test]
    fn identifiers_are_short_path_safe_and_distinct() {
        let ids: HashSet<String> = (0..500)
            .map(|_| AgentId::generate().as_str().to_owned())
            .collect();
        assert_eq!(ids.len(), 500);
        for id in &ids {
            assert_eq!(id.chars().count(), IDENTIFIER_CHARS);
            assert!(
                id.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            );
        }
    }

    #[test]
    fn the_label_comes_from_the_prompt_and_the_branch_from_the_identifier() {
        let task = task("  \nFix the auth redirect loop!\nMore details below.");
        assert_eq!(task.label, "fix-the-auth-redirect-loop");
        assert_eq!(isolation(&task).branch, format!("agent/{}", task.id));
        assert!(!isolation(&task).branch.contains(&task.label));
    }

    #[test]
    fn a_long_prompt_is_cut_at_a_word_boundary() {
        let id = AgentId::generate();
        let label = label_from_prompt(
            "Refactor the orchestrator so that every agent tab reads its state from a read model",
            &id,
        );
        assert!(label.chars().count() <= LABEL_MAX_CHARS, "{label}");
        assert!(!label.ends_with('-'));
        assert_eq!(label, "refactor-the-orchestrator-so-that-every");
    }

    #[test]
    fn an_unusable_prompt_falls_back_to_the_identifier() {
        let id = AgentId::generate();
        assert_eq!(label_from_prompt("   \n\n", &id), id.as_str());
        assert_eq!(label_from_prompt("!!! ???", &id), id.as_str());
        let unprompted = Agent::isolated(
            "claude",
            None,
            Base::Ref("main".into()),
            "x".into(),
            "main".into(),
        );
        assert_eq!(unprompted.label, unprompted.id.as_str());
    }

    #[test]
    fn agents_the_floor_release_recorded_are_still_loaded() {
        let home = home("tasks-earlier-name");
        let root = uze_testkit::temp::scratch("tasks-earlier-name-project");
        let kept = task("kept");
        let mut store = AgentStore::default();
        store.upsert(kept.clone());
        save(&home, &root, &store).unwrap();
        let current = store_path(&home, &root);
        let id = current
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        std::fs::rename(&current, home.retired_tasks_path(&id)).unwrap();

        assert!(load(&home, &root).unwrap().get(&kept.id).is_some());
    }

    #[test]
    fn a_mutation_waiting_while_the_record_moves_finds_it_where_it_went() {
        let home = home("tasks-moved-during-wait");
        let root = uze_testkit::temp::scratch("tasks-moved-during-wait-project");
        let kept = task("kept");
        let mut store = AgentStore::default();
        store.upsert(kept.clone());
        save(&home, &root, &store).unwrap();
        let current = store_path(&home, &root);
        let id = project_id(&root);
        let (was, was_lock) = (
            home.retired_tasks_path(&id),
            home.retired_tasks_lock_path(&id),
        );
        std::fs::rename(&current, &was).unwrap();
        let holder = crate::persistence::FileLock::acquire(
            &was_lock,
            std::time::Duration::from_secs(1),
            std::time::Duration::from_millis(5),
        )
        .unwrap();

        let (waiter_home, waiter_root) = (home.clone(), root.clone());
        let waiter = std::thread::spawn(move || {
            locked(&waiter_home, &waiter_root, |store| Ok(store.agents.len()))
        });
        std::thread::sleep(std::time::Duration::from_millis(100));
        std::fs::rename(&was, &current).unwrap();
        std::fs::remove_file(&was_lock).unwrap();
        drop(holder);

        assert_eq!(waiter.join().unwrap().unwrap(), 1, "it read the record");
        assert!(load(&home, &root).unwrap().get(&kept.id).is_some());
    }

    /// The property the split exists for: everything keyed on the task is
    /// untouched by a new label.
    #[test]
    fn the_identifier_is_stable_while_the_label_changes() {
        let home = home("tasks-relabel");
        let root = uze_testkit::temp::scratch("tasks-relabel-project");
        let original = task("first name");
        let mut store = AgentStore::default();
        store.upsert(original.clone());
        save(&home, &root, &store).unwrap();

        let mut store = load(&home, &root).unwrap();
        store.get_mut(&original.id).unwrap().label = "second-name".into();
        save(&home, &root, &store).unwrap();

        let reloaded = load(&home, &root).unwrap();
        let task = reloaded.get(&original.id).unwrap();
        assert_eq!(task.label, "second-name");
        assert_eq!(isolation(task).branch, isolation(&original).branch);
        assert_eq!(reloaded.agents.len(), 1);
    }

    #[test]
    fn state_survives_checkout_removal() {
        let home = home("tasks-outlive-checkout");
        let root = uze_testkit::temp::scratch("tasks-outlive-checkout-project");
        let checkout_dir = root.join(".worktrees").join("abc123");
        fs::create_dir_all(&checkout_dir).unwrap();
        let mut task = task("work that outlives its directory");
        task.isolation_mut().unwrap().checkout = Some(CheckoutId::generate());
        task.state = WorkState::Ready;
        let mut store = AgentStore::default();
        store.upsert(task.clone());
        save(&home, &root, &store).unwrap();

        fs::remove_dir_all(&checkout_dir).unwrap();

        let reloaded = load(&home, &root).unwrap();
        assert_eq!(reloaded.get(&task.id), Some(&task));
        assert!(
            store_path(&home, &root).starts_with(home.state_dir()),
            "the document lives under UZE's own state, never inside the project"
        );
    }

    #[test]
    fn a_missing_document_is_an_empty_store_and_an_unknown_schema_is_refused() {
        let home = home("tasks-schema");
        let root = uze_testkit::temp::scratch("tasks-schema-project");
        assert_eq!(load(&home, &root).unwrap(), AgentStore::default());

        let path = store_path(&home, &root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, br#"{"schema_version": 99, "agents": []}"#).unwrap();
        let error = load(&home, &root).unwrap_err();
        assert!(
            matches!(error, UzeError::UnsupportedStateSchema { found: 99, .. }),
            "{error}"
        );
    }

    /// An agent working in the project's root has none of the vocabulary
    /// that only means anything against a branch of its own. The first
    /// round of this change kept a second record to make that true; the
    /// type now says it, which is the whole reason the work is nested
    /// inside the isolation rather than flattened beside a flag.
    #[test]
    fn an_agent_in_the_root_has_no_branch_no_readiness_and_no_delivery() {
        let agent = Agent::in_the_root("claude");

        assert!(!agent.is_isolated());
        assert!(agent.isolation().is_none(), "nothing to be ready in");
        assert!(!agent.is_named(), "no branch, so nothing to be named by");
        assert!(agent.is_live());
        assert_eq!(agent.harness, "claude");
        assert_eq!(
            agent.own_directory(Path::new("/repo")),
            Some(PathBuf::from("/repo")),
            "it stands in the project's own root"
        );
    }

    /// The other half: an isolated agent stands in its slot, and every
    /// question about a branch has somewhere to be asked.
    #[test]
    fn an_isolated_agent_stands_in_its_slot_and_carries_the_work() {
        let mut agent = task("fix the redirect");
        agent.isolation_mut().unwrap().checkout = Some(CheckoutId::adopted("slot-1"));

        assert!(agent.is_isolated());
        assert_eq!(
            agent.own_directory(Path::new("/repo")),
            Some(PathBuf::from("/repo/.worktrees/slot-1"))
        );
        assert_eq!(agent.state, WorkState::Running);
        assert!(isolation(&agent).branch.starts_with(BRANCH_PREFIX));

        agent.take_name("fix/the-redirect".to_owned());
        assert!(agent.is_named());
        assert_eq!(
            agent.label, "the redirect",
            "the label is the branch's subject, which is what a reviewer reads"
        );
        assert_eq!(isolation(&agent).branch, "fix/the-redirect");
    }

    /// An agent whose checkout is gone stands nowhere of its own — the
    /// one case where an isolated agent has no directory, and the reason
    /// `own_directory` answers with an option at all.
    #[test]
    fn an_isolated_agent_without_its_checkout_stands_nowhere() {
        let agent = task("lost");

        assert!(agent.is_isolated());
        assert_eq!(agent.own_directory(Path::new("/repo")), None);
    }

    /// A document from an older schema is named by its version, never by
    /// serde. Every field of a `Task` is required, so the strict parse
    /// used to fail first and the version guard never ran: what the
    /// operator was shown for a state file written by a previous UZE was
    /// `failed to parse JSON in ...: missing field`, about a file they
    /// never wrote and could not act on.
    #[test]
    fn an_older_schema_is_named_by_its_version_rather_than_by_a_missing_field() {
        let home = home("tasks-older-schema");
        let root = uze_testkit::temp::scratch("tasks-older-schema-project");
        let path = store_path(&home, &root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        // Schema 1's document: a task with the fields of the day, under
        // the key it was written with.
        fs::write(
            &path,
            br#"{"schema_version": 1, "tasks": [{"id": "abc123", "label": "a", "pushed": false}]}"#,
        )
        .unwrap();
        let error = load(&home, &root).unwrap_err();
        assert!(
            matches!(error, UzeError::UnsupportedStateSchema { found: 1, .. }),
            "{error}"
        );
    }

    /// The condition this recovery exists for: a document UZE cannot read
    /// used to refuse every mutation of the project, so no agent could be
    /// placed at all — over a file nobody authored. It is moved aside,
    /// the bytes are kept, and the work carries on.
    /// The first thing a build does to a project it never recorded is often
    /// to place an agent, under the lock: a release's agents, still at the
    /// layout's old name, are carried in before that agent is added.
    #[test]
    fn a_mutation_meets_the_agents_the_previous_layout_recorded() {
        let home = home("task-previous-layout");
        let root = uze_testkit::temp::scratch("task-previous-layout-project");
        let canonical = root.canonical().unwrap();
        let old = home
            .state_dir()
            .join("tasks")
            .join(format!("{}.json", project_id_for(&canonical)));
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(
            &old,
            br#"{"schema_version":4,"agents":[{"id":"released","harness":"claude",
              "label":"a","created_at_unix":1,"ended_at_unix":null,
              "state":{"state":"running"},"isolation":null}]}"#,
        )
        .unwrap();

        locked(&home, &root, |store| {
            store.upsert(task("placed by this build"));
            Ok(())
        })
        .unwrap();

        let store = load(&home, &root).unwrap();
        assert!(
            store.get(&AgentId("released".to_owned())).is_some(),
            "the release's agent is still recorded"
        );
        assert_eq!(store.agents.len(), 2, "beside the one this build placed");
        assert!(!old.exists(), "and nothing is left at the old name");
    }

    /// Shape 3 kept where the work stood inside the isolation, so an
    /// agent in the project's own root had no state at all — and therefore
    /// no mark on any surface. The rung lifts it out, and gives the one
    /// that never had a place to keep it the state its checkout has.
    #[test]
    fn the_shape_that_kept_the_state_inside_the_isolation_is_carried_across() {
        let home = home("task-shape-3");
        let root = uze_testkit::temp::scratch("task-shape-3-project");
        let path = store_path(&home, &root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            br#"{"schema_version":3,"agents":[
              {"id":"isolated","harness":"claude","label":"a","created_at_unix":1,
               "ended_at_unix":null,
               "isolation":{"base":{"kind":"ref","value":"main"},"base_commit":"",
                 "target":"main","branch":"agent/isolated","checkout":"slot",
                 "state":{"state":"ready"},"published_as":null,"published_request":null,
                 "request_branch":null,"request_asked_at_unix":null}},
              {"id":"inroot","harness":"codex","label":"b","created_at_unix":2,
               "ended_at_unix":null,"isolation":null}]}"#,
        )
        .unwrap();

        let store = load(&home, &root).expect("a shape this build knows is carried across");
        let isolated = store.get(&AgentId("isolated".to_owned())).unwrap();
        assert_eq!(
            isolated.state,
            WorkState::Ready,
            "what the isolation held is now beside it, unchanged"
        );
        assert!(isolated.isolation().is_some());
        let in_the_root = store.get(&AgentId("inroot".to_owned())).unwrap();
        assert_eq!(
            in_the_root.state,
            WorkState::Running,
            "and the agent that had nowhere to keep one starts from nothing observed"
        );
    }

    /// Shape 4 called an ended agent holding work `parked`, and it still
    /// named the checkout it kept. The rung renames the state; the checkout
    /// stays named until the next release shelves its work and frees it.
    #[test]
    fn a_parked_agent_from_shape_4_is_carried_across_as_shelved() {
        let home = home("task-shape-4");
        let root = uze_testkit::temp::scratch("task-shape-4-project");
        let path = store_path(&home, &root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            br#"{"schema_version":4,"agents":[
              {"id":"left","harness":"claude","label":"a","created_at_unix":1,
               "ended_at_unix":null,"state":{"state":"parked"},
               "isolation":{"base":{"kind":"ref","value":"main"},"base_commit":"",
                 "target":"main","branch":"agent/left","checkout":"slot",
                 "published_as":null,"published_request":null,
                 "request_branch":null,"request_asked_at_unix":null}},
              {"id":"running","harness":"codex","label":"b","created_at_unix":2,
               "ended_at_unix":null,"state":{"state":"running"},"isolation":null}]}"#,
        )
        .unwrap();

        let store = load(&home, &root).expect("a shape this build knows is carried across");
        let left = store.get(&AgentId("left".to_owned())).unwrap();
        assert_eq!(left.state, WorkState::Shelved);
        assert_eq!(
            left.isolation().unwrap().checkout,
            Some(CheckoutId::adopted("slot")),
            "the checkout is still named, for the release to free"
        );
        assert_eq!(
            store.get(&AgentId("running".to_owned())).unwrap().state,
            WorkState::Running
        );
    }

    /// A project's first pass records it even when it changes nothing:
    /// a project UZE has run in is a recorded one.
    #[test]
    fn a_first_pass_that_changes_nothing_still_records_the_project() {
        let home = home("tasks-first-pass");
        let root = uze_testkit::temp::scratch("tasks-first-pass-project");
        assert!(!is_recorded(&home, &root));

        locked(&home, &root, |_| Ok(())).unwrap();

        assert!(is_recorded(&home, &root));
    }

    #[test]
    fn a_document_this_build_cannot_read_is_set_aside_rather_than_refused() {
        let home = home("tasks-set-aside");
        let root = uze_testkit::temp::scratch("tasks-set-aside-project");
        let path = store_path(&home, &root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"{ this is not the document").unwrap();

        let (recorded, recovery) = locked_reporting(&home, &root, |store| {
            store.upsert(task("after the recovery"));
            Ok(store.agents.len())
        })
        .expect("an unreadable document is recovered from, not refused");
        assert_eq!(
            recorded, 1,
            "the project is recorded again from an empty document"
        );

        let set_aside = recovery.set_aside.expect("the recovery is reported");
        assert_eq!(
            fs::read(&set_aside.path).unwrap(),
            b"{ this is not the document",
            "the bytes UZE could not read are kept, not overwritten"
        );
        assert!(
            !set_aside.reason.is_empty(),
            "and the reason travels with them"
        );
        assert_eq!(
            load(&home, &root).unwrap().agents.len(),
            1,
            "what the mutation wrote is what the next pass reads"
        );
    }

    /// A document from a schema *ahead* of this build is left exactly
    /// where it is. Two builds on one machine is the ordinary state of
    /// this repository — a release beside a debug build — and a rule that
    /// set aside whatever it could not read would have them take turns
    /// destroying each other's records, one adoption at a time, each
    /// saying "recovered" as it went.
    #[test]
    fn a_document_from_a_newer_uze_is_refused_rather_than_set_aside() {
        let home = home("tasks-newer-schema");
        let root = uze_testkit::temp::scratch("tasks-newer-schema-project");
        let path = store_path(&home, &root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let written = format!(
            r#"{{"schema_version": {}, "agents": [], "futures": []}}"#,
            SCHEMA_VERSION + 1
        );
        fs::write(&path, &written).unwrap();

        let refused = locked(&home, &root, |store| {
            store.upsert(task("from the older build"));
            Ok(())
        })
        .expect_err("a newer document is not this build's to rewrite");
        assert!(
            matches!(refused, UzeError::UnsupportedStateSchema { .. }),
            "{refused}"
        );
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            written,
            "and the newer build's record is untouched"
        );
        assert!(
            !path
                .parent()
                .unwrap()
                .read_dir()
                .unwrap()
                .flatten()
                .any(|entry| entry.file_name().to_string_lossy().contains("unreadable")),
            "nothing was set aside"
        );
    }

    /// The property the lock exists for: neither writer's record is the
    /// version the other read back, however the two passes interleave.
    #[test]
    fn overlapping_mutations_do_not_erase_each_other() {
        let home = home("tasks-locked");
        let root = uze_testkit::temp::scratch("tasks-locked-project");
        let (first, second) = (task("first"), task("second"));
        locked(&home, &root, |store| {
            store.upsert(first.clone());
            store.upsert(second.clone());
            Ok(())
        })
        .unwrap();

        // Both start contending together, and each holds its pass open long
        // enough that, were the lock missing, the other would have read the
        // document before it is written back. The outcome does not depend
        // on the timing; only how surely a missing lock is caught does.
        let together = std::sync::Arc::new(std::sync::Barrier::new(2));
        let deliverer = {
            let (home, root, id) = (home.clone(), root.clone(), first.id.clone());
            let together = together.clone();
            std::thread::spawn(move || {
                together.wait();
                locked(&home, &root, |store| {
                    std::thread::sleep(Duration::from_millis(80));
                    store.get_mut(&id).unwrap().state = WorkState::Integrated;
                    Ok(())
                })
                .unwrap();
            })
        };
        let evaluator = {
            let (home, root, id) = (home.clone(), root.clone(), second.id.clone());
            std::thread::spawn(move || {
                together.wait();
                locked(&home, &root, |store| {
                    std::thread::sleep(Duration::from_millis(80));
                    store.get_mut(&id).unwrap().state = WorkState::Ready;
                    Ok(())
                })
                .unwrap();
            })
        };
        deliverer.join().unwrap();
        evaluator.join().unwrap();

        let store = load(&home, &root).unwrap();
        assert_eq!(store.get(&first.id).unwrap().state, WorkState::Integrated);
        assert_eq!(store.get(&second.id).unwrap().state, WorkState::Ready);
    }

    /// A mutation that gives up writes nothing, so a caller can abandon a
    /// pass without having to undo what it had already changed in memory.
    #[test]
    fn a_refused_mutation_leaves_the_document_untouched() {
        let home = home("tasks-refused");
        let root = uze_testkit::temp::scratch("tasks-refused-project");
        let seed = task("seed");
        locked(&home, &root, |store| {
            store.upsert(seed.clone());
            Ok(())
        })
        .unwrap();

        let refused = locked(&home, &root, |store| {
            store.get_mut(&seed.id).unwrap().state = WorkState::Integrated;
            Err::<(), _>(UzeError::UnknownTask("gave up".into()))
        });

        assert!(refused.is_err());
        assert_eq!(
            load(&home, &root).unwrap().get(&seed.id).unwrap().state,
            WorkState::Running
        );
    }

    /// Saves in a tight loop until killed; the process side of the test
    /// below. Ignored so it never runs on its own.
    #[test]
    #[ignore = "the process side of a save test, run only when it spawns it"]
    fn save_until_killed() {
        let (Some(home), Some(root)) = (
            std::env::var_os("UZE_TASK_STORE_HOME"),
            std::env::var_os("UZE_TASK_STORE_ROOT"),
        ) else {
            return;
        };
        let home = UzeHome::at(home);
        let root = PathBuf::from(root);
        let mut store = AgentStore::default();
        let mut task = task("seed");
        let mut round = 0u64;
        loop {
            round += 1;
            task.label = round.to_string();
            store.upsert(task.clone());
            save(&home, &root, &store).unwrap();
        }
    }

    #[test]
    fn a_kill_mid_write_leaves_the_previous_or_the_new_document() {
        let home = home("tasks-kill");
        let root = uze_testkit::temp::scratch("tasks-kill-project");
        let mut writer = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "task::tests::save_until_killed", "--ignored"])
            .env("UZE_TASK_STORE_HOME", home.root())
            .env("UZE_TASK_STORE_ROOT", &root)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let path = store_path(&home, &root);
        let started = Instant::now();
        while !path.exists() {
            assert!(
                started.elapsed() < Duration::from_secs(30),
                "writer never wrote"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(150));
        writer.kill().unwrap();
        writer.wait().unwrap();

        let store = load(&home, &root).expect("the document is whole or previous, never torn");
        assert_eq!(store.agents.len(), 1);
        let round: u64 = store.agents[0]
            .label
            .parse()
            .expect("a label the writer produced");
        assert!(round > 0, "the writer got past its first save");
    }
}

#[cfg(test)]
mod naming_tests {
    use super::*;

    fn task() -> Agent {
        Agent::isolated(
            "claude",
            None,
            Base::Ref("main".into()),
            "0123abcd".into(),
            "main".into(),
        )
    }

    /// The one predicate the whole codebase asks, and it is about the
    /// namespace rather than the identifier: everything under `agent/` is
    /// still UZE's to name, including the branch an adopted checkout was
    /// found on.
    #[test]
    fn only_a_branch_outside_uzes_namespace_reads_as_named() {
        let mut task = task();
        assert!(!task.is_named(), "the generated identifier is not a name");
        task.isolation_mut().unwrap().branch = format!("{BRANCH_PREFIX}adopted-from-somewhere");
        assert!(
            !task.is_named(),
            "a branch inside UZE's namespace is still UZE's to name"
        );
        task.take_name("fix/branch-naming".to_owned());
        assert!(task.is_named());
    }

    /// A label is chosen when nothing UZE derives would have produced it:
    /// not the identifier, and not what the branch says.
    #[test]
    fn only_a_label_nothing_derived_reads_as_chosen() {
        let mut task = task();
        assert!(!task.has_chosen_label(), "the generated identifier");
        task.take_name("fix/branch-naming".to_owned());
        assert!(!task.has_chosen_label(), "what the branch says");
        task.label = "vscode workspace".to_owned();
        assert!(task.has_chosen_label());
    }

    #[test]
    fn taking_a_name_sets_both_halves_and_disturbs_nothing_else() {
        let mut task = task();
        let (id, checkout, created) = (
            task.id.clone(),
            task.isolation().unwrap().checkout.clone(),
            task.created_at_unix,
        );
        task.take_name("fix/branch-naming".to_owned());
        assert_eq!(task.isolation().unwrap().branch, "fix/branch-naming");
        assert_eq!(task.label, "branch naming");
        assert!(task.is_named());
        assert_eq!(task.id, id);
        assert_eq!(task.isolation().unwrap().checkout, checkout);
        assert_eq!(task.created_at_unix, created);
    }
}
