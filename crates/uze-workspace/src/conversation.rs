//! The conversation an agent is in, remembered for the agent.
//!
//! # Bound to the agent, never to the directory
//!
//! A slot is reused, and a space's root is shared by every agent in it:
//! the directory an agent stands in was somebody else's yesterday, or is
//! somebody else's right now. A conversation keyed on the directory would
//! therefore hand one agent another's history. Keyed on the agent's
//! identity, a recycled slot simply finds nothing, and a task given its
//! slot back finds exactly what it left.
//!
//! # Advisory, not authoritative
//!
//! Everything here answers one question — should this launch resume, and
//! what — and the answer "no idea" is always safe: the agent starts fresh.
//! So an unreadable, corrupt or unknown-schema document reads as *no
//! record* rather than as an error. The task store refuses a schema it does
//! not know because guessing at a task's state could destroy work; this
//! document only decides whether a conversation is carried over, and
//! refusing to launch over it would trade a lost conversation for a lost
//! agent.
//!
//! # Storage
//!
//! One JSON document per agent, under
//! `UzeHome::state_dir()/conversations/<project id>/<agent id>.json` — the
//! same project key `state/tasks/<project id>.json` uses, so both are
//! outside every checkout by construction. One file per agent rather than a
//! field on the task store, because a launch writes this and launches
//! happen in their own processes: two agents starting at once would
//! otherwise rewrite one document and drop each other's work.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use uze_core::path::Canonical as _;

use serde::{Deserialize, Serialize};

use crate::session::POINTER_EXTENSION;
pub use crate::session::SessionId;
use crate::{
    Result,
    harness_runtime::project_id_for,
    home::UzeHome,
    persistence::write_atomic,
    task::{self, AgentId, now_unix},
};

pub const SCHEMA_VERSION: u32 = 3;

/// How the identifier in a record got there, which is what the next launch
/// needs to know: one that UZE named is minted again for a new task, one
/// the harness named is waited for.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationOrigin {
    Assigned,
    Observed,
}

/// One harness's conversation for one agent.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct HarnessConversation {
    /// `None` while a launch is still waiting to be read back — the pending
    /// state is the absence of an answer, not a flag beside it.
    pub conversation: Option<SessionId>,
    pub origin: ConversationOrigin,
    /// The floor a read-back accepts a conversation above, and the token an
    /// answer carries back so a launch that has since been replaced cannot
    /// be overwritten by the previous one's answer.
    pub launched_at_unix: u64,
    pub observed_at_unix: Option<u64>,
    /// What the harness's own records pointed at for this checkout when
    /// this launch started, for a harness that keeps one entry per
    /// directory instead of timestamping its conversations. Reading back
    /// that same value means nothing new was started, so the previous
    /// occupant's conversation can never be adopted.
    pub preceded_by: Option<SessionId>,
    /// When the agent last moved on from this harness to another one. A
    /// resume records no launch, so this is the only mark of when a
    /// harness that comes back stopped following the work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_at_unix: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ConversationRecord {
    pub schema_version: u32,
    pub agent: AgentId,
    /// Keyed by integration id, so a fifth harness adds a key rather than a
    /// shape.
    pub harnesses: BTreeMap<String, HarnessConversation>,
    /// The briefing written for the harness the agent was last switched
    /// to: the one conversation text the record holds, because the channel
    /// that gives it on every launch keeps no copy UZE could read back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub briefing: Option<Briefing>,
}

/// What the agent was doing when it was switched, for the harness it was
/// switched to.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Briefing {
    pub integration: String,
    pub text: String,
    /// The checkout's commit when the switch happened. Once the branch has
    /// moved past it the work has moved on, and the briefing retires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_at_switch: Option<String>,
    /// Set once a harness with no invisible channel was pointed at the
    /// briefing by its first turn, which is given only once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub first_turn_given: bool,
}

impl ConversationRecord {
    pub fn new(agent: AgentId) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            agent,
            harnesses: BTreeMap::new(),
            briefing: None,
        }
    }

    /// The briefing written for `integration`, if one applies to it.
    pub fn briefing_for(&self, integration: &str) -> Option<&Briefing> {
        self.briefing
            .as_ref()
            .filter(|briefing| briefing.integration == integration)
    }

    /// The briefing for `integration` whose first turn has not been given
    /// yet, marking it given: a harness without an invisible channel is
    /// pointed at it by one launch only.
    pub fn take_first_turn(&mut self, integration: &str) -> Option<String> {
        let briefing = self
            .briefing
            .as_mut()
            .filter(|briefing| briefing.integration == integration && !briefing.first_turn_given)?;
        briefing.first_turn_given = true;
        Some(briefing.text.clone())
    }

    /// Retires the briefing once the checkout's commit is no longer the
    /// one it was switched at. Returns whether it did.
    pub fn retire_briefing_past(&mut self, head: &str) -> bool {
        let moved_on = self
            .briefing
            .as_ref()
            .and_then(|briefing| briefing.head_at_switch.as_deref())
            .is_some_and(|at_switch| at_switch != head);
        if moved_on {
            self.briefing = None;
        }
        moved_on
    }

    pub fn get(&self, integration: &str) -> Option<&HarnessConversation> {
        self.harnesses.get(integration)
    }

    /// Records a launch, replacing whatever the previous one left. An
    /// assigned conversation is known here; an observed one is not, and
    /// stays pending until it is read back.
    pub fn launched(
        &mut self,
        integration: &str,
        origin: ConversationOrigin,
        conversation: Option<SessionId>,
        preceded_by: Option<SessionId>,
    ) {
        self.harnesses.insert(
            integration.to_owned(),
            HarnessConversation {
                conversation,
                origin,
                launched_at_unix: now_unix(),
                observed_at_unix: None,
                preceded_by,
                left_at_unix: None,
            },
        );
    }

    /// Marks that the agent moved on from `integration` now.
    pub fn left(&mut self, integration: &str) {
        if let Some(entry) = self.harnesses.get_mut(integration) {
            entry.left_at_unix = Some(now_unix());
        }
    }

    /// Writes back what was observed for `launched_at_unix`'s launch.
    ///
    /// Returns whether it applied: an answer whose launch this record no
    /// longer names is an answer to a launch that has been replaced, and is
    /// dropped rather than written — the same rule the client applies to a
    /// Git answer that arrives after the viewer moved on.
    pub fn observed(
        &mut self,
        integration: &str,
        launched_at_unix: u64,
        conversation: SessionId,
    ) -> bool {
        let Some(entry) = self.harnesses.get_mut(integration) else {
            return false;
        };
        if entry.launched_at_unix != launched_at_unix {
            return false;
        }
        entry.conversation = Some(conversation);
        entry.observed_at_unix = Some(now_unix());
        true
    }
}

/// The document for one agent of `project_root`.
pub fn store_path(home: &UzeHome, project_root: &Path, agent: &AgentId) -> PathBuf {
    home.conversation_path(&project_id(project_root), agent.as_str())
}

pub(crate) fn project_id(project_root: &Path) -> String {
    let canonical = project_root
        .canonical()
        .unwrap_or_else(|_| project_root.to_path_buf());
    project_id_for(&canonical)
}

/// How long a rewrite waits for another one. Short, because the launch
/// path waits on it and what it guards is one small read and write.
const REWRITE_PATIENCE: Duration = Duration::from_secs(5);

/// Reads `agent`'s record, lets `change` edit it, and writes it back when it
/// changed, as one operation. The launched process ([`crate::continuity::plan`])
/// and the workspace client ([`crate::continuity::refresh`]) both rewrite the
/// same record, and each would otherwise write back the version it read
/// over the one the other just wrote.
pub fn update<T>(
    home: &UzeHome,
    project_root: &Path,
    agent: &AgentId,
    change: impl FnOnce(&mut ConversationRecord) -> T,
) -> Result<T> {
    // Before the lock, whose file sits in the project's directory and would
    // otherwise create it unmarked and readable by anyone.
    crate::record::ensure(home, project_root)?;
    let _held = crate::file_lock::Held::acquire(
        &home.conversations_lock_path(&project_id(project_root)),
        REWRITE_PATIENCE,
    )?;
    let mut record = load(home, project_root, agent);
    let read = record.clone();
    let outcome = change(&mut record);
    if record != read {
        save(home, project_root, &record)?;
    }
    Ok(outcome)
}

/// What was recorded for `agent`, or an empty record. Never fails: see the
/// module's note on why continuity state is advisory.
/// Best-effort: a conversation nobody can read costs a resumed session,
/// never work, so this answers with an empty record rather than refusing.
///
/// What it must not do — and used to — is discard a record of a shape this
/// build *knows*, in silence. A shape with a rung is carried across; only
/// what has none falls back to empty.
pub fn load(home: &UzeHome, project_root: &Path, agent: &AgentId) -> ConversationRecord {
    let path = store_path(home, project_root, agent);
    uze_document::read::<ConversationRecord>(&path)
        .ok()
        .and_then(uze_document::Carried::record)
        .unwrap_or_else(|| ConversationRecord::new(agent.clone()))
}

/// A record: which harness session this agent was last carrying. The
/// harness has its own sessions, but which one belonged to which agent is
/// only ever here.
impl uze_document::Shaped for ConversationRecord {
    const SHAPE: u32 = SCHEMA_VERSION;
    const KIND: &'static str = "conversation";

    fn ladder() -> uze_document::Ladder {
        &[uze_document::Step {
            from: 2,
            to: 3,
            lasts: uze_document::earlier::Lasts::Unbounded,
            // Shape 2's briefing named a generated file under `runtime/`,
            // which is not carried across; the conversations are.
            climb: |mut document| {
                if let Some(fields) = document.as_object_mut() {
                    fields.remove("briefing");
                }
                Ok(document)
            },
        }]
    }
}

/// Replaces the document atomically, unless a newer build wrote it: [`load`]
/// answers such a record with an empty one, which must not then be saved
/// over it.
pub fn save(home: &UzeHome, project_root: &Path, record: &ConversationRecord) -> Result<()> {
    crate::record::ensure(home, project_root)?;
    let path = store_path(home, project_root, &record.agent);
    if let Err(error) = uze_document::read::<ConversationRecord>(&path)
        && error.written_by_a_newer_build()
    {
        return Err(error.into());
    }
    let payload =
        serde_json::to_vec_pretty(record).expect("conversation record serialization is infallible");
    write_atomic(&path, &payload)
}

/// The conversations every other agent of `project_root` holds in
/// `integration`. Each is one small read of a directory kept to the
/// project's own agents, and an unreadable record holds nothing: at worst
/// an agent may still adopt that conversation, which is today's behaviour
/// rather than a new failure.
pub(crate) fn claimed_by_others(
    home: &UzeHome,
    project_root: &Path,
    agent: &AgentId,
    integration: &str,
) -> Vec<SessionId> {
    let own = store_path(home, project_root, agent);
    let Some(Ok(entries)) = own.parent().map(fs::read_dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| *path != own)
        .filter_map(|path| {
            uze_document::read::<ConversationRecord>(&path)
                .ok()
                .and_then(uze_document::Carried::record)
        })
        .filter_map(|record| record.harnesses.get(integration)?.conversation.clone())
        .collect()
}

/// Forgets an agent's conversations and the overrides it was launched
/// with. Best-effort by construction: a record
/// that is already gone is the outcome asked for.
pub fn forget(home: &UzeHome, project_root: &Path, agent: &AgentId) {
    // A channel that finds the context by conversation keeps one document
    // per conversation, outside the agent's own directory, and a pointer to
    // it for each conversation begun in the same launch.
    let files = session_files(home);
    for (integration, entry) in load(home, project_root, agent).harnesses {
        let Some(session) = entry.conversation else {
            continue;
        };
        let given: Vec<&str> = files
            .iter()
            .filter(|file| file.integration == integration && file.session == session.as_str())
            .filter_map(|file| file.document.as_deref())
            .collect();
        for file in &files {
            if file.integration == integration
                && file
                    .document
                    .as_deref()
                    .is_some_and(|document| given.contains(&document))
            {
                let _ = fs::remove_file(&file.path);
            }
        }
    }
    let _ = fs::remove_file(store_path(home, project_root, agent));
    // Its overrides were typed for it alone; the history keeps the sets.
    let _ = crate::overrides::record::forget_agent(home, project_root, agent);
    let context = home.agent_context_dir(&project_id(project_root), agent.as_str());
    forget_context_links(project_root, &context);
    let _ = fs::remove_dir_all(context);
}

/// The documents of conversations that ended without [`forget`] reaching
/// them — a harness or a workspace killed, a conversation a relaunch
/// replaced — and answers what it removed. A document is kept while any
/// agent's record still names its conversation: a launch records the
/// conversation it assigned before it writes the document, so one being
/// started is never taken. The document a named conversation's pointer
/// gives it is kept too, and a pointer stays as long as its document's
/// conversation does. When any record cannot be read, or a project's
/// records are still in the layout before they were gathered, nothing is
/// removed: that record may be what names a document.
pub fn collect_session_documents(home: &UzeHome) -> Vec<PathBuf> {
    collect_session_documents_with(home, || {})
}

/// [`collect_session_documents`], running `between` after the documents
/// are listed and before the records are read: where a launch landing
/// mid-collection falls.
fn collect_session_documents_with(home: &UzeHome, between: impl FnOnce()) -> Vec<PathBuf> {
    if uze_core::project_earlier::holds_records_before_the_move(home) {
        return Vec::new();
    }
    // Documents are listed before the records are read: a launch records
    // its conversation before it writes the document, so any document this
    // listing holds has its record on disk by the time the records are
    // read. Read the other way round, a launch landing between the two
    // reads would lose its fresh document.
    let listed = session_files(home);
    between();
    let Some(mut kept) = named_conversations(home) else {
        return Vec::new();
    };
    // Pointers are read after the records, the other way round: a pointer
    // is written before any record names its conversation.
    let given: Vec<_> = session_files(home)
        .into_iter()
        .filter(|file| kept.contains(&(file.integration.clone(), file.session.clone())))
        .filter_map(|file| Some((file.integration, file.document?)))
        .collect();
    kept.extend(given);
    listed
        .into_iter()
        .filter(|file| {
            !file.document.as_ref().is_some_and(|document| {
                kept.contains(&(file.integration.clone(), document.clone()))
            })
        })
        .filter_map(|file| fs::remove_file(&file.path).is_ok().then_some(file.path))
        .collect()
}

/// A session document on disk, or a pointer to one.
struct SessionFile {
    integration: String,
    /// The conversation it is for.
    session: String,
    /// The conversation whose document it is or points to; `None` for a
    /// pointer that names none.
    document: Option<String>,
    path: PathBuf,
}

fn session_files(home: &UzeHome) -> Vec<SessionFile> {
    let mut files = Vec::new();
    for integration in fs::read_dir(home.runtime_sessions_dir())
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = integration.file_name().to_string_lossy().into_owned();
        for document in fs::read_dir(home.session_context_dir(&name))
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = document.path();
            let Some((session, extension)) = path
                .file_name()
                .and_then(|file| file.to_str())
                .and_then(|file| file.rsplit_once('.'))
            else {
                continue;
            };
            let document = match extension {
                "md" => Some(session.to_owned()),
                POINTER_EXTENSION => fs::read_to_string(&path)
                    .ok()
                    .and_then(|named| SessionId::parse(named.trim()).ok())
                    .map(|named| named.as_str().to_owned()),
                _ => continue,
            };
            files.push(SessionFile {
                integration: name.clone(),
                session: session.to_owned(),
                document,
                path,
            });
        }
    }
    files
}

/// Every (integration, session) a conversation record names, or `None`
/// when any record cannot be read.
fn named_conversations(home: &UzeHome) -> Option<std::collections::BTreeSet<(String, String)>> {
    let mut named = std::collections::BTreeSet::new();
    for project in fs::read_dir(home.projects_dir())
        .into_iter()
        .flatten()
        .flatten()
    {
        let project = project.file_name().to_string_lossy().into_owned();
        for entry in fs::read_dir(home.conversations_dir(&project))
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            if path.extension().is_none_or(|extension| extension != "json") {
                continue;
            }
            let carried = uze_document::read::<ConversationRecord>(&path).ok()?;
            for (integration, harness) in carried.record().into_iter().flat_map(|r| r.harnesses) {
                if let Some(session) = harness.conversation {
                    named.insert((integration, session.as_str().to_owned()));
                }
            }
        }
    }
    Some(named)
}

/// Removes the links a context channel made to `context` in the project's
/// `.worktrees/` (beside a slot as `<id>~uze`, or under `~uze/`). Taken here,
/// when the agent ends, and never by a launch: a launch cannot tell a link
/// to a context not yet written from one whose agent is gone, and two
/// relaunching agents would take each other's.
fn forget_context_links(project_root: &Path, context: &Path) {
    let worktrees = project_root.join(crate::worktree::WORKTREES_DIRECTORY);
    let candidates = fs::read_dir(&worktrees)
        .into_iter()
        .chain(fs::read_dir(worktrees.join("~uze")))
        .flatten()
        .flatten()
        .map(|entry| entry.path());
    for link in candidates {
        if fs::read_link(&link).is_ok_and(|target| target == context) {
            let _ = uze_platform::fs::remove_link(&link);
        }
    }
}

/// The agent a verified claim resolved to, which kind of record it is, and
/// the project root every record for it is keyed on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Owner {
    pub project_root: PathBuf,
    pub agent: AgentId,
    /// Whether the agent works in a checkout of its own. What a caller
    /// asks before offering anything that only means something against a
    /// branch — naming the work, delivering it.
    pub isolated: bool,
}

/// What a process says about itself: the identifier its launch carried,
/// the secret it was issued, and the directory it stands in. All three are
/// verified together — the identifier says *which* agent, the key proves
/// the process was started by that agent's launch, the directory says
/// *where* it should be — and a claim the record contradicts is no claim
/// at all. The identifier and the directory are the caller's own to
/// choose; the key is the one part another agent does not hold.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Claim<'a> {
    pub id: &'a str,
    pub key: &'a str,
    pub cwd: &'a Path,
}

/// The project whose task store the directory falls under: the nearest
/// ancestor one is kept for. The same walk [`owner_of`] makes, for a claim
/// it did not recognize.
pub fn project_of(home: &UzeHome, cwd: &Path) -> Option<PathBuf> {
    let cwd = cwd.canonical().unwrap_or_else(|_| cwd.to_path_buf());
    cwd.ancestors()
        .find(|root| task::is_recorded(home, root))
        .map(Path::to_path_buf)
}

/// Whose agent is this process?
///
/// Ancestors of the claimed directory, nearest first, are asked whether a
/// store keyed on them names the identifier; the first that does answers,
/// provided the key is the one that agent's latest launch was issued and
/// the record's own directory contains the claimed one. A few `stat`s and
/// one small read: no subprocess, nothing that scales with the Store,
/// because a harness launch waits on this. `None` for a claim no record
/// backs — an identifier nobody recorded, a key that launch was not given,
/// a directory the record does not allow — which is what keeps an ordinary
/// invocation ordinary, and keeps a process that sets another agent's
/// identifier and stands in its checkout from being taken for it.
pub fn owner_of(home: &UzeHome, claim: Claim<'_>) -> Option<Owner> {
    let cwd = claim
        .cwd
        .canonical()
        .unwrap_or_else(|_| claim.cwd.to_path_buf());
    cwd.ancestors().find_map(|root| {
        if !task::is_recorded(home, root) {
            return None;
        }
        let store = task::load(home, root).ok()?;
        let record = store.agent(claim.id)?;
        if !record.admits_launch(claim.key) {
            return None;
        }
        let own = record.own_directory(root)?;
        let own = own.canonical().unwrap_or(own);
        cwd.starts_with(&own).then(|| Owner {
            project_root: root.to_path_buf(),
            agent: record.id.clone(),
            isolated: record.is_isolated(),
        })
    })
}

/// The rungs of this module's record's ladder, for the crate's
/// [`earlier`](crate::earlier) registry.
pub(crate) fn rungs() -> Vec<uze_document::earlier::Earlier> {
    uze_document::earlier::rungs::<ConversationRecord>(file!())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::{Agent, AgentStore, Base};

    fn home(label: &str) -> UzeHome {
        UzeHome::at(uze_testkit::temp::scratch(label))
    }

    /// A project root of its own per test, so two tests never key the same
    /// document.
    fn project(label: &str) -> PathBuf {
        let root = uze_testkit::temp::scratch(label).join("repo");
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn task_named(checkout: &str) -> Agent {
        let mut agent = Agent::isolated(
            "claude",
            None,
            Base::Ref("main".into()),
            String::new(),
            "main".into(),
        );
        agent.isolation_mut().unwrap().checkout =
            Some(crate::checkout::CheckoutId::adopted(checkout));
        agent
    }

    #[test]
    fn a_record_written_before_briefings_reads_with_none_pending() {
        let record: ConversationRecord =
            serde_json::from_slice(br#"{"schema_version":2,"agent":"x","harnesses":{}}"#).unwrap();
        assert_eq!(record.briefing, None);
        assert!(
            !serde_json::to_string(&record).unwrap().contains("briefing"),
            "nothing pending writes nothing"
        );
    }

    fn briefing(integration: &str, head: Option<&str>) -> Briefing {
        Briefing {
            integration: integration.into(),
            text: "the work so far".into(),
            head_at_switch: head.map(str::to_owned),
            first_turn_given: false,
        }
    }

    #[test]
    fn a_briefing_applies_only_to_the_harness_it_was_written_for() {
        let mut record = ConversationRecord::new(AgentId::adopted("x"));
        record.briefing = Some(briefing("codex", None));
        assert!(record.briefing_for("claude").is_none());
        assert_eq!(
            record.briefing_for("codex").map(|b| b.text.as_str()),
            Some("the work so far")
        );
        // Given on every launch: reading it leaves it where it is.
        assert!(record.briefing_for("codex").is_some());
    }

    #[test]
    fn a_first_turn_is_given_once() {
        let mut record = ConversationRecord::new(AgentId::adopted("x"));
        record.briefing = Some(briefing("codex", None));
        assert_eq!(record.take_first_turn("claude"), None);
        assert_eq!(
            record.take_first_turn("codex").as_deref(),
            Some("the work so far")
        );
        assert_eq!(record.take_first_turn("codex"), None);
        assert!(record.briefing_for("codex").is_some());
    }

    #[test]
    fn a_briefing_retires_once_the_checkout_moved_past_its_switch() {
        let mut record = ConversationRecord::new(AgentId::adopted("x"));
        record.briefing = Some(briefing("codex", Some("abc")));
        assert!(!record.retire_briefing_past("abc"));
        assert!(record.briefing.is_some());
        assert!(record.retire_briefing_past("def"));
        assert!(record.briefing.is_none());
    }

    #[test]
    fn a_shape_two_record_is_carried_across_without_its_briefing_path() {
        let home = home("conversation-shape-two");
        let root = project("conversation-shape-two-project");
        let agent = AgentId::generate();
        let path = store_path(&home, &root, &agent);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            serde_json::json!({
                "schema_version": 2,
                "agent": agent.as_str(),
                "harnesses": {"claude": {
                    "conversation": "c-1", "origin": "assigned",
                    "launched_at_unix": 1, "observed_at_unix": null, "preceded_by": null
                }},
                "briefing": {"integration": "codex", "path": "/runtime/b.md"}
            })
            .to_string(),
        )
        .unwrap();
        let record = load(&home, &root, &agent);
        assert_eq!(record.schema_version, SCHEMA_VERSION);
        assert!(record.briefing.is_none());
        assert_eq!(
            record
                .get("claude")
                .and_then(|e| e.conversation.as_ref())
                .map(|c| c.as_str()),
            Some("c-1")
        );
    }

    #[test]
    fn a_record_round_trips_through_the_document() {
        let home = home("conversation-round-trip");
        let root = project("conversation-round-trip-project");
        let task = AgentId::generate();

        let mut record = ConversationRecord::new(task.clone());
        record.launched(
            "claude-code",
            ConversationOrigin::Assigned,
            Some(SessionId::parse("c-1").unwrap()),
            None,
        );
        save(&home, &root, &record).unwrap();

        let read = load(&home, &root, &task);
        assert_eq!(
            read.get("claude-code").and_then(|e| e.conversation.clone()),
            Some(SessionId::parse("c-1").unwrap())
        );
    }

    /// The property the lock exists for: the launched process and the
    /// client rewriting one agent's record at once each keep what the
    /// other wrote.
    #[test]
    fn concurrent_rewrites_of_one_record_lose_nothing() {
        let home = home("conversation-concurrent");
        let root = project("conversation-concurrent-project");
        let task = AgentId::generate();
        let writers = 8;

        std::thread::scope(|scope| {
            for writer in 0..writers {
                let (home, root, task) = (&home, &root, &task);
                scope.spawn(move || {
                    update(home, root, task, |record| {
                        record.launched(
                            &format!("harness-{writer}"),
                            ConversationOrigin::Assigned,
                            Some(SessionId::parse(format!("c-{writer}")).unwrap()),
                            None,
                        );
                    })
                    .unwrap();
                });
            }
        });

        assert_eq!(load(&home, &root, &task).harnesses.len(), writers);
    }

    #[test]
    fn an_unreadable_document_reads_as_no_record_rather_than_as_an_error() {
        let home = home("conversation-unreadable");
        let root = project("conversation-unreadable-project");
        let task = AgentId::generate();
        let path = store_path(&home, &root, &task);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"{ not json").unwrap();

        assert!(load(&home, &root, &task).harnesses.is_empty());
    }

    #[test]
    fn a_document_from_a_schema_this_build_does_not_know_is_ignored_not_refused() {
        let home = home("conversation-unknown-schema");
        let root = project("conversation-unknown-schema-project");
        let task = AgentId::generate();
        let path = store_path(&home, &root, &task);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            br#"{"schema_version":99,"agent":"x","harnesses":{}}"#,
        )
        .unwrap();

        assert!(load(&home, &root, &task).harnesses.is_empty());
    }

    #[test]
    fn a_newer_builds_record_is_never_saved_over() {
        let home = home("conversation-newer-schema");
        let root = project("conversation-newer-schema-project");
        let task = AgentId::generate();
        let path = store_path(&home, &root, &task);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let newer = br#"{"schema_version":99,"agent":"x","harnesses":{}}"#;
        fs::write(&path, newer).unwrap();

        let mut record = load(&home, &root, &task);
        record.launched("claude-code", ConversationOrigin::Assigned, None, None);

        assert!(save(&home, &root, &record).is_err());
        assert_eq!(fs::read(&path).unwrap(), newer);
    }

    #[test]
    fn each_harness_keeps_its_own_conversation() {
        let mut record = ConversationRecord::new(AgentId::generate());
        record.launched(
            "claude-code",
            ConversationOrigin::Assigned,
            Some(SessionId::parse("c-1").unwrap()),
            None,
        );
        record.launched("codex", ConversationOrigin::Observed, None, None);

        assert_eq!(
            record.get("claude-code").unwrap().conversation,
            Some(SessionId::parse("c-1").unwrap())
        );
        assert_eq!(record.get("codex").unwrap().conversation, None);
    }

    #[test]
    fn an_answer_to_a_replaced_launch_is_dropped() {
        let mut record = ConversationRecord::new(AgentId::generate());
        record.launched("codex", ConversationOrigin::Observed, None, None);
        let stale = record.get("codex").unwrap().launched_at_unix;

        // The pane was relaunched, so the entry names a different launch.
        record.launched("codex", ConversationOrigin::Observed, None, None);
        record.harnesses.get_mut("codex").unwrap().launched_at_unix = stale + 1;

        assert!(!record.observed("codex", stale, SessionId::parse("late").unwrap()));
        assert_eq!(record.get("codex").unwrap().conversation, None);
        assert!(record.observed("codex", stale + 1, SessionId::parse("current").unwrap()));
        assert_eq!(
            record.get("codex").unwrap().conversation,
            Some(SessionId::parse("current").unwrap())
        );
    }

    #[test]
    fn a_claim_no_record_backs_has_no_owner() {
        let home = home("conversation-no-owner");
        let primary = project("conversation-no-owner-project");
        let slot = primary.join(".worktrees").join("slot-1");
        fs::create_dir_all(&slot).unwrap();
        let mut store = AgentStore::default();
        let mut task = task_named("slot-1");
        let key = task.issue_launch_key().unwrap();
        let id = task.id.as_str().to_owned();
        let mut sibling = task_named("slot-2");
        let sibling_key = sibling.issue_launch_key().unwrap();
        store.upsert(task);
        store.upsert(sibling);
        task::save(&home, &primary, &store).unwrap();
        let claim = |id, key, cwd| owner_of(&home, Claim { id, key, cwd });

        assert!(claim(&id, &key, &slot).is_some(), "the agent itself");
        assert_eq!(
            claim("unrecorded", &key, &slot),
            None,
            "an identifier nobody recorded"
        );
        assert_eq!(
            claim(&id, &key, &primary),
            None,
            "the operator's own checkout is not the task's directory"
        );
        let elsewhere = project("conversation-no-owner-elsewhere");
        assert_eq!(
            claim(&id, &key, &elsewhere),
            None,
            "a directory outside the project"
        );
        // The identifier and the directory are both the caller's to set;
        // the key is what its launch alone was given.
        assert_eq!(claim(&id, &sibling_key, &slot), None, "another agent's key");
        assert_eq!(claim(&id, "", &slot), None, "no key at all");
    }

    #[test]
    fn a_verified_claim_resolves_to_its_own_record_wherever_inside_its_directory() {
        let home = home("conversation-owner");
        let primary = project("conversation-owner-project");
        let slot = primary.join(".worktrees").join("slot-1");
        let nested = slot.join("src").join("deep");
        fs::create_dir_all(&nested).unwrap();

        let mut store = AgentStore::default();
        let mut previous = task_named("slot-1");
        let mut current = task_named("slot-1");
        let previous_key = previous.issue_launch_key().unwrap();
        let current_key = current.issue_launch_key().unwrap();
        let previous_id = previous.id.clone();
        let current_id = current.id.clone();
        store.upsert(previous);
        store.upsert(current);
        task::save(&home, &primary, &store).unwrap();

        let owner = owner_of(
            &home,
            Claim {
                id: current_id.as_str(),
                key: &current_key,
                cwd: &nested,
            },
        )
        .expect("the claim is backed by its record");
        assert_eq!(owner.agent, current_id);
        assert!(owner.isolated);
        assert_eq!(owner.project_root, primary.canonical().unwrap());
        // Two records over one slot are told apart by the identifier alone.
        let previous_owner = owner_of(
            &home,
            Claim {
                id: previous_id.as_str(),
                key: &previous_key,
                cwd: &slot,
            },
        )
        .expect("the slot's earlier agent still resolves by its own id");
        assert_eq!(previous_owner.agent, previous_id);
    }

    /// A record holding no key digest proves nothing about who names it:
    /// absent proof is no proof (audit WKS-5). Whatever a claim offers,
    /// even nothing, it is refused, and a record issued a key admits only
    /// that key.
    #[test]
    fn a_record_issued_no_key_admits_no_claim() {
        let home = home("conversation-before-keys");
        let primary = project("conversation-before-keys-project");
        let slot = primary.join(".worktrees").join("slot-1");
        fs::create_dir_all(&slot).unwrap();
        let mut store = AgentStore::default();
        let before_keys = task_named("slot-1");
        let mut keyed = task_named("slot-1");
        let key = keyed.issue_launch_key().unwrap();
        let before_keys_id = before_keys.id.clone();
        let keyed_id = keyed.id.clone();
        store.upsert(before_keys);
        store.upsert(keyed);
        task::save(&home, &primary, &store).unwrap();

        let owner = |id: &AgentId, key: &str| {
            owner_of(
                &home,
                Claim {
                    id: id.as_str(),
                    key,
                    cwd: &slot,
                },
            )
            .map(|owner| owner.agent)
        };
        assert_eq!(owner(&before_keys_id, ""), None, "no key offered");
        assert_eq!(
            owner(&before_keys_id, "guessed-anything"),
            None,
            "nothing was issued to compare with, so nothing is admitted"
        );
        assert_eq!(
            owner(&keyed_id, ""),
            None,
            "a record issued a key still refuses a launch carrying none"
        );
        assert_eq!(owner(&keyed_id, &key), Some(keyed_id));
    }

    #[test]
    fn a_claim_in_the_root_resolves_there_and_says_it_is_not_isolated() {
        let home = home("conversation-in-the-root-owner");
        let root = project("conversation-in-the-root-owner-project")
            .canonical()
            .unwrap();
        let nested = root.join("src");
        fs::create_dir_all(&nested).unwrap();
        let mut agent = Agent::in_the_root("claude-code");
        let key = agent.issue_launch_key().unwrap();
        let id = agent.id.clone();
        let mut store = AgentStore::default();
        store.upsert(agent);
        task::save(&home, &root, &store).unwrap();

        let owner = owner_of(
            &home,
            Claim {
                id: id.as_str(),
                key: &key,
                cwd: &nested,
            },
        )
        .expect("the claim is backed by its record");
        assert_eq!(owner.agent, id);
        assert!(!owner.isolated);
        assert_eq!(owner.project_root, root);
    }

    #[test]
    fn a_recycled_slots_new_task_finds_nothing_the_previous_one_left() {
        let home = home("conversation-recycled");
        let root = project("conversation-recycled-project");

        let previous = AgentId::generate();
        let mut record = ConversationRecord::new(previous.clone());
        record.launched(
            "claude-code",
            ConversationOrigin::Assigned,
            Some(SessionId::parse("old").unwrap()),
            None,
        );
        save(&home, &root, &record).unwrap();

        let recycled = AgentId::generate();
        assert!(load(&home, &root, &recycled).harnesses.is_empty());
        // And the previous task's own record is untouched by that.
        assert!(load(&home, &root, &previous).get("claude-code").is_some());
    }

    // A link made the Unix way; Windows makes a junction, which `remove_link`
    // takes the same.
    #[cfg(unix)]
    #[test]
    fn forgetting_an_agent_takes_its_context_links_and_no_one_elses() {
        let root = uze_testkit::temp::scratch("conversation-forget-links");
        let home = UzeHome::at(root.join("uze"));
        let project = root.join("repo");
        let worktrees = project.join(".worktrees");
        fs::create_dir_all(worktrees.join("~uze")).unwrap();
        let agent = AgentId::adopted("agent-1");
        let other = AgentId::adopted("agent-2");
        let mine = home.agent_context_dir(&project_id(&project), agent.as_str());
        let theirs = home.agent_context_dir(&project_id(&project), other.as_str());
        fs::create_dir_all(&mine).unwrap();
        fs::create_dir_all(&theirs).unwrap();
        std::os::unix::fs::symlink(&mine, worktrees.join("ab12cd~uze")).unwrap();
        std::os::unix::fs::symlink(&mine, worktrees.join("~uze").join(agent.as_str())).unwrap();
        std::os::unix::fs::symlink(&theirs, worktrees.join("ef34gh~uze")).unwrap();

        forget(&home, &project, &agent);

        assert!(worktrees.join("ab12cd~uze").symlink_metadata().is_err());
        assert!(
            worktrees
                .join("~uze")
                .join("agent-1")
                .symlink_metadata()
                .is_err()
        );
        assert!(
            worktrees.join("ef34gh~uze").exists(),
            "another agent's link stays"
        );
        let _ = fs::remove_dir_all(root);
    }

    /// A launch that lands after the documents were listed and before the
    /// records are read keeps its document; one no record names goes.
    #[test]
    fn a_launch_landing_mid_collection_keeps_its_document() {
        let home = home("conversation-collect-race");
        let root = project("conversation-collect-race-project");
        let sessions = home.session_context_dir("claude-code");
        fs::create_dir_all(&sessions).unwrap();
        let orphan = sessions.join("orphan.md");
        fs::write(&orphan, "ended\n").unwrap();
        let fresh = sessions.join("fresh.md");
        fs::write(&fresh, "starting\n").unwrap();

        let removed = collect_session_documents_with(&home, || {
            let mut record = ConversationRecord::new(AgentId::generate());
            record.launched(
                "claude-code",
                ConversationOrigin::Assigned,
                Some(SessionId::parse("fresh").unwrap()),
                None,
            );
            save(&home, &root, &record).unwrap();
        });

        assert_eq!(removed, vec![orphan.clone()]);
        assert!(fresh.is_file(), "the launch's document was collected");
        assert!(!orphan.exists());
    }

    /// A document no record names goes, and the collection says it went.
    #[test]
    fn a_document_no_record_names_is_collected_and_said() {
        let home = home("conversation-collect-orphan");
        let sessions = home.session_context_dir("claude-code");
        fs::create_dir_all(&sessions).unwrap();
        let orphan = sessions.join("orphan.md");
        fs::write(&orphan, "ended\n").unwrap();

        assert_eq!(collect_session_documents(&home), vec![orphan.clone()]);
        assert!(!orphan.exists());
    }

    /// An agent whose record names `named`, with a launch's document
    /// (`launched.md`), a pointer to it for `cleared` and another for a
    /// conversation since left, and a pointer to nothing kept.
    fn launched_then_cleared(label: &str, named: &str) -> (UzeHome, PathBuf, AgentId, PathBuf) {
        let home = home(label);
        let root = project(&format!("{label}-project"));
        let sessions = home.session_context_dir("opencode");
        fs::create_dir_all(&sessions).unwrap();
        for (file, text) in [
            ("launched.md", "instructions"),
            ("cleared.ref", "launched"),
            ("left.ref", "launched\n"),
            ("other.ref", "ended"),
            ("odd.ref", "../launched"),
        ] {
            fs::write(sessions.join(file), text).unwrap();
        }
        let agent = AgentId::generate();
        let mut record = ConversationRecord::new(agent.clone());
        record.launched(
            "opencode",
            ConversationOrigin::Assigned,
            Some(SessionId::parse(named).unwrap()),
            None,
        );
        save(&home, &root, &record).unwrap();
        (home, root, agent, sessions)
    }

    fn files_in(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// The record names the launch's conversation until the read-back, and
    /// the cleared one after it: the document and its pointers stay either
    /// way, and a pointer to a document nobody is given goes.
    #[test]
    fn a_pointer_is_kept_with_the_document_it_names() {
        for named in ["launched", "cleared"] {
            let (home, _, _, sessions) =
                launched_then_cleared(&format!("conversation-collect-pointer-{named}"), named);

            collect_session_documents(&home);

            assert_eq!(
                files_in(&sessions),
                ["cleared.ref", "launched.md", "left.ref"],
                "the record names {named}"
            );
        }
        let (home, root, agent, sessions) =
            launched_then_cleared("conversation-collect-pointer-ended", "launched");
        let _ = fs::remove_file(store_path(&home, &root, &agent));
        collect_session_documents(&home);
        assert!(files_in(&sessions).is_empty());
    }

    /// A conversation cleared, and its pointer and record written, after
    /// the files were listed keeps the document it is given.
    #[test]
    fn a_clear_landing_mid_collection_keeps_the_launchs_document() {
        let (home, root, agent, sessions) =
            launched_then_cleared("conversation-collect-pointer-race", "launched");

        collect_session_documents_with(&home, || {
            fs::write(sessions.join("fresh.ref"), "launched").unwrap();
            let mut record = load(&home, &root, &agent);
            let at = record.get("opencode").unwrap().launched_at_unix;
            record.observed("opencode", at, SessionId::parse("fresh").unwrap());
            save(&home, &root, &record).unwrap();
        });

        assert!(sessions.join("launched.md").is_file());
        assert!(sessions.join("fresh.ref").is_file());
    }

    #[test]
    fn forgetting_an_agent_takes_its_launchs_document_and_every_pointer_to_it() {
        for named in ["launched", "cleared"] {
            let (home, root, agent, sessions) =
                launched_then_cleared(&format!("conversation-forget-pointer-{named}"), named);

            forget(&home, &root, &agent);

            assert_eq!(files_in(&sessions), ["odd.ref", "other.ref"], "{named}");
        }
    }

    #[test]
    fn forgetting_a_task_takes_its_record_with_it() {
        let home = home("conversation-forget");
        let root = project("conversation-forget-project");
        let task = AgentId::generate();
        let mut record = ConversationRecord::new(task.clone());
        record.launched("codex", ConversationOrigin::Observed, None, None);
        save(&home, &root, &record).unwrap();

        forget(&home, &root, &task);

        assert!(!store_path(&home, &root, &task).exists());
        assert!(load(&home, &root, &task).harnesses.is_empty());
    }

    #[test]
    fn forgetting_a_task_takes_its_overrides_with_it() {
        let home = home("conversation-forget-overrides");
        let root = project("conversation-forget-overrides-project");
        let (task, other) = (AgentId::generate(), AgentId::generate());
        let opus = ["--model".to_owned(), "opus".to_owned()];
        for agent in [&task, &other] {
            crate::overrides::record::record_launch(
                &home,
                &root,
                agent,
                "codex",
                uze_core::flag_catalog::FlagCatalog::default(),
                &opus,
            )
            .unwrap();
        }

        forget(&home, &root, &task);

        assert!(crate::overrides::record::recorded(&home, &root, &task, "codex").is_empty());
        assert_eq!(
            crate::overrides::record::recorded(&home, &root, &other, "codex"),
            opus
        );
    }
}
