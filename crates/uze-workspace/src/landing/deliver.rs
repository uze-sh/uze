//! Delivering a checkout: rebasing it onto the target, running the gate and landing it.

use super::*;

/// Delivers a ready task according to `policy`, under the repository write
/// lock. Updates `task` to say what happened, whatever that was.
///
/// A delivery that fails without saying where the work stands — a fetch
/// or a push refused — gives the task back the state it had: left
/// `Integrating`, it would read as a delivery still running, and every
/// later one would be refused as already under way.
pub fn deliver(
    primary: &Path,
    agent: &mut Agent,
    policy: &Policy<'_>,
    uze: &Uze,
) -> Result<Delivered, DeliveryFailure> {
    let before = agent.state.clone();
    let delivered = uze_git::locked(primary, uze_git::DEFAULT_WRITE_TIMEOUT, || {
        deliver_locked(primary, agent, policy, uze)
    })
    .map_err(|error| DeliveryFailure::Git(error.to_string()))
    .and_then(|delivered| delivered);
    if delivered.is_err() && agent.state == WorkState::Integrating {
        agent.state = before;
    }
    delivered
}

pub(super) fn deliver_locked(
    primary: &Path,
    agent: &mut Agent,
    policy: &Policy<'_>,
    uze: &Uze,
) -> Result<Delivered, DeliveryFailure> {
    // Split rather than borrowed one at a time: the state and the branch
    // are disjoint fields of one record, and delivery writes both.
    let Agent {
        state, isolation, ..
    } = agent;
    let Some(isolation) = isolation.as_mut() else {
        // Only what UZE cut is UZE's to deliver. An agent in the project's
        // own root is on the operator's branch, and rebasing or pushing it
        // is theirs to ask for.
        return Err(DeliveryFailure::NotReady(Readiness::Running));
    };
    let slot =
        slot_path(primary, isolation).ok_or(DeliveryFailure::NotReady(Readiness::Running))?;
    checkout::anchored(primary, &slot).map_err(DeliveryFailure::Git)?;
    match readiness(primary, isolation) {
        Readiness::Ready { base, .. } => isolation.base_commit = base,
        other => return Err(DeliveryFailure::NotReady(other)),
    }
    let gate = policy
        .gate
        .ok_or(DeliveryFailure::GateAwaitingApproval)?
        .commands();
    *state = WorkState::Integrating;
    let tip = target_tip(primary, isolation, policy.completion.into())?;
    // Merged elsewhere — squashed on the forge before the local target
    // heard of it — the work is in the tip under commits of its own, and
    // rebasing would replay it onto itself.
    if checkout::is_integrated(primary, &tip, &isolation.branch) {
        mark_delivered(primary, state, isolation);
        return Err(DeliveryFailure::AlreadyDelivered);
    }
    if policy.completion == CompletionBehavior::Push {
        record_carried(primary, isolation);
    }
    rebase_in_slot(primary, &slot, state, isolation, &tip)?;
    let checked = checkout::tip_of(primary, &isolation.branch);
    for step in gate {
        // A gate with no spelling for this platform refuses delivery: it
        // cannot be run, and work it never checked must not land.
        let (passed, output) = match step.runs_here() {
            Ok(runs) => run_bounded(uze, &slot, runs, GATE_TIMEOUT),
            Err(reason) => (
                false,
                format!(
                    "this gate {} in agents.yaml",
                    crate::checkout::not_run(&reason)
                ),
            ),
        };
        if !passed {
            *state = WorkState::GateFailed;
            return Err(DeliveryFailure::GateFailed {
                command: step.to_string(),
                output,
            });
        }
    }
    match policy.completion {
        CompletionBehavior::Merge => {
            let overlap = overlapping_files(primary, &tip, &checked);
            if !overlap.is_empty() {
                *state = WorkState::Ready;
                return Err(DeliveryFailure::Overlap { files: overlap });
            }
            let landing = signed(&slot, &isolation.branch, &checked, &tip, SIGNATURE_WAIT)
                .inspect_err(|_| *state = WorkState::Ready)?;
            fast_forward(primary, &isolation.target, &landing).map_err(|reason| {
                *state = WorkState::Ready;
                DeliveryFailure::Git(format!("fast-forward refused: {reason}"))
            })?;
            *state = WorkState::Integrated;
            Ok(Delivered::Merged {
                target_tip: checkout::tip_of(primary, &isolation.target),
            })
        }
        CompletionBehavior::Push => {
            let landing = signed(&slot, &isolation.branch, &checked, &tip, SIGNATURE_WAIT)
                .inspect_err(|_| *state = WorkState::Ready)?;
            let published = publish(primary, isolation, policy.vocabulary, landing)?;
            *state = WorkState::Ready;
            Ok(published)
        }
    }
}

/// Rebases a live task onto the target when the target has moved, under
/// the same rules as delivery. Only for a clean, ready checkout that is
/// not on the remote yet: never under an agent mid-edit, and never under
/// an open request. Returns whether anything moved.
///
/// Never a fetch, whatever the completion behaviour: this runs whenever a
/// pane goes quiet, and a fetch on that cadence would be paid for on every
/// tick of every task. It follows the furthest tip the target sync already
/// fetched, and `push` reaches the remote's own tip at delivery, which is
/// the one that decides.
/// Takes the state beside the branch rather than the whole agent: this
/// runs inside a pass that is already holding one, and two disjoint
/// fields borrowed apart is what lets it.
///
/// Never waits for the repository's write lock: a busy lock is answered
/// as an error and the next pass follows the target instead. The pass
/// that calls this holds the tasks document, and a delivery holding the
/// write lock through a slow `pre-push` needs that document to record
/// its outcome — waiting here left both standing still until the lock's
/// timeout, and the operator watching a delivery that had already pushed.
pub fn refresh(
    primary: &Path,
    state: &mut WorkState,
    isolation: &mut Isolation,
) -> Result<bool, DeliveryFailure> {
    uze_git::locked(primary, Duration::ZERO, || {
        let slot =
            slot_path(primary, isolation).ok_or(DeliveryFailure::NotReady(Readiness::Running))?;
        checkout::anchored(primary, &slot).map_err(DeliveryFailure::Git)?;
        match readiness(primary, isolation) {
            Readiness::Ready { base, .. } => isolation.base_commit = base,
            // Nothing committed yet, but clean: following the target costs
            // the agent nothing.
            Readiness::Running => {}
            other => return Err(DeliveryFailure::NotReady(other)),
        }
        // A published branch is what its request shows. Rewritten here, it
        // no longer matches the remote: every commit reads as unpushed and
        // the agent's next plain push is refused. Rebasing it stays
        // delivery's, which the operator asks for.
        if publication(primary, isolation).is_some() {
            return Ok(false);
        }
        let tip = target_tip(primary, isolation, TargetSource::Local)?;
        // The target already holds this work under commits of its own — a
        // squash or rebase merge. Replaying it there conflicts with itself.
        if checkout::is_integrated(primary, &tip, &isolation.branch) {
            return Ok(false);
        }
        rebase_in_slot(primary, &slot, state, isolation, &tip)
    })
    .map_err(|error| DeliveryFailure::Git(error.to_string()))?
}

/// Fetches `target` from the remote into its tracking ref and names that
/// ref. An explicit refspec, so the tracking ref moves whatever the
/// remote's configured fetch refspecs say.
pub(super) fn fetch_target(primary: &Path, target: &str) -> Result<String, String> {
    let tracking = format!("refs/remotes/{REMOTE}/{target}");
    let refspec = format!("+refs/heads/{target}:{tracking}");
    git(primary, &["fetch", "--quiet", REMOTE, &refspec])?;
    Ok(tracking)
}

/// The target's tip where the target lives: the remote's after a fetch when
/// delivery pushes the branch, and otherwise the furthest tip this
/// machine already has ([`checkout::target_reach`]) — the local branch, or
/// the remote's as the last sync fetched it when that is ahead. An agent
/// cut from the remote's tip and rebased onto the local one would record
/// a base behind its own history, and count the remote's commits as its
/// own.
pub(super) fn target_tip(
    primary: &Path,
    isolation: &Isolation,
    source: TargetSource,
) -> Result<String, DeliveryFailure> {
    if source == TargetSource::Remote {
        if !has_remote(primary) {
            return Err(DeliveryFailure::NoRemote);
        }
        let tracking = fetch_target(primary, &isolation.target).map_err(DeliveryFailure::Git)?;
        let tip = checkout::tip_of(primary, &tracking);
        if tip.is_empty() {
            return Err(DeliveryFailure::Git(format!(
                "`{}` does not exist on `{REMOTE}`",
                isolation.target
            )));
        }
        return Ok(tip);
    }
    checkout::target_reach(primary, &isolation.target, Some(&isolation.branch))
        .ok_or_else(|| DeliveryFailure::Git(format!("`{}` has no commit", isolation.target)))
}

/// Rebases the task's branch onto `tip` in its checkout, and says whether
/// anything moved: a branch already on `tip` only records it as its base.
///
/// Never signed: a key that fails halfway would leave the rebase paused
/// with nothing for the agent to resolve. [`signed`] does it at delivery.
pub(super) fn rebase_in_slot(
    primary: &Path,
    slot: &Path,
    state: &mut WorkState,
    isolation: &mut Isolation,
    tip: &str,
) -> Result<bool, DeliveryFailure> {
    if tip == isolation.base_commit || is_ancestor(primary, tip, &isolation.branch) {
        isolation.base_commit = tip.to_owned();
        return Ok(false);
    }
    // Work delivered by a squash or rebase merge sits below `base_commit`
    // on the branch, and in the target only under commits of its own:
    // replayed, it conflicts with itself. Only what came after it is this
    // task's to move.
    let base = isolation.base_commit.clone();
    let delivered_below = !base.is_empty()
        && is_ancestor(primary, &base, &isolation.branch)
        && !is_ancestor(primary, &base, tip);
    let mut rebase = vec!["rebase", "--no-gpg-sign", "--quiet"];
    if delivered_below {
        rebase.extend(["--onto", tip, "--", base.as_str()]);
    } else {
        rebase.extend(["--", tip]);
    }
    match crate::git::write(slot, &rebase) {
        Ok(output) if output.is_success() => {
            isolation.base_commit = tip.to_owned();
            Ok(true)
        }
        Ok(output) => {
            if let Some(files) = paused_rebase(slot) {
                *state = WorkState::Conflicted {
                    files: files.clone(),
                };
                Err(DeliveryFailure::Conflict { files })
            } else {
                *state = WorkState::Ready;
                Err(DeliveryFailure::Git(output.stderr.trim().to_owned()))
            }
        }
        Err(error) => {
            *state = WorkState::Ready;
            Err(DeliveryFailure::Git(error.to_string()))
        }
    }
}

/// The files a paused rebase stopped on, or `None` when no rebase is
/// paused in `slot`.
pub fn paused_rebase(slot: &Path) -> Option<Vec<PathBuf>> {
    // One question, not one per name. Both states live directly under the
    // checkout's own Git directory — the linked worktree's, for a slot —
    // and asking Git where that is answers for both. This is read three
    // times per agent on every evaluation pass, which is the cadence that
    // makes the difference between one spawn and two worth having.
    let git_dir = crate::git::read(slot, &["rev-parse", "--git-dir"])
        .ok()
        .and_then(|output| output.successful().ok())?;
    let git_dir = uze_git::native_path(git_dir.trim());
    let git_dir = if git_dir.is_absolute() {
        git_dir.to_path_buf()
    } else {
        slot.join(git_dir)
    };
    let in_progress = ["rebase-merge", "rebase-apply"]
        .iter()
        .any(|kind| git_dir.join(kind).exists());
    if !in_progress {
        return None;
    }
    let files = crate::git::read(slot, &["diff", "--name-only", "--diff-filter=U"])
        .ok()
        .and_then(|output| output.successful().ok())
        .map(|stdout| stdout.lines().map(PathBuf::from).collect())
        .unwrap_or_default();
    Some(files)
}

/// Ends a task whose work the target already carries, when nothing of the
/// agent's is at stake. Returns whether it was ended.
///
/// A rebase paused in its checkout on nothing but that work is replaying it
/// onto itself, and is abandoned: the branch ref does not move until a
/// rebase finishes, so it still names every commit the agent made, and
/// aborting puts the checkout back exactly where the agent left it. One that
/// holds anything since ([`only_replays`]), and a checkout with changes of
/// its own, are never touched.
///
/// Only for a task that has something to settle — one shelved, or with a
/// rebase paused: a branch with no commits of its own reads as integrated
/// too, and a live agent that has committed nothing yet is not done.
pub fn settle_delivered(
    primary: &Path,
    refs: &checkout::Refs,
    task: &str,
    state: &mut WorkState,
    isolation: &mut Isolation,
) -> bool {
    if !refs.tips.contains(&isolation.branch)
        || !checkout::is_integrated_among(&refs.tips, primary, &isolation.target, &isolation.branch)
    {
        return false;
    }
    // The branch's commits reached the target; work kept on a shelf beside
    // them did not, and is not delivered by their arriving. The task's own
    // shelf, by its ref: the branch a shelf names is the one it had when
    // it was cut, and a branch renamed since names it no more.
    if refs.shelf_of(task).is_some_and(|commit| {
        !refs.carries(primary, commit, &isolation.target, Some(&isolation.branch))
    }) {
        return false;
    }
    if let Some(slot) = slot_path(primary, isolation) {
        if paused_rebase(&slot).is_some()
            && !(only_replays(primary, &slot, isolation) && abort_rebase(primary, &slot))
        {
            return false;
        }
        if is_dirty(&slot) {
            return false;
        }
    }
    mark_delivered(primary, state, isolation);
    true
}

/// Whether the rebase paused in `slot` holds nothing its branch does not,
/// so that aborting it loses nothing: every commit it has made replays one of
/// the branch's, and its files are as Git left them when it stopped.
///
/// Git keeps that state as `AUTO_MERGE` from a conflict until the next
/// commit. A rebase stopped by anything else has none, and nothing in its
/// files where the checkout is clean.
fn only_replays(primary: &Path, slot: &Path, isolation: &Isolation) -> bool {
    let branch = &isolation.branch;
    let Some(target) = checkout::target_reach(primary, &isolation.target, Some(branch)) else {
        return false;
    };
    let as_git_left_it = crate::git::read(slot, &["diff", "--quiet", "AUTO_MERGE", "--"])
        .is_ok_and(|output| output.is_success())
        || !is_dirty(slot);
    as_git_left_it
        && crate::git::read(
            slot,
            &[
                "rev-list",
                "--count",
                "--cherry-pick",
                "--right-only",
                "--end-of-options",
                &format!("{branch}...HEAD"),
                &format!("^{target}"),
            ],
        )
        .and_then(uze_git::Output::successful)
        .is_ok_and(|made| made.trim() == "0")
}

/// Records a task's work as delivered by patch — a squash or rebase merge
/// the target carries under commits of its own. The branch's tip becomes
/// its base: everything up to it is in the target, so an agent that keeps
/// committing on the same branch is measured, and moved, by what it adds.
pub fn mark_delivered(primary: &Path, state: &mut WorkState, isolation: &mut Isolation) {
    *state = WorkState::Integrated;
    let tip = checkout::tip_of(primary, &isolation.branch);
    if !tip.is_empty() {
        isolation.base_commit = tip;
    }
}

/// Abandons the rebase paused in `slot`, without waiting for the write
/// lock: only an evaluation pass asks, and it holds the tasks document a
/// delivery holding the lock needs (see [`refresh`]). A busy lock leaves
/// the rebase for the next pass.
pub(super) fn abort_rebase(primary: &Path, slot: &Path) -> bool {
    uze_git::locked(primary, Duration::ZERO, || {
        crate::git::write(slot, &["rebase", "--abort"]).is_ok_and(|output| output.is_success())
    })
    .unwrap_or(false)
}
