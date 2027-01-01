//! The one place a declared extension's source is answered
//! (`extension-platform` D3, D4).
//!
//! An extension's engine asks a question (its identity, a source id, the
//! input and the directory its agent stands in) and never says what runs.
//! The runner reads the extension's directory once, finds the source in
//! that compile, and only then knows whether a fixture or a script answers
//! it: a fixture from the bytes it read, a script only while the operator
//! consented to those bytes and enabled the extension in the place that
//! directory belongs to: its project, or the directory itself where it
//! belongs to none (`extension-anywhere` D1). A script reads the checkout
//! the directory lies in and nothing else; where there is none it still
//! runs, and only what needs a checkout fails.
//!
//! What a source's script answered is remembered for the session, in
//! memory, by (identity, source, directory and its checkout, input digest)
//! and the digest of the files it ran from: two surfaces asking the same
//! question share one run, and a save of the extension is a new question.
//! A refresh runs the script and replaces what was remembered; an action's
//! script runs on every gesture, under the same consent, and is never
//! remembered.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use uze_contract::{
    Answer, Asking, Does, Envelope, Identity, Output, Program, Question, ResidentCall, SourceKind,
    StoreScope,
};
use uze_core::capability::extension::Loaded;
use uze_script::{Grants, Resident, ResidentScript, ScriptCache, ScriptError};
use uze_workspace::extensions::store::{self, StoreOf};

use super::place::{JudgedIn, resolved};
use super::runs::{self, ExtensionCost, ExtensionRun, RunBook};
use super::warrant::{read, warrant};
use super::{CheckoutReach, ExtensionCheckout, ExtensionState, NotACheckout};
use crate::application::services::Extensions;

/// How many answers a session remembers of one extension: one per input
/// it was asked with (a selection, a page), each kept until the checkout,
/// the files or the input changes back. Past this the oldest goes.
const REMEMBERED_PER_EXTENSION: usize = 64;

/// What a session's answer is remembered by.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct Asked {
    identity: Identity,
    /// What was asked: a source's answer is remembered and an action's
    /// never is, and a refresh runs whatever is remembered.
    asking: Asking,
    declaration: String,
    /// The directory the agent stands in, canonical. A script is told it,
    /// and it says the place; the place alone would not do, since two
    /// worktrees of one project are one place and answer apart.
    directory: PathBuf,
    /// The root of the checkout `directory` lies in, when it lies in one:
    /// a repository made, moved or refused there is a new question.
    checkout: Option<PathBuf>,
    /// The place it was judged in, whose store it was handed; none for a
    /// rehearsal, which keeps nothing.
    place: Option<PathBuf>,
    /// `sha256:` of the input as JSON.
    input: String,
    /// The digest of the extension's files the script ran from.
    files: String,
}

/// Answers declared extensions' questions for one session. Its default
/// confines, as [`ExtensionRunner::new`] does: a runner built without
/// saying so never runs a program unconfined.
#[derive(Debug)]
pub struct ExtensionRunner {
    /// Each remembered answer, with what its data weighs as JSON and when
    /// it was remembered, oldest first out past [`REMEMBERED_PER_EXTENSION`].
    answered: Mutex<HashMap<Asked, (Envelope, usize, u64)>>,
    /// Counts what was remembered, ordering it.
    remembered: AtomicU64,
    scripts: Mutex<ScriptCache>,
    /// The digest each extension's script file was last compiled from, so
    /// an edited file lets go of the script it replaced.
    compiled_from: Mutex<HashMap<(Identity, String), String>>,
    runs: AtomicU64,
    /// What it answered for each extension, for the inspector.
    book: Mutex<RunBook>,
    /// The installed extensions as last listed, and when.
    listing: Mutex<Option<(std::time::Instant, Vec<super::InstalledExtension>)>>,
    /// The resident sources running now, by extension and source: each
    /// opened by its `Start` and closed by its `Stop`, its first failure or
    /// the operator's consent changing.
    residents: Mutex<HashMap<(Identity, String), Arc<Running>>>,
    /// The program that confines an extension's programs: this binary,
    /// where this machine confines. `None` runs them unconfined, which
    /// only an extension accepted to run as the operator may.
    helper: Option<PathBuf>,
    /// The `curl` that makes the requests a script asks for.
    curl: PathBuf,
    /// The MCP servers extensions call, live between their calls.
    mcp: Arc<super::mcp::McpSessions>,
}

/// A resident session, and what applies its answers' store patches.
struct Running {
    session: Resident,
    stands: Stands,
    file: String,
    /// Why it was handed no checkout, when it was not.
    refused: Option<NotACheckout>,
    keep: KeepsStore,
}

/// Applies an answer's store patch.
type KeepsStore = Box<dyn Fn(Envelope) -> Envelope + Send + Sync>;

/// Where a resident session was started, which it is held to for as long as
/// it runs.
struct Stands {
    /// The directory it was asked for, its links followed.
    directory: PathBuf,
    judged_in: JudgedIn,
}

/// What a resident session starts with, beside its question.
struct Opening<'a> {
    stands: Stands,
    file: &'a str,
    grants: &'a Grants,
    reach: Arc<CheckoutReach>,
    keep: KeepsStore,
}

impl std::fmt::Debug for Running {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Running").field("file", &self.file).finish()
    }
}

/// What answers a question, found in the compile that was consented to.
enum Answerer<'a> {
    /// A component's script, and the function of it that answers.
    Script(&'a str, &'a str),
    Resident(&'a str),
    Program {
        program: &'a Program,
        output: &'a Output,
        with_store: bool,
    },
}

impl Default for ExtensionRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl ExtensionRunner {
    /// A runner for this session, confining programs through this very
    /// binary's `__confine` where the machine can.
    pub fn new() -> Self {
        let helper = super::confinement()
            .is_available()
            .then(std::env::current_exe)
            .and_then(Result::ok);
        Self::confining_through(helper)
    }

    /// A runner whose programs are confined by `helper`, or run
    /// unconfined when it is `None`.
    pub fn confining_through(helper: Option<PathBuf>) -> Self {
        Self {
            answered: Mutex::default(),
            scripts: Mutex::default(),
            compiled_from: Mutex::default(),
            runs: AtomicU64::default(),
            remembered: AtomicU64::default(),
            book: Mutex::default(),
            listing: Mutex::default(),
            residents: Mutex::default(),
            helper,
            curl: super::fetch::system_curl(),
            mcp: Arc::default(),
        }
    }

    /// How many times a script ran this session: a remembered answer is
    /// not a run.
    pub fn runs(&self) -> u64 {
        self.runs.load(Ordering::Relaxed)
    }

    /// Lets go of what `identity`'s sources answered this session: what
    /// the operator allowed it changed, so nothing it answered before
    /// stands for what it would answer now.
    pub fn forget(&self, identity: &Identity) {
        *lock(&self.listing) = None;
        lock(&self.answered).retain(|asked, _| asked.identity != *identity);
        lock(&self.residents).retain(|(running, _), _| running != identity);
    }

    /// Ends the MCP servers the extensions among `installed` may no longer
    /// call where they were started for, and those started from other bytes
    /// than their plugin holds now. Waits on processes to end, so never
    /// while drawing.
    #[tracing::instrument(name = "extensions.review_servers", skip_all)]
    pub fn review_servers(
        &self,
        extensions: &Extensions<'_>,
        installed: &[super::InstalledExtension],
    ) {
        if !self.mcp.any_running() {
            return;
        }
        self.mcp.review(|identity, server, judged_in| {
            let found = installed.iter().find(|one| one.identity == *identity);
            let load = || read(extensions, identity, found);
            warrant(extensions, load, identity, server, None, judged_in)
        });
    }

    /// Ends every MCP server, whatever it is doing, and starts none after:
    /// the workspace is closing.
    pub fn close(&self) {
        self.mcp.close();
    }

    /// The bytes of the picture `name` an `Image` or a sprite of
    /// `identity` names: a file of the extension as installed, or
    /// `scratch:<file>`, one its programs left in their scratch and the
    /// run kept. Read no further than [`uze_contract::IMAGE_FILE_MAX`] and
    /// a byte, so the engine refuses a larger one without it being held.
    pub fn media(
        &self,
        extensions: &Extensions<'_>,
        identity: &Identity,
        name: &str,
    ) -> Result<Vec<u8>, String> {
        let Some(installed) = extensions
            .installed()
            .into_iter()
            .find(|installed| installed.identity == *identity)
        else {
            return Err(format!("no installed plugin carries {identity}"));
        };
        if let Some(file) = name.strip_prefix(uze_contract::SCRATCH_PREFIX) {
            if !super::program::is_picture_name(file) {
                return Err(format!("`{name}` names no picture of its scratch"));
            }
            let kept = extensions
                .0
                .home
                .extension_pictures_dir(&super::consent::plugin_key(identity), &identity.id);
            return read_bounded(&kept.join(file))
                .map_err(|_| format!("its program has not written `{file}`"));
        }
        let files = Loaded::read(&installed.dir)
            .map_err(|refusal| format!("its files cannot be read: {refusal}"))?;
        let bytes = files
            .bytes(name)
            .ok_or_else(|| format!("`{name}` is not in the extension"))?;
        Ok(bytes[..bytes.len().min(uze_contract::IMAGE_FILE_MAX + 1)].to_vec())
    }

    /// Answers `question` from what is installed and consented to now.
    #[tracing::instrument(name = "extensions.answer", skip_all, fields(extension = %question.identity, source = %question.declaration))]
    pub fn answer(&self, extensions: &Extensions<'_>, question: &Question) -> Answer {
        self.answer_over(extensions, question, |path| extensions.checkout(path))
    }

    /// [`Self::answer`], with the checkout resolved by `checkout`, noted
    /// in the session's account. A running resident session's calls, up
    /// to thirty a second, are its own and are not.
    pub(crate) fn answer_over(
        &self,
        extensions: &Extensions<'_>,
        question: &Question,
        checkout: impl Fn(&Path) -> Result<ExtensionCheckout, NotACheckout>,
    ) -> Answer {
        if matches!(question.asking, Asking::Resident(call) if call != ResidentCall::Start) {
            return self.answer_unnoted(extensions, question, checkout);
        }
        TOLD.with(|told| told.set(Told::default()));
        let started = std::time::Instant::now();
        let answer = self.answer_unnoted(extensions, question, checkout);
        let took = started.elapsed();
        let told = TOLD.with(std::cell::Cell::get);
        let digest = input_digest(&question.input);
        let digest = digest.trim_start_matches("sha256:");
        lock(&self.book).note(
            &question.identity,
            ExtensionRun {
                declaration: question.declaration.clone(),
                asking: question.asking,
                input: runs::input_line(&question.input),
                digest: digest.chars().take(8).collect(),
                took,
                outcome: runs::outcome_of(&answer, told.ran, told.fixture),
                ran: told.ran,
                at: started,
            },
        );
        answer
    }

    /// Where `identity` is installed, from a listing at most
    /// [`LISTING_KEPT`] old: listing every installed plugin is most of
    /// what a question costs, and a burst of questions (D28's storm) asks
    /// it dozens of times for the same answer. What runs is still read and
    /// judged against the operator's record on every question.
    fn installed(
        &self,
        extensions: &Extensions<'_>,
        identity: &Identity,
    ) -> Option<super::InstalledExtension> {
        let mut listing = lock(&self.listing);
        let now = std::time::Instant::now();
        let fresh = listing
            .as_ref()
            .is_some_and(|(at, _)| now.saturating_duration_since(*at) < LISTING_KEPT);
        if !fresh {
            *listing = Some((now, extensions.installed()));
        }
        listing
            .as_ref()
            .and_then(|(_, installed)| installed.iter().find(|one| one.identity == *identity))
            .cloned()
    }

    /// What it answered for `identity` this session, newest first.
    pub fn runs_of(&self, identity: &Identity) -> Vec<ExtensionRun> {
        lock(&self.book).runs(identity)
    }

    /// What `identity` costs at `now`: its runs per minute and p95, and
    /// what the runner holds of its answers.
    pub fn cost_of(&self, identity: &Identity, now: std::time::Instant) -> ExtensionCost {
        let mut cost = lock(&self.book).cost(identity, now);
        cost.remembered_bytes = lock(&self.answered)
            .iter()
            .filter(|(asked, _)| asked.identity == *identity)
            .map(|(_, (_, bytes, _))| *bytes)
            .sum();
        cost
    }

    /// Whether the programs it starts run confined.
    pub fn confines(&self) -> bool {
        self.helper.is_some()
    }

    /// A run started: counted for the session, and told to the question
    /// it ran for.
    fn count_run(&self) {
        self.runs.fetch_add(1, Ordering::Relaxed);
        TOLD.with(|told| {
            told.set(Told {
                ran: true,
                ..told.get()
            });
        });
    }

    fn answer_unnoted(
        &self,
        extensions: &Extensions<'_>,
        question: &Question,
        checkout: impl Fn(&Path) -> Result<ExtensionCheckout, NotACheckout>,
    ) -> Answer {
        // A running session was judged by its files when it started: its
        // calls, up to thirty a second, read none of them again.
        if let Asking::Resident(call) = question.asking
            && call != ResidentCall::Start
        {
            return self.call_resident(extensions, question, call);
        }
        let identity = &question.identity;
        let Some(installed) = self.installed(extensions, identity) else {
            return Answer::withheld(format!("no installed plugin carries {identity}"));
        };
        let (load, files) = match extensions.load_with_files(&installed) {
            Ok(read) => read,
            Err(diagnostics) => {
                let first = diagnostics
                    .first()
                    .map(ToString::to_string)
                    .unwrap_or_default();
                return Answer::withheld(format!("it does not compile: {first}"));
            }
        };
        let manifest = &load.compiled.manifest;
        let answerer = match question.asking {
            Asking::Source | Asking::Refresh | Asking::Resident(_) => {
                let Some(source) = manifest.source(&question.declaration) else {
                    return failed(format!("it declares no source `{}`", question.declaration));
                };
                if matches!(question.asking, Asking::Resident(_)) && source.resident().is_none() {
                    return failed(format!(
                        "the source `{}` is not resident",
                        question.declaration
                    ));
                }
                match &source.kind {
                    SourceKind::Fixture(file) => {
                        TOLD.with(|told| {
                            told.set(Told {
                                fixture: true,
                                ..told.get()
                            });
                        });
                        return match super::compiled::loaded_fixture(&files, file) {
                            Ok(data) => Answer::Answered {
                                envelope: Envelope::data(data),
                                trace: Vec::new(),
                            },
                            Err(reason) => failed(reason),
                        };
                    }
                    SourceKind::Run(program) => Answerer::Program {
                        program,
                        output: &source.output,
                        with_store: source.with_store,
                    },
                    SourceKind::Script(file) => Answerer::Script(file, uze_contract::SOURCE_ENTRY),
                    SourceKind::Resident(file)
                        if matches!(question.asking, Asking::Resident(_)) =>
                    {
                        Answerer::Resident(file)
                    }
                    SourceKind::Events(_) | SourceKind::Agents | SourceKind::Resident(_) => {
                        return failed(format!(
                            "the source `{}` is answered by the workspace, from what it sees",
                            question.declaration
                        ));
                    }
                }
            }
            Asking::Action => {
                let Some(action) = manifest.action(&question.declaration) else {
                    return failed(format!("it declares no action `{}`", question.declaration));
                };
                match &action.does {
                    Does::Call { .. } => match manifest.script_of(action) {
                        Some((file, function)) => Answerer::Script(file, function),
                        None => {
                            return failed(format!(
                                "the action `{}` is on a surface it does not declare",
                                question.declaration
                            ));
                        }
                    },
                    Does::Run(program) => Answerer::Program {
                        program,
                        output: &Output::Json,
                        with_store: false,
                    },
                    _ => {
                        return failed(format!(
                            "the action `{}` runs nothing the host answers",
                            question.declaration
                        ));
                    }
                }
            }
        };
        let Some(directory) = &question.directory else {
            return Answer::withheld("no agent's directory is in front to answer for");
        };
        let Some(here) = extensions.place_here_over(directory, &checkout) else {
            // Nobody's to answer, save an action's, which someone chose.
            let gone = NotACheckout::Gone(directory.clone());
            return match question.asking {
                Asking::Action => failed(gone.in_short().to_owned()),
                _ => Answer::not_here(gone.reason()),
            };
        };
        let directory = resolved(directory);
        let place = here.root.clone();
        match extensions.judged(&load, &place) {
            Ok(ExtensionState::Enabled) => {}
            Ok(state) => return Answer::withheld(withheld_because(&state)),
            Err(error) => return Answer::withheld(error.to_string()),
        }
        let checkout = here
            .checkout_for(|owner| extensions.runs_in(&load, owner))
            .cloned();
        let lender = checkout.is_ok().then(|| here.lender()).flatten();
        let judged_in = JudgedIn {
            place: place.clone(),
            lender: lender.map(Path::to_path_buf),
        };
        // A source that names its preferences is asked with them, as they
        // are set now: a different setting is a different question.
        let with_preferences = matches!(question.asking, Asking::Source | Asking::Refresh)
            && manifest
                .source(&question.declaration)
                .is_some_and(|source| source.with_preferences);
        let mut input = question.input.clone();
        if with_preferences && let serde_json::Value::Object(fields) = &mut input {
            fields.insert(
                "preferences".to_owned(),
                super::consent::admitted_preferences(&extensions.0.home, identity, manifest),
            );
        }
        let question = &Question {
            input,
            directory: Some(directory.clone()),
            ..question.clone()
        };
        let grants: Grants = manifest.wants.iter().cloned().collect();
        let asked = Asked {
            identity: identity.clone(),
            asking: question.asking,
            declaration: question.declaration.clone(),
            directory: directory.clone(),
            checkout: root_of(&checkout),
            place: Some(place.clone()),
            input: input_digest(&question.input),
            files: load.digest.clone(),
        };
        let plugin = super::consent::plugin_key(identity);
        let store_of = manifest.store().map(|scope| StoreOf {
            plugin: &plugin,
            id: &identity.id,
            project: (scope == StoreScope::Project).then_some(place.as_path()),
        });
        let home = &extensions.0.home;
        let pictures = home.extension_pictures_dir(&plugin, &identity.id);
        let read_store = || {
            store_of
                .as_ref()
                .map(|of| serde_json::Value::Object(store::read(home, of)))
        };
        let keep = |envelope: Envelope| keep_store(home, store_of.as_ref(), envelope);
        let consent = extensions.consent_record(identity);
        let ask_program = |program: &Program,
                           output: &Output,
                           checkout: &ExtensionCheckout,
                           store: Option<&serde_json::Value>,
                           literal: bool| {
            let reads: Vec<String> = if program.is_packaged() {
                Vec::new()
            } else {
                manifest.reads_of(program.program()).to_vec()
            };
            let ask = super::program::Asked {
                home,
                extension_dir: &installed.dir,
                files: Some(&files),
                program,
                output,
                reads: &reads,
                asking: question.asking,
                declaration: &question.declaration,
                extension: &identity.id,
                checkout,
                input: &question.input,
                store,
                consent: consent.as_ref(),
                helper: self.helper.as_deref(),
                literal,
                pictures: Some(&pictures),
            };
            if literal {
                Err(super::program::reply(&ask))
            } else {
                Ok(super::program::answer(&ask))
            }
        };
        // Set once a request of this answer carried a secret, for its
        // whole session when it is resident.
        let tainted = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reach = || {
            let mut reach = reach_over(&checkout);
            if let Some(store) = read_store() {
                reach = reach.with_store(store);
            }
            if let Some(fetcher) =
                super::fetch::Fetcher::of(home, identity, manifest, self.helper.as_deref())
            {
                reach = reach.with_fetcher(super::fetch::Fetcher {
                    curl: self.curl.clone(),
                    tainted: Arc::clone(&tainted),
                    ..fetcher
                });
            }
            if manifest
                .wants
                .iter()
                .any(|grant| grant.mcp_tool().is_some())
            {
                reach = reach.with_mcp(self.mcp_calls(
                    home,
                    identity,
                    manifest,
                    &judged_in,
                    root_of(&checkout),
                ));
            }
            if manifest.programs().next().is_some()
                && let Ok(checkout) = &checkout
            {
                reach = reach.with_programs(self.programs_for(
                    home,
                    &installed.dir,
                    manifest,
                    identity,
                    checkout,
                    consent.clone(),
                ));
            }
            reach
        };
        match answerer {
            Answerer::Resident(file) => {
                let plugin = plugin.clone();
                let id = identity.id.clone();
                let owned_home = home.clone();
                let scope = manifest.store();
                let stored_in = place.clone();
                let tainted = Arc::clone(&tainted);
                let keep = move |envelope: Envelope| {
                    let envelope = super::fetch::untainted(&tainted, envelope);
                    let of = scope.map(|scope| StoreOf {
                        plugin: &plugin,
                        id: &id,
                        project: (scope == StoreScope::Project).then_some(stored_in.as_path()),
                    });
                    keep_store(&owned_home, of.as_ref(), envelope)
                };
                self.start_resident(
                    question,
                    &files,
                    Opening {
                        stands: Stands {
                            directory: directory.clone(),
                            judged_in: judged_in.clone(),
                        },
                        file,
                        grants: &grants,
                        reach: Arc::new(reach()),
                        keep: Box::new(keep),
                    },
                )
            }
            Answerer::Script(script, function) => self.run_script(
                asked,
                &files,
                script,
                function,
                &grants,
                &question.input,
                Arc::new(reach()),
                &|envelope| keep(super::fetch::untainted(&tainted, envelope)),
            ),
            Answerer::Program {
                program,
                output,
                with_store,
            } => {
                let checkout = match &checkout {
                    Ok(checkout) => checkout,
                    Err(refused) if question.asking == Asking::Action => {
                        return failed(refused.in_short());
                    }
                    Err(refused) => return Answer::not_here(refused.reason()),
                };
                self.remembered_or(asked, || {
                    let store = with_store.then(read_store).flatten();
                    match ask_program(program, output, checkout, store.as_ref(), false) {
                        Ok(Answer::Answered { envelope, trace }) => Answer::Answered {
                            envelope: keep(envelope),
                            trace,
                        },
                        Ok(other) => other,
                        Err(_) => unreachable!("a declaration's program answers"),
                    }
                })
            }
        }
    }

    /// Opens the session of a resident source, closing any it had: its
    /// script compiled from the consented bytes, started with the
    /// engine's context and what the runner knows of where it runs.
    fn start_resident(&self, question: &Question, files: &Loaded, opening: Opening<'_>) -> Answer {
        let Opening {
            stands,
            file,
            grants,
            reach,
            keep,
        } = opening;
        let key = (question.identity.clone(), question.declaration.clone());
        if let Some(running) = lock(&self.residents).remove(&key) {
            running.session.stop();
        }
        let Some(bytes) = files.bytes(file) else {
            return failed(format!("{file}: not found"));
        };
        let bytes = match uze_script::script_of(file, bytes) {
            Ok(bytes) => bytes,
            Err(error) => return failed(format!("{file}: {error}")),
        };
        let script = match ResidentScript::compile(&bytes) {
            Ok(script) => Arc::new(script),
            Err(error) => return failed(format!("{file}: {error}")),
        };
        let mut context = question.input.clone();
        if let serde_json::Value::Object(fields) = &mut context {
            fields.insert("extension".to_owned(), question.identity.id.clone().into());
            fields.insert("source".to_owned(), question.declaration.clone().into());
            if let Some(directory) = &question.directory {
                fields.insert("directory".to_owned(), shown(directory).into());
            }
            fields.insert(
                "checkout".to_owned(),
                reach.root().map(shown).unwrap_or_default().into(),
            );
        }
        self.count_run();
        let refused = reach.refusal().cloned();
        let (session, answered) = Resident::start(
            script,
            grants,
            reach as Arc<dyn uze_script::Reach>,
            &context,
        );
        let running = Arc::new(Running {
            session,
            stands,
            file: file.to_owned(),
            refused,
            keep,
        });
        let answer = resident_answer(&running, ResidentCall::Start, answered);
        if matches!(answer, Answer::Answered { .. }) {
            lock(&self.residents).insert(key, running);
        }
        answer
    }

    /// One call into a running resident source's session. Its first
    /// failure closes it: what it says is the bound it crossed. It answers
    /// for the directory it was started in alone, and only while it is
    /// still enabled in that directory's place and in the project whose
    /// checkout it was handed; closing it is always allowed.
    fn call_resident(
        &self,
        extensions: &Extensions<'_>,
        question: &Question,
        call: ResidentCall,
    ) -> Answer {
        let key = (question.identity.clone(), question.declaration.clone());
        let directory = question.directory.as_deref().map(resolved);
        if call != ResidentCall::Stop
            && let Some(gone) = directory.as_ref().filter(|directory| !directory.is_dir())
        {
            let ended = lock(&self.residents).remove(&key);
            if let Some(running) = ended {
                running.session.stop();
            }
            return Answer::not_here(NotACheckout::Gone(gone.clone()).reason());
        }
        let running = lock(&self.residents)
            .get(&key)
            .filter(|running| Some(&running.stands.directory) == directory.as_ref())
            .cloned();
        let Some(running) = running else {
            return match call {
                ResidentCall::Stop => Answer::Answered {
                    envelope: Envelope::default(),
                    trace: Vec::new(),
                },
                _ => failed(format!(
                    "the resident source `{}` is not running",
                    question.declaration
                )),
            };
        };
        let session = &running.session;
        if call != ResidentCall::Stop && !running.stands.still(extensions, &question.identity) {
            lock(&self.residents).remove(&key);
            session.stop();
            return Answer::withheld(withheld_because(&ExtensionState::NeedsEnabling));
        }
        let answered = match call {
            ResidentCall::Start => unreachable!("a start opens a session"),
            ResidentCall::Event => session.event(&question.input),
            ResidentCall::Input => session.input(&question.input),
            ResidentCall::Render => {
                let side = |name: &str| {
                    question
                        .input
                        .get(name)
                        .and_then(serde_json::Value::as_u64)
                        .and_then(|side| u16::try_from(side).ok())
                        .unwrap_or(0)
                };
                session.render(side("width"), side("height"))
            }
            ResidentCall::Stop => {
                lock(&self.residents).remove(&key);
                session.stop()
            }
        };
        let answer = resident_answer(&running, call, answered);
        if !matches!(answer, Answer::Answered { .. }) {
            lock(&self.residents).remove(&key);
        }
        answer
    }

    /// How many resident sources are running now.
    pub fn residents(&self) -> usize {
        lock(&self.residents).len()
    }

    /// What calls the MCP tools a script of `identity` asks for, judged in
    /// `judged_in` and standing in `checkout`.
    fn mcp_calls(
        &self,
        home: &uze_core::UzeHome,
        identity: &Identity,
        manifest: &uze_contract::Manifest,
        judged_in: &JudgedIn,
        checkout: Option<PathBuf>,
    ) -> super::reach::CallsMcp {
        let sessions = Arc::clone(&self.mcp);
        let (home, identity, judged_in) = (home.clone(), identity.clone(), judged_in.clone());
        let timeouts: HashMap<String, std::time::Duration> = manifest
            .mcp
            .iter()
            .filter_map(|decl| Some((decl.server.clone(), decl.timeout?)))
            .collect();
        Arc::new(
            move |server: &str, tool: &str, arguments: &serde_json::Value| {
                let app = crate::UzeApplication::new(home.clone(), Vec::new());
                let extensions = app.extensions();
                let read_once = std::cell::OnceCell::new();
                let load = || {
                    read_once
                        .get_or_init(|| {
                            let found = extensions.installed_as(&identity);
                            read(&extensions, &identity, found.as_ref())
                        })
                        .as_ref()
                        .map_err(Clone::clone)
                };
                let call = super::mcp::Call {
                    home: &home,
                    identity: &identity,
                    server,
                    tool,
                    within: timeouts
                        .get(server)
                        .copied()
                        .unwrap_or(uze_contract::MCP_TIMEOUT),
                    judged_in: &judged_in,
                    checkout: checkout.as_deref(),
                    warrant: &|tool| {
                        warrant(&extensions, load, &identity, server, tool, &judged_in)
                    },
                };
                sessions.call(&call, arguments)
            },
        )
    }

    /// What runs the programs a script of `identity` calls `run_program`
    /// with: the same pinning, environment, bounds and confinement as a
    /// `run` source, with the script's arguments taken as they are.
    fn programs_for(
        &self,
        home: &uze_core::UzeHome,
        extension_dir: &std::path::Path,
        manifest: &uze_contract::Manifest,
        identity: &Identity,
        checkout: &ExtensionCheckout,
        consent: Option<super::ExtensionConsent>,
    ) -> super::reach::RunsPrograms {
        let home = home.clone();
        let extension_dir = extension_dir.to_path_buf();
        let reads: std::collections::BTreeMap<String, Vec<String>> = manifest
            .programs()
            .map(|name| (name.to_owned(), manifest.reads_of(name).to_vec()))
            .collect();
        let id = identity.id.clone();
        let pictures = home.extension_pictures_dir(&super::consent::plugin_key(identity), &id);
        let checkout = checkout.clone();
        let helper = self.helper.clone();
        Arc::new(move |name: &str, args: &[String]| {
            let program = Program::new(
                std::iter::once(name.to_owned())
                    .chain(args.iter().cloned())
                    .collect(),
            );
            let ask = super::program::Asked {
                home: &home,
                extension_dir: &extension_dir,
                files: None,
                program: &program,
                output: &Output::Json,
                reads: reads.get(name).map_or(&[], Vec::as_slice),
                asking: Asking::Source,
                declaration: "run_program",
                extension: &id,
                checkout: &checkout,
                input: &serde_json::Value::Null,
                store: None,
                consent: consent.as_ref(),
                helper: helper.as_deref(),
                literal: true,
                pictures: Some(&pictures),
            };
            super::program::reply(&ask)
        })
    }

    /// Remembers `envelope` as the answer to `asked`. What the same source
    /// answered for the same directory from other files is let go, since
    /// those files are not asked again; past [`REMEMBERED_PER_EXTENSION`]
    /// of its extension, the oldest goes.
    fn remember(&self, asked: Asked, envelope: &Envelope) {
        let order = self.remembered.fetch_add(1, Ordering::Relaxed);
        let (envelope, bytes) = weighed(envelope);
        let mut answered = lock(&self.answered);
        answered.retain(|kept, _| {
            kept.identity != asked.identity
                || kept.declaration != asked.declaration
                || kept.directory != asked.directory
                || kept.files == asked.files
        });
        let mine = |kept: &Asked| kept.identity == asked.identity;
        while answered.keys().filter(|kept| mine(kept)).count() >= REMEMBERED_PER_EXTENSION {
            let Some(oldest) = answered
                .iter()
                .filter(|(kept, _)| mine(kept))
                .min_by_key(|(_, (_, _, order))| *order)
                .map(|(kept, _)| kept.clone())
            else {
                break;
            };
            answered.remove(&oldest);
        }
        answered.insert(asked, (envelope, bytes, order));
    }

    /// What a source asked as `asked` answered this session, or what
    /// `run` answers now, remembered when it is a source's: an action is
    /// run on every gesture.
    fn remembered_or(&self, asked: Asked, run: impl FnOnce() -> Answer) -> Answer {
        let remembered = Asked {
            asking: Asking::Source,
            ..asked.clone()
        };
        if asked.asking == Asking::Source
            && let Some((envelope, _, _)) = lock(&self.answered).get(&remembered)
        {
            return Answer::Answered {
                envelope: envelope.clone(),
                trace: Vec::new(),
            };
        }
        self.count_run();
        let answer = run();
        if asked.asking != Asking::Action
            && let Answer::Answered { envelope, .. } = &answer
        {
            self.remember(remembered, envelope);
        }
        answer
    }

    /// Runs the script that answers `source` of the extension in `dir`,
    /// as `uze agent plugin check --run` does: the author's files as they
    /// are on disk, asked with the input the source declares, over the
    /// checkout `directory` sits in, when it sits in one. No consent is
    /// asked: a check runs what the person running it is writing, and the
    /// engine still reaches only what the manifest's grants register,
    /// beneath that checkout. `None` when `source` is not answered by a
    /// script.
    #[tracing::instrument(name = "extensions.rehearse", skip_all, fields(source))]
    pub fn rehearse(
        &self,
        extensions: &Extensions<'_>,
        dir: &Path,
        identity: &Identity,
        source: &str,
        directory: &Path,
    ) -> Option<Answer> {
        self.rehearse_over(
            &extensions.0.home,
            dir,
            identity,
            source,
            directory,
            |path| extensions.checkout(path),
        )
    }

    /// [`Self::rehearse`], with the checkout resolved by `resolve`.
    pub(crate) fn rehearse_over(
        &self,
        home: &uze_core::UzeHome,
        dir: &Path,
        identity: &Identity,
        source: &str,
        directory: &Path,
        resolve: impl Fn(&Path) -> Result<ExtensionCheckout, NotACheckout>,
    ) -> Option<Answer> {
        let files = match Loaded::read(dir) {
            Ok(files) => files,
            Err(refusal) => return Some(Answer::withheld(refusal.to_string())),
        };
        let compiled =
            match uze_core::capability::extension::compile_loaded(identity.clone(), &files) {
                Ok(compiled) => compiled,
                Err(diagnostics) => {
                    let first = diagnostics
                        .first()
                        .map(ToString::to_string)
                        .unwrap_or_default();
                    return Some(Answer::withheld(format!("it does not compile: {first}")));
                }
            };
        let declared = compiled.manifest.source(source)?;
        let directory = resolved(directory);
        let checkout = resolve(&directory);
        let mut input = serde_json::to_value(&declared.input).unwrap_or_default();
        // A check is asked with the preferences as declared: their defaults.
        if declared.with_preferences
            && let serde_json::Value::Object(fields) = &mut input
        {
            let defaults = compiled
                .manifest
                .preferences
                .iter()
                .map(|decl| (decl.name.clone(), decl.default.clone()))
                .collect();
            fields.insert(
                "preferences".to_owned(),
                serde_json::Value::Object(defaults),
            );
        }
        let file = match &declared.kind {
            SourceKind::Script(file) => file,
            SourceKind::Fixture(_)
            | SourceKind::Events(_)
            | SourceKind::Agents
            | SourceKind::Resident(_) => return None,
            SourceKind::Run(program) => {
                let checkout = match &checkout {
                    Ok(checkout) => checkout,
                    Err(refused) => return Some(Answer::not_here(refused.reason())),
                };
                return Some(self.rehearse_program(
                    home,
                    dir,
                    &files,
                    &compiled.manifest,
                    identity,
                    declared,
                    program,
                    checkout,
                    &input,
                ));
            }
        };
        let grants: Grants = compiled.manifest.wants.iter().cloned().collect();
        let asked = Asked {
            identity: identity.clone(),
            asking: Asking::Source,
            declaration: declared.id.clone(),
            directory,
            checkout: root_of(&checkout),
            place: None,
            input: input_digest(&input),
            files: files.digest().to_owned(),
        };
        // A check rehearses what the author wrote; it keeps nothing, and
        // starts from an empty store. The programs it calls run only where
        // this machine confines them, resolved now (S12).
        let manifest = &compiled.manifest;
        let mut reach = reach_over(&checkout);
        if manifest.store().is_some() {
            reach = reach.with_store(serde_json::json!({}));
        }
        if manifest.programs().next().is_some()
            && self.helper.is_some()
            && let Ok(checkout) = &checkout
        {
            reach = reach.with_programs(self.programs_for(
                home,
                dir,
                manifest,
                identity,
                checkout,
                Some(rehearsed_consent(manifest, home)),
            ));
        }
        let reach = Arc::new(reach);
        Some(self.run_script(
            asked,
            &files,
            file,
            uze_contract::SOURCE_ENTRY,
            &grants,
            &input,
            reach,
            &|envelope| Envelope {
                store: None,
                ..envelope
            },
        ))
    }

    /// A program source rehearsed as a check runs it: its programs
    /// resolved now, and run only where this machine confines them, since
    /// nobody consented to running them as the author (S12).
    #[allow(clippy::too_many_arguments)]
    fn rehearse_program(
        &self,
        home: &uze_core::UzeHome,
        dir: &Path,
        files: &Loaded,
        manifest: &uze_contract::Manifest,
        identity: &Identity,
        declared: &uze_contract::SourceDecl,
        program: &Program,
        checkout: &ExtensionCheckout,
        input: &serde_json::Value,
    ) -> Answer {
        if self.helper.is_none() {
            return Answer::withheld(
                "this machine does not confine programs, so a check runs none; its recorded \
                 answers stand in",
            );
        }
        let rehearsed = rehearsed_consent(manifest, home);
        let reads: Vec<String> = if program.is_packaged() {
            Vec::new()
        } else {
            manifest.reads_of(program.program()).to_vec()
        };
        let ask = super::program::Asked {
            home,
            extension_dir: dir,
            files: Some(files),
            program,
            output: &declared.output,
            reads: &reads,
            asking: Asking::Source,
            declaration: &declared.id,
            extension: &identity.id,
            checkout,
            input,
            store: None,
            consent: Some(&rehearsed),
            helper: self.helper.as_deref(),
            literal: false,
            pictures: None,
        };
        let answer = super::program::answer(&ask);
        match answer {
            // A check keeps nothing.
            Answer::Answered { envelope, trace } => Answer::Answered {
                envelope: Envelope {
                    store: None,
                    ..envelope
                },
                trace,
            },
            other => other,
        }
    }

    /// The script `file` of `identity` compiles to, compiled once per
    /// digest. A file edited while the session runs compiles under a new
    /// one, and the script it replaced goes unless another file still has it.
    fn compiled(
        &self,
        identity: &Identity,
        file: &str,
        digest: String,
        bytes: &[u8],
    ) -> Result<Arc<uze_script::Script>, uze_script::ScriptError> {
        let mut compiled_from = lock(&self.compiled_from);
        let mut scripts = lock(&self.scripts);
        let replaced = compiled_from.insert((identity.clone(), file.to_owned()), digest.clone());
        if let Some(replaced) = replaced
            && replaced != digest
            && !compiled_from.values().any(|kept| *kept == replaced)
        {
            scripts.forget(&replaced);
        }
        scripts.get_or_compile(&digest, bytes)
    }

    #[allow(clippy::too_many_arguments)]
    fn run_script(
        &self,
        asked: Asked,
        files: &Loaded,
        file: &str,
        function: &str,
        grants: &Grants,
        input: &serde_json::Value,
        reach: Arc<CheckoutReach>,
        keep: &dyn Fn(Envelope) -> Envelope,
    ) -> Answer {
        let remembered = Asked {
            asking: Asking::Source,
            ..asked.clone()
        };
        if asked.asking == Asking::Source
            && let Some((envelope, _, _)) = lock(&self.answered).get(&remembered)
        {
            return Answer::Answered {
                envelope: envelope.clone(),
                trace: Vec::new(),
            };
        }
        let Some(bytes) = files.bytes(file) else {
            return failed(format!("{file}: not found"));
        };
        let bytes = match uze_script::script_of(file, bytes) {
            Ok(bytes) => bytes,
            Err(error) => return failed(format!("{file}: {error}")),
        };
        let digest = uze_core::digest::sha256(&bytes);
        let compiled = self.compiled(&asked.identity, file, digest, &bytes);
        let script = match compiled {
            Ok(script) => script,
            Err(error) => return failed(format!("{file}: {error}")),
        };
        let declared = match asked.asking {
            Asking::Action => "action",
            Asking::Source | Asking::Refresh | Asking::Resident(_) => "source",
        };
        let context = serde_json::json!({
            "directory": shown(&asked.directory),
            "checkout": asked.checkout.as_deref().map(shown).unwrap_or_default(),
            "extension": asked.identity.id,
            declared: asked.declaration,
        });
        self.count_run();
        let refused = reach.refusal().cloned();
        let answered = script.call(
            function,
            input,
            &context,
            grants,
            reach as Arc<dyn uze_script::Reach>,
        );
        let trace = answered
            .trace
            .lines
            .iter()
            .map(|line| line.text.clone())
            .collect();
        match answered.outcome {
            Ok(envelope) => {
                let envelope = keep(envelope);
                if asked.asking != Asking::Action {
                    self.remember(remembered, &envelope);
                }
                Answer::Answered { envelope, trace }
            }
            // An action may have done something before it failed, so it
            // fails where the operator sees it: with the reason first, since
            // it is no mistake in the script to be found by its place.
            Err(ScriptError::NeedsCheckout { reason, .. }) if asked.asking == Asking::Action => {
                Answer::Failed {
                    reason: in_short(refused.as_ref(), reason),
                    trace,
                }
            }
            Err(ScriptError::NeedsCheckout { reason, .. }) => Answer::not_here(reason),
            Err(error) => Answer::Failed {
                reason: format!("{file}: {error}"),
                trace,
            },
        }
    }
}

impl Stands {
    /// Whether `identity` may still run as it was started: enabled in its
    /// place, and in the project whose checkout it was handed.
    fn still(&self, extensions: &Extensions<'_>, identity: &Identity) -> bool {
        self.judged_in
            .holds(|project| extensions.is_enabled_in(identity, project))
    }
}

/// What a toast says of a script that needed a checkout, `why` being what
/// it was told and `refused` the refusal that said it.
fn in_short(refused: Option<&NotACheckout>, why: String) -> String {
    refused.map_or(why, |refused| refused.in_short().to_owned())
}

fn root_of(checkout: &Result<ExtensionCheckout, NotACheckout>) -> Option<PathBuf> {
    checkout.as_ref().ok().map(|checkout| checkout.root.clone())
}

/// What a script reaches of `checkout`, or of a place that is none.
fn reach_over(checkout: &Result<ExtensionCheckout, NotACheckout>) -> CheckoutReach {
    match checkout {
        Ok(checkout) => CheckoutReach::new(checkout.root.clone()),
        Err(refused) => CheckoutReach::without_checkout(refused.clone()),
    }
}

/// `path` as a script's `context` spells it.
fn shown(path: &Path) -> String {
    path.display().to_string()
}

/// What a check runs a program under: its programs resolved now, as
/// confined as an enabled run, recorded nowhere.
fn rehearsed_consent(
    manifest: &uze_contract::Manifest,
    home: &uze_core::UzeHome,
) -> super::ExtensionConsent {
    let pins = super::consent::resolve_programs(manifest, home);
    super::ExtensionConsent {
        exec_paths: Some(
            pins.iter()
                .filter_map(|pin| Some((pin.name.clone(), pin.path.clone()?)))
                .collect(),
        ),
        enforced_at_accept: Some(true),
        ..super::ExtensionConsent::default()
    }
}

/// Applies an answer's store patch, as answers arrive, where the extension
/// keeps a store; says in the answer's notice why one was not kept.
fn keep_store(
    home: &uze_core::UzeHome,
    of: Option<&StoreOf<'_>>,
    mut envelope: Envelope,
) -> Envelope {
    let Some(patch) = envelope.store.take() else {
        return envelope;
    };
    let unkept = match of {
        None => Some("it asked to keep something, and does not want `store`".to_owned()),
        Some(of) => store::patch(home, of, &patch)
            .err()
            .map(|error| error.to_string()),
    };
    if let Some(why) = unkept {
        envelope.notice = Some(match envelope.notice.take() {
            Some(notice) => format!("{notice} · {why}"),
            None => why,
        });
    }
    envelope
}

/// `path`'s bytes, no further than one past [`uze_contract::IMAGE_FILE_MAX`].
fn read_bounded(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(uze_contract::IMAGE_FILE_MAX as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// A resident call's answer, as the engine takes a source's: its store
/// patch applied, its trace kept, and a failure naming the script. Only a
/// start can find that the source does not apply where it stands: a session
/// that already runs is on a surface, where what stops it is said.
fn resident_answer(
    running: &Running,
    call: ResidentCall,
    answered: uze_script::Answered,
) -> Answer {
    let trace = answered
        .trace
        .lines
        .iter()
        .map(|line| line.text.clone())
        .collect();
    match answered.outcome {
        Ok(envelope) => Answer::Answered {
            envelope: (running.keep)(envelope),
            trace,
        },
        Err(ScriptError::NeedsCheckout { reason, .. }) if call == ResidentCall::Start => {
            Answer::not_here(reason)
        }
        Err(ScriptError::NeedsCheckout { reason, .. }) => Answer::Failed {
            reason: in_short(running.refused.as_ref(), reason),
            trace,
        },
        Err(error) => Answer::Failed {
            reason: format!("{}: {error}", running.file),
            trace,
        },
    }
}

fn failed(reason: impl Into<String>) -> Answer {
    Answer::Failed {
        reason: reason.into(),
        trace: Vec::new(),
    }
}

/// Why a script of an extension in `state` does not run, as the surface
/// says it.
fn withheld_because(state: &ExtensionState) -> String {
    match state {
        ExtensionState::NeedsConsent { .. } => "needs consent".to_owned(),
        ExtensionState::NeedsEnabling => "needs enabling here".to_owned(),
        held @ ExtensionState::Held { .. } => format!(
            "held: its update wants {}, which nobody accepted",
            held.wanted_anew().join(", ")
        ),
        ExtensionState::FixturesOnly | ExtensionState::Enabled => "runs nothing".to_owned(),
    }
}

/// How long a listing of the installed extensions answers questions: no
/// longer than the workspace takes to notice an install from another
/// terminal (it looks every five seconds), and long enough to cover a burst.
const LISTING_KEPT: std::time::Duration = std::time::Duration::from_secs(1);

/// What the current question was told while it was answered, on the
/// thread answering it.
#[derive(Clone, Copy, Debug, Default)]
struct Told {
    ran: bool,
    fixture: bool,
}

thread_local! {
    static TOLD: std::cell::Cell<Told> = std::cell::Cell::new(Told::default());
}

/// An answer to remember, with what its data weighs.
fn weighed(envelope: &Envelope) -> (Envelope, usize) {
    let bytes = serde_json::to_vec(&envelope.data).map_or(0, |bytes| bytes.len());
    (envelope.clone(), bytes)
}

fn input_digest(input: &serde_json::Value) -> String {
    uze_core::digest::sha256(serde_json::to_string(input).unwrap_or_default().as_bytes())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
pub(super) use tests::World;

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::application::extensions::checkout::{Surroundings, extension_checkout};
    use crate::{Asker, ExtensionPlace, UzeApplication};

    /// The `gsd` fixture plugin installed from a marketplace linked to its
    /// working tree, and a checkout of a project whose state file its
    /// `state.uze` counts the lines of, in a world whose temporary
    /// directory is elsewhere.
    pub(crate) struct World {
        pub(crate) scratch: PathBuf,
        pub(crate) app: UzeApplication,
        pub(crate) band: PathBuf,
        pub(crate) checkout: PathBuf,
        pub(crate) around: Surroundings,
    }

    impl World {
        pub(crate) fn new(label: &str) -> Self {
            let scratch =
                uze_platform::path::canonical(&uze_testkit::temp::scratch(label)).unwrap();
            let market = scratch.join("market");
            let manifest = serde_json::json!({
                "name": "studio",
                "plugins": [{ "name": "gsd", "source": "./plugins/gsd", "description": "GSD." }],
            });
            uze_testkit::marketplace::stage(
                &market,
                &manifest.to_string(),
                &[("gsd".to_owned(), uze_testkit::fixtures::canonical("gsd"))],
            );
            let app = UzeApplication::new(uze_core::UzeHome::at(scratch.join("uze")), Vec::new());
            app.marketplace()
                .add(&market.display().to_string())
                .unwrap();
            app.marketplace().link("studio", &market).unwrap();
            app.marketplace()
                .install_plugin("gsd@studio", &crate::AlwaysTrust)
                .unwrap();
            let checkout = scratch.join("project");
            fs::create_dir_all(checkout.join(".planning")).unwrap();
            uze_testkit::git::isolated_git_in(&checkout, &["init", "-q"]);
            fs::write(checkout.join(".planning/STATE.md"), "one\ntwo\nthree").unwrap();
            let around = Surroundings {
                home: Some(scratch.join("home")),
                uze_home: scratch.join("uze"),
                temp: vec![scratch.join("tmp")],
                volume_roots: Vec::new(),
            };
            Self {
                band: market.join("plugins/gsd/extensions/gsd-band"),
                scratch,
                app,
                checkout,
                around,
            }
        }

        pub(crate) fn band(&self) -> Identity {
            Identity {
                marketplace: "studio".to_owned(),
                plugin: "gsd".to_owned(),
                id: "gsd-band".to_owned(),
            }
        }

        fn question(&self, source: &str) -> Question {
            Question {
                identity: self.band(),
                declaration: source.to_owned(),
                asking: Asking::Source,
                input: serde_json::json!({}),
                directory: Some(self.checkout.join(".planning")),
            }
        }

        /// The band wanting `wants` alone, its `state` answered by `script`.
        fn rewritten(&self, wants: &str, script: &str) {
            let manifest = self.band.join("extension.kdl");
            let text = fs::read_to_string(&manifest).unwrap();
            fs::write(
                &manifest,
                text.replace("wants \"read:checkout\"", &format!("wants {wants}")),
            )
            .unwrap();
            fs::write(
                self.band.join("state.uze"),
                format!("<script>\n{script}\n</script>\n"),
            )
            .unwrap();
        }

        /// A project nested in the world's checkout, made.
        pub(crate) fn nested(&self) -> PathBuf {
            let nested = self.checkout.join("packages/web");
            fs::create_dir_all(&nested).unwrap();
            fs::write(nested.join("agents.yaml"), "plugins: {}\n").unwrap();
            nested
        }

        /// A runner whose `curl` is a script answering `opened`, status 200.
        // A `/bin/sh` script, which only a Unix runs.
        #[cfg(unix)]
        fn runner_fetching(&self) -> ExtensionRunner {
            let curl = self.scratch.join("curl");
            uze_testkit::process::install_executable(
                &curl,
                b"#!/bin/sh\ncat > /dev/null\nprintf 'opened\\n200'\n",
            );
            ExtensionRunner {
                curl,
                ..ExtensionRunner::confining_through(None)
            }
        }

        /// `relative` of the world's home directory, made.
        pub(crate) fn folder(&self, relative: &str) -> PathBuf {
            let folder = self.scratch.join("home").join(relative);
            fs::create_dir_all(&folder).unwrap();
            folder
        }

        pub(crate) fn state_from(&self, directory: &Path) -> Question {
            Question {
                directory: Some(directory.to_path_buf()),
                ..self.question("state")
            }
        }

        /// Where an extension stands for an agent in `directory`.
        pub(crate) fn stands(&self, directory: &Path) -> ExtensionPlace {
            self.app
                .extensions()
                .place_here_over(directory, |path| extension_checkout(path, &self.around))
                .unwrap()
        }

        /// Where the workspace enables an extension for an agent in
        /// `directory`.
        fn place_here(&self, directory: &Path) -> PathBuf {
            self.stands(directory).root
        }

        pub(crate) fn enabled_in(&self, place: &Path) {
            let extensions = self.app.extensions();
            extensions
                .consent(
                    &self.band(),
                    &extensions.digest(&self.band()).unwrap(),
                    Asker::Operator,
                )
                .unwrap();
            extensions
                .enable(&self.band(), place, Asker::Operator)
                .unwrap();
        }

        fn enabled_everywhere(&self) {
            self.enabled_in(&self.checkout);
            self.app
                .extensions()
                .enable_everywhere(&self.band(), &self.checkout, Asker::Operator)
                .unwrap();
        }

        pub(crate) fn ask(&self, runner: &ExtensionRunner, question: &Question) -> Answer {
            runner.answer_over(&self.app.extensions(), question, |path| {
                extension_checkout(path, &self.around)
            })
        }

        pub(crate) fn enabled(&self) {
            self.enabled_in(&self.checkout);
        }
    }

    impl Drop for World {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.scratch);
        }
    }

    fn data(answer: Answer) -> serde_json::Value {
        match answer {
            Answer::Answered { envelope, .. } => envelope.data,
            other => panic!("not answered: {other:?}"),
        }
    }

    fn withheld(answer: Answer) -> String {
        match answer {
            Answer::Withheld { reason } => reason,
            other => panic!("not withheld: {other:?}"),
        }
    }

    fn not_here(answer: Answer) -> String {
        match answer {
            Answer::NotHere { reason } => reason,
            other => panic!("not said to be absent here: {other:?}"),
        }
    }

    /// A script file edited while the session runs compiles again, and the
    /// script it replaced is let go rather than kept for the session; one
    /// another file still compiles from stays.
    #[test]
    fn an_edited_script_lets_go_of_the_one_it_replaced() {
        let runner = ExtensionRunner::new();
        let band = Identity {
            marketplace: "studio".to_owned(),
            plugin: "gsd".to_owned(),
            id: "gsd-band".to_owned(),
        };
        let compile = |file: &str, bytes: &[u8]| {
            runner
                .compiled(&band, file, uze_core::digest::sha256(bytes), bytes)
                .unwrap();
        };
        let first = b"fn state(input, context) { 1 }";
        let shared = b"fn state(input, context) { 2 }";
        compile("state.uze", first);
        compile("other.uze", shared);
        compile("state.uze", shared);
        compile("state.uze", b"fn state(input, context) { 3 }");

        let cached = |bytes: &[u8]| {
            lock(&runner.scripts)
                .get_or_compile(&uze_core::digest::sha256(bytes), b"not a script (")
                .is_ok()
        };
        assert!(!cached(first), "the script an edit replaced is let go");
        assert!(cached(shared), "one another file compiles from stays");
    }

    #[test]
    fn a_script_answers_only_once_consented_to_and_enabled_in_the_project() {
        let world = World::new("runner-enabled");
        let runner = ExtensionRunner::new();
        let question = world.question("state");

        assert_eq!(withheld(world.ask(&runner, &question)), "needs consent");
        world
            .app
            .extensions()
            .consent(
                &world.band(),
                &world.app.extensions().digest(&world.band()).unwrap(),
                Asker::Operator,
            )
            .unwrap();
        assert_eq!(
            withheld(world.ask(&runner, &question)),
            "needs enabling here"
        );
        assert_eq!(runner.runs(), 0, "nothing ran");

        world
            .app
            .extensions()
            .enable(&world.band(), &world.checkout, Asker::Operator)
            .unwrap();
        assert_eq!(
            data(world.ask(&runner, &question)),
            serde_json::json!({ "lines": 3 })
        );
        assert_eq!(runner.runs(), 1);

        world
            .app
            .extensions()
            .disable(&world.band(), &world.checkout)
            .unwrap();
        assert_eq!(
            withheld(world.ask(&runner, &question)),
            "needs enabling here",
            "a remembered answer is not served once it may not run"
        );
    }

    /// Enabled in every project, an extension answers in a project it was
    /// never named in, and the Extensions screen's Disable takes it from
    /// all of them while keeping what was accepted.
    #[test]
    fn enabled_everywhere_answers_in_any_project_until_disabled_everywhere() {
        let world = World::new("runner-everywhere");
        let extensions = world.app.extensions();
        extensions
            .consent(
                &world.band(),
                &extensions.digest(&world.band()).unwrap(),
                Asker::Operator,
            )
            .unwrap();
        let other = world.scratch.join("other");
        fs::create_dir_all(&other).unwrap();

        let switched = extensions
            .enable_everywhere(&world.band(), &world.checkout, Asker::Operator)
            .unwrap();
        assert!(switched.everywhere && switched.changed);
        assert_eq!(
            extensions.state(&world.band(), &other).unwrap(),
            ExtensionState::Enabled,
            "a project it was never named in"
        );

        extensions
            .disable_everywhere(&world.band(), &world.checkout)
            .unwrap();
        for project in [&world.checkout, &other] {
            assert_eq!(
                extensions.state(&world.band(), project).unwrap(),
                ExtensionState::NeedsEnabling,
                "consent is kept: {}",
                project.display()
            );
        }
    }

    /// One that reaches agents is enabled in the place asked from even when
    /// everywhere is asked for, and a consent that brings an agent grant
    /// takes "everywhere" back (`extension-agent-bridge` D42).
    #[test]
    fn an_extension_that_reaches_agents_is_never_enabled_everywhere() {
        let world = World::new("runner-everywhere-agents");
        let manifest = world.band.join("extension.kdl");
        let plain = fs::read_to_string(&manifest).unwrap();
        let other = world.scratch.join("other");
        fs::create_dir_all(&other).unwrap();
        let extensions = world.app.extensions();
        let consent = |extensions: &crate::application::services::Extensions| {
            extensions
                .consent(
                    &world.band(),
                    &extensions.digest(&world.band()).unwrap(),
                    Asker::Operator,
                )
                .unwrap();
        };

        fs::write(
            &manifest,
            plain.replace(
                "wants \"read:checkout\"",
                "wants \"read:checkout\" \"agent:observe\"",
            ),
        )
        .unwrap();
        consent(&extensions);
        let switched = extensions
            .enable_everywhere(&world.band(), &world.checkout, Asker::Operator)
            .unwrap();
        assert!(!switched.everywhere, "kept to the project asked from");
        assert_eq!(
            extensions.state(&world.band(), &world.checkout).unwrap(),
            ExtensionState::Enabled
        );
        assert_eq!(
            extensions.state(&world.band(), &other).unwrap(),
            ExtensionState::NeedsEnabling
        );

        // Enabled everywhere while it reached no agent, then updated to.
        fs::write(&manifest, &plain).unwrap();
        consent(&extensions);
        extensions
            .enable_everywhere(&world.band(), &world.checkout, Asker::Operator)
            .unwrap();
        fs::write(
            &manifest,
            plain.replace(
                "wants \"read:checkout\"",
                "wants \"read:checkout\" \"agent:observe\"",
            ),
        )
        .unwrap();
        consent(&extensions);
        assert_eq!(
            extensions.state(&world.band(), &other).unwrap(),
            ExtensionState::NeedsEnabling,
            "every project is taken back"
        );
        assert_eq!(
            extensions.state(&world.band(), &world.checkout).unwrap(),
            ExtensionState::Enabled,
            "the project named stays"
        );
    }

    /// The inspector lists every question with its input and how it ended,
    /// and what it costs counts only what ran (D25, D28).
    #[test]
    fn every_question_is_listed_and_only_runs_cost() {
        let world = World::new("runner-account");
        let runner = ExtensionRunner::new();
        let mut question = world.question("state");
        question.input = serde_json::json!({ "phase": "12" });
        withheld(world.ask(&runner, &question));
        world.enabled();
        data(world.ask(&runner, &question));
        data(world.ask(&runner, &question));
        data(world.ask(&runner, &world.question("milestone")));

        let runs = runner.runs_of(&world.band());
        use super::runs::RunOutcome;
        let outcomes: Vec<(&str, &RunOutcome, bool)> = runs
            .iter()
            .map(|run| (run.declaration.as_str(), &run.outcome, run.ran))
            .collect();
        assert_eq!(
            outcomes,
            [
                ("milestone", &RunOutcome::Fixture, false),
                ("state", &RunOutcome::Remembered, false),
                ("state", &RunOutcome::Answered, true),
                (
                    "state",
                    &RunOutcome::Withheld("needs consent".to_owned()),
                    false
                ),
            ]
        );
        assert_eq!(runs[2].input, r#"{"phase":"12"}"#);
        assert_eq!(runs[2].digest.len(), 8);

        let cost = runner.cost_of(&world.band(), std::time::Instant::now());
        assert!(cost.runs_per_minute > 0.0 && cost.runs_per_minute <= 1.0);
        assert!(cost.p95.is_some());
        assert!(cost.remembered_bytes > 0, "the answer it remembers weighs");
        runner.forget(&world.band());
        let forgotten = runner.cost_of(&world.band(), std::time::Instant::now());
        assert_eq!(forgotten.remembered_bytes, 0);
        assert_eq!(runner.runs_of(&world.band()).len(), 4, "the account stays");
    }

    #[test]
    fn two_surfaces_asking_the_same_question_share_one_run() {
        let world = World::new("runner-shared");
        world.enabled();
        let runner = ExtensionRunner::new();
        let question = world.question("state");

        let first = data(world.ask(&runner, &question));
        fs::write(world.checkout.join(".planning/STATE.md"), "changed").unwrap();
        let second = data(world.ask(&runner, &question));
        assert_eq!(first, second, "the session's answer");
        assert_eq!(runner.runs(), 1);

        let mut other = question.clone();
        other.input = serde_json::json!({ "phase": "12" });
        assert_eq!(
            data(world.ask(&runner, &other)),
            serde_json::json!({ "lines": 1 }),
            "another input is another question"
        );
        assert_eq!(runner.runs(), 2);

        let script = world.band.join("state.uze");
        let text = fs::read_to_string(&script).unwrap();
        fs::write(&script, text.replace("lines:", "count:")).unwrap();
        assert_eq!(
            data(world.ask(&runner, &question)),
            serde_json::json!({ "count": 1 }),
            "a save of the extension is a new question"
        );
        assert_eq!(runner.runs(), 3);
    }

    #[test]
    fn an_extension_forgotten_answers_again_and_another_keeps_its_answer() {
        let world = World::new("runner-forget");
        world.enabled();
        let runner = ExtensionRunner::new();
        let question = world.question("state");

        data(world.ask(&runner, &question));
        fs::write(world.checkout.join(".planning/STATE.md"), "changed").unwrap();
        runner.forget(&Identity {
            id: "another".to_owned(),
            ..world.band()
        });
        data(world.ask(&runner, &question));
        assert_eq!(runner.runs(), 1, "another extension's record moved");

        runner.forget(&world.band());
        assert_eq!(
            data(world.ask(&runner, &question)),
            serde_json::json!({ "lines": 1 }),
            "what it allowed changed, so it runs again"
        );
        assert_eq!(runner.runs(), 2);
    }

    #[test]
    fn what_a_session_remembers_of_one_extension_stays_bounded() {
        let world = World::new("runner-bounded");
        world.enabled();
        let runner = ExtensionRunner::new();
        for page in 0..200 {
            let question = Question {
                input: serde_json::json!({ "page": page }),
                ..world.question("state")
            };
            world.ask(&runner, &question);
        }
        assert_eq!(runner.runs(), 200, "each new input ran");
        assert!(
            lock(&runner.answered).len() <= REMEMBERED_PER_EXTENSION,
            "{} remembered",
            lock(&runner.answered).len()
        );
        let newest = Question {
            input: serde_json::json!({ "page": 199 }),
            ..world.question("state")
        };
        world.ask(&runner, &newest);
        assert_eq!(runner.runs(), 200, "the newest answer is still remembered");
    }

    #[test]
    fn a_call_runs_a_function_of_the_component_it_names() {
        let world = World::new("runner-call");
        fs::write(
            world.band.join("state.uze"),
            "<script>\nfn answer(input, context) { #{ data: #{ lines: 0 } } }\n\nfn count(input, context) {\n    #{ data: #{ counted: input.item ?? \"nothing\" } }\n}\n</script>\n",
        )
        .unwrap();
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            format!(
                "{text}\naction \"count\" label=\"Count\" on=\"board\" {{\n    call \"count\" in=\"state.uze\"\n}}\naction \"absent\" label=\"Absent\" on=\"board\" {{\n    call \"absent\" in=\"state.uze\"\n}}\n"
            ),
        )
        .unwrap();
        world.enabled();
        let runner = ExtensionRunner::new();
        let call = |declaration: &str| Question {
            declaration: declaration.to_owned(),
            asking: Asking::Action,
            input: serde_json::json!({ "item": "phase 2" }),
            ..world.question("state")
        };
        assert_eq!(
            data(world.ask(&runner, &call("count"))),
            serde_json::json!({ "counted": "phase 2" })
        );
        assert!(matches!(
            world.ask(&runner, &call("absent")),
            Answer::Failed { reason, .. } if reason.contains("defines no `fn absent(input, context)`")
        ));
    }

    #[test]
    fn a_refresh_runs_again_and_an_action_is_never_remembered() {
        let world = World::new("runner-action");
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            format!("{text}\naction \"count\" label=\"Count\" on=\"board\" {{\n    call \"count\" in=\"state.uze\"\n}}\n"),
        )
        .unwrap();
        // The action counts as the source does, from the same component.
        let state = world.band.join("state.uze");
        let script = fs::read_to_string(&state).unwrap().replace(
            "</script>",
            "\nfn count(input, context) { answer(input, context) }\n</script>",
        );
        fs::write(&state, script).unwrap();
        world.enabled();
        let runner = ExtensionRunner::new();
        let question = world.question("state");
        assert_eq!(
            data(world.ask(&runner, &question)),
            serde_json::json!({ "lines": 3 })
        );

        fs::write(world.checkout.join(".planning/STATE.md"), "one").unwrap();
        let refresh = Question {
            asking: Asking::Refresh,
            ..question.clone()
        };
        assert_eq!(
            data(world.ask(&runner, &refresh)),
            serde_json::json!({ "lines": 1 })
        );
        assert_eq!(
            data(world.ask(&runner, &question)),
            serde_json::json!({ "lines": 1 }),
            "the refreshed answer is the one remembered"
        );
        assert_eq!(runner.runs(), 2);

        let action = Question {
            declaration: "count".to_owned(),
            asking: Asking::Action,
            input: serde_json::json!({ "item": null }),
            ..question.clone()
        };
        world.ask(&runner, &action);
        world.ask(&runner, &action);
        assert_eq!(runner.runs(), 4, "an action runs on every gesture");

        let refresh_action = Question {
            declaration: "refresh".to_owned(),
            ..action.clone()
        };
        assert!(matches!(
            world.ask(&runner, &refresh_action),
            Answer::Failed { reason, .. } if reason.contains("runs nothing the host answers")
        ));
        world
            .app
            .extensions()
            .disable(&world.band(), &world.checkout)
            .unwrap();
        assert_eq!(withheld(world.ask(&runner, &action)), "needs enabling here");
    }

    /// The bytes a script runs from are the load the consent was judged
    /// over: a save under the same grants is recorded as that load's
    /// digest, and the saved script is the one that answers.
    /// The band given a resident source answered by `script`.
    fn with_resident(world: &World, script: &str) {
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap().replace(
            "wants \"read:checkout\"",
            "wants \"read:checkout\" \"resident\"\n\nsource \"game\" {\n    resident \"game.uze\"\n}",
        );
        fs::write(&manifest, text).unwrap();
        fs::write(
            world.band.join("game.uze"),
            format!("<script>\n{script}\n</script>\n"),
        )
        .unwrap();
    }

    fn resident(world: &World, call: ResidentCall, input: serde_json::Value) -> Question {
        Question {
            asking: Asking::Resident(call),
            input,
            ..world.question("game")
        }
    }

    #[test]
    fn a_resident_source_keeps_its_session_until_it_is_stopped() {
        let world = World::new("runner-resident");
        with_resident(
            &world,
            "fn start(context) { this.keys = []; this.checkout = context.checkout; true }
             fn input(input) { this.keys.push(input.key); true }
             fn render(size) { #{ type: \"text\", args: [`${this.keys.len()} ${size.width}`] } }",
        );
        let runner = ExtensionRunner::new();
        let start = resident(&world, ResidentCall::Start, serde_json::json!({}));
        assert!(
            withheld(world.ask(&runner, &start)).contains("consent"),
            "nothing starts before consent"
        );
        world.enabled();
        assert_eq!(data(world.ask(&runner, &start)), serde_json::json!(true));
        assert_eq!(runner.residents(), 1);
        for key in ["up", "left"] {
            let input = resident(
                &world,
                ResidentCall::Input,
                serde_json::json!({ "key": key }),
            );
            assert_eq!(data(world.ask(&runner, &input)), serde_json::json!(true));
        }
        let render = resident(
            &world,
            ResidentCall::Render,
            serde_json::json!({ "width": 30, "height": 8 }),
        );
        assert_eq!(
            data(world.ask(&runner, &render)),
            serde_json::json!({ "type": "text", "args": ["2 30"] })
        );
        let stop = resident(&world, ResidentCall::Stop, serde_json::json!({}));
        assert!(matches!(world.ask(&runner, &stop), Answer::Answered { .. }));
        assert_eq!(runner.residents(), 0);
        assert!(matches!(
            world.ask(&runner, &render),
            Answer::Failed { reason, .. } if reason.contains("not running")
        ));
    }

    #[test]
    fn a_resident_source_past_its_bound_is_stopped_naming_it() {
        let world = World::new("runner-resident-bound");
        with_resident(&world, "fn render(size) { loop {} }");
        world.enabled();
        let runner = ExtensionRunner::new();
        let start = resident(&world, ResidentCall::Start, serde_json::json!({}));
        assert_eq!(data(world.ask(&runner, &start)), serde_json::json!(true));
        let render = resident(&world, ResidentCall::Render, serde_json::json!({}));
        let Answer::Failed { reason, .. } = world.ask(&runner, &render) else {
            panic!("a runaway render fails");
        };
        assert!(
            reason.starts_with("game.uze: the script crossed its"),
            "{reason}"
        );
        assert!(reason.contains("bound"), "{reason}");
        assert_eq!(runner.residents(), 0, "a breach stops the session");
        let source = Question {
            asking: Asking::Source,
            ..world.question("game")
        };
        assert!(
            matches!(world.ask(&runner, &source), Answer::Failed { .. }),
            "a resident source is never answered per question"
        );
    }

    #[test]
    fn what_runs_is_the_load_whose_digest_was_accepted() {
        let world = World::new("runner-digest");
        world.enabled();
        fs::write(
            world.band.join("state.uze"),
            "<script>\nfn answer(input, context) { #{ data: #{ saved: true } } }\n</script>\n",
        )
        .unwrap();
        let runner = ExtensionRunner::new();
        assert_eq!(
            data(world.ask(&runner, &world.question("state"))),
            serde_json::json!({ "saved": true })
        );
        let home = uze_core::UzeHome::at(world.scratch.join("uze"));
        let accepted =
            uze_workspace::extensions::consent::consent(&home, &crate::consent_key(&world.band()))
                .expect("recorded")
                .accepted_digest;
        assert_eq!(accepted, Loaded::read(&world.band).unwrap().digest());
    }

    #[test]
    fn an_update_that_widens_the_grants_runs_nothing_until_consented_to() {
        let world = World::new("runner-widened");
        world.enabled();
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            text.replace(
                "wants \"read:checkout\"",
                "wants \"read:checkout\" \"clipboard\"",
            ),
        )
        .unwrap();
        let runner = ExtensionRunner::new();
        let question = world.question("state");
        assert_eq!(
            withheld(world.ask(&runner, &question)),
            "held: its update wants clipboard, which nobody accepted"
        );
        assert_eq!(runner.runs(), 0, "nothing ran");

        world
            .app
            .extensions()
            .consent(
                &world.band(),
                &world.app.extensions().digest(&world.band()).unwrap(),
                Asker::Operator,
            )
            .unwrap();
        assert_eq!(
            data(world.ask(&runner, &question)),
            serde_json::json!({ "lines": 3 })
        );
    }

    /// Enabled by name in a project, an extension runs neither in a folder
    /// that is none nor with no agent in front.
    #[test]
    fn one_enabled_by_name_elsewhere_needs_enabling_where_there_is_no_repository() {
        let world = World::new("runner-elsewhere");
        world.enabled();
        let runner = ExtensionRunner::new();

        let notes = world.folder("notes");
        assert_eq!(
            withheld(world.ask(&runner, &world.state_from(&notes))),
            "needs enabling here"
        );
        let mut nowhere = world.question("state");
        nowhere.directory = None;
        assert_eq!(
            withheld(world.ask(&runner, &nowhere)),
            "no agent's directory is in front to answer for"
        );
        assert_eq!(runner.runs(), 0);
    }

    const KEEPS_A_COUNT: &str = "fn answer(input, context) {
        let count = (store().count ?? 0) + 1;
        #{ data: #{ count: count }, store: #{ count: count } }
    }";

    /// What reads no file needs no checkout; each folder that is no project
    /// is a place of its own, with its own answer and its own store.
    #[test]
    fn folders_that_are_no_project_answer_apart_from_stores_of_their_own() {
        let world = World::new("runner-folders");
        world.rewritten("\"store\"", KEEPS_A_COUNT);
        world.enabled_everywhere();
        let runner = ExtensionRunner::new();
        let count = |question: &Question| data(world.ask(&runner, question))["count"].clone();

        let notes = world.state_from(&world.folder("notes"));
        let refreshed = Question {
            asking: Asking::Refresh,
            ..notes.clone()
        };
        assert_eq!(count(&notes), 1);
        assert_eq!(count(&refreshed), 2, "its store was kept");
        assert_eq!(count(&notes), 2, "remembered, not run");
        assert_eq!(runner.runs(), 2);

        let other = world.state_from(&world.folder("other"));
        assert_eq!(count(&other), 1, "neither the answer nor the store");
        assert_eq!(count(&notes), 2, "and the first is still remembered");
        assert_eq!(runner.runs(), 3);
    }

    /// Two slots are two checkouts of one project: enabled as one, and each
    /// answered from its own files.
    #[test]
    fn two_slots_of_one_project_keep_separate_answers() {
        let world = World::new("runner-slots");
        uze_testkit::git::commit_everything_in(&world.checkout);
        world.enabled();
        let runner = ExtensionRunner::new();
        let slot = |name: &str, state: &str| {
            let slot = world.checkout.join(".worktrees").join(name);
            uze_testkit::git::isolated_git_in(
                &world.checkout,
                &["worktree", "add", "-q", slot.to_str().unwrap()],
            );
            fs::write(slot.join(".planning/STATE.md"), state).unwrap();
            world.state_from(&slot)
        };
        let (first, second) = (slot("a1", "one"), slot("b2", "one\ntwo"));
        for _ in 0..2 {
            assert_eq!(
                data(world.ask(&runner, &first)),
                serde_json::json!({ "lines": 1 })
            );
            assert_eq!(
                data(world.ask(&runner, &second)),
                serde_json::json!({ "lines": 2 })
            );
        }
        assert_eq!(runner.runs(), 2, "each remembered as its own");
    }

    /// A read says why there is no checkout, whichever way there is none.
    #[test]
    fn a_read_says_why_there_is_no_checkout() {
        let world = World::new("runner-refusals");
        world.enabled_everywhere();
        let notes = world.folder("notes");
        let runner = ExtensionRunner::new();
        assert_eq!(
            not_here(world.ask(&runner, &world.state_from(&notes))),
            format!("{} is not inside a Git checkout", notes.display())
        );

        let home = world.folder("");
        uze_testkit::git::isolated_git_in(&home, &["init", "-q"]);
        assert_eq!(
            not_here(world.ask(&runner, &world.state_from(&home))),
            "your home directory is not a checkout"
        );

        let uze = world.scratch.join("uze");
        uze_testkit::git::isolated_git_in(&uze, &["init", "-q"]);
        assert_eq!(
            not_here(world.ask(&runner, &world.state_from(&uze))),
            format!(
                "{} is UZE's own directory or holds it, and is not a checkout",
                uze.display()
            )
        );
    }

    const READS_IF_IT_CAN: &str = "fn answer(input, context) {
        let read = false;
        try { read_checkout(\"README.md\"); read = true; } catch {}
        #{ data: #{ read: read } }
    }";

    /// A script that copes with the refusal answers, and is asked again
    /// once the folder became a repository.
    #[test]
    fn a_folder_that_becomes_a_repository_is_a_new_question() {
        let world = World::new("runner-becomes");
        world.rewritten("\"read:checkout\"", READS_IF_IT_CAN);
        world.enabled_everywhere();
        let runner = ExtensionRunner::new();
        let notes = world.folder("notes");
        fs::write(notes.join("README.md"), "notes").unwrap();
        let question = world.state_from(&notes);
        assert_eq!(
            data(world.ask(&runner, &question)),
            serde_json::json!({ "read": false })
        );
        uze_testkit::git::isolated_git_in(&notes, &["init", "-q"]);
        assert_eq!(
            data(world.ask(&runner, &question)),
            serde_json::json!({ "read": true })
        );
    }

    /// An action's script fails where the operator sees it, since it may
    /// have done something before it asked for a checkout.
    #[test]
    fn an_action_wanting_a_checkout_fails_where_there_is_none() {
        let world = World::new("runner-action-outside");
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            format!("{text}\naction \"count\" label=\"Count\" on=\"board\" {{\n    call \"count\" in=\"state.uze\"\n}}\n"),
        )
        .unwrap();
        let state = world.band.join("state.uze");
        let script = fs::read_to_string(&state).unwrap().replace(
            "</script>",
            "\nfn count(input, context) { answer(input, context) }\n</script>",
        );
        fs::write(&state, script).unwrap();
        world.enabled_everywhere();
        let action = Question {
            declaration: "count".to_owned(),
            asking: Asking::Action,
            ..world.state_from(&world.folder("notes"))
        };
        assert!(matches!(
            world.ask(&ExtensionRunner::new(), &action),
            Answer::Failed { reason, .. }
                if reason == "this folder is not a Git checkout"
        ));
        let gone = Question {
            directory: Some(world.scratch.join("home/gone")),
            ..action
        };
        assert!(matches!(
            world.ask(&ExtensionRunner::new(), &gone),
            Answer::Failed { reason, .. } if reason == "this folder is not there"
        ));
    }

    /// Everywhere, asked from a folder that is no project, is that folder
    /// alone for one that reaches agents (`extension-anywhere` D8).
    #[test]
    fn one_that_reaches_agents_is_enabled_in_a_plain_folder_alone() {
        let world = World::new("runner-agents-folder");
        let manifest = world.band.join("extension.kdl");
        let reaching = fs::read_to_string(&manifest).unwrap().replace(
            "wants \"read:checkout\"",
            "wants \"read:checkout\" \"agent:observe\"",
        );
        fs::write(&manifest, reaching).unwrap();
        let extensions = world.app.extensions();
        extensions
            .consent(
                &world.band(),
                &extensions.digest(&world.band()).unwrap(),
                Asker::Operator,
            )
            .unwrap();
        let notes = world.place_here(&world.folder("notes"));
        let other = world.place_here(&world.folder("other"));
        let switched = extensions
            .enable_everywhere(&world.band(), &notes, Asker::Operator)
            .unwrap();
        assert!(!switched.everywhere, "kept to the folder asked from");
        assert_eq!(switched.project, notes);
        for (place, state) in [
            (&notes, ExtensionState::Enabled),
            (&other, ExtensionState::NeedsEnabling),
            (&world.checkout, ExtensionState::NeedsEnabling),
        ] {
            assert_eq!(extensions.state(&world.band(), place).unwrap(), state);
        }
    }

    /// Neither a source's program nor one a script asks for is started
    /// without a checkout, and nothing is laid out for it.
    #[test]
    fn a_program_is_not_started_without_a_checkout() {
        let world = World::new("runner-program-outside");
        world.rewritten(
            "\"exec:git\"",
            "fn answer(input, context) { #{ data: run_program(\"git\", [\"--version\"]) } }",
        );
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            format!("{text}\nsource \"version\" {{\n    run \"git\" \"--version\"\n}}\n"),
        )
        .unwrap();
        world.enabled_everywhere();
        let runner = ExtensionRunner::new();
        let notes = world.folder("notes");
        let why = format!("{} is not inside a Git checkout", notes.display());

        let version = Question {
            declaration: "version".to_owned(),
            ..world.state_from(&notes)
        };
        assert_eq!(not_here(world.ask(&runner, &version)), why);
        assert_eq!(runner.runs(), 0, "nothing ran");
        assert_eq!(not_here(world.ask(&runner, &world.state_from(&notes))), why);
        let scratch = world.app.home.extension_scratch_dir("any");
        assert!(
            !scratch.parent().unwrap().exists(),
            "nothing was laid out to run"
        );
        let rehearsed = runner
            .rehearse_over(
                &world.app.home,
                &world.band,
                &world.band(),
                "version",
                &notes,
                |path| extension_checkout(path, &world.around),
            )
            .unwrap();
        assert_eq!(not_here(rehearsed), why);
    }

    /// An action's program fails where the operator sees it.
    #[test]
    fn an_action_running_a_program_fails_without_a_checkout() {
        let world = World::new("runner-action-program-outside");
        world.rewritten("\"exec:git\"", KEEPS_A_COUNT);
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            format!("{text}\naction \"log\" label=\"Log\" on=\"board\" {{\n    run \"git\" \"--version\"\n}}\n"),
        )
        .unwrap();
        world.enabled_everywhere();
        let notes = world.folder("notes");
        let action = Question {
            declaration: "log".to_owned(),
            asking: Asking::Action,
            ..world.state_from(&notes)
        };
        assert_eq!(
            world.ask(&ExtensionRunner::new(), &action),
            failed("this folder is not a Git checkout")
        );
    }

    /// A script that failed for another reason failed, wherever it runs.
    #[test]
    fn a_failure_outside_a_checkout_is_still_a_failure() {
        let world = World::new("runner-fails-outside");
        world.rewritten(
            "\"read:checkout\"",
            "fn answer(input, context) {
                try { read_checkout(\"README.md\") } catch {}
                throw \"the tracker said 401\"
            }",
        );
        world.enabled_everywhere();
        assert!(matches!(
            world.ask(&ExtensionRunner::new(), &world.state_from(&world.folder("notes"))),
            Answer::Failed { reason, .. } if reason.contains("the tracker said 401")
        ));
    }

    /// A running session answers for the directory it started in, and only
    /// while it is enabled there.
    #[test]
    fn a_running_resident_is_held_to_the_place_it_started_in() {
        let world = World::new("runner-resident-place");
        with_resident(
            &world,
            "fn start(context) { true }
             fn render(size) { #{ type: \"text\", args: [\"on\"] } }",
        );
        let notes = world.folder("notes");
        world.enabled_in(&notes);
        let runner = ExtensionRunner::new();
        let from = |directory: &Path, call: ResidentCall| Question {
            directory: Some(directory.to_path_buf()),
            ..resident(&world, call, serde_json::json!({}))
        };
        data(world.ask(&runner, &from(&notes, ResidentCall::Start)));
        data(world.ask(&runner, &from(&notes, ResidentCall::Render)));

        let other = world.folder("other");
        assert!(matches!(
            world.ask(&runner, &from(&other, ResidentCall::Render)),
            Answer::Failed { reason, .. } if reason.contains("is not running")
        ));
        assert_eq!(runner.residents(), 1, "the one in notes still runs");

        world
            .app
            .extensions()
            .disable(&world.band(), &notes)
            .unwrap();
        assert_eq!(
            withheld(world.ask(&runner, &from(&notes, ResidentCall::Render))),
            "needs enabling here"
        );
        assert_eq!(runner.residents(), 0);
    }

    /// A session handed the checkout around its nested project runs only
    /// while the extension is enabled in the project that checkout is of.
    #[test]
    fn a_running_resident_is_held_to_the_project_whose_checkout_it_was_handed() {
        let world = World::new("runner-resident-lender");
        with_resident(
            &world,
            "fn start(context) { true }
             fn render(size) { #{ type: \"text\", args: [read_checkout(\".planning/STATE.md\")] } }",
        );
        let nested = world.nested();
        world.enabled_in(&nested);
        world.enabled_in(&world.checkout);
        let runner = ExtensionRunner::new();
        let from = |call: ResidentCall| Question {
            directory: Some(nested.clone()),
            ..resident(&world, call, serde_json::json!({}))
        };
        data(world.ask(&runner, &from(ResidentCall::Start)));
        data(world.ask(&runner, &from(ResidentCall::Render)));

        world
            .app
            .extensions()
            .disable(&world.band(), &world.checkout)
            .unwrap();
        assert_eq!(
            withheld(world.ask(&runner, &from(ResidentCall::Render))),
            "needs enabling here"
        );
        assert_eq!(runner.residents(), 0);
    }

    /// Enabled at the root alone, a nested project needs enabling; enabled
    /// in the nested project alone, the checkout around it is not handed
    /// over. In the primary checkout and in a slot alike.
    #[test]
    fn a_nested_project_is_judged_alike_in_the_primary_checkout_and_a_slot() {
        for nested_alone in [false, true] {
            let world = World::new("runner-nested-slot");
            let nested = world.nested();
            uze_testkit::git::commit_everything_in(&world.checkout);
            let slot = world.checkout.join(".worktrees/a1");
            let made = ["worktree", "add", "-q", slot.to_str().unwrap()];
            uze_testkit::git::isolated_git_in(&world.checkout, &made);
            world.enabled_in(if nested_alone {
                &nested
            } else {
                &world.checkout
            });
            let runner = ExtensionRunner::new();
            for directory in [nested.clone(), slot.join("packages/web")] {
                let answer = world.ask(&runner, &world.state_from(&directory));
                if nested_alone {
                    let Answer::NotHere { reason } = answer else {
                        panic!("{}: {answer:?}", directory.display());
                    };
                    assert!(reason.contains("not enabled"), "{reason}");
                } else {
                    assert_eq!(withheld(answer), "needs enabling here");
                }
            }
        }
    }

    /// A directory that is gone is no place: what is asked there does not
    /// apply, which is nobody's to answer, and a running session ends.
    #[test]
    fn a_directory_that_is_gone_is_no_place_to_run_in() {
        let world = World::new("runner-gone");
        with_resident(
            &world,
            "fn start(context) { true }
             fn render(size) { #{ type: \"text\", args: [\"on\"] } }",
        );
        let folder = world.folder("notes");
        world.enabled_in(&folder);
        let runner = ExtensionRunner::new();
        let from = |call: ResidentCall| Question {
            directory: Some(folder.clone()),
            ..resident(&world, call, serde_json::json!({}))
        };
        data(world.ask(&runner, &from(ResidentCall::Start)));
        fs::remove_dir_all(&folder).unwrap();
        let gone = Answer::not_here(format!("{} is not there", folder.display()));
        assert_eq!(world.ask(&runner, &world.state_from(&folder)), gone);
        assert_eq!(world.ask(&runner, &from(ResidentCall::Render)), gone);
        assert_eq!(runner.residents(), 0);
        assert_eq!(world.ask(&runner, &from(ResidentCall::Start)), gone);
    }

    /// Only a start finds that a session does not apply where it stands: a
    /// call of one already running fails where the operator sees it.
    #[test]
    fn a_running_resident_wanting_a_checkout_fails_where_there_is_none() {
        for (call, function) in [
            (ResidentCall::Input, "input(input)"),
            (ResidentCall::Event, "event(event)"),
            (ResidentCall::Render, "render(size)"),
        ] {
            let world = World::new("runner-resident-read-late");
            let render = if call == ResidentCall::Render {
                String::new()
            } else {
                "fn render(size) { 1 }".to_owned()
            };
            with_resident(
                &world,
                &format!(
                    "fn start(context) {{ true }}\n{render}\nfn {function} {{ read_checkout(\"README.md\") }}"
                ),
            );
            world.enabled_everywhere();
            let notes = world.folder("notes");
            let runner = ExtensionRunner::new();
            let from = |call: ResidentCall| Question {
                directory: Some(notes.clone()),
                ..resident(&world, call, serde_json::json!({}))
            };
            data(world.ask(&runner, &from(ResidentCall::Start)));
            assert_eq!(
                world.ask(&runner, &from(call)),
                failed("this folder is not a Git checkout"),
                "{call:?}"
            );
            assert_eq!(runner.residents(), 0, "it is closed");
        }
    }

    /// A folder an `agents.yaml` comes to declare a project above is
    /// another place, with a store of its own: what the first one's store
    /// answered is not served in the second.
    #[test]
    fn an_answer_is_not_served_in_another_place_over_the_same_directory() {
        let world = World::new("runner-place-moves");
        world.rewritten("\"store\"", KEEPS_A_COUNT);
        world.enabled_everywhere();
        let notes = world.folder("work/notes");
        let runner = ExtensionRunner::new();
        let question = world.state_from(&notes);
        let again = Question {
            asking: Asking::Refresh,
            ..question.clone()
        };
        data(world.ask(&runner, &question));
        assert_eq!(
            data(world.ask(&runner, &again)),
            serde_json::json!({ "count": 2 })
        );
        fs::write(world.folder("work").join("agents.yaml"), "plugins: {}\n").unwrap();
        assert_eq!(
            data(world.ask(&runner, &question)),
            serde_json::json!({ "count": 1 }),
            "the project's own store, not the folder's"
        );
    }

    /// An extension wanting only hosts answers in a folder that is no
    /// repository.
    // The stand-in `curl` is a `/bin/sh` script, which only a Unix runs.
    #[cfg(unix)]
    #[test]
    fn a_source_that_only_fetches_answers_outside_a_checkout() {
        let world = World::new("runner-fetch-outside");
        world.rewritten("\"net:gitlab.com\"", FETCHES);
        world.enabled_everywhere();
        let runner = world.runner_fetching();
        for (folder, said) in [("notes", "opened"), ("other", "opened")] {
            assert_eq!(
                data(world.ask(&runner, &world.state_from(&world.folder(folder)))),
                serde_json::json!({ "status": 200, "body": said })
            );
        }
    }

    /// In a home directory that is a Git worktree a fetch answers, and a
    /// read says the home directory is not a checkout.
    // The stand-in `curl` is a `/bin/sh` script, which only a Unix runs.
    #[cfg(unix)]
    #[test]
    fn in_a_home_directory_repository_a_fetch_answers_and_a_read_does_not() {
        let world = World::new("runner-fetch-home");
        world.rewritten("\"read:checkout\" \"net:gitlab.com\"", FETCHES);
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            format!("{text}\nsource \"reads\" {{\n    script \"reads.uze\"\n}}\n"),
        )
        .unwrap();
        fs::write(
            world.band.join("reads.uze"),
            "<script>\nfn answer(input, context) { #{ data: read_checkout(\"README.md\") } }\n</script>\n",
        )
        .unwrap();
        world.enabled_everywhere();
        let home = world.folder("");
        fs::write(home.join("README.md"), "mine").unwrap();
        uze_testkit::git::isolated_git_in(&home, &["init", "-q"]);
        let runner = world.runner_fetching();
        assert_eq!(
            data(world.ask(&runner, &world.state_from(&home))),
            serde_json::json!({ "status": 200, "body": "opened" })
        );
        let reads = Question {
            declaration: "reads".to_owned(),
            ..world.state_from(&home)
        };
        assert_eq!(
            not_here(world.ask(&runner, &reads)),
            "your home directory is not a checkout"
        );
    }

    /// A source calling an MCP tool where there is no checkout starts the
    /// server in the delivered copy of the plugin it comes from.
    // The server is a POSIX `sh` stand-in.
    #[cfg(unix)]
    #[test]
    fn a_source_calling_an_mcp_tool_outside_a_checkout_starts_it_in_its_package() {
        let world = World::new("runner-mcp-outside");
        crate::application::extensions::mcp::tracker_installed(&world.scratch, &world.app.home);
        world.rewritten(
            "\"mcp:rtc/where\"",
            "fn answer(input, context) { #{ data: mcp(\"rtc\", \"where\", #{}) } }",
        );
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            format!("{text}\nmcp \"rtc\" plugin=\"tracker@local\"\n"),
        )
        .unwrap();
        world.enabled_everywhere();
        let package = uze_core::store::PackageId::from_marketplace_plugin(
            "local",
            "tracker",
            &world.app.home.plugins_dir(),
        )
        .unwrap();
        let started_in = |directory: &Path| {
            data(world.ask(&ExtensionRunner::new(), &world.state_from(directory)))["cwd"]
                .as_str()
                .map(PathBuf::from)
                .unwrap()
        };
        assert_eq!(
            started_in(&world.folder("notes")),
            world.app.home.delivered_package_dir(&package)
        );
        assert_eq!(started_in(&world.checkout), world.checkout);
    }

    /// A world whose band calls the tool `tool` of the server `rtc` that the
    /// plugin `tracker` delivers, enabled in its checkout.
    // The server is a POSIX `sh` stand-in.
    #[cfg(unix)]
    fn world_calling(label: &str, tool: &str) -> World {
        let world = World::new(label);
        crate::application::extensions::mcp::tracker_installed(&world.scratch, &world.app.home);
        world.rewritten(
            &format!("\"store\" \"mcp:rtc/{tool}\""),
            &format!(
                "fn answer(input, context) {{ #{{ data: mcp(\"rtc\", \"{tool}\", #{{}}) }} }}"
            ),
        );
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            format!("{text}\nmcp \"rtc\" plugin=\"tracker@local\"\n"),
        )
        .unwrap();
        world.enabled();
        world
    }

    // For the tests of the POSIX `sh` stand-in.
    #[cfg(unix)]
    fn asked_afresh(world: &World, runner: &ExtensionRunner) -> Answer {
        world.ask(
            runner,
            &Question {
                asking: Asking::Refresh,
                ..world.question("state")
            },
        )
    }

    /// The process id a stand-in answered as `key`.
    // For the tests of the POSIX `sh` stand-in.
    #[cfg(unix)]
    fn pid_in(answer: Answer, key: &str) -> u32 {
        let data = data(answer);
        data[key]
            .as_u64()
            .unwrap_or_else(|| panic!("no `{key}` in {data}")) as u32
    }

    /// The world's home as another process, a shell's `uze`, opens it.
    // For the tests of the POSIX `sh` stand-in.
    #[cfg(unix)]
    fn another_process(world: &World) -> UzeApplication {
        UzeApplication::new(world.app.home.clone(), Vec::new())
    }

    /// `uze update` in a shell, while the workspace holds the server open:
    /// the next call is answered by the new bytes and the old server ended.
    // The server is a POSIX `sh` stand-in.
    #[cfg(unix)]
    #[test]
    fn an_updated_plugins_server_answers_the_next_call_and_the_old_one_is_ended() {
        use crate::application::extensions::mcp::{ended, tracker_rewritten};
        let world = world_calling("runner-mcp-updated", "sheet");
        let runner = ExtensionRunner::new();
        let old = pid_in(asked_afresh(&world, &runner), "pid");
        assert_eq!(pid_in(asked_afresh(&world, &runner), "pid"), old, "kept");

        tracker_rewritten(&world.scratch);
        another_process(&world)
            .plugins()
            .update("tracker", &crate::AlwaysTrust)
            .unwrap();

        let new = pid_in(asked_afresh(&world, &runner), "updated");
        assert_ne!(new, old);
        assert!(ended(old), "the server of the old bytes");
        assert!(!ended(new));
    }

    /// Nobody has to call it again for the server to go: the workspace's
    /// look at what is installed ends one whose plugin's bytes changed, and
    /// one its extension no longer has a reason to hold. One that has it
    /// stays.
    // The server is a POSIX `sh` stand-in.
    #[cfg(unix)]
    #[test]
    fn a_look_at_what_is_installed_ends_each_server_whose_reason_went() {
        use crate::application::extensions::mcp::{ended, tracker_rewritten};
        type Takes = fn(&World, &UzeApplication);
        /// What the next question is told, once its server went.
        const ANSWERED: &str = "";
        let reasons: [(&str, usize, &str, Takes); 8] = [
            ("disabled", 1, "needs enabling here", |world, app| {
                app.extensions()
                    .disable(&world.band(), &world.checkout)
                    .unwrap();
            }),
            ("switched-off", 1, "no longer allowed here", |world, app| {
                app.extensions()
                    .set_enabled(&crate::consent_key(&world.band()), false)
                    .unwrap();
            }),
            ("consent-forgotten", 1, "needs consent", |_, app| {
                app.extensions().forget_plugin("gsd", "studio").unwrap();
            }),
            ("grant-dropped", 1, ANSWERED, |world, _| {
                fs::write(
                    world.band.join("state.uze"),
                    "<script>\nfn answer(input, context) { #{ data: 1 } }\n</script>\n",
                )
                .unwrap();
                let manifest = world.band.join("extension.kdl");
                let text = fs::read_to_string(&manifest).unwrap();
                fs::write(
                    &manifest,
                    text.replace(" \"mcp:rtc/sheet\"", "")
                        .replace("mcp \"rtc\" plugin=\"tracker@local\"", ""),
                )
                .unwrap();
            }),
            ("held", 1, "held", |world, _| {
                let manifest = world.band.join("extension.kdl");
                let text = fs::read_to_string(&manifest).unwrap();
                fs::write(
                    &manifest,
                    text.replace("wants \"store\"", "wants \"clipboard\" \"store\""),
                )
                .unwrap();
            }),
            (
                "extension-removed",
                1,
                "no installed plugin carries",
                |_, app| {
                    app.plugins().remove("gsd").unwrap();
                },
            ),
            (
                "server-removed",
                2,
                "tracker@local is not installed",
                |_, app| {
                    app.plugins().remove("tracker").unwrap();
                },
            ),
            ("updated", 1, ANSWERED, |world, app| {
                tracker_rewritten(&world.scratch);
                app.plugins()
                    .update("tracker", &crate::AlwaysTrust)
                    .unwrap();
            }),
        ];
        for (reason, looks, told, take) in reasons {
            let world = world_calling(&format!("runner-mcp-{reason}"), "sheet");
            let runner = ExtensionRunner::new();
            let look = || {
                let extensions = world.app.extensions();
                runner.review_servers(&extensions, &extensions.installed());
            };
            let pid = pid_in(asked_afresh(&world, &runner), "pid");
            look();
            assert!(!ended(pid), "{reason}: ended while it had its reason");

            take(&world, &another_process(&world));
            for _ in 1..looks {
                look();
                assert!(!ended(pid), "{reason}: ended for what one look missed");
            }
            look();
            assert!(ended(pid), "{reason}: still running");
            runner.forget(&world.band());
            let said = match asked_afresh(&world, &runner) {
                Answer::Withheld { reason } | Answer::Failed { reason, .. } => reason,
                Answer::Answered { .. } => ANSWERED.to_owned(),
                other => panic!("{reason}: {other:?}"),
            };
            assert_eq!(said.is_empty(), told.is_empty(), "{reason}: {said}");
            assert!(said.contains(told), "{reason}: {said}");
        }
    }

    /// Does `meanwhile` while a call of the world's `hang` waits; answers
    /// the server's process id and what the call answered.
    // For the tests of the POSIX `sh` stand-in.
    #[cfg(unix)]
    fn while_it_hangs(
        world: &World,
        runner: &ExtensionRunner,
        meanwhile: impl FnOnce(),
    ) -> (u32, Answer) {
        let hung = world.checkout.join("hung");
        let answer = std::thread::scope(|scope| {
            let calling = scope.spawn(|| asked_afresh(world, runner));
            while !hung.exists() && !calling.is_finished() {
                std::thread::yield_now();
            }
            meanwhile();
            calling.join().unwrap()
        });
        let pid = fs::read_to_string(&hung).unwrap_or_else(|error| panic!("{error}: {answer:?}"));
        (pid.trim().parse().unwrap(), answer)
    }

    /// Has the `hang` waiting in the world answer. Opened to read as well,
    /// which waits for no reader: one that went fails the call instead.
    // For the tests of the POSIX `sh` stand-in.
    #[cfg(unix)]
    fn let_go(world: &World) {
        use std::io::Write as _;
        fs::File::options()
            .read(true)
            .write(true)
            .open(world.checkout.join("gate"))
            .and_then(|mut gate| gate.write_all(b"go\n"))
            .unwrap();
    }

    /// Runs updates of `tracker` until `inside` was done while one had it
    /// uninstalled: between taking the old bytes away and putting the new.
    // For the tests of the POSIX `sh` stand-in.
    #[cfg(unix)]
    fn inside_an_update(world: &World, inside: impl Fn()) {
        let bulk = world.scratch.join("tracker/bulk");
        fs::create_dir_all(&bulk).unwrap();
        for index in 0..2000 {
            fs::write(bulk.join(index.to_string()), "").unwrap();
        }
        let app = another_process(world);
        let gone = || app.package_by_name("tracker").is_err();
        for _ in 0..50 {
            let seen = std::thread::scope(|scope| {
                let updating = scope.spawn(|| {
                    another_process(world)
                        .plugins()
                        .update("tracker", &crate::AlwaysTrust)
                        .unwrap();
                });
                while !gone() && !updating.is_finished() {
                    std::thread::yield_now();
                }
                if !gone() {
                    return false;
                }
                inside();
                gone()
            });
            if seen {
                return;
            }
        }
        panic!("no update was ever seen midway");
    }

    /// An update takes the plugin away before it puts it back. A look in
    /// between ends nothing: a waiting call is answered, and an idle server
    /// still answers, then and afterwards when its bytes did not change.
    // The server is a POSIX `sh` stand-in.
    #[cfg(unix)]
    #[test]
    fn a_look_midway_through_an_update_ends_no_server() {
        let look = |world: &World, runner: &ExtensionRunner| {
            let extensions = world.app.extensions();
            runner.review_servers(&extensions, &extensions.installed());
        };
        let world = world_calling("runner-mcp-midway", "sheet");
        // The bytes the updates bring are the ones installed.
        inside_an_update(&world, || {});
        let runner = ExtensionRunner::new();
        let pid = pid_in(asked_afresh(&world, &runner), "pid");
        inside_an_update(&world, || {
            assert_eq!(pid_in(asked_afresh(&world, &runner), "pid"), pid);
        });
        look(&world, &runner);
        inside_an_update(&world, || look(&world, &runner));
        look(&world, &runner);
        assert_eq!(pid_in(asked_afresh(&world, &runner), "pid"), pid);

        let world = world_calling("runner-mcp-midway-call", "hang");
        let runner = ExtensionRunner::new();
        let (pid, answer) = while_it_hangs(&world, &runner, || {
            inside_an_update(&world, || {
                for _ in 0..3 {
                    look(&world, &runner);
                }
            });
            let_go(&world);
        });
        assert_eq!(pid_in(answer, "pid"), pid);
    }

    /// An author saves a file half written: the server goes only once two
    /// looks running found the extension unreadable.
    // The server is a POSIX `sh` stand-in.
    #[cfg(unix)]
    #[test]
    fn an_extension_that_does_not_compile_keeps_its_server_for_one_look() {
        use crate::application::extensions::mcp::ended;
        let world = world_calling("runner-mcp-halfway", "sheet");
        let runner = ExtensionRunner::new();
        let look = || {
            let extensions = world.app.extensions();
            runner.review_servers(&extensions, &extensions.installed());
        };
        let manifest = world.band.join("extension.kdl");
        let whole = fs::read_to_string(&manifest).unwrap();
        let pid = pid_in(asked_afresh(&world, &runner), "pid");
        for _ in 0..2 {
            fs::write(&manifest, "protocol {").unwrap();
            look();
            fs::write(&manifest, &whole).unwrap();
            look();
        }
        assert!(!ended(pid), "never two looks running");
        fs::write(&manifest, "protocol {").unwrap();
        look();
        look();
        assert!(ended(pid));
    }

    /// An answer still running holds what it was judged with, so what the
    /// operator allows is read on every call it makes.
    // The server is a POSIX `sh` stand-in.
    #[cfg(unix)]
    #[test]
    fn an_answer_still_running_calls_nothing_once_it_may_not() {
        use crate::application::extensions::mcp::ended;
        type Takes = fn(&World);
        let takes: [(&str, Takes); 3] = [
            ("disabled", |world| {
                let extensions = world.app.extensions();
                extensions.disable(&world.band(), &world.checkout).unwrap();
            }),
            ("switched-off", |world| {
                let key = crate::consent_key(&world.band());
                world.app.extensions().set_enabled(&key, false).unwrap();
            }),
            ("forgotten", |world| {
                world
                    .app
                    .extensions()
                    .forget_plugin("gsd", "studio")
                    .unwrap();
            }),
        ];
        for (how, take) in takes {
            let world = world_calling(&format!("runner-mcp-held-{how}"), "sheet");
            let runner = ExtensionRunner::new();
            let load = world.app.extensions().load_identity(&world.band()).unwrap();
            let judged_in = JudgedIn {
                place: world.checkout.clone(),
                lender: None,
            };
            let mcp = runner.mcp_calls(
                &world.app.home,
                &world.band(),
                &load.compiled.manifest,
                &judged_in,
                Some(world.checkout.clone()),
            );
            let nothing = serde_json::json!({});
            let pid = mcp("rtc", "sheet", &nothing).unwrap()["pid"]
                .as_u64()
                .unwrap() as u32;
            let refused = mcp("rtc", "other", &nothing).unwrap_err().to_string();
            assert!(refused.contains("no longer allowed"), "{how}: {refused}");
            assert!(!ended(pid), "{how}: another tool's refusal ends nothing");

            take(&world);
            let refused = mcp("rtc", "sheet", &nothing).unwrap_err().to_string();
            assert!(refused.contains("no longer allowed"), "{how}: {refused}");
            assert!(ended(pid), "{how}");
        }
    }

    /// The plugin that delivers the server is removed while calls follow one
    /// another with no pause a look could end it in: the call the second
    /// look finds is answered, and the next is refused.
    // The server is a POSIX `sh` stand-in.
    #[cfg(unix)]
    #[test]
    fn a_server_whose_plugin_was_removed_answers_no_call_after_the_one_two_looks_found() {
        use crate::application::extensions::mcp::ended;
        let world = world_calling("runner-mcp-removed-midway", "hang");
        let runner = ExtensionRunner::new();
        let look = || {
            let extensions = world.app.extensions();
            runner.review_servers(&extensions, &extensions.installed());
        };
        let (pid, answer) = while_it_hangs(&world, &runner, || {
            another_process(&world).plugins().remove("tracker").unwrap();
            look();
            look();
            let_go(&world);
        });
        assert_eq!(pid_in(answer, "pid"), pid);
        assert!(ended(pid), "with no look after the call");
        let Answer::Failed { reason, .. } = asked_afresh(&world, &runner) else {
            panic!("answered with its plugin gone");
        };
        assert!(
            reason.contains("tracker@local is not installed"),
            "{reason}"
        );
    }

    /// A project nested in a repository runs its server in the checkout
    /// around it: taking the extension from the one leaves the other's.
    // The server is a POSIX `sh` stand-in.
    #[cfg(unix)]
    #[test]
    fn disabling_in_a_nested_project_leaves_the_server_of_the_project_around_it() {
        use crate::application::extensions::mcp::ended;
        let world = world_calling("runner-mcp-nested", "sheet");
        let nested = world.nested();
        world.enabled_in(&nested);
        let runner = ExtensionRunner::new();
        let pid_from = |directory: &Path| {
            let question = Question {
                asking: Asking::Refresh,
                directory: Some(directory.to_owned()),
                ..world.question("state")
            };
            pid_in(world.ask(&runner, &question), "pid")
        };
        let inside = pid_from(&nested);
        let around = pid_from(&world.checkout);
        assert_ne!(inside, around);

        let extensions = world.app.extensions();
        extensions.disable(&world.band(), &nested).unwrap();
        runner.review_servers(&extensions, &extensions.installed());

        assert!(ended(inside));
        assert_eq!(pid_from(&world.checkout), around);
    }

    /// Which extensions are switched off cannot be read: what runs goes on,
    /// however often it is looked at, and nothing starts.
    // The server is a POSIX `sh` stand-in.
    #[cfg(unix)]
    #[test]
    fn an_unreadable_switch_starts_no_server_and_ends_none() {
        use crate::application::extensions::mcp::ended;
        let world = world_calling("runner-mcp-switch", "sheet");
        let runner = ExtensionRunner::new();
        let look = |runner: &ExtensionRunner| {
            let extensions = world.app.extensions();
            runner.review_servers(&extensions, &extensions.installed());
        };
        let pid = pid_in(asked_afresh(&world, &runner), "pid");
        let config = world.app.home.config_path();
        let whole = fs::read_to_string(&config).unwrap_or_default();
        fs::write(&config, "[extensions").unwrap();
        assert!(world.app.extensions().disabled().is_err());
        for _ in 0..3 {
            look(&runner);
        }
        assert_eq!(pid_in(asked_afresh(&world, &runner), "pid"), pid);
        assert!(matches!(
            asked_afresh(&world, &ExtensionRunner::new()),
            Answer::Failed { .. }
        ));

        let extensions = world.app.extensions();
        extensions.disable(&world.band(), &world.checkout).unwrap();
        look(&runner);
        assert!(ended(pid), "what the operator said is still heard");
        fs::write(&config, whole).unwrap();
    }

    /// An update does not cut a call short: the server of the old bytes
    /// answers what it was asked, and is ended once it has.
    // The server is a POSIX `sh` stand-in.
    #[cfg(unix)]
    #[test]
    fn a_call_waiting_while_its_plugin_is_updated_is_answered_before_its_server_ends() {
        use crate::application::extensions::mcp::{ended, tracker_rewritten};
        let world = world_calling("runner-mcp-updated-midway", "hang");
        let runner = ExtensionRunner::new();
        let look = || {
            let extensions = world.app.extensions();
            runner.review_servers(&extensions, &extensions.installed());
        };
        let (pid, answer) = while_it_hangs(&world, &runner, || {
            tracker_rewritten(&world.scratch);
            another_process(&world)
                .plugins()
                .update("tracker", &crate::AlwaysTrust)
                .unwrap();
            look();
            let_go(&world);
        });
        assert_eq!(pid_in(answer, "pid"), pid);
        look();
        assert!(ended(pid));
    }

    /// A call may wait ten minutes: it does not keep a server its extension
    /// lost, nor one of a workspace that closes, which starts none after.
    // The server is a POSIX `sh` stand-in.
    #[cfg(unix)]
    #[test]
    fn a_server_in_the_middle_of_a_call_is_ended_with_its_reason_and_with_the_workspace() {
        use crate::application::extensions::mcp::ended;
        type Ends = fn(&World, &ExtensionRunner);
        let ends: [(&str, Ends); 2] = [
            ("disabled", |world, runner| {
                let extensions = world.app.extensions();
                extensions.disable(&world.band(), &world.checkout).unwrap();
                runner.review_servers(&extensions, &extensions.installed());
            }),
            ("closed", |world, runner| {
                runner.close();
                let pid = fs::read_to_string(world.checkout.join("hung")).unwrap();
                assert!(ended(pid.trim().parse().unwrap()), "reaped by then");
            }),
        ];
        for (how, end) in ends {
            let world = world_calling(&format!("runner-mcp-hung-{how}"), "hang");
            let runner = ExtensionRunner::new();
            let (pid, answer) = while_it_hangs(&world, &runner, || end(&world, &runner));
            let Answer::Failed { reason, .. } = answer else {
                panic!("{how}: {answer:?}");
            };
            assert!(reason.contains("the server ended"), "{how}: {reason}");
            assert!(ended(pid), "{how}");
        }

        let world = world_calling("runner-mcp-closed", "sheet");
        let runner = ExtensionRunner::new();
        let pid = pid_in(asked_afresh(&world, &runner), "pid");
        runner.close();
        assert!(ended(pid), "an idle one too");
        let Answer::Failed { reason, .. } = asked_afresh(&world, &runner) else {
            panic!("a closing workspace started a server");
        };
        assert!(reason.contains("the workspace is closing"), "{reason}");
    }

    // Used only by the tests of the `/bin/sh` stand-in, which only a Unix runs.
    #[cfg(unix)]
    const FETCHES: &str = "fn answer(input, context) {
        let reply = fetch(\"https://gitlab.com/api/v4/issues\");
        #{ data: #{ status: reply.status, body: reply.body } }
    }";

    const TELLS_WHERE: &str = "fn answer(input, context) {
        #{ data: #{ directory: context.directory, checkout: context.checkout } }
    }";

    #[test]
    fn a_script_is_told_the_directory_and_the_checkout_when_there_is_one() {
        let world = World::new("runner-context");
        world.rewritten("\"store\"", TELLS_WHERE);
        world.enabled_everywhere();
        let runner = ExtensionRunner::new();

        let notes = world.folder("notes");
        assert_eq!(
            data(world.ask(&runner, &world.state_from(&notes))),
            serde_json::json!({ "directory": notes.display().to_string(), "checkout": "" })
        );
        let below = world.checkout.join(".planning");
        assert_eq!(
            data(world.ask(&runner, &world.state_from(&below))),
            serde_json::json!({
                "directory": below.display().to_string(),
                "checkout": world.checkout.display().to_string(),
            })
        );
    }

    /// A resident is told the same, and its read is refused the same way.
    #[test]
    fn a_resident_runs_where_there_is_no_checkout_and_reads_none() {
        let world = World::new("runner-resident-outside");
        with_resident(
            &world,
            "fn start(context) { this.told = `${context.directory}|${context.checkout}`; true }
             fn render(size) { #{ type: \"text\", args: [this.told] } }",
        );
        world.enabled_everywhere();
        let notes = world.folder("notes");
        let runner = ExtensionRunner::new();
        let from = |call: ResidentCall| Question {
            directory: Some(notes.clone()),
            ..resident(&world, call, serde_json::json!({}))
        };
        assert_eq!(
            data(world.ask(&runner, &from(ResidentCall::Start))),
            serde_json::json!(true)
        );
        assert_eq!(
            data(world.ask(&runner, &from(ResidentCall::Render)))["args"],
            serde_json::json!([format!("{}|", notes.display())])
        );

        fs::write(
            world.band.join("game.uze"),
            "<script>\nfn start(context) { read_checkout(\"README.md\"); true }\nfn render(size) { 1 }\n</script>\n",
        )
        .unwrap();
        assert!(
            not_here(world.ask(&runner, &from(ResidentCall::Start)))
                .contains("not inside a Git checkout")
        );
        assert_eq!(runner.residents(), 0);
    }

    /// With a repository in the home directory, a folder under it is its
    /// own place: enabling there by name covers it alone. An `agents.yaml`
    /// makes a project of what is below it, as anywhere.
    #[test]
    fn a_folder_under_a_home_directory_repository_is_its_own_place() {
        let world = World::new("runner-home-repository");
        world.rewritten("\"store\"", KEEPS_A_COUNT);
        let (notes, other) = (world.folder("notes"), world.folder("other"));
        uze_testkit::git::isolated_git_in(&world.folder(""), &["init", "-q"]);

        let place = world.place_here(&notes);
        assert_eq!(place, notes);
        world.enabled_in(&place);
        let runner = ExtensionRunner::new();
        assert_eq!(
            data(world.ask(&runner, &world.state_from(&notes))),
            serde_json::json!({ "count": 1 })
        );
        assert_eq!(
            withheld(world.ask(&runner, &world.state_from(&other))),
            "needs enabling here"
        );
        world.enabled_in(&other);
        assert_eq!(
            data(world.ask(&runner, &world.state_from(&other))),
            serde_json::json!({ "count": 1 }),
            "a store of its own"
        );

        let below = world.folder("declared/docs");
        fs::write(
            world.folder("declared").join("agents.yaml"),
            "plugins: {}\n",
        )
        .unwrap();
        assert_eq!(world.place_here(&below), world.folder("declared"));
    }

    /// A project nested in a checkout is a place of its own. Enabled there
    /// by name, an extension runs, and reads the files around it only once
    /// enabled in the project they belong to.
    #[test]
    fn enabling_in_a_nested_project_does_not_hand_over_the_checkout_around_it() {
        let world = World::new("runner-nested");
        let nested = world.nested();
        world.enabled_in(&nested);
        let runner = ExtensionRunner::new();
        let question = world.state_from(&nested);
        assert!(not_here(world.ask(&runner, &question)).contains("this extension is not enabled"));
        world.enabled_in(&world.checkout);
        assert_eq!(
            data(world.ask(&runner, &question)),
            serde_json::json!({ "lines": 3 })
        );
    }

    #[test]
    fn a_fixture_is_answered_by_the_same_path_without_consent() {
        let world = World::new("runner-fixture");
        let runner = ExtensionRunner::new();
        let mut question = world.question("milestone");
        question.directory = None;

        let milestone = data(world.ask(&runner, &question));
        assert_eq!(milestone["milestone"], "v1.23", "{milestone}");
        assert_eq!(runner.runs(), 0, "a fixture is not a run");
        assert!(matches!(
            world.ask(&runner, &world.question("nothing")),
            Answer::Failed { reason, .. } if reason.contains("no source `nothing`")
        ));
    }

    #[test]
    fn a_picture_is_read_from_the_extension_or_what_its_programs_kept() {
        let world = World::new("runner-media");
        let runner = ExtensionRunner::new();
        let extensions = world.app.extensions();
        fs::write(world.band.join("cat.png"), b"cat").unwrap();
        assert_eq!(
            runner.media(&extensions, &world.band(), "cat.png").unwrap(),
            b"cat"
        );
        let kept = uze_core::UzeHome::at(world.scratch.join("uze"))
            .extension_pictures_dir("gsd@studio", "gsd-band");
        fs::create_dir_all(&kept).unwrap();
        fs::write(kept.join("shot.png"), b"shot").unwrap();
        assert_eq!(
            runner
                .media(&extensions, &world.band(), "scratch:shot.png")
                .unwrap(),
            b"shot"
        );
        for refused in ["scratch:../cat.png", "scratch:notes.txt", "missing.png"] {
            assert!(
                runner.media(&extensions, &world.band(), refused).is_err(),
                "{refused}"
            );
        }
    }

    #[test]
    fn a_failing_script_says_its_bound_and_keeps_its_trace() {
        let world = World::new("runner-failing");
        world.enabled();
        fs::write(
            world.band.join("state.uze"),
            "<script>\nfn answer(input, context) { print(\"looking\"); loop {} }\n</script>\n",
        )
        .unwrap();
        let runner = ExtensionRunner::new();
        // The update wants no new grant, so it is accepted as it is judged.
        match world.ask(&runner, &world.question("state")) {
            Answer::Failed { reason, trace } => {
                assert!(reason.starts_with("state.uze: "), "{reason}");
                assert!(reason.contains("bound"), "{reason}");
                assert_eq!(trace, ["looking"]);
            }
            other => panic!("not failed: {other:?}"),
        }
    }

    #[test]
    fn a_check_rehearses_a_script_without_consent_and_only_a_script() {
        let world = World::new("runner-rehearse");
        let runner = ExtensionRunner::new();
        let rehearse = |source: &str, checkout: &Path| {
            runner.rehearse_over(
                &world.app.home,
                &world.band,
                &world.band(),
                source,
                checkout,
                |path| extension_checkout(path, &world.around),
            )
        };
        assert_eq!(
            data(rehearse("state", &world.checkout).unwrap()),
            serde_json::json!({ "lines": 3 }),
            "nobody consented, and the check still runs it"
        );
        assert!(
            rehearse("milestone", &world.checkout).is_none(),
            "a fixture is no run"
        );
        assert!(rehearse("nothing", &world.checkout).is_none());
        fs::create_dir_all(world.scratch.join("tmp")).unwrap();
        assert!(
            not_here(rehearse("state", &world.scratch.join("tmp")).unwrap())
                .contains("not inside a Git checkout")
        );
    }

    #[test]
    fn a_runner_confines_only_through_a_helper() {
        assert!(ExtensionRunner::confining_through(Some(PathBuf::from("helper"))).confines());
        assert!(!ExtensionRunner::confining_through(None).confines());
    }

    /// Forgetting an extension closes its resident sessions; there is
    /// nothing left to stop, and stopping nothing is no failure.
    #[test]
    fn forgetting_an_extension_closes_its_resident_sessions() {
        let world = World::new("runner-resident-forget");
        with_resident(&world, "fn start(context) { true }\nfn render(size) { 1 }");
        world.enabled();
        let runner = ExtensionRunner::new();
        let start = resident(&world, ResidentCall::Start, serde_json::json!({}));
        assert_eq!(data(world.ask(&runner, &start)), serde_json::json!(true));

        runner.forget(&Identity {
            id: "another".to_owned(),
            ..world.band()
        });
        assert_eq!(runner.residents(), 1, "another extension's forgetting");
        runner.forget(&world.band());
        assert_eq!(runner.residents(), 0);
        let render = resident(&world, ResidentCall::Render, serde_json::json!({}));
        assert!(matches!(
            world.ask(&runner, &render),
            Answer::Failed { reason, .. } if reason.contains("not running")
        ));
        let stop = resident(&world, ResidentCall::Stop, serde_json::json!({}));
        assert!(matches!(world.ask(&runner, &stop), Answer::Answered { .. }));
    }

    /// A picture its programs kept is read no further than the bound and a
    /// byte, so the engine refuses it without holding all of it.
    #[test]
    fn a_kept_picture_is_read_no_further_than_one_past_the_bound() {
        let world = World::new("runner-media-bound");
        let runner = ExtensionRunner::new();
        let kept = world
            .app
            .home
            .extension_pictures_dir("gsd@studio", "gsd-band");
        fs::create_dir_all(&kept).unwrap();
        fs::File::create(kept.join("big.png"))
            .unwrap()
            .set_len(uze_contract::IMAGE_FILE_MAX as u64 + 5)
            .unwrap();
        assert_eq!(
            runner
                .media(&world.app.extensions(), &world.band(), "scratch:big.png")
                .unwrap()
                .len(),
            uze_contract::IMAGE_FILE_MAX + 1
        );
    }

    /// A check is answered for a source the extension declares, and for
    /// nothing it does not.
    #[test]
    fn a_check_through_the_application_answers_a_scripts_source() {
        let world = World::new("runner-rehearse-public");
        let runner = ExtensionRunner::new();
        let extensions = world.app.extensions();
        assert!(
            runner
                .rehearse(
                    &extensions,
                    &world.band,
                    &world.band(),
                    "state",
                    &world.checkout
                )
                .is_some()
        );
        assert!(
            runner
                .rehearse(
                    &extensions,
                    &world.band,
                    &world.band(),
                    "nothing",
                    &world.checkout
                )
                .is_none()
        );
    }

    /// A check keeps nothing: what its script asks to keep is dropped.
    #[test]
    fn a_check_keeps_nothing_its_script_asks_to_keep() {
        let world = World::new("runner-rehearse-store");
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            text.replace(
                "wants \"read:checkout\"",
                "wants \"read:checkout\" \"store\"",
            ),
        )
        .unwrap();
        fs::write(
            world.band.join("state.uze"),
            "<script>\nfn answer(input, context) { #{ data: #{ ok: true }, store: #{ last: 1 } } }\n</script>\n",
        )
        .unwrap();
        let runner = ExtensionRunner::new();
        let answer = runner
            .rehearse_over(
                &world.app.home,
                &world.band,
                &world.band(),
                "state",
                &world.checkout,
                |path| extension_checkout(path, &world.around),
            )
            .unwrap();
        match answer {
            Answer::Answered { envelope, .. } => {
                assert_eq!(envelope.data, serde_json::json!({ "ok": true }));
                assert_eq!(envelope.store, None);
            }
            other => panic!("not answered: {other:?}"),
        }
    }

    /// Where nothing confines programs, a check's script runs none.
    #[test]
    fn a_check_where_nothing_confines_runs_no_program() {
        let world = World::new("runner-rehearse-unconfined");
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            text.replace(
                "wants \"read:checkout\"",
                "wants \"read:checkout\" \"exec:git\"",
            ),
        )
        .unwrap();
        fs::write(
            world.band.join("state.uze"),
            "<script>\nfn answer(input, context) {\n    let ran = run_program(\"git\", [\"--version\"]);\n    #{ data: #{ code: ran.code } }\n}\n</script>\n",
        )
        .unwrap();
        let runner = ExtensionRunner::confining_through(None);
        let answer = runner
            .rehearse_over(
                &world.app.home,
                &world.band,
                &world.band(),
                "state",
                &world.checkout,
                |path| extension_checkout(path, &world.around),
            )
            .unwrap();
        match answer {
            Answer::Failed { reason, .. } => {
                assert!(reason.contains("`git` is not run here"), "{reason}");
            }
            other => panic!("a program ran: {other:?}"),
        }
    }

    /// A source that names its preferences is asked with them as they are
    /// set; one that does not is asked without.
    #[test]
    fn only_a_source_naming_its_preferences_is_asked_with_them() {
        let world = World::new("runner-preferences");
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            format!(
                "{text}\nsource \"tuned\" {{\n    script \"state.uze\"\n    preferences\n}}\n\npreferences {{\n    number \"warn-at\" label=\"Warn at\" default=70 min=1 max=100\n}}\n"
            ),
        )
        .unwrap();
        fs::write(
            world.band.join("state.uze"),
            "<script>\nfn answer(input, context) {\n    let set = input.preferences ?? #{};\n    #{ data: #{ warn: set[\"warn-at\"] ?? \"none\" } }\n}\n</script>\n",
        )
        .unwrap();
        world.enabled();
        world
            .app
            .extensions()
            .set_preference(&world.band(), "warn-at", 40.into())
            .unwrap();
        let runner = ExtensionRunner::new();
        assert_eq!(
            data(world.ask(&runner, &world.question("tuned"))),
            serde_json::json!({ "warn": 40 })
        );
        assert_eq!(
            data(world.ask(&runner, &world.question("state"))),
            serde_json::json!({ "warn": "none" })
        );
    }

    /// A project's store is that project's: another project's answers do
    /// not read it.
    #[test]
    fn a_project_store_is_kept_apart_from_another_projects() {
        let world = World::new("runner-project-store");
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            text.replace(
                "wants \"read:checkout\"",
                "wants \"read:checkout\" \"store\"",
            ),
        )
        .unwrap();
        fs::write(
            world.band.join("state.uze"),
            "<script>\nfn answer(input, context) {\n    let kept = store();\n    #{ data: #{ seen: kept.count ?? 0 }, store: #{ count: 1 } }\n}\n</script>\n",
        )
        .unwrap();
        let other = world.checkout.with_file_name("other");
        fs::create_dir_all(&other).unwrap();
        uze_testkit::git::isolated_git_in(&other, &["init", "-q"]);
        world.enabled();
        let extensions = world.app.extensions();
        extensions
            .enable(&world.band(), &other, Asker::Operator)
            .unwrap();
        let runner = ExtensionRunner::new();
        let ask_in = |checkout: &Path| {
            data(world.ask(
                &runner,
                &Question {
                    directory: Some(checkout.to_path_buf()),
                    ..world.question("state")
                },
            ))
        };
        assert_eq!(ask_in(&world.checkout), serde_json::json!({ "seen": 0 }));
        assert_eq!(ask_in(&other), serde_json::json!({ "seen": 0 }));
    }

    /// What a source answered from files since saved over is let go, and
    /// what it answered other inputs from the same files is kept.
    #[test]
    fn answers_from_files_saved_over_are_let_go() {
        let world = World::new("runner-remember-files");
        world.enabled();
        let runner = ExtensionRunner::new();
        let question = world.question("state");
        let other = Question {
            input: serde_json::json!({ "phase": "1" }),
            ..question.clone()
        };
        data(world.ask(&runner, &question));
        data(world.ask(&runner, &other));
        assert_eq!(lock(&runner.answered).len(), 2, "both inputs remembered");

        let script = world.band.join("state.uze");
        let text = fs::read_to_string(&script).unwrap();
        fs::write(&script, text.replace("lines:", "count:")).unwrap();
        data(world.ask(&runner, &question));
        assert_eq!(
            lock(&runner.answered).len(),
            1,
            "the answers from the files saved over went"
        );
    }

    /// An action that runs a program is judged as any question is: before
    /// consent it is withheld for it.
    #[test]
    fn an_action_running_a_program_waits_for_consent() {
        let world = World::new("runner-action-run");
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            format!(
                "{}\naction \"version\" label=\"Version\" on=\"board\" {{\n    run \"git\" \"--version\"\n}}\n",
                text.replace("wants \"read:checkout\"", "wants \"read:checkout\" \"exec:git\"")
            ),
        )
        .unwrap();
        let runner = ExtensionRunner::new();
        let action = Question {
            declaration: "version".to_owned(),
            asking: Asking::Action,
            ..world.question("state")
        };
        assert_eq!(withheld(world.ask(&runner, &action)), "needs consent");
    }
}
