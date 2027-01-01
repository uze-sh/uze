use super::*;
use crate::{
    approval::Approved,
    checkout::{acquire, tip_of},
    task::{AgentStore, Base},
    worktree::BranchVocabulary,
};
use std::fs;
use uze_testkit::git::Repository;

mod signing;

const TARGET: &str = "main";

/// [`super::deliver`] with the gate's portable lines started from this
/// process. No gate here is a plain line: this process is the test binary,
/// not `uze`.
fn deliver(
    primary: &Path,
    agent: &mut Agent,
    policy: &Policy<'_>,
) -> Result<Delivered, DeliveryFailure> {
    super::deliver(primary, agent, policy, &Uze::ThisProcess)
}

fn repository(label: &str) -> Repository {
    Repository::new(label)
}

/// Asking the remote and writing the answer down, as one step. The
/// evaluation pass runs the two apart — the question outside the
/// tasks document's lock, the answer inside it — and these tests are
/// about what the pair decides, not about where each half runs.
fn observe_and_adopt(primary: &Path, isolation: &mut Isolation) {
    let observed = observe_request(primary, isolation);
    adopt_request(isolation, &observed);
}

/// An agent launched in a slot of its own, the way the application
/// does it. The tests here are about the branch, so they are handed
/// the isolation and the store keeps the agent.
/// Answers with the whole agent, not its isolation: where the work
/// stands lives beside the branch now, and a test that held only one
/// of the two could not say what it was asserting about.
fn launch(repository: &Repository, store: &mut AgentStore, label: &str) -> Agent {
    launch_from(repository, store, label, &tip_of(repository.root(), TARGET))
}

/// [`launch`], cut from `base` rather than from the local target.
fn launch_from(repository: &Repository, store: &mut AgentStore, label: &str, base: &str) -> Agent {
    let primary = repository.root();
    let mut agent = crate::task::Agent::isolated(
        "claude",
        Some(label),
        Base::Ref(TARGET.into()),
        base.to_owned(),
        TARGET.into(),
    );
    let owner = agent.id.clone();
    let isolation = agent
        .isolation_mut()
        .expect("an isolated agent carries its isolation");
    let base = isolation.base_commit.clone();
    let acquired = acquire(primary, store, &owner, isolation, &base, None, &|| {
        crate::checkout::Presence::Known(Vec::new())
    })
    .unwrap();
    isolation.checkout = Some(acquired.id);
    store.upsert(agent.clone());
    agent
}

/// The branch half of an agent, for the helpers that only read it.
fn work(agent: &Agent) -> &Isolation {
    agent.isolation().expect("an isolated agent in these tests")
}

/// The agent commits a file on its branch.
/// Commits with a subject of its own — what the publish-time fallback
/// reads, since the branch is named from the work rather than from
/// anything said at launch.
fn agent_commits_saying(repository: &Repository, isolation: &Isolation, file: &str, subject: &str) {
    let slot = slot_path(repository.root(), isolation).unwrap();
    fs::write(slot.join(file), "").unwrap();
    repository.git_in(&slot, &["add", "--", file]);
    repository.git_in(&slot, &["commit", "-qm", subject]);
}

fn agent_commits(repository: &Repository, isolation: &Isolation, file: &str, contents: &str) {
    let slot = slot_path(repository.root(), isolation).unwrap();
    fs::write(slot.join(file), contents).unwrap();
    repository.git_in(&slot, &["add", "--", file]);
    repository.git_in(&slot, &["commit", "-qm", file]);
}

fn merge(gate: &[uze_core::shell::ShellCommand]) -> Policy<'_> {
    Policy {
        completion: CompletionBehavior::Merge,
        gate: Some(Approved::assumed(gate)),
        vocabulary: &BranchVocabulary::Unset,
    }
}

fn steps(commands: &[uze_core::shell::ShellCommand]) -> Vec<uze_core::shell::ShellCommand> {
    commands.to_vec()
}

/// A gate step that passes when `path` exists in the checkout.
fn exists(path: &str) -> uze_core::shell::ShellCommand {
    uze_core::shell::ShellCommand::spelled(
        format!("test -f {path}"),
        format!("if (-not (Test-Path {path})) {{ exit 1 }}"),
    )
}

/// A gate step that creates `path`, as a step with an effect.
fn creates(path: &str) -> uze_core::shell::ShellCommand {
    uze_core::shell::ShellCommand::spelled(
        format!("touch {path}"),
        format!("New-Item {path} -ItemType File | Out-Null"),
    )
}

/// A gate step that says `line` on stderr and fails.
fn fails_saying(line: &str) -> uze_core::shell::ShellCommand {
    uze_core::shell::ShellCommand::spelled(
        format!("echo '{line}' >&2; exit 1"),
        format!("[Console]::Error.WriteLine('{line}'); exit 1"),
    )
}

#[test]
fn readiness_is_read_from_the_checkout() {
    let repository = repository("landing-readiness");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let isolation = launch(&repository, &mut store, "readiness");
    assert_eq!(readiness(primary, work(&isolation)), Readiness::Running);

    let slot = slot_path(primary, work(&isolation)).unwrap();
    fs::write(slot.join("draft.rs"), "").unwrap();
    assert_eq!(readiness(primary, work(&isolation)), Readiness::Uncommitted);

    repository.git_in(&slot, &["add", "."]);
    repository.git_in(&slot, &["commit", "-qm", "draft"]);
    assert!(matches!(
        readiness(primary, work(&isolation)),
        Readiness::Ready { ahead: 1, .. }
    ));
}

#[test]
fn merge_advances_the_target_linearly_after_the_gate() {
    let repository = repository("landing-merge");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "merge");
    agent_commits(&repository, work(&isolation), "a.rs", "");
    agent_commits(&repository, work(&isolation), "b.rs", "");
    // The target moved underneath, without touching the same files.
    repository.commit_file("elsewhere.txt", "moved on");

    let delivered = deliver(
        primary,
        &mut isolation,
        &merge(&steps(&[exists("a.rs"), exists("b.rs")])),
    )
    .unwrap();
    assert!(matches!(delivered, Delivered::Merged { .. }));
    assert_eq!(isolation.state, WorkState::Integrated);
    assert_eq!(
        tip_of(primary, TARGET),
        tip_of(primary, &work(&isolation).branch)
    );
    let log = repository.git(&["log", "--format=%p", "-n", "3"]);
    assert!(
        log.lines()
            .all(|parents| parents.split_whitespace().count() == 1),
        "linear history, no merge commit: {log}"
    );
    assert!(primary.join("a.rs").is_file() && primary.join("elsewhere.txt").is_file());
}

/// `git merge` advances `HEAD`, not the declared target. An operator
/// looking at an old commit — `git checkout <sha>` — used to get a
/// delivery reported as merged while the target never moved, and the
/// isolation recorded `Integrated` over work that was still only on its
/// branch.
#[test]
fn merge_moves_the_target_while_the_primary_stands_on_a_detached_head() {
    let repository = repository("landing-merge-detached");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "detached");
    agent_commits(&repository, work(&isolation), "a.rs", "");
    let parked_at = tip_of(primary, TARGET);
    repository.git(&["checkout", "--quiet", "--detach", &parked_at]);

    let delivered = deliver(primary, &mut isolation, &merge(&[])).unwrap();
    assert_eq!(
        delivered,
        Delivered::Merged {
            target_tip: tip_of(primary, &work(&isolation).branch)
        }
    );
    assert_eq!(isolation.state, WorkState::Integrated);
    assert_eq!(
        tip_of(primary, TARGET),
        tip_of(primary, &work(&isolation).branch),
        "the declared target is what a delivery moves"
    );
    assert_eq!(
        tip_of(primary, "HEAD"),
        parked_at,
        "where the operator was standing is left where it was"
    );
}

/// On any branch that is an ancestor of the rebased tip, `git merge`
/// fast-forwarded *that* branch — pulling the whole target plus the
/// agent's work into a release branch or a stale local one.
#[test]
fn merge_never_moves_the_branch_the_primary_happens_to_be_on() {
    let repository = repository("landing-merge-third-branch");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "third branch");
    agent_commits(&repository, work(&isolation), "a.rs", "");
    repository.git(&["checkout", "--quiet", "-b", "release/1.0"]);
    let release_tip = tip_of(primary, "release/1.0");

    deliver(primary, &mut isolation, &merge(&[])).unwrap();
    assert_eq!(
        tip_of(primary, TARGET),
        tip_of(primary, &work(&isolation).branch),
        "the declared target moved"
    );
    assert_eq!(
        tip_of(primary, "release/1.0"),
        release_tip,
        "a branch nobody delivered against is never fast-forwarded"
    );
}

/// The gate must see the target's newest state, or it passes on a base
/// that no longer exists.
#[test]
fn the_gate_runs_after_the_rebase_not_before() {
    let repository = repository("landing-gate-order");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "gate order");
    agent_commits(&repository, work(&isolation), "feature.rs", "");
    repository.commit_file("from-target.txt", "only on the target after launch");

    let outcome = deliver(
        primary,
        &mut isolation,
        &merge(&steps(&[exists("from-target.txt")])),
    );
    assert!(
        outcome.is_ok(),
        "{outcome:?}: the gate saw the rebased tree"
    );
}

#[test]
fn a_gate_failure_leaves_the_target_untouched() {
    let repository = repository("landing-gate-fails");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "gate fails");
    agent_commits(&repository, work(&isolation), "a.rs", "");
    let before = tip_of(primary, TARGET);

    let failure = deliver(
        primary,
        &mut isolation,
        &merge(&steps(&[fails_saying("assertion failed: x")])),
    )
    .unwrap_err();
    assert!(
        matches!(&failure, DeliveryFailure::GateFailed { output, .. } if output.contains("assertion failed")),
        "{failure:?}"
    );
    assert_eq!(tip_of(primary, TARGET), before);
    assert_eq!(isolation.state, WorkState::GateFailed);
}

/// A gate nobody approved is never run, and refuses the delivery before
/// anything moves: work its gate never checked must not land.
#[test]
fn an_unapproved_gate_refuses_delivery_without_running() {
    let repository = repository("landing-gate-unapproved");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "gate unapproved");
    agent_commits(&repository, work(&isolation), "a.rs", "");
    let before = tip_of(primary, TARGET);
    let state_before = isolation.state.clone();

    let failure = deliver(
        primary,
        &mut isolation,
        &Policy {
            completion: CompletionBehavior::Merge,
            gate: None,
            vocabulary: &BranchVocabulary::Unset,
        },
    )
    .unwrap_err();

    assert_eq!(failure, DeliveryFailure::GateAwaitingApproval);
    assert!(
        failure.to_string().contains("uze workspace allow"),
        "{failure}"
    );
    assert_eq!(tip_of(primary, TARGET), before, "the target is untouched");
    assert_eq!(isolation.state, state_before, "the work is where it was");
}

/// A gate of several steps must say which one refused the delivery:
/// the agent that has to fix it reads this message, not the manifest.
#[test]
fn a_multi_step_gate_stops_at_the_first_failure_and_names_it() {
    let repository = repository("landing-gate-steps");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "gate steps");
    agent_commits(&repository, work(&isolation), "a.rs", "");
    let slot = slot_path(primary, work(&isolation)).unwrap();

    let failure = deliver(
        primary,
        &mut isolation,
        &merge(&steps(&[
            creates("ran-first"),
            fails_saying("lint: 3 problems"),
            creates("never-ran"),
        ])),
    )
    .unwrap_err();

    let DeliveryFailure::GateFailed { command, output } = &failure else {
        panic!("expected a failed gate, got {failure:?}");
    };
    assert!(command.contains("lint"), "{command}");
    assert!(output.contains("3 problems"), "{output}");
    assert!(
        failure.to_string().contains(&format!("`{command}")),
        "the failure names the step: {failure}"
    );
    assert!(slot.join("ran-first").exists(), "the first step ran");
    assert!(
        !slot.join("never-ran").exists(),
        "a step after the failure must not run"
    );
}

#[test]
fn a_conflict_leaves_the_rebase_paused_and_the_target_untouched() {
    let repository = repository("landing-conflict");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "conflict");
    agent_commits(
        &repository,
        work(&isolation),
        "shared.rs",
        "agent's version\n",
    );
    repository.commit_file("shared.rs", "operator's version\n");
    let before = tip_of(primary, TARGET);

    let failure = deliver(primary, &mut isolation, &merge(&[])).unwrap_err();
    let DeliveryFailure::Conflict { files } = &failure else {
        panic!("{failure:?}");
    };
    assert_eq!(files, &[PathBuf::from("shared.rs")]);
    assert_eq!(tip_of(primary, TARGET), before);
    assert!(matches!(isolation.state, WorkState::Conflicted { .. }));
    let slot = slot_path(primary, work(&isolation)).unwrap();
    assert!(
        paused_rebase(&slot).is_some(),
        "the rebase waits for the owner"
    );
    assert_eq!(
        readiness(primary, work(&isolation)),
        Readiness::Rebasing {
            files: files.clone()
        }
    );
}

/// What the agent does after the message above, and what the next
/// evaluation makes of it.
#[test]
fn a_resolved_conflict_reads_as_ready_on_the_next_evaluation() {
    let repository = repository("landing-resolved");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "resolved");
    agent_commits(
        &repository,
        work(&isolation),
        "shared.rs",
        "agent's version\n",
    );
    repository.commit_file("shared.rs", "operator's version\n");
    deliver(primary, &mut isolation, &merge(&[])).unwrap_err();

    let slot = slot_path(primary, work(&isolation)).unwrap();
    fs::write(slot.join("shared.rs"), "both versions\n").unwrap();
    repository.git_in(&slot, &["add", "shared.rs"]);
    repository
        .try_git_in(&slot, &["-c", "core.editor=true", "rebase", "--continue"])
        .unwrap();

    let ready = readiness(primary, work(&isolation));
    let Readiness::Ready { ahead, base } = ready else {
        panic!("{ready:?}");
    };
    assert_eq!(ahead, 1, "the agent's commit, not the target's");
    assert_eq!(base, tip_of(primary, TARGET));
    assert!(matches!(
        deliver(primary, &mut isolation, &merge(&[])),
        Ok(Delivered::Merged { .. })
    ));
    assert_eq!(
        fs::read_to_string(primary.join("shared.rs")).unwrap(),
        "both versions\n"
    );
}

#[test]
fn the_second_task_sees_the_first() {
    let repository = repository("landing-sequence");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut first = launch(&repository, &mut store, "first");
    let mut second = launch(&repository, &mut store, "second");
    agent_commits(&repository, work(&first), "first.rs", "");
    agent_commits(&repository, work(&second), "second.rs", "");

    deliver(primary, &mut first, &merge(&[])).unwrap();
    deliver(primary, &mut second, &merge(&steps(&[exists("first.rs")]))).unwrap();
    assert!(primary.join("first.rs").is_file() && primary.join("second.rs").is_file());
    assert_eq!(
        work(&second).base_commit,
        tip_of(primary, &work(&first).branch)
    );
}

#[test]
fn overlap_with_the_operators_uncommitted_work_refuses_and_writes_nothing() {
    let repository = repository("landing-overlap");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "overlap");
    agent_commits(
        &repository,
        work(&isolation),
        "README.md",
        "the agent rewrote it\n",
    );
    fs::write(primary.join("README.md"), "the operator is editing it\n").unwrap();
    let before = tip_of(primary, TARGET);

    let failure = deliver(primary, &mut isolation, &merge(&[])).unwrap_err();
    assert!(
        matches!(&failure, DeliveryFailure::Overlap { files } if files == &[PathBuf::from("README.md")]),
        "{failure:?}"
    );
    assert_eq!(tip_of(primary, TARGET), before);
    assert_eq!(
        fs::read_to_string(primary.join("README.md")).unwrap(),
        "the operator is editing it\n"
    );
    assert_eq!(isolation.state, WorkState::Ready);
}

#[test]
fn a_task_without_commits_is_not_delivered() {
    let repository = repository("landing-not-ready");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "empty");
    assert_eq!(
        deliver(primary, &mut isolation, &merge(&[])),
        Err(DeliveryFailure::NotReady(Readiness::Running))
    );
    let slot = slot_path(primary, work(&isolation)).unwrap();
    fs::write(slot.join("wip"), "").unwrap();
    assert_eq!(
        deliver(primary, &mut isolation, &merge(&[])),
        Err(DeliveryFailure::NotReady(Readiness::Uncommitted))
    );
}

#[test]
fn a_live_task_follows_the_target_when_clean_and_is_left_alone_when_dirty() {
    let repository = repository("landing-refresh");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "refresh");
    agent_commits(&repository, work(&isolation), "mine.rs", "");
    repository.commit_file("theirs.rs", "");
    let target = tip_of(primary, TARGET);

    assert_eq!(
        refresh(
            primary,
            &mut isolation.state,
            isolation.isolation.as_mut().unwrap()
        ),
        Ok(true)
    );
    assert_eq!(work(&isolation).base_commit, target);
    let slot = slot_path(primary, work(&isolation)).unwrap();
    assert!(slot.join("theirs.rs").is_file() && slot.join("mine.rs").is_file());
    assert_eq!(
        refresh(
            primary,
            &mut isolation.state,
            isolation.isolation.as_mut().unwrap()
        ),
        Ok(false)
    );

    fs::write(slot.join("editing"), "").unwrap();
    repository.commit_file("more.rs", "");
    assert_eq!(
        refresh(
            primary,
            &mut isolation.state,
            isolation.isolation.as_mut().unwrap()
        ),
        Err(DeliveryFailure::NotReady(Readiness::Uncommitted))
    );
    assert!(
        !slot.join("more.rs").exists(),
        "never rebased under an agent mid-edit"
    );
}

/// Following the target while a delivery holds the repository's write
/// lock answers at once and moves nothing: the pass that asks holds the
/// tasks document, which the delivery needs to record what it did.
#[test]
fn following_the_target_never_waits_for_a_write_in_progress() {
    let repository = repository("landing-refresh-busy");
    let primary = repository.root().to_path_buf();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "refresh-busy");
    agent_commits(&repository, work(&isolation), "mine.rs", "");
    repository.commit_file("theirs.rs", "");
    let base = work(&isolation).base_commit.clone();

    let (held, release) = (
        std::sync::mpsc::channel::<()>(),
        std::sync::mpsc::channel::<()>(),
    );
    let holder = {
        let primary = primary.clone();
        std::thread::spawn(move || {
            uze_git::locked(&primary, uze_git::DEFAULT_WRITE_TIMEOUT, || {
                held.0.send(()).unwrap();
                release.1.recv().unwrap();
            })
            .unwrap();
        })
    };
    held.1.recv().unwrap();
    let started = std::time::Instant::now();
    let answer = refresh(
        &primary,
        &mut isolation.state,
        isolation.isolation.as_mut().unwrap(),
    );
    let waited = started.elapsed();
    release.0.send(()).unwrap();
    holder.join().unwrap();

    assert!(matches!(answer, Err(DeliveryFailure::Git(_))), "{answer:?}");
    assert!(waited < std::time::Duration::from_secs(1), "{waited:?}");
    assert_eq!(work(&isolation).base_commit, base, "nothing moved");
}

/// A repository with a bare `origin` behind it and a second checkout
/// of that remote, standing in for whoever else pushes to it.
fn published(label: &str) -> (Repository, PathBuf) {
    let repository = repository(label);
    repository.with_origin(TARGET);
    let other = repository.clone_origin();
    (repository, other)
}

/// What someone else merged, pushed from their own checkout.
fn push_from(repository: &Repository, other: &Path, file: &str) -> String {
    fs::write(other.join(file), "").unwrap();
    repository.git_in(other, &["add", "."]);
    repository.git_in(other, &["commit", "-qm", file]);
    repository.git_in(other, &["push", "--quiet"]);
    repository.git_in(other, &["rev-parse", "HEAD"])
}

/// The reason this exists: every agent is placed on the local target,
/// and a local target nobody fetched is a day of merges behind the one
/// the rest of the team is on.
#[test]
fn the_local_target_is_fast_forwarded_onto_the_remotes() {
    let (repository, other) = published("landing-sync");
    let primary = repository.root();
    repository.git(&["switch", "--quiet", "-c", "elsewhere"]);
    let pushed = push_from(&repository, &other, "merged-by-someone-else.rs");

    assert_eq!(
        sync_target(primary, TARGET),
        TargetSync::FastForwarded { commits: 1 }
    );
    assert_eq!(tip_of(primary, TARGET), pushed);
    assert!(
        !primary.join("merged-by-someone-else.rs").exists(),
        "the operator's own checkout is left on the branch it is on"
    );
    assert_eq!(
        sync_target(primary, TARGET),
        TargetSync::Current,
        "nothing moved the second time"
    );
}

/// The sync runs on a clock, so it never moves files under an operator
/// standing on the target: their checkout already says what a pull brings.
#[test]
fn a_target_the_operator_stands_on_is_left_for_their_pull() {
    let (repository, other) = published("landing-sync-checked-out");
    let primary = repository.root();
    let before = tip_of(primary, TARGET);
    push_from(&repository, &other, "merged-by-someone-else.rs");

    let sync = sync_target(primary, TARGET);

    assert!(
        matches!(sync, TargetSync::Stalled { behind: 1, .. }),
        "{sync:?}"
    );
    assert_eq!(tip_of(primary, TARGET), before);
    assert!(!primary.join("merged-by-someone-else.rs").exists());
    assert_eq!(
        sync.concern(TARGET),
        None,
        "a new agent is cut from the remote's tip anyway"
    );
}

/// The operator's pull moves the target they stand on, files and all,
/// by fast-forward only, and refuses rather than overwrite an
/// uncommitted change in the way.
#[test]
fn the_operators_pull_moves_the_target_they_stand_on() {
    let (repository, other) = published("landing-pull");
    let primary = repository.root();
    let pushed = push_from(&repository, &other, "merged-by-someone-else.rs");
    fs::write(primary.join("merged-by-someone-else.rs"), "mine, unsaved\n").unwrap();

    let refused = pull_target(primary, TARGET);
    assert!(
        matches!(refused, TargetSync::Stalled { behind: 1, .. }),
        "{refused:?}"
    );
    assert_eq!(
        fs::read_to_string(primary.join("merged-by-someone-else.rs")).unwrap(),
        "mine, unsaved\n",
        "an uncommitted file in the way is never overwritten"
    );

    fs::remove_file(primary.join("merged-by-someone-else.rs")).unwrap();
    assert_eq!(
        pull_target(primary, TARGET),
        TargetSync::FastForwarded { commits: 1 }
    );
    assert_eq!(tip_of(primary, TARGET), pushed);
    assert!(primary.join("merged-by-someone-else.rs").is_file());
}

/// Fast-forward only: an operator's unpushed commit is never rewound,
/// reordered or merged into, and the placement says so instead.
#[test]
fn a_target_carrying_its_own_commits_is_left_alone_and_reported() {
    let (repository, other) = published("landing-sync-diverged");
    let primary = repository.root();
    push_from(&repository, &other, "theirs.rs");
    let mine = repository.commit_file("mine.rs", "");

    let sync = sync_target(primary, TARGET);
    assert_eq!(
        sync,
        TargetSync::Diverged { behind: 1 },
        "the remote is ahead and the local target cannot be moved"
    );
    assert_eq!(tip_of(primary, TARGET), mine, "nothing was rewritten");
    assert!(
        sync.concern(TARGET)
            .is_some_and(|concern| concern.contains(TARGET)),
        "and an agent placed on it is told"
    );
}

/// What the sync fetched is the target an agent is judged against,
/// with the operator still standing on a local target behind it: an
/// agent cut from the remote's tip owns none of the remote's commits, and
/// following the target never rewinds its base to the local tip.
#[test]
fn an_agent_cut_from_the_remotes_tip_counts_only_its_own_commits() {
    let (repository, other) = published("landing-remote-born");
    let primary = repository.root();
    let local = tip_of(primary, TARGET);
    let remote = push_from(&repository, &other, "merged-by-someone-else.rs");
    sync_target(primary, TARGET);
    assert_eq!(tip_of(primary, TARGET), local, "the operator stands on it");
    let mut store = AgentStore::default();
    let mut agent = launch_from(&repository, &mut store, "remote-born", &remote);
    assert_eq!(readiness(primary, work(&agent)), Readiness::Running);

    agent_commits(&repository, work(&agent), "mine.rs", "");

    assert_eq!(
        readiness(primary, work(&agent)),
        Readiness::Ready {
            ahead: 1,
            base: remote.clone()
        }
    );
    assert_eq!(
        refresh(primary, &mut agent.state, agent.isolation.as_mut().unwrap()),
        Ok(false)
    );
    assert_eq!(work(&agent).base_commit, remote);
}

/// An agent cut from a local target the remote has since moved past —
/// one moved into a checkout of its own from the operator's — counts its
/// own commits from where it was cut, and follows the target onto the
/// remote's tip, which is where it will be delivered.
#[test]
fn an_agent_cut_behind_the_remote_counts_only_its_own_commits() {
    let (repository, other) = published("landing-local-born");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut agent = launch(&repository, &mut store, "local-born");
    let remote = push_from(&repository, &other, "merged-by-someone-else.rs");
    sync_target(primary, TARGET);
    agent_commits(&repository, work(&agent), "mine.rs", "");
    let cut_from = work(&agent).base_commit.clone();

    assert_eq!(
        readiness(primary, work(&agent)),
        Readiness::Ready {
            ahead: 1,
            base: cut_from
        }
    );
    assert_eq!(
        refresh(primary, &mut agent.state, agent.isolation.as_mut().unwrap()),
        Ok(true)
    );
    assert_eq!(work(&agent).base_commit, remote);
    let slot = slot_path(primary, work(&agent)).unwrap();
    assert!(slot.join("merged-by-someone-else.rs").is_file());
    assert_eq!(
        readiness(primary, work(&agent)),
        Readiness::Ready {
            ahead: 1,
            base: remote
        }
    );
}

/// A target nobody stands on is moved as a compare-and-swap of a
/// fast-forward: onto a descendant of the commit read, and never under a
/// checkout that has it out. `git branch --force` moved it anywhere.
#[test]
fn a_target_nobody_stands_on_moves_only_forward() {
    let repository = repository("landing-ff-swap");
    let primary = repository.root();
    repository.git(&["switch", "-q", "-c", "sideways"]);
    repository.commit_file("sideways.rs", "");
    repository.git(&["switch", "-q", TARGET]);
    repository.commit_file("released.rs", "");
    repository.git(&["branch", "release"]);
    let released = tip_of(primary, "release");
    let ahead = repository.commit_file("ahead.rs", "");

    assert!(fast_forward(primary, "release", "sideways").is_err());
    assert_eq!(tip_of(primary, "release"), released, "never moved sideways");

    repository.git(&["worktree", "add", "-q", ".worktrees/holder", "release"]);
    assert!(
        fast_forward(primary, "release", TARGET)
            .is_err_and(|reason| reason.contains("checked out")),
        "a checkout that has the branch out is not left behind its own HEAD"
    );
    repository.git(&["worktree", "remove", "--force", ".worktrees/holder"]);

    fast_forward(primary, "release", TARGET).unwrap();
    assert_eq!(tip_of(primary, "release"), ahead);
}

#[test]
fn a_repository_with_no_remote_has_nothing_to_sync_against() {
    let repository = repository("landing-sync-local");
    assert_eq!(
        sync_target(repository.root(), TARGET),
        TargetSync::Unpublished
    );
    assert_eq!(sync_target(repository.root(), TARGET).concern(TARGET), None);
}

/// A named isolation publishes under the name it already has: the
/// publish-time derivation is a net under everything else, never a
/// second naming that overrules the agent's own.
#[test]
fn a_named_task_publishes_under_its_own_name() {
    let repository = repository("landing-named-publish");
    repository.with_origin(TARGET);
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "anything");
    agent_commits_saying(
        &repository,
        work(&isolation),
        "auth.rs",
        "fix(auth): stop the redirect loop",
    );
    let slot = slot_path(primary, work(&isolation)).unwrap();
    repository.git_in(&slot, &["branch", "--move", "fix/chosen-by-the-agent"]);
    isolation.take_name("fix/chosen-by-the-agent".to_owned());
    assert_eq!(
        readable_branch_name(primary, work(&isolation), &BranchVocabulary::Unset),
        "fix/stop-the-redirect",
        "the derivation still has an answer of its own"
    );

    let gate = steps(&[]);
    let policy = Policy {
        completion: CompletionBehavior::Push,
        gate: Some(Approved::assumed(&gate)),
        vocabulary: &BranchVocabulary::Unset,
    };
    let Delivered::Published {
        branch,
        request: None,
    } = deliver(primary, &mut isolation, &policy).unwrap()
    else {
        panic!("no request exists yet, so opening one is the agent's");
    };
    assert_eq!(branch, "fix/chosen-by-the-agent");
    assert_eq!(
        publication(primary, work(&isolation)).map(|published| published.branch),
        Some("fix/chosen-by-the-agent".to_owned()),
        "the remote holds the chosen name, not the derived one"
    );
}

/// A colleague's branch, known here only as a remote-tracking ref,
/// shares the name the agent chose. The name is taken, and the work is
/// never force-pushed over theirs: the only remote tip a delivery may
/// replace is one UZE recorded pushing.
#[test]
fn a_colleagues_branch_of_the_same_name_is_never_overwritten() {
    let (repository, other) = published("landing-colleague-branch");
    let primary = repository.root();
    repository.git_in(&other, &["switch", "-q", "-c", "fix/shared-name"]);
    fs::write(other.join("theirs.rs"), "").unwrap();
    repository.git_in(&other, &["add", "."]);
    repository.git_in(&other, &["commit", "-qm", "theirs"]);
    repository.git_in(
        &other,
        &["push", "--quiet", "-u", REMOTE, "fix/shared-name"],
    );
    let theirs = repository.git_in(&other, &["rev-parse", "HEAD"]);
    repository.git(&["fetch", "--quiet", REMOTE]);
    assert!(!checkout::branch_exists(primary, "fix/shared-name"));
    assert!(checkout::name_is_taken(primary, "fix/shared-name"));
    assert!(!checkout::name_is_taken(primary, "fix/nobody-has-this"));

    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "anything");
    agent_commits(&repository, work(&isolation), "mine.rs", "");
    let slot = slot_path(primary, work(&isolation)).unwrap();
    repository.git_in(&slot, &["branch", "--move", "fix/shared-name"]);
    isolation.take_name("fix/shared-name".to_owned());
    let policy = Policy {
        completion: CompletionBehavior::Push,
        gate: Some(Approved::assumed(&[])),
        vocabulary: &BranchVocabulary::Unset,
    };

    let before = isolation.state.clone();
    let refused = deliver(primary, &mut isolation, &policy);
    assert!(
        matches!(&refused, Err(DeliveryFailure::Git(reason)) if reason.contains("did not push")),
        "{refused:?}"
    );
    // Refused, the task is not left reading as a delivery under way.
    assert_eq!(
        isolation.state, before,
        "the refused delivery kept its claim"
    );
    let remote = repository.git_in(&other, &["ls-remote", REMOTE, "refs/heads/fix/shared-name"]);
    assert!(
        remote.starts_with(&theirs),
        "their branch was replaced: {remote}"
    );
}

/// What UZE pushed it may push again after a rebase, and only that: a
/// commit somebody else added on top of the published branch since is
/// theirs, and the lease on the recorded commit refuses to drop it.
#[test]
fn a_republish_replaces_only_the_commit_uze_pushed() {
    let (repository, other) = published("landing-republish");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "anything");
    agent_commits_saying(&repository, work(&isolation), "a.rs", "fix(a): first");
    let policy = Policy {
        completion: CompletionBehavior::Push,
        gate: Some(Approved::assumed(&[])),
        vocabulary: &BranchVocabulary::Unset,
    };
    let Delivered::Published {
        branch,
        request: None,
    } = deliver(primary, &mut isolation, &policy).unwrap()
    else {
        panic!("published, awaiting its request");
    };
    let pushed = tip_of(primary, &work(&isolation).branch);
    assert_eq!(
        work(&isolation).published_tip.as_deref(),
        Some(pushed.as_str())
    );

    push_from(&repository, &other, "target-moved.rs");
    agent_commits(&repository, work(&isolation), "b.rs", "");
    deliver(primary, &mut isolation, &policy).unwrap();
    let rebased = tip_of(primary, &work(&isolation).branch);
    let remote = repository.git_in(
        &other,
        &["ls-remote", REMOTE, &format!("refs/heads/{branch}")],
    );
    assert!(
        remote.starts_with(&rebased),
        "a rebased republish lands: {remote}"
    );

    repository.git_in(&other, &["fetch", "--quiet", REMOTE]);
    repository.git_in(
        &other,
        &[
            "switch",
            "-q",
            "-c",
            "theirs",
            &format!("{REMOTE}/{branch}"),
        ],
    );
    fs::write(other.join("on-top.rs"), "").unwrap();
    repository.git_in(&other, &["add", "."]);
    repository.git_in(&other, &["commit", "-qm", "on top"]);
    repository.git_in(
        &other,
        &["push", "--quiet", REMOTE, &format!("HEAD:{branch}")],
    );
    let on_top = repository.git_in(&other, &["rev-parse", "HEAD"]);
    repository.git_in(&other, &["switch", "-q", TARGET]);
    push_from(&repository, &other, "target-moved-again.rs");
    repository.git(&["fetch", "--quiet", REMOTE]);
    agent_commits(&repository, work(&isolation), "c.rs", "");

    assert!(deliver(primary, &mut isolation, &policy).is_err());
    let remote = repository.git_in(
        &other,
        &["ls-remote", REMOTE, &format!("refs/heads/{branch}")],
    );
    assert!(
        remote.starts_with(&on_top),
        "their commit was dropped: {remote}"
    );
}

/// A subject cut for length never ends on a connective either: the cut that
/// drops a long third word exposes the second, and `of` is no name.
#[test]
fn a_subject_cut_for_length_never_ends_on_a_connective() {
    let repository = repository("landing-long-word-subject");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let isolation = launch(&repository, &mut store, "anything");
    agent_commits_saying(
        &repository,
        work(&isolation),
        "auth.rs",
        "refactor: split of WorktreeReconciliationService",
    );

    assert_eq!(
        readable_branch_name(primary, work(&isolation), &BranchVocabulary::Unset),
        "refactor/split"
    );
}

/// A subject with no conventional type keeps UZE's own prefix rather
/// than inventing one the project never declared.
#[test]
fn a_subject_without_a_type_keeps_the_prefix() {
    let repository = repository("landing-plain-subject");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let isolation = launch(&repository, &mut store, "anything");
    agent_commits_saying(
        &repository,
        work(&isolation),
        "auth.rs",
        "make the thing work",
    );

    assert_eq!(
        readable_branch_name(primary, work(&isolation), &BranchVocabulary::Unset),
        "agent/make-the-thing"
    );
}

/// A type the project does not accept is no more publishable than it
/// would be nameable: the branch keeps the name UZE gave it.
#[test]
fn a_type_the_vocabulary_refuses_publishes_under_the_identifier() {
    let repository = repository("landing-refused-type");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let isolation = launch(&repository, &mut store, "anything");
    agent_commits_saying(
        &repository,
        work(&isolation),
        "auth.rs",
        "wip: half a thought",
    );
    let vocabulary = BranchVocabulary::Types(vec!["fix".to_owned()]);

    assert_eq!(
        readable_branch_name(primary, work(&isolation), &vocabulary),
        work(&isolation).branch.clone()
    );
}

/// Nothing committed, nothing to read: the identifier is the honest
/// answer rather than an invented word.
#[test]
fn a_branch_with_no_commits_falls_back_to_the_identifier() {
    let repository = repository("landing-no-commits");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let isolation = launch(&repository, &mut store, "anything");

    assert_eq!(
        readable_branch_name(primary, work(&isolation), &BranchVocabulary::Unset),
        work(&isolation).branch.clone()
    );
}

/// `pr` against a bare remote, with no forge CLI anywhere: the push
/// is UZE's, the request is the agent's, and the branch is rebased
/// onto the *remote's* target rather than the operator's local one.
#[test]
fn push_publishes_and_leaves_the_request_to_the_agent() {
    let repository = repository("landing-pr");
    let origin = repository.with_origin(TARGET);

    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "Fix the auth redirect");
    // The published name comes from the *work*, not from the launch
    // prompt: this is the first commit's subject, which is the only
    // place the agent wrote down what it was doing.
    agent_commits_saying(
        &repository,
        work(&isolation),
        "auth.rs",
        "fix(auth): stop the redirect loop",
    );
    // The remote target moved: the rebase base must be the remote's tip.
    let other = uze_testkit::temp::scratch("landing-pr-other");
    repository.git(&[
        "clone",
        "--quiet",
        origin.to_str().unwrap(),
        other.to_str().unwrap(),
    ]);
    repository.git_in(&other, &["config", "user.name", "Other"]);
    repository.git_in(&other, &["config", "user.email", "other@uze.invalid"]);
    fs::write(other.join("remote-only.txt"), "").unwrap();
    repository.git_in(&other, &["add", "."]);
    repository.git_in(&other, &["commit", "-qm", "remote moved"]);
    repository.git_in(&other, &["push", "--quiet"]);
    let local_target_before = tip_of(primary, TARGET);

    let gate = steps(&[exists("remote-only.txt")]);
    let policy = Policy {
        completion: CompletionBehavior::Push,
        gate: Some(Approved::assumed(&gate)),
        vocabulary: &BranchVocabulary::Unset,
    };
    let Delivered::Published {
        branch,
        request: None,
    } = deliver(primary, &mut isolation, &policy).unwrap()
    else {
        panic!("no request exists yet, so opening one is the agent's");
    };
    assert_eq!(branch, "fix/stop-the-redirect");
    assert_eq!(
        publication(primary, work(&isolation)).map(|published| published.branch),
        Some("fix/stop-the-redirect".to_owned()),
        "the branch is on the remote, and that is read from Git"
    );
    assert_eq!(work(&isolation).published_request, None);
    assert_eq!(
        work(&isolation).published_as.as_deref(),
        Some("fix/stop-the-redirect")
    );
    let remote_branches = repository.git_in(&other, &["ls-remote", "--heads", REMOTE]);
    assert!(
        remote_branches.contains("refs/heads/fix/stop-the-redirect"),
        "{remote_branches}"
    );
    assert!(
        !remote_branches.contains(&work(&isolation).branch),
        "the local id never leaves the machine"
    );
    assert_eq!(
        tip_of(primary, TARGET),
        local_target_before,
        "the operator's local target is never pulled"
    );

    // The agent opened it: the forge now publishes the request's head
    // under its own namespace, which is the only thing UZE reads to
    // learn the number — no CLI, no token, no forge named.
    let tip = tip_of(primary, &work(&isolation).branch);
    repository.git(&[
        "push",
        "--quiet",
        REMOTE,
        &format!("{tip}:refs/pull/11/head"),
    ]);
    assert_eq!(
        deliver(primary, &mut isolation, &policy).unwrap(),
        Delivered::Published {
            branch: "fix/stop-the-redirect".into(),
            request: Some(11),
        },
        "a published branch with a request open for it is a sync"
    );
    assert_eq!(work(&isolation).published_request, Some(11));
    assert_eq!(
        publication(primary, work(&isolation)).map(|published| published.tip),
        Some(tip_of(primary, &work(&isolation).branch)),
        "what the request carries, so a surface can tell a sync that \
             would send something from one that would send nothing"
    );
}

/// The same discovery, in the namespace the other family of forges
/// serves. Nothing but the ref name differs, which is the point.
#[test]
fn a_merge_request_is_discovered_the_same_way_a_pull_request_is() {
    let repository = repository("landing-mr");
    repository.with_origin(TARGET);

    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "Fix the auth redirect");
    agent_commits_saying(
        &repository,
        work(&isolation),
        "auth.rs",
        "fix(auth): stop the redirect loop",
    );
    let policy = Policy {
        completion: CompletionBehavior::Push,
        gate: Some(Approved::assumed(&[])),
        vocabulary: &BranchVocabulary::Unset,
    };
    deliver(primary, &mut isolation, &policy).unwrap();
    let tip = tip_of(primary, &work(&isolation).branch);
    repository.git(&[
        "push",
        "--quiet",
        REMOTE,
        &format!("{tip}:refs/merge-requests/4/head"),
    ]);
    assert_eq!(
        deliver(primary, &mut isolation, &policy).unwrap(),
        Delivered::Published {
            branch: "fix/stop-the-redirect".into(),
            request: Some(4),
        }
    );
}

/// The whole point of reading publication from Git: an agent told to
/// push and open the request itself does everything UZE's `publish`
/// would have done, and nothing about that reaches UZE's records. Read
/// from the record, the branch looked unpublished and the button went
/// on offering to send commits the remote already had.
#[test]
fn a_branch_its_own_agent_pushed_is_published_and_in_sync() {
    let (repository, _other) = published("landing-agent-push");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let isolation = launch(&repository, &mut store, "agent push");
    agent_commits(&repository, work(&isolation), "a.rs", "");
    assert_eq!(
        publication(primary, work(&isolation)),
        None,
        "nothing is on the remote yet"
    );

    let slot = slot_path(primary, work(&isolation)).unwrap();
    repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);

    let published = publication(primary, work(&isolation)).expect("the agent's own push is a push");
    assert_eq!(published.branch, work(&isolation).branch);
    assert_eq!(published.tip, tip_of(primary, &work(&isolation).branch));
    assert_eq!(
        commits_ahead(primary, &published.tip, &work(&isolation).branch),
        0,
        "nothing is left to sync"
    );

    agent_commits(&repository, work(&isolation), "b.rs", "");
    assert_eq!(
        commits_ahead(
            primary,
            &publication(primary, work(&isolation)).unwrap().tip,
            &work(&isolation).branch
        ),
        1,
        "and a commit made after the push is one commit to sync"
    );
}

/// Following the target rewrites every commit of the branch, and a
/// published branch rewritten behind its request read as all of its
/// commits waiting to be pushed — and refused the agent's next plain push.
#[test]
fn a_published_branch_is_not_rewritten_to_follow_the_target() {
    let (repository, _other) = published("landing-refresh-published");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "refresh published");
    agent_commits(&repository, work(&isolation), "mine.rs", "");
    let slot = slot_path(primary, work(&isolation)).unwrap();
    repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);
    let pushed = tip_of(primary, &work(&isolation).branch);
    repository.commit_file("theirs.rs", "");

    assert_eq!(
        refresh(
            primary,
            &mut isolation.state,
            isolation.isolation.as_mut().unwrap()
        ),
        Ok(false)
    );
    assert_eq!(tip_of(primary, &work(&isolation).branch), pushed);
}

/// Delivery rebases a branch its agent pushed onto the moved target, and a
/// plain push of the rebased branch is refused. The remote holds nothing
/// the branch did not already carry, so it is overwritten under a lease.
#[test]
fn a_branch_its_agent_pushed_is_delivered_onto_a_moved_target() {
    let (repository, other) = published("landing-push-agent-pushed");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "agent pushed");
    agent_commits(&repository, work(&isolation), "mine.rs", "");
    let slot = slot_path(primary, work(&isolation)).unwrap();
    repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);
    push_from(&repository, &other, "theirs.rs");

    let gate = steps(&[]);
    let policy = Policy {
        completion: CompletionBehavior::Push,
        gate: Some(Approved::assumed(&gate)),
        vocabulary: &BranchVocabulary::Unset,
    };
    deliver(primary, &mut isolation, &policy).unwrap();
    let branch = work(&isolation).branch.clone();
    let remote = repository.git_in(
        &other,
        &["ls-remote", REMOTE, &format!("refs/heads/{branch}")],
    );
    assert!(remote.starts_with(&tip_of(primary, &branch)), "{remote}");
    assert!(slot.join("theirs.rs").is_file(), "rebased onto the target");
}

/// Rebased, the branch no longer descends from what its agent pushed, and a
/// delivery that stops before the push leaves it so for the next one.
#[test]
fn a_branch_its_agent_pushed_is_delivered_after_a_delivery_that_did_not_reach_the_push() {
    let (repository, other) = published("landing-push-second-try");
    let primary = repository.root();
    let mut agent = launch(&repository, &mut AgentStore::default(), "agent pushed");
    agent_commits(&repository, work(&agent), "mine.rs", "");
    let slot = slot_path(primary, work(&agent)).unwrap();
    repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);
    push_from(&repository, &other, "theirs.rs");
    let refusing = [fails_saying("not yet")];
    let policy = |gate| Policy {
        completion: CompletionBehavior::Push,
        gate: Some(Approved::assumed(gate)),
        vocabulary: &BranchVocabulary::Unset,
    };
    let stopped = deliver(primary, &mut agent, &policy(&refusing)).unwrap_err();
    assert!(
        matches!(stopped, DeliveryFailure::GateFailed { .. }),
        "{stopped:?}"
    );
    assert!(slot.join("theirs.rs").is_file(), "rebased onto the target");

    deliver(primary, &mut agent, &policy(&[])).unwrap();

    let branch = &work(&agent).branch;
    let remote = repository.git_in(
        &other,
        &["ls-remote", REMOTE, &format!("refs/heads/{branch}")],
    );
    assert!(remote.starts_with(&tip_of(primary, branch)), "{remote}");
}

/// The agent adds to a request UZE published: the remote tip is no
/// longer the commit UZE recorded pushing, but the branch carries it, so
/// the next delivery still lands.
#[test]
fn a_redelivery_lands_over_commits_the_agent_pushed_since() {
    let (repository, other) = published("landing-push-after-publish");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "added to");
    agent_commits_saying(&repository, work(&isolation), "a.rs", "fix(a): first");
    let policy = Policy {
        completion: CompletionBehavior::Push,
        gate: Some(Approved::assumed(&[])),
        vocabulary: &BranchVocabulary::Unset,
    };
    let Delivered::Published { branch, .. } = deliver(primary, &mut isolation, &policy).unwrap()
    else {
        panic!("published");
    };
    agent_commits(&repository, work(&isolation), "b.rs", "");
    let slot = slot_path(primary, work(&isolation)).unwrap();
    repository.git_in(
        &slot,
        &["push", "--quiet", REMOTE, &format!("HEAD:{branch}")],
    );
    push_from(&repository, &other, "target-moved.rs");

    deliver(primary, &mut isolation, &policy).unwrap();
    let remote = repository.git_in(
        &other,
        &["ls-remote", REMOTE, &format!("refs/heads/{branch}")],
    );
    assert!(
        remote.starts_with(&tip_of(primary, &work(&isolation).branch)),
        "{remote}"
    );
}

/// A request closed and its branch deleted on the forge leaves the
/// remote-tracking ref behind, and a branch read as published for good
/// never followed the target again.
#[test]
fn a_branch_gone_from_the_remote_is_no_longer_published() {
    let (repository, other) = published("landing-forget-unpublished");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let gone = launch(&repository, &mut store, "gone");
    let kept = launch(&repository, &mut store, "kept");
    for agent in [&gone, &kept] {
        agent_commits(&repository, work(agent), &format!("{}.rs", agent.label), "");
        let slot = slot_path(primary, work(agent)).unwrap();
        repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);
    }
    repository.git_in(
        &other,
        &["push", "--quiet", REMOTE, "--delete", &work(&gone).branch],
    );

    forget_unpublished(primary, [work(&gone), work(&kept)]);
    assert_eq!(publication(primary, work(&gone)), None);
    assert!(publication(primary, work(&kept)).is_some());
}

/// A remote that cannot be asked says nothing about what it holds.
#[test]
fn nothing_is_forgotten_when_the_remote_cannot_be_asked() {
    let (repository, _other) = published("landing-forget-unreachable");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let agent = launch(&repository, &mut store, "offline");
    agent_commits(&repository, work(&agent), "a.rs", "");
    let slot = slot_path(primary, work(&agent)).unwrap();
    repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);
    let unreachable = primary.join("no-such-remote.git");
    repository.git(&["remote", "set-url", REMOTE, unreachable.to_str().unwrap()]);

    forget_unpublished(primary, [work(&agent)]);
    assert!(publication(primary, work(&agent)).is_some());
}

/// A fork workflow fetches from one repository and pushes to another, and
/// a branch is on the remote where it was pushed.
#[test]
fn a_branch_is_asked_about_where_it_was_pushed() {
    let (repository, _other) = published("landing-forget-pushurl");
    let primary = repository.root();
    let origin = repository.git(&["remote", "get-url", REMOTE]);
    let fork = primary.with_file_name("fork.git");
    repository.git(&[
        "clone",
        "--quiet",
        "--bare",
        origin.trim(),
        fork.to_str().unwrap(),
    ]);
    repository.git(&["config", "remote.origin.pushurl", fork.to_str().unwrap()]);
    let mut store = AgentStore::default();
    let agent = launch(&repository, &mut store, "forked");
    agent_commits(&repository, work(&agent), "a.rs", "");
    let slot = slot_path(primary, work(&agent)).unwrap();
    repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);

    forget_unpublished(primary, [work(&agent)]);
    assert!(publication(primary, work(&agent)).is_some());
}

/// The push URL is read back from the repository's configuration, which
/// an agent can write: one shaped like an option is a URL no remote
/// answers, never an `--upload-pack` that `ls-remote` runs.
// The planted upload pack is a POSIX shell command.
#[cfg(unix)]
#[test]
fn a_push_url_shaped_like_an_option_runs_nothing() {
    let (repository, _other) = published("landing-forget-option-url");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let agent = launch(&repository, &mut store, "planted");
    agent_commits(&repository, work(&agent), "a.rs", "");
    let slot = slot_path(primary, work(&agent)).unwrap();
    repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);
    let marker = primary.with_file_name("upload-pack-ran");
    repository.git(&[
        "config",
        "remote.origin.pushurl",
        &format!("--upload-pack=touch '{}'; false", marker.display()),
    ]);

    forget_unpublished(primary, [work(&agent)]);
    assert!(!marker.exists(), "the push URL ran as an upload pack");
    assert!(
        publication(primary, work(&agent)).is_some(),
        "a remote that could not be asked forgets nothing"
    );
}

/// The other half the agent can do alone. UZE learns the number from
/// the remote on the pass that already runs, so a request opened
/// outside a delivery is still the request this branch has.
#[test]
fn a_request_the_agent_opened_is_discovered_on_the_evaluation_pass() {
    let (repository, _other) = published("landing-agent-request");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "agent request");
    agent_commits(&repository, work(&isolation), "a.rs", "");

    observe_and_adopt(primary, isolation.isolation.as_mut().unwrap());
    assert_eq!(
        work(&isolation).published_request,
        None,
        "an unpublished branch is never asked about"
    );
    assert_eq!(
        work(&isolation).request_asked_at_unix,
        None,
        "and the round trip is not spent"
    );

    let slot = slot_path(primary, work(&isolation)).unwrap();
    repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);
    let tip = tip_of(primary, &work(&isolation).branch);
    repository.git(&[
        "push",
        "--quiet",
        REMOTE,
        &format!("{tip}:refs/merge-requests/7/head"),
    ]);

    observe_and_adopt(primary, isolation.isolation.as_mut().unwrap());
    assert_eq!(work(&isolation).published_request, Some(7));
    assert!(work(&isolation).request_asked_at_unix.is_some());
}

/// The question that leaves the machine is asked on a clock, and stops
/// being asked at all once it has an answer.
#[test]
fn the_remote_is_asked_about_a_missing_request_at_most_once_a_minute() {
    let (repository, _other) = published("landing-request-clock");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "request clock");
    agent_commits(&repository, work(&isolation), "a.rs", "");
    let slot = slot_path(primary, work(&isolation)).unwrap();
    repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);

    observe_and_adopt(primary, isolation.isolation.as_mut().unwrap());
    assert_eq!(
        work(&isolation).published_request,
        None,
        "no request is open"
    );
    let asked = work(&isolation)
        .request_asked_at_unix
        .expect("the remote was asked");

    // The request appears, but the minute has not passed.
    let tip = tip_of(primary, &work(&isolation).branch);
    repository.git(&[
        "push",
        "--quiet",
        REMOTE,
        &format!("{tip}:refs/pull/9/head"),
    ]);
    observe_and_adopt(primary, isolation.isolation.as_mut().unwrap());
    assert_eq!(work(&isolation).published_request, None);
    assert_eq!(work(&isolation).request_asked_at_unix, Some(asked));

    isolation.isolation.as_mut().unwrap().request_asked_at_unix =
        Some(asked - REQUEST_INTERVAL.as_secs());
    observe_and_adopt(primary, isolation.isolation.as_mut().unwrap());
    assert_eq!(work(&isolation).published_request, Some(9));

    // Answered, and never asked again: the number does not change.
    repository.git(&["push", "--quiet", REMOTE, ":refs/pull/9/head"]);
    isolation.isolation.as_mut().unwrap().request_asked_at_unix = None;
    observe_and_adopt(primary, isolation.isolation.as_mut().unwrap());
    assert_eq!(work(&isolation).published_request, Some(9));
    assert_eq!(
        work(&isolation).request_asked_at_unix,
        None,
        "nothing was asked"
    );
}

/// A isolation outlives its first request: the agent that delivered keeps
/// working in the same checkout, on a branch of its own, and opens
/// another. A number cached for good went on naming the merged one.
#[test]
fn a_request_answers_for_the_branch_it_was_found_on() {
    let (repository, _other) = published("landing-request-branch");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "first request");
    agent_commits(&repository, work(&isolation), "a.rs", "");
    let slot = slot_path(primary, work(&isolation)).unwrap();
    repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);
    let tip = tip_of(primary, &work(&isolation).branch);
    repository.git(&[
        "push",
        "--quiet",
        REMOTE,
        &format!("{tip}:refs/pull/51/head"),
    ]);
    observe_and_adopt(primary, isolation.isolation.as_mut().unwrap());
    assert_eq!(work(&isolation).published_request, Some(51));

    // The agent moves to new work on a new branch — what evaluation
    // reads off the checkout's HEAD and takes as the isolation's name.
    repository.git_in(&slot, &["checkout", "-q", "-b", "feat/auto-update"]);
    std::fs::write(slot.join("b.rs"), "").unwrap();
    repository.git_in(&slot, &["add", "."]);
    repository.git_in(&slot, &["commit", "-qm", "feat: auto-update"]);
    isolation.isolation.as_mut().unwrap().branch = "feat/auto-update".to_owned();

    observe_and_adopt(primary, isolation.isolation.as_mut().unwrap());
    assert_eq!(
        work(&isolation).published_request,
        None,
        "the merged request is not this branch's"
    );

    repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);
    let tip = tip_of(primary, &work(&isolation).branch);
    repository.git(&[
        "push",
        "--quiet",
        REMOTE,
        &format!("{tip}:refs/pull/60/head"),
    ]);
    observe_and_adopt(primary, isolation.isolation.as_mut().unwrap());
    assert_eq!(
        work(&isolation).published_request,
        Some(60),
        "the new branch's own"
    );
}

/// A number recorded before the branch it answered for was kept
/// cannot say whose it is, so it is asked once more.
#[test]
fn a_request_recorded_without_its_branch_is_asked_again() {
    let (repository, _other) = published("landing-request-unowned");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "old record");
    agent_commits(&repository, work(&isolation), "a.rs", "");
    let slot = slot_path(primary, work(&isolation)).unwrap();
    repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);
    let tip = tip_of(primary, &work(&isolation).branch);
    repository.git(&[
        "push",
        "--quiet",
        REMOTE,
        &format!("{tip}:refs/pull/60/head"),
    ]);
    isolation.isolation.as_mut().unwrap().published_request = Some(51);
    isolation.isolation.as_mut().unwrap().request_branch = None;

    observe_and_adopt(primary, isolation.isolation.as_mut().unwrap());
    assert_eq!(work(&isolation).published_request, Some(60));
    assert_eq!(
        work(&isolation).request_branch.as_deref(),
        Some(work(&isolation).branch.as_str())
    );
}

#[test]
fn push_without_a_remote_is_refused_before_anything_moves() {
    let repository = repository("landing-pr-no-remote");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut isolation = launch(&repository, &mut store, "no remote");
    agent_commits(&repository, work(&isolation), "a.rs", "");
    let policy = Policy {
        completion: CompletionBehavior::Push,
        gate: Some(Approved::assumed(&[])),
        vocabulary: &BranchVocabulary::Unset,
    };
    assert_eq!(
        deliver(primary, &mut isolation, &policy),
        Err(DeliveryFailure::NoRemote)
    );
    assert_eq!(publication(primary, work(&isolation)), None);
}

/// An agent whose branch is on the remote, pushed by the agent itself.
fn pushed(label: &str) -> (Repository, PathBuf, Agent) {
    let (repository, other) = published(label);
    let mut store = AgentStore::default();
    let agent = launch(&repository, &mut store, label);
    agent_commits(&repository, work(&agent), "a.rs", "");
    let slot = slot_path(repository.root(), work(&agent)).unwrap();
    repository.git_in(&slot, &["push", "--quiet", REMOTE, "HEAD"]);
    (repository, other, agent)
}

/// A pass asks the remote only about a published branch with no request
/// yet and not asked within the interval, or about a number whose branch
/// is no longer the one published.
#[test]
fn a_request_is_due_only_for_what_the_remote_could_change() {
    let (repository, _other, agent) = pushed("landing-request-due");
    let primary = repository.root();
    let tips = checkout::BranchTips::read(primary);
    let mut isolation = work(&agent).clone();

    assert!(request_due(&tips, &isolation), "published, never asked");
    isolation.request_asked_at_unix = Some(crate::task::now_unix());
    assert!(!request_due(&tips, &isolation), "asked just now");
    isolation.request_asked_at_unix = Some(crate::task::now_unix() - REQUEST_INTERVAL.as_secs());
    assert!(request_due(&tips, &isolation), "asked a whole interval ago");

    isolation.published_request = Some(7);
    isolation.request_branch = Some(isolation.branch.clone());
    assert!(!request_due(&tips, &isolation), "its number is known");
    isolation.request_branch = Some("fix/an-earlier-branch".to_owned());
    assert!(
        request_due(&tips, &isolation),
        "the number is another branch's"
    );
}

#[test]
fn an_unpublished_branch_has_no_request_due() {
    let repository = repository("landing-request-unpublished");
    let mut store = AgentStore::default();
    let agent = launch(&repository, &mut store, "unpublished");
    let tips = checkout::BranchTips::read(repository.root());

    assert!(!request_due(&tips, work(&agent)));
    let observed = observe_request(repository.root(), work(&agent));
    assert!(!observed.asked_the_remote(), "nothing was asked");
}

#[test]
fn observing_a_published_branch_asks_the_remote() {
    let (repository, _other, agent) = pushed("landing-request-asked");
    let observed = observe_request(repository.root(), work(&agent));
    assert!(observed.asked_the_remote());
}

/// A checkout nobody cut for an agent is ready once it carries commits
/// its target lacks, and running until then.
#[test]
fn a_checkout_is_ready_once_it_is_ahead_of_its_target() {
    let repository = repository("landing-readiness-of-checkout");
    let primary = repository.root();
    assert_eq!(readiness_of_checkout(primary, TARGET), Readiness::Running);

    repository.git(&["switch", "--quiet", "-c", "feature"]);
    repository.commit_file("feature.rs", "");
    assert_eq!(
        readiness_of_checkout(primary, TARGET),
        Readiness::Ready {
            ahead: 1,
            base: TARGET.to_owned()
        }
    );
}

#[test]
fn a_refusal_over_files_names_each_of_them() {
    let said = DeliveryFailure::Overlap {
        files: vec![PathBuf::from("a.rs"), PathBuf::from("b.rs")],
    }
    .to_string();
    assert!(said.contains("a.rs, b.rs"), "{said}");
}

/// A head with a space in it is a sentence, not a type: the whole subject
/// names the work.
#[test]
fn a_subject_whose_head_is_a_sentence_carries_no_type() {
    let repository = repository("landing-sentence-head");
    let mut store = AgentStore::default();
    let agent = launch(&repository, &mut store, "sentence");
    agent_commits_saying(&repository, work(&agent), "a.rs", "update docs: typo");

    let (kind, subject) = commit_derived_halves(repository.root(), work(&agent)).unwrap();
    assert_eq!(kind, None);
    assert!(subject.starts_with("update-docs"), "{subject}");
}

/// A subject of one word is that word, even a connective: the cut keeps
/// at least one.
#[test]
fn a_subject_of_one_connective_is_kept() {
    let repository = repository("landing-one-connective");
    let mut store = AgentStore::default();
    let agent = launch(&repository, &mut store, "connective");
    agent_commits_saying(&repository, work(&agent), "a.rs", "fix: with");

    assert_eq!(
        commit_derived_halves(repository.root(), work(&agent)),
        Some((Some("fix".to_owned()), "with".to_owned()))
    );
}

/// A name derived from the work that somebody already has on the remote
/// is not taken: the work is published under the name it already has.
#[test]
fn a_derived_name_somebody_has_on_the_remote_is_not_taken() {
    let (repository, other) = published("landing-derived-taken");
    let primary = repository.root();
    repository.git_in(&other, &["switch", "-q", "-c", "fix/stop-the-redirect"]);
    fs::write(other.join("theirs.rs"), "").unwrap();
    repository.git_in(&other, &["add", "."]);
    repository.git_in(&other, &["commit", "-qm", "theirs"]);
    repository.git_in(
        &other,
        &["push", "--quiet", "-u", REMOTE, "fix/stop-the-redirect"],
    );
    let theirs = repository.git_in(&other, &["rev-parse", "HEAD"]);
    repository.git(&["fetch", "--quiet", REMOTE]);

    let mut store = AgentStore::default();
    let mut agent = launch(&repository, &mut store, "anything");
    agent_commits_saying(
        &repository,
        work(&agent),
        "auth.rs",
        "fix(auth): stop the redirect loop",
    );
    let own = work(&agent).branch.clone();
    let policy = Policy {
        completion: CompletionBehavior::Push,
        gate: Some(Approved::assumed(&[])),
        vocabulary: &BranchVocabulary::Unset,
    };

    let Delivered::Published { branch, .. } = deliver(primary, &mut agent, &policy).unwrap() else {
        panic!("published");
    };
    assert_eq!(branch, own);
    let remote = repository.git_in(
        &other,
        &["ls-remote", REMOTE, "refs/heads/fix/stop-the-redirect"],
    );
    assert!(remote.starts_with(&theirs), "{remote}");
}

/// The commit UZE pushed is what it may replace, even once the agent
/// rewrote it rather than adding to it.
#[test]
fn a_branch_the_agent_rewrote_is_published_again_over_what_uze_pushed() {
    let (repository, other) = published("landing-republish-rewritten");
    let primary = repository.root();
    let mut store = AgentStore::default();
    let mut agent = launch(&repository, &mut store, "anything");
    agent_commits_saying(&repository, work(&agent), "a.rs", "fix(a): first");
    let policy = Policy {
        completion: CompletionBehavior::Push,
        gate: Some(Approved::assumed(&[])),
        vocabulary: &BranchVocabulary::Unset,
    };
    let Delivered::Published { branch, .. } = deliver(primary, &mut agent, &policy).unwrap() else {
        panic!("published");
    };

    let slot = slot_path(primary, work(&agent)).unwrap();
    repository.git_in(
        &slot,
        &["commit", "--quiet", "--amend", "-m", "fix(a): first, again"],
    );
    let rewritten = tip_of(primary, &work(&agent).branch);
    deliver(primary, &mut agent, &policy).unwrap();

    let remote = repository.git_in(
        &other,
        &["ls-remote", REMOTE, &format!("refs/heads/{branch}")],
    );
    assert!(remote.starts_with(&rewritten), "{remote}");
}
