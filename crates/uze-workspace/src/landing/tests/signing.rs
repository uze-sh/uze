//! Commits delivered where the person signs, with a stand-in for the
//! signing program: no key, and nothing of the person's, is ever read.

use super::*;
use std::time::Instant;

/// What the signing program runs when it is asked: shell, in the checkout.
const SIGNS: &str = "sign";
const REFUSES: &str = "exit 1";

/// A repository whose person signs with a program this test answers for.
struct Signing {
    repository: Repository,
    answers: PathBuf,
}

impl Signing {
    /// The person's own configuration asks for signatures.
    fn by_the_person(label: &str) -> Self {
        let signing = Self::with_a_program(label);
        signing.configure("[commit]\n\tgpgsign = true\n");
        signing
    }

    /// Nobody asks for a signature, and a program is there to make one.
    fn with_a_program(label: &str) -> Self {
        let repository = repository(label);
        let answers = repository.root().parent().unwrap().join("signer");
        fs::create_dir_all(&answers).unwrap();
        let program = answers.join("program");
        fs::write(
            &program,
            format!(
                r#"#!/bin/sh
here='{}'
echo asked >> "$here/asked"
sign() {{
    cat > /dev/null
    printf -- '-----BEGIN PGP SIGNATURE-----\n-----END PGP SIGNATURE-----\n'
    echo '[GNUPG:] SIG_CREATED ' >&2
}}
. "$here/answer"
"#,
                spelled(&answers)
            ),
        )
        .unwrap();
        // Git for Windows starts a script by its first line; Unix asks for the
        // executable bit.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let signing = Self {
            repository,
            answers,
        };
        signing.configure(&format!("[gpg]\n\tprogram = \"{}\"\n", spelled(&program)));
        signing.answer(SIGNS);
        signing
    }

    /// Adds to the person's configuration, which the fixture keeps.
    fn configure(&self, lines: &str) {
        let person = std::env::var_os("GIT_CONFIG_GLOBAL").unwrap();
        let kept = fs::read_to_string(&person).unwrap();
        fs::write(&person, format!("{kept}{lines}")).unwrap();
    }

    fn answer(&self, script: &str) {
        fs::write(self.answers.join("answer"), format!("{script}\n")).unwrap();
        let _ = fs::remove_file(self.answers.join("asked"));
    }

    /// How many signatures were asked for since the last [`Self::answer`].
    fn asked(&self) -> usize {
        fs::read_to_string(self.answers.join("asked")).map_or(0, |asked| asked.lines().count())
    }

    fn primary(&self) -> &Path {
        self.repository.root()
    }

    fn agent(&self) -> Agent {
        launch(&self.repository, &mut AgentStore::default(), "signing")
    }

    fn slot(&self, agent: &Agent) -> PathBuf {
        slot_path(self.primary(), work(agent)).unwrap()
    }

    fn tip(&self, agent: &Agent) -> String {
        tip_of(self.primary(), &work(agent).branch)
    }

    /// The agent commits without the key, as one whose sandbox hides it does.
    fn commits_unsigned(&self, agent: &Agent, file: &str) -> String {
        self.commits(&self.slot(agent), file, "--no-gpg-sign")
    }

    fn commits(&self, checkout: &Path, file: &str, signature: &str) -> String {
        fs::write(checkout.join(file), file).unwrap();
        self.repository.git_in(checkout, &["add", "--", file]);
        self.repository
            .git_in(checkout, &["commit", "--quiet", signature, "-m", file]);
        tip_of(checkout, "HEAD")
    }

    /// Each commit of `range`, oldest first: its subject, and whether Git
    /// stores a signature with it.
    fn commits_of(&self, range: &str) -> Vec<(String, bool)> {
        let ids = self.repository.git(&["rev-list", "--reverse", range]);
        ids.lines()
            .map(|id| {
                let stored = self.repository.git(&["cat-file", "commit", id]);
                let (header, message) = stored.split_once("\n\n").unwrap();
                (message.trim().to_owned(), header.contains("\ngpgsig "))
            })
            .collect()
    }

    fn branches_of(&self, remote: &Path) -> String {
        let branches = ["for-each-ref", "--format=%(refname:short)"];
        self.repository.git_in(remote, &branches)
    }

    /// The branch on `tip`, its checkout clean and on it, no rebase paused,
    /// and the work still there to deliver.
    fn assert_untouched(&self, agent: &Agent, tip: &str) {
        let slot = self.slot(agent);
        assert_eq!(self.tip(agent), tip);
        assert_eq!(self.repository.branch_of(&slot), work(agent).branch);
        assert_eq!(agent.state, WorkState::Ready);
        assert!(matches!(
            readiness(self.primary(), work(agent)),
            Readiness::Ready { .. }
        ));
    }
}

fn spelled(path: &Path) -> String {
    path.to_str().unwrap().replace('\\', "/")
}

fn signed_commits(subjects: &[&str]) -> Vec<(String, bool)> {
    subjects
        .iter()
        .map(|subject| ((*subject).to_owned(), true))
        .collect()
}

fn push() -> Policy<'static> {
    Policy {
        completion: CompletionBehavior::Push,
        ..merge(&[])
    }
}

#[test]
fn unsigned_commits_already_on_the_target_are_signed_before_they_land() {
    for by_the_repository in [false, true] {
        let signing = Signing::with_a_program("signing-on-target");
        let primary = signing.primary();
        let mut agent = signing.agent();
        let slot = signing.slot(&agent);
        signing.commits_unsigned(&agent, "a.rs");
        signing.repository.git_in(
            &slot,
            &[
                "commit",
                "--quiet",
                "--amend",
                "--no-edit",
                "--author=Ada L. <ada@uze.invalid>",
                "--date=@1700000000 -0330",
            ],
        );
        signing.commits_unsigned(&agent, "b.rs");
        let before = tip_of(primary, TARGET);
        let made = |tip: &str| {
            let format = "--format=%T %an %ae %ad";
            let range = format!("{before}..{tip}");
            signing
                .repository
                .git(&["log", "--date=raw", format, &range])
        };
        let carried = made(&signing.tip(&agent));
        if by_the_repository {
            signing.repository.git(&["config", "commit.gpgsign", "yes"]);
        } else {
            signing.configure("[commit]\n\tgpgsign = true\n");
        }

        deliver(primary, &mut agent, &merge(&[])).unwrap();

        assert_eq!(
            signing.commits_of(&format!("{before}..{TARGET}")),
            signed_commits(&["a.rs", "b.rs"])
        );
        assert_eq!(made(TARGET), carried, "what they hold and who wrote it");
        assert!(carried.contains("Ada L. ada@uze.invalid 1700000000 -0330"));
        assert_eq!(tip_of(primary, TARGET), signing.tip(&agent));
        assert!(!is_dirty(&slot));
        assert_eq!(signing.asked(), 2);
    }
}

/// What a person settled while merging is in the merge alone, and a rebase
/// would drop it.
#[test]
fn a_merge_keeps_what_only_it_holds() {
    let signing = Signing::by_the_person("signing-merge");
    let primary = signing.primary();
    let mut agent = signing.agent();
    let slot = signing.slot(&agent);
    signing.commits_unsigned(&agent, "a.rs");
    signing.commits(primary, "theirs.rs", "--no-gpg-sign");
    signing
        .repository
        .git_in(&slot, &["merge", "--quiet", "--no-commit", TARGET]);
    let merged = signing.commits_unsigned(&agent, "settled.rs");
    let before = tip_of(primary, TARGET);

    deliver(primary, &mut agent, &merge(&[])).unwrap();

    assert_eq!(
        signing.commits_of(&format!("{before}..{TARGET}")),
        signed_commits(&["a.rs", "settled.rs"])
    );
    let tree = |commit: &str| tip_of(primary, &format!("{commit}^{{tree}}"));
    assert_eq!(tree(TARGET), tree(&merged));
    assert_eq!(tip_of(primary, &format!("{TARGET}^2")), before);
}

#[test]
fn what_was_signed_below_the_first_unsigned_commit_is_left_as_it_is() {
    let signing = Signing::by_the_person("signing-prefix");
    let primary = signing.primary();
    let mut agent = signing.agent();
    let slot = signing.slot(&agent);
    let somebody_elses = signing.commits(&slot, "a.rs", "--gpg-sign");
    signing.commits_unsigned(&agent, "b.rs");
    signing.commits(&slot, "c.rs", "--gpg-sign");
    let before = tip_of(primary, TARGET);
    signing.answer(SIGNS);

    deliver(primary, &mut agent, &merge(&[])).unwrap();

    assert_eq!(
        signing.commits_of(&format!("{before}..{TARGET}")),
        signed_commits(&["a.rs", "b.rs", "c.rs"])
    );
    assert_eq!(tip_of(primary, &format!("{TARGET}~2")), somebody_elses);
    assert_eq!(signing.asked(), 2);
}

#[test]
fn nothing_is_signed_that_needs_no_signature() {
    for (label, signature, asks) in [
        ("signing-all-signed", "--gpg-sign", true),
        ("signing-off", "--no-gpg-sign", false),
    ] {
        let signing = Signing::with_a_program(label);
        let mut agent = signing.agent();
        signing.commits(&signing.slot(&agent), "a.rs", signature);
        let made = signing.commits(&signing.slot(&agent), "b.rs", signature);
        signing.configure(&format!("[commit]\n\tgpgsign = {asks}\n"));
        signing.answer(REFUSES);

        deliver(signing.primary(), &mut agent, &merge(&[])).unwrap();

        assert_eq!(tip_of(signing.primary(), TARGET), made, "{label}");
        assert_eq!(signing.asked(), 0, "{label}");
    }
}

/// Read as "no", a setting Git refuses would deliver unsigned what somebody
/// asked to be signed.
#[test]
fn a_signing_setting_git_cannot_read_delivers_nothing() {
    let signing = Signing::with_a_program("signing-unreadable");
    let origin = signing.repository.with_origin(TARGET);
    let mut agent = signing.agent();
    let made = signing.commits_unsigned(&agent, "a.rs");
    signing.configure("[commit]\n\tgpgsign = perhaps\n");

    let failure = deliver(signing.primary(), &mut agent, &push()).unwrap_err();

    assert!(matches!(failure, DeliveryFailure::Git(_)), "{failure:?}");
    assert_eq!(signing.branches_of(&origin), TARGET);
    signing.assert_untouched(&agent, &made);
}

/// A branch its agent pushed unsigned is on the remote already, and is
/// replaced there under the lease a rebased branch has.
#[test]
fn a_branch_pushed_unsigned_is_signed_on_the_remote() {
    let signing = Signing::by_the_person("signing-pushed");
    let primary = signing.primary();
    let origin = signing.repository.with_origin(TARGET);
    let mut agent = signing.agent();
    signing.commits_unsigned(&agent, "a.rs");
    let branch = work(&agent).branch.clone();
    signing
        .repository
        .git_in(&signing.slot(&agent), &["push", "-q", "origin", &branch]);
    agent.isolation.as_mut().unwrap().published_as = Some(branch.clone());

    deliver(primary, &mut agent, &push()).unwrap();

    let pushed = signing.repository.git_in(&origin, &["rev-parse", &branch]);
    assert_eq!(
        signing.commits_of(&format!("{TARGET}..{pushed}")),
        signed_commits(&["a.rs"])
    );
    assert_eq!(work(&agent).published_tip, Some(pushed.clone()));

    deliver(primary, &mut agent, &push()).unwrap();
    assert_eq!(work(&agent).published_tip, Some(pushed));
    assert_eq!(
        signing.asked(),
        1,
        "what was signed is delivered again as it is"
    );
}

/// The remote still holds what the agent pushed, and the signed commits do
/// not descend from it: left on the branch, no later delivery would land.
#[test]
fn a_push_that_fails_after_signing_leaves_the_branch_as_it_was() {
    let signing = Signing::by_the_person("signing-push-fails");
    let primary = signing.primary();
    let origin = signing.repository.with_origin(TARGET);
    let mut agent = signing.agent();
    let made = signing.commits_unsigned(&agent, "a.rs");
    let branch = work(&agent).branch.clone();
    signing
        .repository
        .git_in(&signing.slot(&agent), &["push", "-q", "origin", &branch]);
    let refuses = ["config", "receive.denyNonFastForwards"];
    signing
        .repository
        .git_in(&origin, &[&refuses[..], &["true"]].concat());

    let failure = deliver(primary, &mut agent, &push()).unwrap_err();

    assert!(matches!(failure, DeliveryFailure::Git(_)), "{failure:?}");
    assert_eq!(signing.asked(), 1);
    assert_eq!(signing.tip(&agent), made);
    assert!(!is_dirty(&signing.slot(&agent)));

    signing
        .repository
        .git_in(&origin, &[&refuses[..], &["false"]].concat());
    deliver(primary, &mut agent, &push()).unwrap();
    assert_eq!(
        signing.repository.git_in(&origin, &["rev-parse", &branch]),
        signing.tip(&agent)
    );
}

/// Following runs whenever a pane goes quiet, and joining inside an agent's
/// own turn: neither asks for the key.
#[test]
fn only_a_delivery_asks_for_the_key() {
    use crate::checkout::subagent::{JoinOutcome, join};

    let signing = Signing::by_the_person("signing-follow");
    let primary = signing.primary();
    let mut store = AgentStore::default();
    let mut agent = launch(&signing.repository, &mut store, "agent");
    let child = launch(&signing.repository, &mut store, "child");
    let split_at = tip_of(primary, TARGET);
    signing.commits_unsigned(&agent, "a.rs");
    signing.commits_unsigned(&child, "b.rs");
    signing.commits(primary, "theirs.rs", "--no-gpg-sign");
    signing.answer(REFUSES);

    let isolation = agent.isolation.as_mut().unwrap();
    assert_eq!(refresh(primary, &mut agent.state, isolation), Ok(true));
    let joined = join(
        primary,
        &signing.slot(&agent),
        &signing.slot(&child),
        &work(&child).branch,
        &split_at,
    );

    assert!(matches!(joined, Ok(JoinOutcome::Joined { commits: 1, .. })));
    assert_eq!(signing.asked(), 0);
}

#[test]
fn a_key_that_fails_delivers_nothing_and_leaves_the_branch_as_it_was() {
    for answer in [REFUSES, r#"[ $(wc -l < "$here/asked") = 1 ] && sign"#] {
        let signing = Signing::by_the_person("signing-refused");
        let primary = signing.primary();
        let origin = signing.repository.with_origin(TARGET);
        let mut agent = signing.agent();
        signing.commits_unsigned(&agent, "a.rs");
        let made = signing.commits_unsigned(&agent, "b.rs");
        signing.answer(answer);

        let failure = deliver(primary, &mut agent, &push()).unwrap_err();

        assert_eq!(failure, DeliveryFailure::Unsigned, "{answer}");
        signing.assert_untouched(&agent, &made);
        assert_eq!(signing.branches_of(&origin), TARGET);

        signing.answer(SIGNS);
        deliver(primary, &mut agent, &merge(&[])).unwrap();
        assert_eq!(
            signing.commits_of(&format!("origin/{TARGET}..{TARGET}")),
            signed_commits(&["a.rs", "b.rs"])
        );
    }
}

/// The write lock is given back with the answer: a key nobody unlocks costs
/// every other write in the repository the bound, and no more.
#[test]
fn a_key_that_never_answers_is_waited_for_only_so_long() {
    let signing = Signing::by_the_person("signing-never-answers");
    let mut agent = signing.agent();
    let made = signing.commits_unsigned(&agent, "a.rs");
    agent.state = WorkState::Ready;
    signing.answer("sleep 60");
    let started = Instant::now();

    let stopped = signed(
        &signing.slot(&agent),
        &work(&agent).branch,
        &made,
        TARGET,
        Duration::from_secs(3),
    );

    assert_eq!(stopped, Err(DeliveryFailure::Unsigned));
    assert!(started.elapsed() < Duration::from_secs(30));
    assert_eq!(signing.asked(), 1, "the key was being waited for");
    signing.assert_untouched(&agent, &made);
    let elsewhere = signing.primary().to_path_buf();
    std::thread::spawn(move || uze_git::locked(&elsewhere, Duration::ZERO, || ()))
        .join()
        .unwrap()
        .expect("the write lock is free");
}

#[test]
fn a_branch_moved_while_the_key_was_waited_for_is_not_delivered() {
    for (answer, left) in [
        (
            "sign; git commit --quiet --no-gpg-sign --allow-empty -m meanwhile >&2",
            "meanwhile",
        ),
        (
            "sign; git rebase --quiet --exec false HEAD~1 > /dev/null 2>&1; true",
            "a.rs",
        ),
    ] {
        let signing = Signing::by_the_person("signing-moved");
        let primary = signing.primary();
        let mut agent = signing.agent();
        signing.commits_unsigned(&agent, "a.rs");
        let before = tip_of(primary, TARGET);
        signing.answer(answer);

        let failure = deliver(primary, &mut agent, &merge(&[])).unwrap_err();

        assert_eq!(failure, DeliveryFailure::Moved, "{left}");
        assert_eq!(agent.state, WorkState::Ready);
        assert_eq!(tip_of(primary, TARGET), before);
        let subject = ["log", "-1", "--format=%s", &work(&agent).branch];
        assert_eq!(signing.repository.git(&subject), left);
        assert_eq!(
            signing.commits_of(&format!("{before}..{}", work(&agent).branch))[0],
            ("a.rs".to_owned(), false)
        );
    }
}

/// What the gate never ran on is not delivered, whoever signs.
#[test]
fn a_commit_made_while_the_gate_runs_is_not_delivered() {
    for (signs, policy) in [
        (true, push()),
        (false, push()),
        (true, merge(&[])),
        (false, merge(&[])),
    ] {
        let signing = Signing::with_a_program("signing-during-the-gate");
        let origin = signing.repository.with_origin(TARGET);
        signing.configure(&format!("[commit]\n\tgpgsign = {signs}\n"));
        let mut agent = signing.agent();
        signing.commits_unsigned(&agent, "a.rs");
        let before = tip_of(signing.primary(), TARGET);
        let commits = "git commit --quiet --no-gpg-sign --allow-empty -m meanwhile";
        let gate = [uze_core::shell::ShellCommand::spelled(commits, commits)];
        let policy = Policy {
            gate: Some(Approved::assumed(&gate)),
            ..policy
        };

        let failure = deliver(signing.primary(), &mut agent, &policy).unwrap_err();

        assert_eq!(failure, DeliveryFailure::Moved);
        assert_eq!(agent.state, WorkState::Ready);
        assert_eq!(signing.asked(), 0);
        assert_eq!(signing.branches_of(&origin), TARGET);
        assert_eq!(tip_of(signing.primary(), TARGET), before);
        let subject = ["log", "-1", "--format=%s", &work(&agent).branch];
        assert_eq!(signing.repository.git(&subject), "meanwhile");
    }
}

#[test]
fn what_an_agent_leaves_in_its_checkout_meanwhile_is_kept() {
    for (ends, delivers) in [("sign", true), ("exit 1", false)] {
        let signing = Signing::by_the_person("signing-worked-on");
        let mut agent = signing.agent();
        let slot = signing.slot(&agent);
        signing.commits_unsigned(&agent, "a.rs");
        signing.answer(&format!(
            "echo staged > staged.rs; git add staged.rs; echo edited > a.rs; echo new > new.rs; {ends}"
        ));

        let delivered = deliver(signing.primary(), &mut agent, &merge(&[]));

        assert_eq!(delivered.is_ok(), delivers, "{delivered:?}");
        let status = ["status", "--porcelain", "--untracked-files=all"];
        assert_eq!(
            crate::git::read(&slot, &status).unwrap().stdout,
            " M a.rs\nA  staged.rs\n?? new.rs\n"
        );
        for (file, holds) in [("staged.rs", "staged\n"), ("a.rs", "edited\n")] {
            assert_eq!(fs::read_to_string(slot.join(file)).unwrap(), holds);
        }
    }
}

/// A commit's message is bytes in the encoding its header names, and none of
/// them is Git's, or ours, to tidy.
#[test]
fn a_message_is_signed_byte_for_byte() {
    for (message, encoding) in [
        (b"no newline at the end".as_slice(), "UTF-8"),
        (b"\n  # indented\n\n\n", "UTF-8"),
        (b"caf\xe9\n", "ISO-8859-1"),
    ] {
        let signing = Signing::by_the_person("signing-bytes");
        let primary = signing.primary();
        let mut agent = signing.agent();
        let slot = signing.slot(&agent);
        let setting = format!("i18n.commitEncoding={encoding}");
        let args = ["-c", &setting, "commit-tree", "-p", TARGET, "main^{tree}"];
        let made = crate::git::write_raw(primary, &args, &[], message, SIGNATURE_WAIT).unwrap();
        let made = String::from_utf8(made.stdout).unwrap();
        signing
            .repository
            .git_in(&slot, &["reset", "--hard", "--quiet", made.trim()]);
        signing.configure("[i18n]\n\tcommitEncoding = ISO-8859-15\n");

        deliver(primary, &mut agent, &merge(&[])).unwrap();

        let args = ["cat-file", "commit", TARGET];
        let stored = crate::git::write_raw(primary, &args, &[], b"", SIGNATURE_WAIT).unwrap();
        let holds = |bytes: &[u8]| stored.stdout.windows(bytes.len()).any(|at| at == bytes);
        assert!(stored.stdout.ends_with(&[b"\n\n", message].concat()));
        assert!(holds(b"\ngpgsig "));
        assert_eq!(holds(b"\nencoding ISO-8859-1\n"), encoding != "UTF-8");
        assert!(!holds(b"ISO-8859-15"));
    }
}

/// A merged tag's own signature is kept in the commit that merged it, and
/// writing that commit again would drop it.
#[test]
fn a_commit_that_would_lose_a_header_is_not_signed() {
    let signing = Signing::by_the_person("signing-merged-tag");
    let primary = signing.primary();
    let mut agent = signing.agent();
    let slot = signing.slot(&agent);
    let side = signing.commits(primary, "side.rs", "--gpg-sign");
    signing
        .repository
        .git(&["tag", "--sign", "--message", "signed", "v1", &side]);
    signing
        .repository
        .git(&["reset", "--hard", "--quiet", "HEAD~1"]);
    signing.repository.git_in(
        &slot,
        &["merge", "-q", "--no-ff", "--no-edit", "--no-gpg-sign", "v1"],
    );
    let made = signing.tip(&agent);
    signing.answer(SIGNS);

    let failure = deliver(primary, &mut agent, &merge(&[])).unwrap_err();

    assert_eq!(
        failure,
        DeliveryFailure::Unsignable {
            commit: made.clone()
        }
    );
    assert_eq!(signing.asked(), 0);
    signing.assert_untouched(&agent, &made);
}

/// Bytes that are not what the commit says they are, which Git corrects as
/// it writes them.
#[test]
fn a_commit_git_would_alter_is_not_signed() {
    let signing = Signing::by_the_person("signing-altered");
    let primary = signing.primary();
    let mut agent = signing.agent();
    let tree = tip_of(primary, "main^{tree}");
    let parent = tip_of(primary, TARGET);
    let who = "t <t@uze.invalid> 1700000000 +0000";
    let header = format!("tree {tree}\nparent {parent}\nauthor {who}\ncommitter {who}\n\n");
    let stored = [header.as_bytes(), b"caf\xe9\n"].concat();
    let args = ["hash-object", "-t", "commit", "-w", "--stdin"];
    let made = crate::git::write_raw(primary, &args, &[], &stored, SIGNATURE_WAIT).unwrap();
    let made = String::from_utf8(made.stdout).unwrap().trim().to_owned();
    signing.repository.git_in(
        &signing.slot(&agent),
        &["reset", "--hard", "--quiet", &made],
    );

    let failure = deliver(primary, &mut agent, &merge(&[])).unwrap_err();

    assert_eq!(
        failure,
        DeliveryFailure::Unsignable {
            commit: made.clone()
        }
    );
    signing.assert_untouched(&agent, &made);
}

/// A replacement is shown in this repository alone: a push sends the commit
/// it stands for.
#[test]
fn a_commit_shown_as_another_is_signed_as_it_is_stored() {
    let signing = Signing::by_the_person("signing-replaced");
    let agent = signing.agent();
    let slot = signing.slot(&agent);
    let shown = signing.commits(&slot, "shown.rs", "--gpg-sign");
    signing
        .repository
        .git_in(&slot, &["reset", "--hard", "--quiet", TARGET]);
    let made = signing.commits_unsigned(&agent, "a.rs");
    signing.repository.git(&["replace", &made, &shown]);
    signing.answer(SIGNS);

    signed(&slot, &work(&agent).branch, &made, TARGET, SIGNATURE_WAIT).unwrap();

    signing.repository.git(&["replace", "--delete", &made]);
    assert_eq!(
        signing.commits_of(&format!("{TARGET}..{}", work(&agent).branch)),
        signed_commits(&["a.rs"])
    );
}

/// A notice holds one line of 48 columns.
#[test]
fn each_refusal_says_what_to_do_next_in_one_line() {
    for (failure, next) in [
        (DeliveryFailure::Unsigned, "unlock your key"),
        (DeliveryFailure::Moved, "deliver again"),
        (
            DeliveryFailure::Unsignable {
                commit: "1a2b3c4d5e6f".to_owned(),
            },
            "sign it yourself",
        ),
    ] {
        let said = failure.to_string();
        assert!(said.contains(next) && said.len() <= 48, "{said}");
    }
}
