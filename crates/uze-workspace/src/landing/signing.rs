//! Signing what a delivery carries.
//!
//! An agent often cannot reach the person's key, so its commits have no
//! signature. They are written again as objects, each with the tree, the
//! message, the author and the date it had, and the branch is moved onto
//! them in one step. The checkout is never touched, so nothing in it can be
//! lost to a key that fails or an agent that works meanwhile.

use std::collections::HashMap;

use super::*;

/// How long one commit's signature is waited for, with the repository's
/// write lock held: a key may ask for a touch for each.
pub(super) const SIGNATURE_WAIT: Duration = Duration::from_secs(60);

/// A commit as it is stored, less who committed it and when, which writing
/// it again sets.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Commit {
    tree: String,
    parents: Vec<String>,
    author: Vec<u8>,
    encoding: Option<String>,
    message: Vec<u8>,
    signed: bool,
    /// The first header that writing the commit again would drop.
    extra: Option<String>,
}

/// The commit of `branch` to deliver onto `target`. Where the person signs,
/// each commit `target` lacks that has no signature is given one, with every
/// commit above it, and `branch` is moved onto the result.
pub(super) fn signed(
    slot: &Path,
    branch: &str,
    target: &str,
    wait: Duration,
) -> Result<String, DeliveryFailure> {
    let tip = checkout::tip_of(slot, branch);
    // Pushed, no commit at all would delete the branch on the remote.
    if tip.is_empty() {
        return Err(DeliveryFailure::Git(format!("`{branch}` has no commit")));
    }
    if !asks_for_signatures(slot)? {
        return Ok(tip);
    }
    let range = format!("{target}..{tip}");
    let walked = stored(
        slot,
        &["rev-list", "--topo-order", "--reverse", &range],
        b"",
    )?;
    let ids = String::from_utf8_lossy(&walked);
    let mut rewritten: HashMap<&str, String> = HashMap::new();
    for (id, mut commit) in ids.lines().zip(commits(slot, &walked)?) {
        let parents = commit.parents.clone();
        for parent in &mut commit.parents {
            if let Some(new) = rewritten.get(parent.as_str()) {
                parent.clone_from(new);
            }
        }
        if !commit.signed || commit.parents != parents {
            rewritten.insert(id, sign(slot, id, commit, wait)?);
        }
    }
    let Some(landing) = rewritten.remove(tip.as_str()) else {
        return Ok(tip);
    };
    // A rebase the agent began meanwhile ends by moving the branch from the
    // commit it started at, and would fail on one moved under it.
    if paused_rebase(slot).is_some() {
        return Err(DeliveryFailure::Moved);
    }
    let reference = format!("refs/heads/{branch}");
    git(
        slot,
        &["update-ref", "-m", "uze: sign", &reference, &landing, &tip],
    )
    .map_err(|reason| {
        if checkout::tip_of(slot, branch) == tip {
            DeliveryFailure::Git(reason)
        } else {
            DeliveryFailure::Moved
        }
    })?;
    Ok(landing)
}

/// A setting Git cannot read is an error and never a "no", which would
/// deliver unsigned what somebody asked to be signed.
fn asks_for_signatures(slot: &Path) -> Result<bool, DeliveryFailure> {
    crate::git::read(slot, &["config", "--type=bool", "--get", "commit.gpgSign"])
        .and_then(|output| output.or_exit(&[1]))
        .map(|value| value.trim() == "true")
        .map_err(DeliveryFailure::Git)
}

/// Writes `commit` with the person's signature. It is written without one
/// first and read back, so whatever Git would change or refuse is known
/// before the key is asked for, and what fails after that is the key.
fn sign(slot: &Path, id: &str, commit: Commit, wait: Duration) -> Result<String, DeliveryFailure> {
    let unsignable = |reason: &str| DeliveryFailure::Unsignable {
        commit: id.to_owned(),
        reason: reason.to_owned(),
    };
    if let Some(header) = &commit.extra {
        return Err(unsignable(header));
    }
    let (name, email, date) = authorship(&commit.author).ok_or_else(|| unsignable("its author"))?;
    let environment = [
        ("GIT_AUTHOR_NAME", name),
        ("GIT_AUTHOR_EMAIL", email),
        ("GIT_AUTHOR_DATE", &format!("@{date}")),
    ];
    // Given always: the one the person configured would become this commit's.
    let encoding = format!(
        "i18n.commitEncoding={}",
        commit.encoding.as_deref().unwrap_or("UTF-8")
    );
    let write = |signature: &str| {
        let mut args = vec!["-c", &encoding, "commit-tree", signature];
        for parent in &commit.parents {
            args.extend(["-p", parent]);
        }
        args.push(&commit.tree);
        raw(slot, &args, &environment, &commit.message, wait)
            .map(|written| String::from_utf8_lossy(&written).trim().to_owned())
    };
    let plain = write("--no-gpg-sign")
        .map_err(|reason| unsignable(reason.lines().next().unwrap_or("Git refuses it")))?;
    let unsigned = Commit {
        signed: false,
        ..commit.clone()
    };
    if commits(slot, plain.as_bytes())? != [unsigned] {
        return Err(unsignable("Git alters it"));
    }
    write("--gpg-sign").map_err(|reason| {
        tracing::warn!(commit = id, %reason, "a commit could not be signed");
        DeliveryFailure::Unsigned
    })
}

/// The name, the email and the date Git wrote as `Name <email> seconds zone`.
fn authorship(author: &[u8]) -> Option<(&str, &str, &str)> {
    let (who, date) = std::str::from_utf8(author).ok()?.rsplit_once("> ")?;
    let (name, email) = who.split_once(" <")?;
    Some((name, email, date))
}

/// The commits `ids` names, one on each line, in its order.
fn commits(slot: &Path, ids: &[u8]) -> Result<Vec<Commit>, DeliveryFailure> {
    let listing = stored(slot, &["cat-file", "--batch"], ids)?;
    let mut rest = listing.as_slice();
    let mut commits = Vec::new();
    while let Some((entry, body)) = split_at_byte(rest, b'\n') {
        let size = String::from_utf8_lossy(entry)
            .rsplit_once(' ')
            .and_then(|(_, size)| size.parse().ok())
            .filter(|size| *size < body.len())
            .ok_or_else(|| DeliveryFailure::Git("a commit could not be read".to_owned()))?;
        commits.push(Commit::parsed(&body[..size]));
        rest = &body[size + 1..];
    }
    Ok(commits)
}

impl Commit {
    fn parsed(stored: &[u8]) -> Self {
        let mut commit = Self::default();
        let mut rest = stored;
        while let Some((line, after)) = split_at_byte(rest, b'\n') {
            rest = after;
            if line.is_empty() {
                break;
            }
            let (header, value) = split_at_byte(line, b' ').unwrap_or((line, b""));
            let text = || String::from_utf8_lossy(value).into_owned();
            match header {
                b"tree" => commit.tree = text(),
                b"parent" => commit.parents.push(text()),
                b"author" => commit.author = value.to_vec(),
                b"encoding" => commit.encoding = Some(text()),
                b"gpgsig" | b"gpgsig-sha256" => commit.signed = true,
                // The committer, and the lines a header goes on for.
                b"committer" | b"" => {}
                other => {
                    commit
                        .extra
                        .get_or_insert_with(|| String::from_utf8_lossy(other).into_owned());
                }
            }
        }
        commit.message = rest.to_vec();
        commit
    }
}

fn split_at_byte(bytes: &[u8], byte: u8) -> Option<(&[u8], &[u8])> {
    let at = bytes.iter().position(|found| *found == byte)?;
    Some((&bytes[..at], &bytes[at + 1..]))
}

fn stored(slot: &Path, args: &[&str], input: &[u8]) -> Result<Vec<u8>, DeliveryFailure> {
    raw(slot, args, &[], input, SIGNATURE_WAIT).map_err(DeliveryFailure::Git)
}

/// Git over the commits as they are stored and as a push sends them,
/// whatever this repository shows in their place.
fn raw(
    slot: &Path,
    args: &[&str],
    environment: &[(&str, &str)],
    input: &[u8],
    limit: Duration,
) -> Result<Vec<u8>, String> {
    let mut environment = environment.to_vec();
    environment.extend([
        ("GIT_NO_REPLACE_OBJECTS", "1"),
        ("GIT_GRAFT_FILE", uze_platform::fs::NULL_DEVICE),
    ]);
    let output = crate::git::write_raw(slot, args, &environment, input, limit)?;
    if output.code == Some(0) {
        Ok(output.stdout)
    } else {
        Err(output.stderr.trim().to_owned())
    }
}
