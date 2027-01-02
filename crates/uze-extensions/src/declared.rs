//! A declared extension: one written in KDL, hosted through the
//! [`Extension`] contract.
//!
//! The engine holds what it was handed (the compiled extension and its
//! sources' data) and the UI state the host keeps for it, and binds the one
//! to the other into a [`View`] or a [`Section`] on demand. It parses
//! nothing: what reaches it was compiled by `uze-core` and read by the host.
//!
//! - `bind`: the binder, compiled view + data + UI state into a node tree.
//! - `action`: what a declared action does once a gesture reaches it.
//! - `value`: how a binding becomes a value (D23).
//! - `trace`: the inspector's account of a build.
//! - `time`: the instant an `Elapsed` counts from.
//! - `events`: what asks a source again beside its surfaces.
//! - `notify`: what an answer asks to tell the operator outside the frame.
//!
//! What a source answers arrives one way: the engine asks the host, through
//! a [`Job`], to answer the source with its input about the checkout the
//! surface showing it is on, and takes the answer only while it is the
//! latest question asked of that source. What an answer says beside its
//! data is applied as it arrives: the sources it names are asked again,
//! its notice is said on the surfaces showing it, its toast is the host's,
//! and its notification and cue are the host's to send, under `notify`
//! and within the extension's rate.
//! A source is also asked again on its `every` while a surface showing it
//! is in view, and for the events its `refresh-on` names, which the host
//! watches because [`Extension::watches`] says so; an event while nothing
//! showing the source is in view is remembered, and asked once one is.

mod action;
mod authoring;
mod bind;
mod compose;

/// Whether `tree`, a composed source's answer, is one the workspace would
/// draw for `manifest`, or the first reason it is not: what `uze agent
/// extension check --run` says of a composed source.
pub fn validate_composed(
    tree: &serde_json::Value,
    manifest: &uze_contract::Manifest,
) -> Result<(), String> {
    compose::compose(tree, manifest, "").map(drop)
}
mod applies;
mod events;
mod fixture_check;
mod input;
mod links;
mod media;
mod notify;
mod resident;
mod time;
mod trace;
mod value;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Instant;

use uze_contract::{Answer, Asking, Clean, CompiledExtension, CompiledView, Question, SurfaceDecl};

use crate::contract::{
    Checkout, CheckoutEvent, Extension, Gesture, Job, Opaque, Opening, Outcome, Pass, SurfaceInfo,
    SurfaceSlot,
};
use crate::view::{
    Command, Content, ContentRows, Layout, NodeAct, Role, ScrollDirection, ScrollTarget, Section,
    Sight, Size, Sought, Span, View, ViewHit,
};
use action::{ActionAnswer, Pending, Queued};
pub use action::{COPY_UNASKED_MAX, RECORDED_MAX};
pub use applies::RECHECK as APPLIES_RECHECK;
pub use authoring::fake_agents;
pub use bind::NODE_CAP;
use bind::{Act, Built, LAST_LIST};
pub use events::COALESCE;
pub use fixture_check::{FixtureGap, Gap, TAB_COMBINATIONS_MAX, fixture_gaps};
pub use input::FIELD_MAX;
pub use links::Page;
pub use media::{IMAGE_FILE_MAX, MEDIA_BYTES_MAX};
pub use notify::{INTERVAL as NOTIFY_INTERVAL, PER_HOUR as NOTIFY_PER_HOUR};
pub use resident::{INPUT_QUEUED, RENDERS_PER_SECOND};
pub use trace::{Absence, DataState, NO_ROOM, Trace, TraceEntry, TraceNode};

/// What a source answered: its data, or why there is none.
pub type SourceData = Result<serde_json::Value, String>;

/// What a press on a link is recorded as: it is an `open-url` written where
/// the text is, and has no name of its own.
pub const LINK_PRESSED: &str = "open-url";

/// A gesture that reached an action or a link, kept for the inspector: one the
/// manifest declares ran (or was asked about), one it does not ran nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordedAction {
    pub surface: String,
    pub action: String,
    /// The `item` the action received, as the data holds it: whoever
    /// draws it cleans it first, as every other string.
    pub item: serde_json::Value,
    /// Whether the manifest declares it, so it ran.
    pub declared: bool,
    /// The page it was to open, for one that opens one.
    pub opens: Option<uze_contract::WebAddress>,
}

/// The item a surface's selection stood on when it was taken, and what
/// it was taken under: a change of either takes it again.
#[derive(Clone, Debug)]
struct Chosen {
    row: usize,
    gestures: BTreeMap<String, String>,
    item: serde_json::Value,
}

pub struct DeclaredExtension {
    compiled: CompiledExtension,
    /// Bumped by [`DeclaredExtension::replace`], so a build of the old
    /// compile is never served for the new one.
    generation: u64,
    /// By source id.
    data: BTreeMap<String, SourceData>,
    /// Why a source has no data, when the host would not ask it: it needs
    /// consent or enabling, or its checkout is not one it may read. By
    /// source id, and said on the surface in place of the data.
    withheld: BTreeMap<String, String>,
    /// The sources that do not apply where they were asked, by source and
    /// directory.
    not_here: applies::Absent,
    /// A digest of each source's data, taken once when it arrives rather
    /// than on every frame that asks whether it changed.
    digests: BTreeMap<String, u64>,
    /// The directory each source's data was answered for, by source id;
    /// none for data asked of no source there (a fixture, events, agents).
    answered_for: BTreeMap<String, PathBuf>,
    /// The directory of the agent in front, which a section and a drawer are
    /// about.
    in_front: Option<PathBuf>,
    /// The sites it may open a page of, as the host handed them over; none
    /// until it has.
    sites: BTreeSet<String>,
    /// The directory each open view is about, by surface.
    opened: BTreeMap<String, PathBuf>,
    /// The latest question asked of each source, by source id.
    asked: BTreeMap<String, Asked>,
    /// Sources a refresh asked again, which the next question asks past
    /// any answer the host remembers.
    stale: BTreeSet<String>,
    /// Of those, the ones another source's answer asked again.
    refreshed_by_answer: BTreeSet<String>,
    /// The action a question stands on, waiting for its answer.
    pending: Option<Pending>,
    /// Actions' scripts to hand to the host, in the order pressed.
    queued: Vec<Queued>,
    /// What the last answer said on each surface, by surface.
    notices: BTreeMap<String, Span>,
    /// The host's clock at its last pass, which a question is stamped
    /// with; `None` until a host counts time.
    now: Option<Instant>,
    /// When each source's answer last changed, on the host's clock: what a
    /// click on a composed surface is held back by.
    laid_out: BTreeMap<String, Instant>,
    /// The events waiting for the sources they ask again.
    delivery: events::Delivery,
    /// The workspace's agents as last handed over, for `agents` sources.
    agents: serde_json::Value,
    /// Prompts its agent events sent, waiting for the host to take.
    unattended: Vec<crate::contract::AgentRequest>,
    /// Notifications let through, waiting for the host to take.
    outgoing: Vec<crate::contract::Notify>,
    /// How many notifications went out lately, and how many were held back.
    rate: notify::Rate,
    /// The number of the last question each source answered.
    answered: BTreeMap<String, u64>,
    /// The events this extension saw, newest first, at most
    /// [`uze_contract::EVENTS_MAX`]: what an `events` source answers.
    log: std::collections::VecDeque<serde_json::Value>,
    /// Events gathered for their window to close.
    window: events::Window,
    /// Sources an event or their `every` asked again, asked once a surface
    /// showing them is in view.
    due: BTreeSet<String>,
    /// The surfaces in view at the host's last pass; `None` until a host
    /// passes, when every build counts as drawn.
    in_view: Option<Vec<String>>,
    /// How many questions were asked, numbering each.
    questions: u64,
    /// The row selected in each surface's first list and its item as it was
    /// drawn when the operator chose it: what a source's input reads, so
    /// an answer renaming that row never feeds the next question.
    chosen: BTreeMap<String, Chosen>,
    /// `ui.<id>` values, by surface then id.
    ui: BTreeMap<String, BTreeMap<String, String>>,
    /// Where the keys are on each surface. Behind a cell because a build and
    /// a frame each say what of it still stands, through `&self`.
    keys: RefCell<BTreeMap<String, input::Keys>>,
    /// The first row shown, by surface. Behind a cell because bringing the
    /// chosen row into sight is settled while drawing, through `&self`.
    scroll: RefCell<BTreeMap<String, usize>>,
    /// The surfaces whose chosen row an arrow just moved, which their next
    /// frame brings into sight.
    seeking: RefCell<BTreeSet<String>>,
    /// The rows each surface's content was last drawn in. Behind a cell
    /// because the host tells it while drawing, through `&self`.
    rows: RefCell<BTreeMap<String, ContentRows>>,
    /// The nodes of each surface's header its last frame had no room for.
    left_out: RefCell<BTreeMap<String, Vec<usize>>>,
    locale: String,
    /// The operator's preferences, each admitted against its declaration:
    /// what `{pref.<name>}` reads.
    preferences: serde_json::Value,
    recorded: Vec<RecordedAction>,
    /// The resident sources' sessions, by source id.
    residents: BTreeMap<String, resident::Session>,
    /// Sessions closed since the last jobs: their `Stop`s to send, with
    /// the checkout and number each was opened with.
    closing: Vec<(String, PathBuf, u64)>,
    /// How many times a view was drawn, which a render waits on: at most
    /// one per frame.
    frames: std::cell::Cell<u64>,
    /// The last build of each surface. Behind a cell because drawing asks
    /// through `&self`; the contract needs `Send`, never `Sync`.
    memo: RefCell<BTreeMap<String, Memo>>,
    /// How many builds have run, so the inspector can say what drawing
    /// costs and a test can tell a served build from a fresh one.
    builds: std::cell::Cell<u64>,
    /// The pictures its views name, read one at a time.
    media: media::Shelf,
    /// Whether each checkout has each path an `applies-when` names.
    markers: applies::Markers,
    /// Whether every path `applies-when` names is taken as there: a test
    /// draws a surface on no checkout at all.
    every_path_there: bool,
    /// What the author of a linked extension did to it from the inspector.
    authoring: authoring::Authoring,
}

/// A question asked of a source: for an agent in which directory, with which input,
/// and its number, which the answer carries back.
#[derive(Clone, Debug, PartialEq)]
struct Asked {
    directory: PathBuf,
    input: serde_json::Value,
    number: u64,
    /// When it was asked, on the host's clock: what `every` counts from.
    at: Option<Instant>,
    /// A refresh asked by another source's answer: its own answer asks
    /// nothing again, so two sources cannot keep asking each other.
    by_answer: bool,
}

/// The host's answer to the question numbered `number` of `source`.
struct SourceAnswer {
    source: String,
    number: u64,
    answer: Answer,
}

/// What a surface says until its source first answers.
const WAITING: &str = "Waiting for data";

/// How long what has just come under the pointer or the keys is not yet what
/// they were aimed at: after a composed answer changed, a click on its
/// surface is ignored.
pub const RELAYOUT_GUARD: std::time::Duration = std::time::Duration::from_millis(300);

/// What a source's job answers when its thread stopped before answering.
const STOPPED: &str = "the question stopped before it was answered";

/// What a build depends on. The same key is the same tree, so a frame that
/// changed nothing costs a comparison.
#[derive(Clone, Debug, PartialEq)]
struct MemoKey {
    generation: u64,
    /// The shelf's, so a picture read since is drawn.
    media: u64,
    digest: Option<u64>,
    /// Why its source does not apply where the surface stands.
    not_here: Option<String>,
    space: Size,
    ui: BTreeMap<String, String>,
}

struct Memo {
    key: MemoKey,
    built: Built,
}

/// Where the viewer was on a surface: its UI state and scroll.
struct Place {
    ui: BTreeMap<String, String>,
    scroll: usize,
}

/// What outlives every surface: the actions pressed so far.
struct Memory {
    recorded: Vec<RecordedAction>,
}

impl DeclaredExtension {
    pub fn new(compiled: CompiledExtension, locale: impl Into<String>) -> Self {
        let mut extension = Self::unanswered(compiled, locale);
        extension.answer_event_sources();
        extension
    }

    fn unanswered(compiled: CompiledExtension, locale: impl Into<String>) -> Self {
        // The host hands the operator's over once it has read them; until
        // then, and in a check, which has none, a view reads the defaults.
        let preferences = admitted(&compiled.manifest, &serde_json::Value::Null);
        Self {
            compiled,
            generation: 0,
            data: BTreeMap::new(),
            withheld: BTreeMap::new(),
            not_here: applies::Absent::default(),
            digests: BTreeMap::new(),
            answered_for: BTreeMap::new(),
            in_front: None,
            sites: BTreeSet::new(),
            opened: BTreeMap::new(),
            asked: BTreeMap::new(),
            stale: BTreeSet::new(),
            refreshed_by_answer: BTreeSet::new(),
            pending: None,
            queued: Vec::new(),
            notices: BTreeMap::new(),
            now: None,
            answered: BTreeMap::new(),
            // Nothing handed yet, so the first list, even an empty one,
            // reaches the sources.
            agents: serde_json::Value::Null,
            unattended: Vec::new(),
            outgoing: Vec::new(),
            rate: notify::Rate::default(),
            delivery: events::Delivery::default(),
            log: std::collections::VecDeque::new(),
            laid_out: BTreeMap::new(),
            window: events::Window::default(),
            due: BTreeSet::new(),
            in_view: None,
            questions: 0,
            chosen: BTreeMap::new(),
            ui: BTreeMap::new(),
            keys: RefCell::default(),
            scroll: RefCell::default(),
            seeking: RefCell::default(),
            rows: RefCell::default(),
            left_out: RefCell::default(),
            locale: locale.into(),
            preferences,
            recorded: Vec::new(),
            residents: BTreeMap::new(),
            closing: Vec::new(),
            frames: std::cell::Cell::new(0),
            memo: RefCell::default(),
            builds: std::cell::Cell::new(0),
            media: media::Shelf::default(),
            markers: applies::Markers::default(),
            every_path_there: false,
            authoring: authoring::Authoring::default(),
        }
    }

    pub fn compiled(&self) -> &CompiledExtension {
        &self.compiled
    }

    /// A newer compile of the same extension, such as after a linked
    /// extension was saved. UI state is kept where its ids still exist.
    /// Every source shown is asked again, since what answers it may have
    /// changed.
    pub fn replace(&mut self, compiled: CompiledExtension) {
        self.compiled = compiled;
        self.generation += 1;
        self.close_residents();
        self.answer_event_sources();
        self.memo.get_mut().clear();
        self.media.clear();
        self.asked.clear();
        self.not_here.clear();
        self.chosen.clear();
        self.keys.get_mut().clear();
        let surfaces: Vec<String> = self.ui.keys().cloned().collect();
        for surface in surfaces {
            let ids = self
                .compiled
                .view_of(&surface)
                .map(bind::declared_ids)
                .unwrap_or_default();
            if let Some(ui) = self.ui.get_mut(&surface) {
                ui.retain(|id, _| ids.contains(id));
            }
        }
    }

    /// What the operator allowed it changed: consent, or enabling or
    /// disabling it in a project. Every source shown is asked again, and a
    /// reason it was withheld for no longer stands, so it waits for the
    /// new answer instead of saying the old one.
    pub fn reconsider(&mut self) {
        self.asked.clear();
        self.not_here.clear();
        self.close_residents();
        for source in std::mem::take(&mut self.withheld).into_keys() {
            self.digests.remove(&source);
        }
    }

    /// Takes every path a surface's or a source's `applies-when` names as
    /// held by the checkout: what a test draws is the surface given its
    /// data, on no checkout to ask about.
    pub fn assume_every_path_there(&mut self) {
        self.every_path_there = true;
    }

    pub fn set_data(&mut self, source: impl Into<String>, data: SourceData) {
        let source = source.into();
        self.withheld.remove(&source);
        self.answered_for.remove(&source);
        let digest = digest(&data);
        if self.digests.insert(source.clone(), digest) != Some(digest)
            && let Some(now) = self.now
        {
            self.laid_out.insert(source.clone(), now);
        }
        self.data.insert(source, data);
    }

    /// Whether a click, or Enter on a row, on `surface` lands within [`RELAYOUT_GUARD`] of its
    /// composed source answering a new tree: what was under the pointer
    /// may not be what the operator aimed at (D15).
    fn just_laid_out(&self, surface: &str) -> bool {
        let Some(decl) = self.compiled.manifest.surface(surface) else {
            return false;
        };
        let composed = self
            .compiled
            .manifest
            .source(&decl.source)
            .is_some_and(|source| source.output == uze_contract::Output::View);
        composed
            && self
                .laid_out
                .get(&decl.source)
                .zip(self.now)
                .is_some_and(|(at, now)| now.saturating_duration_since(*at) < RELAYOUT_GUARD)
    }

    /// `source` has no data because the host would not ask it, and
    /// `reason` says why.
    fn withhold(&mut self, source: String, reason: String) {
        self.data.remove(&source);
        self.digests
            .insert(source.clone(), digest(&Err(format!("withheld: {reason}"))));
        self.withheld.insert(source, reason);
    }

    /// Why `source` has no data, when the host would not ask it.
    pub fn withheld(&self, source: &str) -> Option<&str> {
        self.withheld.get(source).map(String::as_str)
    }

    /// Every directory a surface of it is about now: what each open one was
    /// opened on, and the one in front.
    pub fn directories(&self) -> impl Iterator<Item = &Path> {
        self.opened
            .values()
            .chain(self.in_front.as_ref())
            .map(PathBuf::as_path)
    }

    /// Each source a surface shows now, with the directory it is about: an
    /// open view's first, then the sections' and drawers' for the agent in
    /// front. A source shown for two directories at once is asked
    /// about the first, so the two never take turns asking.
    fn shown_sources(&self) -> Vec<(String, PathBuf, String)> {
        let surfaces = &self.compiled.manifest.surfaces;
        let opened = surfaces
            .iter()
            .filter_map(|surface| Some((surface, self.opened.get(&surface.id)?.clone())));
        let in_front = surfaces
            .iter()
            .filter(|surface| surface.slot != uze_contract::Slot::View)
            .filter_map(|surface| Some((surface, self.in_front.clone()?)));
        let mut shown: Vec<(String, PathBuf, String)> = Vec::new();
        for (surface, directory) in opened.chain(in_front) {
            if !shown.iter().any(|(source, ..)| *source == surface.source) {
                shown.push((surface.source.clone(), directory, surface.id.clone()));
            }
        }
        shown
    }

    /// The input `source` is asked with on `surface`: what it declares,
    /// each `{field}` resolved as a view's text is (D23), against the item
    /// chosen there, `ui.*` and `context.*`. A lone reference keeps its
    /// type; one to nothing is `null`.
    fn input_of(&self, source: &str, surface: &str) -> serde_json::Value {
        let Some(declared) = self.compiled.manifest.source(source) else {
            return serde_json::Value::Object(serde_json::Map::new());
        };
        let chosen = self
            .chosen
            .get(surface)
            .map(|chosen| chosen.item.clone())
            .unwrap_or_default();
        let item = action::template_scope(&chosen);
        serde_json::Value::Object(
            declared
                .input
                .iter()
                .map(|(name, template)| {
                    let value = self.bind_template(surface, template, &item);
                    (name.clone(), value)
                })
                .collect(),
        )
    }

    /// `template` bound against `scope` as an item, with `surface`'s UI
    /// state and lookups. Text that is not a template is itself.
    fn bind_template(
        &self,
        surface: &str,
        template: &str,
        scope: &serde_json::Value,
    ) -> serde_json::Value {
        let Ok(parts) = uze_contract::binding::parse_text(template) else {
            return serde_json::Value::String(template.to_owned());
        };
        let binding = uze_contract::binding::binding_of(parts);
        let view = self.declaration(surface).map(|(_, view)| view);
        let ui = view
            .map(|view| bind::effective_ui(view, self.ui.get(surface)))
            .unwrap_or_default();
        let context = serde_json::json!({
            "checkout": self
                .directory_of(surface)
                .map(|directory| directory.display().to_string()),
            "slot": self
                .compiled
                .manifest
                .surface(surface)
                .map(|decl| decl.slot.name()),
            "locale": self.locale,
        });
        let env = value::Env {
            ui: &ui,
            context: &context,
            lookups: view.map_or(&[], |view| view.lookups.as_slice()),
            locale: &self.locale,
            preferences: &self.preferences,
        };
        env.bind(&[scope], &binding)
            .map(std::borrow::Cow::into_owned)
            .unwrap_or(serde_json::Value::Null)
    }

    /// `template` resolved to text against `scope`, an action's item with
    /// what it reads beside it.
    fn resolve_scoped(&self, surface: &str, template: &str, scope: &serde_json::Value) -> String {
        value::scalar_text(&self.bind_template(surface, template, scope))
    }

    /// The item of the row selected in `surface`'s first list or table that
    /// chooses, at its last build; `None` when nothing is selected, and
    /// `null` for a row drawn from no item.
    fn selected_item(&self, surface: &str) -> Option<serde_json::Value> {
        let space = self.last_space(surface);
        let first = self.first_act(surface, space, |act| matches!(act, Act::Rows { .. }));
        match first {
            Some(Act::Rows {
                selected: Some(row),
                items,
                ..
            }) => Some(items.get(row).cloned().unwrap_or_default()),
            _ => None,
        }
    }

    /// Takes the item of the row selected in `surface`'s first list or table
    /// that chooses, when the selection moved to another row, or a gesture (a
    /// filter typed, a choice) may have put another item under it, since it
    /// was last taken; never because an answer redrew the row under it: a
    /// source reading the selection of its own list would otherwise ask again
    /// on each of its answers. Rows still answered for another directory give
    /// none.
    fn capture_selection(&mut self, surface: &str) {
        if self.rows_of_another_directory(surface) {
            self.chosen.remove(surface);
            return;
        }
        let space = self.last_space(surface);
        // The row and its item only: the list itself is not copied each pass.
        let selected = self
            .with_built(surface, space, |built| {
                match built
                    .acts
                    .values()
                    .find(|act| matches!(act, Act::Rows { .. }))
                {
                    Some(Act::Rows {
                        selected: Some(row),
                        items,
                        ..
                    }) => Some((*row, items.get(*row).cloned())),
                    _ => None,
                }
            })
            .flatten();
        let Some((row, item)) = selected else {
            self.chosen.remove(surface);
            return;
        };
        let gestures = self.ui.get(surface).cloned().unwrap_or_default();
        let taken = self.chosen.get(surface);
        if taken.is_none_or(|chosen| chosen.row != row || chosen.gestures != gestures) {
            let item = item.unwrap_or_default();
            self.chosen.insert(
                surface.to_owned(),
                Chosen {
                    row,
                    gestures,
                    item,
                },
            );
        }
    }

    /// The pictures the surfaces in view at the last pass draw. A build
    /// out of view that names one is let go, so a folded section, a closed
    /// drawer or a hidden band or overlay holds nothing against the budget;
    /// one naming none is kept, so a surface drawn folded is not rebuilt.
    fn pictures_in_view(&mut self) -> BTreeSet<media::MediaKey> {
        let memo = self.memo.get_mut();
        if let Some(in_view) = &self.in_view {
            memo.retain(|surface, memo| in_view.contains(surface) || memo.built.media.is_empty());
        }
        memo.values()
            .flat_map(|memo| memo.built.media.iter().cloned())
            .collect()
    }

    /// What a surface is called where it is named.
    fn surface_title(&self, surface: &str) -> String {
        match self.compiled.manifest.surface(surface) {
            Some(decl) => self.title(decl),
            None => Clean::label(surface).into_string(),
        }
    }

    /// The job asking `source` for `directory`, numbered so its answer is
    /// taken only while it is the latest.
    fn ask(
        &mut self,
        source: String,
        directory: PathBuf,
        input: serde_json::Value,
        asking: Asking,
        by_answer: bool,
    ) -> Job {
        self.questions += 1;
        let number = self.questions;
        self.asked.insert(
            source.clone(),
            Asked {
                directory: directory.clone(),
                input: input.clone(),
                number,
                at: self.now,
                by_answer,
            },
        );
        // What asked it again rides with the question and is no part of
        // what the question is remembered by: the next frame's input has no
        // event, and is the same question.
        let mut input = input;
        if matches!(asking, Asking::Refresh)
            && let Some(event) = self.delivery.take(&source)
            && let serde_json::Value::Object(fields) = &mut input
        {
            fields.insert("event".to_owned(), event);
        }
        let question = Question {
            identity: self.compiled.identity.clone(),
            declaration: source.clone(),
            asking,
            input,
            directory: Some(directory),
        };
        let stopped = source.clone();
        Job {
            run: Box::new(move |host| {
                Opaque::new(SourceAnswer {
                    source,
                    number,
                    answer: host.answer(question),
                })
            }),
            fallback: Box::new(move || {
                Opaque::new(SourceAnswer {
                    source: stopped,
                    number,
                    answer: Answer::Failed {
                        reason: STOPPED.to_owned(),
                        trace: Vec::new(),
                    },
                })
            }),
        }
    }

    /// The sources shown on a surface in `visible`.
    fn sources_in_view(&self, visible: &[String]) -> BTreeSet<String> {
        self.compiled
            .manifest
            .surfaces
            .iter()
            .filter(|surface| visible.contains(&surface.id))
            .map(|surface| surface.source.clone())
            .collect()
    }

    /// Whether `source`'s `every` has passed since it was last asked.
    fn every_passed(&self, source: &str, now: Instant) -> bool {
        let every = self
            .compiled
            .manifest
            .source(source)
            .and_then(|declared| declared.every);
        let asked = self.asked.get(source).and_then(|asked| asked.at);
        matches!((every, asked), (Some(every), Some(at)) if now.saturating_duration_since(at) >= every)
    }

    /// Gathers each shown source that `happened` is a reason for, where it
    /// is shown.
    fn gather(&mut self, happened: &CheckoutEvent, now: Instant) {
        self.gather_value(happened, events::event_value(happened), now);
    }

    /// [`Self::gather`], with what the sources are asked with as `event`.
    fn gather_value(&mut self, happened: &CheckoutEvent, event: serde_json::Value, now: Instant) {
        self.log.push_front(event.clone());
        self.log.truncate(usize::from(uze_contract::EVENTS_MAX));
        for (source, directory, _) in self.shown_sources() {
            let Some(declared) = self.compiled.manifest.source(&source) else {
                continue;
            };
            let reason = directory == happened.checkout
                && declared
                    .refresh_on
                    .iter()
                    .any(|declared| events::is_reason(declared, &happened.event));
            if reason {
                let each = declared.deliver == uze_contract::Deliver::Each;
                self.delivery.keep(&source, event.clone(), each);
                self.window.add(source, now);
            }
        }
        self.answer_event_sources();
    }

    /// What the workspace's agents did: logged, handed to each source whose
    /// `refresh-on` names it (on any checkout: an agent is the workspace's,
    /// not the surface's), and the unattended prompts it sends queued for
    /// the host, each aimed at the agent that did it.
    fn take_agent_events(&mut self, happened: &[crate::contract::AgentHappened], now: Instant) {
        for event in happened {
            let mut value = serde_json::json!({
                "name": event.event.name(),
                "agent": event.agent,
                "harness": event.harness,
                "checkout": event.checkout.display().to_string(),
            });
            if let (serde_json::Value::Object(fields), serde_json::Value::Object(detail)) =
                (&mut value, &event.detail)
            {
                for (key, detail) in detail {
                    fields.entry(key.clone()).or_insert_with(|| detail.clone());
                }
            }
            self.log.push_front(value.clone());
            let named = uze_contract::EventName::Agent(event.event);
            let reasons: Vec<(String, bool)> = self
                .compiled
                .manifest
                .sources
                .iter()
                .filter(|source| source.refresh_on.contains(&named))
                .map(|source| {
                    (
                        source.id.clone(),
                        source.deliver == uze_contract::Deliver::Each,
                    )
                })
                .collect();
            for (source, each) in reasons {
                self.delivery.keep(&source, value.clone(), each);
                self.window.add(source, now);
            }
            let prompts: Vec<crate::contract::AgentRequest> = self
                .compiled
                .manifest
                .actions
                .iter()
                .filter_map(|action| match &action.does {
                    uze_contract::Does::AgentPrompt {
                        prompt,
                        auto: Some(auto),
                        ..
                    } if auto.on == event.event => Some(crate::contract::AgentRequest {
                        what: match prompt {
                            uze_contract::PromptText::Text(text) => {
                                crate::contract::AgentAsk::Prompt { text: text.clone() }
                            }
                            uze_contract::PromptText::Skill { skill, args } => {
                                crate::contract::AgentAsk::Skill {
                                    skill: skill.clone(),
                                    args: args.clone(),
                                }
                            }
                        },
                        agent: Some(event.agent.clone()),
                        action: action.id.clone(),
                        label: Clean::label(&action.label).into_string(),
                        unattended: true,
                        summary: None,
                    }),
                    _ => None,
                })
                .collect();
            self.unattended.extend(prompts);
        }
        self.log.truncate(usize::from(uze_contract::EVENTS_MAX));
        self.answer_event_sources();
    }

    /// Every `events` source, answered from what this extension saw: the
    /// host is never asked about one.
    fn answer_event_sources(&mut self) {
        let sources: Vec<(String, u16)> = self
            .compiled
            .manifest
            .sources
            .iter()
            .filter_map(|source| match source.kind {
                uze_contract::SourceKind::Events(kept) => Some((source.id.clone(), kept)),
                _ => None,
            })
            .collect();
        for (source, kept) in sources {
            let events: Vec<serde_json::Value> =
                self.log.iter().take(usize::from(kept)).cloned().collect();
            self.set_data(source, Ok(serde_json::Value::Array(events)));
        }
    }

    pub fn data(&self, source: &str) -> Option<&SourceData> {
        self.data.get(source)
    }

    pub fn ui(&self, surface: &str) -> Option<&BTreeMap<String, String>> {
        self.ui.get(surface)
    }

    /// Whether `source`'s latest question is still out.
    fn awaiting(&self, source: &str) -> bool {
        self.stale.contains(source) || self.question_out(source)
    }

    /// Whether a question asked of `source` has not been answered yet.
    fn question_out(&self, source: &str) -> bool {
        self.asked
            .get(source)
            .is_some_and(|asked| self.answered.get(source) != Some(&asked.number))
    }

    /// The surfaces drawn from `source`.
    fn surfaces_showing(&self, source: &str) -> Vec<String> {
        self.compiled
            .manifest
            .surfaces
            .iter()
            .filter(|surface| surface.source == source)
            .map(|surface| surface.id.clone())
            .collect()
    }

    /// Lets go of where the viewer was on `surface`, as on a surface never
    /// opened: what a host hands a drawer arriving in a space it was never
    /// opened in, since one engine answers for every space.
    pub fn forget(&mut self, surface: &str) {
        self.ui.remove(surface);
        self.scroll_from(surface, 0);
    }

    pub fn locale(&self) -> &str {
        &self.locale
    }

    pub fn recorded(&self) -> &[RecordedAction] {
        &self.recorded
    }

    /// Whether `action` answers its key and the index on `surface` now. The
    /// manifest offers it there, and on a drawer a control for it stands in
    /// what the drawer draws: on a surface beside the agent's prompt, a key
    /// does nothing the screen does not show. A control the row had no room
    /// for still stands. An action on a row that the view names nowhere has
    /// the chosen row for its control.
    pub fn answers(&self, surface: &str, action: &str) -> bool {
        let manifest = &self.compiled.manifest;
        let offered = manifest
            .action(action)
            .is_some_and(|declared| declared.on == surface);
        offered
            && (!self.stands_beside_a_prompt(surface)
                || self.shows_a_control_of(surface, action)
                || self.acts_on_the_chosen_row(surface, action))
    }

    /// Whether `surface` is a drawer, drawn beside the agent's prompt and
    /// what is typed there.
    fn stands_beside_a_prompt(&self, surface: &str) -> bool {
        let declared = self.compiled.manifest.surface(surface);
        declared.is_some_and(|surface| surface.slot == uze_contract::Slot::Drawer)
    }

    fn acts_on_the_chosen_row(&self, surface: &str, action: &str) -> bool {
        let declared = self.compiled.manifest.action(action);
        declared.is_some_and(action::acts_on_a_row)
            && self
                .selected_item(surface)
                .is_some_and(|item| !item.is_null())
            && self
                .with_built(surface, self.last_space(surface), |built| {
                    !built.named_actions.contains(action)
                })
                .unwrap_or_default()
    }

    fn shows_a_control_of(&self, surface: &str, action: &str) -> bool {
        let chosen = self.selected_item(surface);
        self.with_built(surface, self.last_space(surface), |built| {
            let controls = |act: &Act| act.is_the_control_of(action, chosen.as_ref());
            built.acts.values().any(controls)
        })
        .unwrap_or_default()
    }

    /// The declared `action` asked for by a key or the index while
    /// `surface` is in front, on the item selected there. One that does not
    /// answer there is nothing, and nothing runs while a question stands.
    pub fn press(&mut self, surface: &str, action: &str, gesture: Option<Gesture>) -> Outcome {
        if !self.answers(surface, action) || self.pending.is_some() {
            return Outcome::Stay;
        }
        let item = self.selected_item(surface).unwrap_or_default();
        self.act_on(surface, action, item, gesture)
    }

    /// The question standing on `surface`, when one does.
    pub fn asking(&self, surface: &str) -> Option<&crate::view::Confirm> {
        self.pending
            .as_ref()
            .filter(|pending| pending.surface == surface)
            .map(|pending| &pending.confirm)
    }

    /// How many times a surface was bound since this extension was made.
    pub fn builds(&self) -> u64 {
        self.builds.get()
    }

    /// How `surface` came to look as it does at its last build: every
    /// compiled node, whether it was drawn and why not, and the actions
    /// pressed on it. `None` for a surface the extension does not declare.
    pub fn trace(&self, surface: &str) -> Option<Trace> {
        let space = self.last_space(surface);
        let (decl, _) = self.declaration(surface)?;
        let said = |reason: &str| Clean::label(reason).into_string();
        let data = match (self.withheld.get(&decl.source), self.data.get(&decl.source)) {
            _ if let Some(reason) = self.not_here_on(surface) => DataState::NotHere(said(&reason)),
            (Some(reason), _) => DataState::Withheld(said(reason)),
            (None, None) => DataState::Waiting,
            (None, Some(Err(reason))) => DataState::Failed(said(reason)),
            (None, Some(Ok(_))) => DataState::Bound,
        };
        let recorded = self
            .recorded
            .iter()
            .filter(|action| action.surface == surface)
            .cloned()
            .collect();
        let mut trace = self.with_built(surface, space, |built| Trace {
            data,
            regions: built.regions.clone(),
            items: built.items.clone(),
            templates: built.templates.clone(),
            folded: built.folded,
            recorded,
        })?;
        if let Some(left) = self.left_out.borrow().get(surface) {
            for nodes in trace
                .regions
                .values_mut()
                .chain(trace.templates.values_mut())
            {
                TraceNode::left_out(nodes, left);
            }
        }
        Some(trace)
    }

    fn declaration(&self, surface: &str) -> Option<(&SurfaceDecl, &CompiledView)> {
        let decl = self.compiled.manifest.surface(surface)?;
        Some((decl, self.compiled.views.get(&decl.view)?))
    }

    fn title(&self, decl: &SurfaceDecl) -> String {
        self.clean_title(decl).into_string()
    }

    fn clean_title(&self, decl: &SurfaceDecl) -> Clean {
        let title = decl.title.as_ref().unwrap_or(&self.compiled.manifest.name);
        Clean::label(title)
    }

    /// A section has no size of its own to bind against; the host lays it
    /// out in whatever the column has.
    fn space_for(&self, surface: &str, space: Size) -> Size {
        match self
            .compiled
            .manifest
            .surface(surface)
            .map(|decl| decl.slot)
        {
            Some(
                uze_contract::Slot::View
                | uze_contract::Slot::Drawer
                | uze_contract::Slot::Status
                | uze_contract::Slot::Band
                | uze_contract::Slot::Overlay,
            ) => space,
            _ => Size::default(),
        }
    }

    /// The rows the last frame drew `surface` in; none, so nowhere to
    /// scroll, before it was drawn.
    fn rows_drawn(&self, surface: &str) -> ContentRows {
        self.rows.borrow().get(surface).copied().unwrap_or_default()
    }

    /// The first row `surface` is asked to show.
    fn first_row(&self, surface: &str) -> usize {
        self.scroll.borrow().get(surface).copied().unwrap_or(0)
    }

    /// Shows `surface` from row `first`, wherever its chosen row stands.
    fn scroll_from(&mut self, surface: &str, first: usize) {
        self.seeking.get_mut().remove(surface);
        self.scroll.get_mut().insert(surface.to_owned(), first);
    }

    /// Moves what `surface` shows by `rows`, from where the last frame
    /// showed it: content that got shorter since was drawn at its end,
    /// whatever row is still held.
    fn scroll_by(&mut self, surface: &str, rows: isize) {
        let furthest = self.rows_drawn(surface).furthest();
        let first = self
            .first_row(surface)
            .min(furthest)
            .saturating_add_signed(rows)
            .min(furthest);
        self.scroll_from(surface, first);
    }

    /// Moves what `surface` shows by a page.
    fn scroll_page(&mut self, surface: &str, direction: ScrollDirection) {
        let page = isize::try_from(self.rows_drawn(surface).page()).unwrap_or(isize::MAX);
        self.scroll_by(
            surface,
            match direction {
                ScrollDirection::Up => -page,
                ScrollDirection::Down => page,
            },
        );
    }

    fn last_space(&self, surface: &str) -> Size {
        self.memo
            .borrow()
            .get(surface)
            .map(|memo| memo.key.space)
            .unwrap_or_default()
    }

    /// Runs `answer` on the build of `surface` for `space`, building it
    /// first unless the last build had the same inputs.
    fn with_built<R>(
        &self,
        surface: &str,
        space: Size,
        answer: impl FnOnce(&Built) -> R,
    ) -> Option<R> {
        let (decl, view) = self.declaration(surface)?;
        let held = self.ui.get(surface);
        let key = MemoKey {
            generation: self.generation,
            media: self.media.generation,
            digest: self.digests.get(&decl.source).copied(),
            not_here: self.not_here_on(surface),
            space,
            ui: held.cloned().unwrap_or_default(),
        };
        let mut memo = self.memo.borrow_mut();
        if memo.get(surface).is_none_or(|last| last.key != key) {
            let before = memo.get(surface).map(|last| last.built.playing.clone());
            let mut built = self.build(decl, view, held, space, before.as_ref());
            self.name_the_links(surface, &mut built);
            self.builds.set(self.builds.get() + 1);
            self.bound(surface, &built.controls);
            memo.insert(surface.to_owned(), Memo { key, built });
        }
        memo.get(surface).map(|last| answer(&last.built))
    }

    fn build(
        &self,
        decl: &SurfaceDecl,
        view: &CompiledView,
        held: Option<&BTreeMap<String, String>>,
        space: Size,
        before: Option<&BTreeMap<String, media::Playing>>,
    ) -> Built {
        // Only an open view asks for it: no other slot is drawn where it
        // does not apply.
        if let Some(reason) = self.not_here_on(&decl.id) {
            return Built::notice(view, &reason, Role::Muted);
        }
        if let Some(reason) = self.withheld.get(&decl.source) {
            return Built::withheld(view, reason);
        }
        let data = match self.data.get(&decl.source) {
            None => None,
            Some(Err(reason)) => return Built::notice(view, reason, Role::Danger),
            Some(Ok(data)) => Some(data),
        };
        let ui = bind::effective_ui(view, held);
        let context = serde_json::json!({
            "size": { "width": space.width, "height": space.height },
            "slot": decl.slot.name(),
            "locale": self.locale,
        });
        let env = value::Env {
            ui: &ui,
            context: &context,
            lookups: &view.lookups,
            locale: &self.locale,
            preferences: &self.preferences,
        };
        // A resident reads the pointer and the keys itself, so a link of it
        // would have no press of its own.
        let none = BTreeSet::new();
        let sites = match self.is_resident(&decl.source) {
            true => &none,
            false => &self.sites,
        };
        let lookup = media::Lookup {
            sites,
            shelf: &self.media,
            sprites: &self.compiled.manifest.sprites,
            icons: &self.compiled.manifest.icons,
            before,
            now: self.now,
        };
        let composed = self.answers_its_view(&decl.source);
        let Some(data) = data else {
            return match composed {
                true => Built::notice(view, WAITING, Role::Muted),
                false => bind::waiting(view, env, lookup, WAITING),
            };
        };
        if composed {
            return match compose::compose(data, &self.compiled.manifest, &view.file) {
                Ok(tree) => bind::build(&tree, &serde_json::Value::Null, env, lookup),
                Err(why) => Built::notice(view, &why, Role::Danger),
            };
        }
        bind::build(view, data, env, lookup)
    }

    /// Whether `source` answers the tree itself: the view file is what draws
    /// while it has not, and the tree replaces it once it has.
    fn answers_its_view(&self, source: &str) -> bool {
        let composed = self
            .compiled
            .manifest
            .source(source)
            .is_some_and(|source| source.output == uze_contract::Output::View);
        composed || self.is_resident(source)
    }

    /// What a gesture on node `node` means at the last build.
    fn act(&self, surface: &str, space: Size, node: usize) -> Option<Act> {
        self.with_built(surface, space, |built| built.acts.get(&node).cloned())
            .flatten()
    }

    /// The first interactive node of a kind, in the order it is drawn.
    fn first_act(&self, surface: &str, space: Size, kind: fn(&Act) -> bool) -> Option<Act> {
        self.with_built(surface, space, |built| {
            built.acts.values().find(|act| kind(act)).cloned()
        })
        .flatten()
    }

    fn set_ui(&mut self, surface: &str, key: String, value: String) {
        self.ui
            .entry(surface.to_owned())
            .or_default()
            .insert(key, value);
    }

    fn perform(
        &mut self,
        surface: &str,
        act: Act,
        how: NodeAct,
        gesture: Option<Gesture>,
    ) -> Outcome {
        match (act, how) {
            (Act::Tabs { key, values, .. }, NodeAct::Tab(index)) => {
                if let Some(value) = values.get(index) {
                    self.set_ui(surface, key, value.clone());
                }
                Outcome::Stay
            }
            (Act::Toggle { key, on }, NodeAct::Toggle) => {
                self.set_ui(surface, key, (!on).to_string());
                Outcome::Stay
            }
            (Act::Link { address }, NodeAct::Press) => match gesture {
                Some(gesture) => {
                    self.record(RecordedAction {
                        surface: surface.to_owned(),
                        action: LINK_PRESSED.to_owned(),
                        item: serde_json::Value::Null,
                        declared: true,
                        opens: Some(address.clone()),
                    });
                    Outcome::OpenUrl(Opening::of(gesture, address))
                }
                None => Outcome::Stay,
            },
            (Act::Button { action, item }, NodeAct::Press) => {
                self.act_on(surface, &action, item, gesture)
            }
            (Act::OnChosen { action }, NodeAct::Press) => {
                let item = self.selected_item(surface).unwrap_or_default();
                self.act_on(surface, &action, item, gesture)
            }
            (Act::Cells { regions }, NodeAct::Region(index)) => match regions.get(index).cloned() {
                Some((action, item)) => self.act_on(surface, &action, item, gesture),
                None => Outcome::Stay,
            },
            (
                Act::Rows {
                    key,
                    rows,
                    action,
                    items,
                    ..
                },
                NodeAct::Row(row),
            ) if row < rows => {
                self.choose_row(surface, key, row);
                match action {
                    Some(action) => {
                        let item = items.get(row).cloned().unwrap_or(serde_json::Value::Null);
                        self.act_on(surface, &action, item, gesture)
                    }
                    None => Outcome::Stay,
                }
            }
            (act @ Act::Select { .. }, NodeAct::Step { forward }) => {
                self.step(surface, act, forward);
                Outcome::Stay
            }
            (act @ Act::Select { .. }, NodeAct::Choose(index)) => {
                self.choose(surface, act, index);
                Outcome::Stay
            }
            (Act::Field { .. }, NodeAct::Edit) => {
                self.type_here(surface);
                Outcome::Stay
            }
            (act @ Act::Form { .. }, NodeAct::Press) => self.submit(surface, act, gesture),
            _ => Outcome::Stay,
        }
    }

    /// The next (or previous) tab of the surface's first `Tabs`, or, where
    /// it draws none, the next (or previous) control.
    fn step_tab(&mut self, surface: &str, space: Size, forward: bool) {
        let first = self.first_act(surface, space, |act| matches!(act, Act::Tabs { .. }));
        let Some(Act::Tabs {
            key,
            values,
            active,
        }) = first
        else {
            self.step_focus(surface, space, forward);
            return;
        };
        if values.is_empty() {
            return;
        }
        let next = if forward {
            (active + 1) % values.len()
        } else {
            (active + values.len() - 1) % values.len()
        };
        self.set_ui(surface, key, values[next].clone());
    }

    /// The next (or previous) row of the list the keys act on.
    fn move_selection(&mut self, surface: &str, space: Size, forward: bool) {
        let Some(Act::Rows {
            key,
            rows,
            selected,
            ..
        }) = self.list_of_the_keys(surface, space)
        else {
            return;
        };
        if rows == 0 {
            return;
        }
        let row = match (selected, forward) {
            (None, _) => 0,
            (Some(row), true) => (row + 1).min(rows - 1),
            (Some(row), false) => row.saturating_sub(1),
        };
        self.choose_row(surface, key, row);
        self.bring_into_sight(surface);
    }

    /// Has the next frame show what the keys act on.
    fn bring_into_sight(&mut self, surface: &str) {
        self.seeking.get_mut().insert(surface.to_owned());
    }

    /// Whatever the last frame hid is no longer what the keys act on.
    fn forget_hidden(&mut self, surface: &str) {
        if let Some(drawn) = self.rows.get_mut().get_mut(surface) {
            drawn.chosen_hidden = false;
        }
    }

    fn last_list(&self, surface: &str) -> Option<&String> {
        self.ui.get(surface)?.get(LAST_LIST)
    }

    fn list_of_the_keys(&self, surface: &str, space: Size) -> Option<Act> {
        self.with_built(surface, space, |built| {
            built
                .list_of_the_keys(self.last_list(surface))
                .map(|(_, list)| list.clone())
        })
        .flatten()
    }

    fn sight(&self, surface: &str, built: &Built) -> Option<Sight> {
        let of = match self.focused_node(surface, built) {
            Some(control) => Sought::Control(control),
            None => Sought::ChosenRow(built.list_of_the_keys(self.last_list(surface))?.0),
        };
        Some(Sight {
            of,
            bring: self.seeking.borrow().contains(surface),
        })
    }

    /// What its keys do: over its controls, and on the one with focus.
    /// None of them moves focus while a field takes what is typed.
    fn footer(&self, surface: &str, space: Size) -> Vec<Command> {
        let mut footer = vec![Command::Close];
        if self.has_a_ring(surface, space) && self.editing(surface, space).is_none() {
            footer.extend([Command::FocusPrevious, Command::FocusNext]);
            if self.focused(surface, space).is_some() {
                footer.push(Command::Activate);
            }
        }
        footer
    }

    /// Selects `row` of the list keeping its selection under `key`, and
    /// takes the focus from any control and the keys from any other list:
    /// they act on what was chosen last. What the last frame hid is the
    /// row chosen before, so another one is not out of sight for it.
    fn choose_row(&mut self, surface: &str, key: String, row: usize) {
        let before = self.list_of_the_keys(surface, self.last_space(surface));
        let unmoved = matches!(
            before,
            Some(Act::Rows { key: held, selected, .. }) if held == key && selected == Some(row)
        );
        if !unmoved {
            self.forget_hidden(surface);
        }
        self.leave_controls(surface);
        self.set_ui(surface, LAST_LIST.to_owned(), key.clone());
        self.set_ui(surface, key, row.to_string());
    }
}

impl Extension for DeclaredExtension {
    fn identity(&self) -> String {
        self.compiled.identity.to_string()
    }

    fn surfaces(&self) -> Vec<SurfaceInfo> {
        self.compiled
            .manifest
            .surfaces
            .iter()
            .map(|surface| SurfaceInfo {
                opens: surface.bar.as_ref().and_then(|bar| bar.opens.clone()),
                id: surface.id.clone(),
                slot: match surface.slot {
                    uze_contract::Slot::View => SurfaceSlot::View,
                    uze_contract::Slot::Section => SurfaceSlot::Section,
                    uze_contract::Slot::Drawer => {
                        SurfaceSlot::Drawer(surface.drawer.unwrap_or_default())
                    }
                    uze_contract::Slot::Status => SurfaceSlot::Status,
                    uze_contract::Slot::Band => SurfaceSlot::Band {
                        rows: surface.band.map_or(1, |band| band.rows),
                        bottom: surface
                            .band
                            .is_some_and(|band| band.place == uze_contract::BandPlace::Bottom),
                    },
                    uze_contract::Slot::Overlay => SurfaceSlot::Overlay,
                    uze_contract::Slot::Bar => SurfaceSlot::Bar {
                        right: surface
                            .bar
                            .as_ref()
                            .is_some_and(|bar| bar.align == uze_contract::BarAlign::Right),
                    },
                },
                title: self.title(surface),
            })
            .collect()
    }

    fn view(&self, surface: &str, space: Size) -> Option<View> {
        let (decl, _) = self.declaration(surface)?;
        if decl.slot == uze_contract::Slot::Section {
            return None;
        }
        // A view already open stays drawn; every other slot is drawn only
        // where it applies, as its door is offered.
        if decl.slot != uze_contract::Slot::View && !self.surface_applies(surface) {
            return None;
        }
        let title = self.clean_title(decl);
        let (header, root, sight) = self.with_built(surface, space, |built| {
            let header = built.header.clone();
            let mut root = built.root.clone();
            self.draw_the_keys(surface, built, &mut root);
            (header, root, self.sight(surface, built))
        })?;
        self.frames.set(self.frames.get() + 1);
        Some(View {
            tabs: Vec::new(),
            title: vec![Span::clean(title, Role::Muted)],
            caption: Vec::new(),
            navigator: None,
            content: Content::Tree {
                heading: String::new(),
                scroll: self.first_row(surface),
                head: self.rows_drawn(surface).head,
                sight,
                header,
                root,
            },
            footer: self.footer(surface, space),
            notice: self.notices.get(surface).cloned(),
            confirm: self.asking(surface).cloned(),
            modes: Vec::new(),
            subjects: Vec::new(),
            layout: Layout::default(),
            trail: Vec::new(),
            label: String::new(),
        })
    }

    fn section(&self, surface: &str, collapsed: bool) -> Option<Section> {
        let (decl, _) = self.declaration(surface)?;
        if decl.slot != uze_contract::Slot::Section || !self.surface_applies(surface) {
            return None;
        }
        let root = self.with_built(surface, Size::default(), |built| built.root.clone())?;
        self.frames.set(self.frames.get() + 1);
        Some(Section {
            title: self.title(decl),
            caption: self.notices.get(surface).cloned().unwrap_or_default(),
            collapsed,
            scroll: 0,
            rows: Vec::new(),
            tree: Some(root),
            lit: Vec::new(),
        })
    }

    fn command(
        &mut self,
        surface: &str,
        command: Command,
        space: Size,
        gesture: Option<Gesture>,
    ) -> Outcome {
        if self.is_asking(surface) {
            return self.command_while_asking(surface, &command, gesture);
        }
        let space = self.space_for(surface, space);
        if let Some(field) = self.editing(surface, space) {
            return self.command_while_editing(surface, field, &command, space, gesture);
        }
        match command {
            Command::Close => return Outcome::Close,
            Command::FocusNext => self.step_focus(surface, space, true),
            Command::FocusPrevious => self.step_focus(surface, space, false),
            Command::Activate => return self.activate(surface, space, gesture),
            Command::NextView => self.step_tab(surface, space, true),
            Command::PreviousView => self.step_tab(surface, space, false),
            Command::SelectNext => self.move_selection(surface, space, true),
            Command::SelectPrevious => self.move_selection(surface, space, false),
            Command::ScrollPageDown => self.scroll_page(surface, ScrollDirection::Down),
            Command::ScrollPageUp => self.scroll_page(surface, ScrollDirection::Up),
            _ => {}
        }
        Outcome::Stay
    }

    fn hit(
        &mut self,
        surface: &str,
        hit: ViewHit,
        space: Size,
        gesture: Option<Gesture>,
    ) -> Outcome {
        if self.is_asking(surface) {
            return match hit {
                ViewHit::Answer(accepted) => self.answer(surface, accepted, gesture),
                _ => Outcome::Stay,
            };
        }
        if matches!(hit, ViewHit::Node { .. }) && self.just_laid_out(surface) {
            return Outcome::Stay;
        }
        let space = self.space_for(surface, space);
        // A press takes the keys from whatever had them, as a click away from
        // any input does.
        self.leave_controls(surface);
        match hit {
            ViewHit::Close => Outcome::Close,
            ViewHit::Node {
                act: NodeAct::Review,
                ..
            } => Outcome::Consent,
            ViewHit::Node { node, act } => {
                let Some(meaning) = self.act(surface, space, node) else {
                    return Outcome::Stay;
                };
                // A click takes the keys to the input it is on, never to a
                // button, a form's included: it has run, and an Enter meant
                // for something else would run it again.
                if !matches!(meaning, Act::Button { .. } | Act::Form { .. }) {
                    self.focus_on(surface, node, space);
                }
                // One cut at an edge answers a press on what shows of it,
                // and is typed into where its caret shows.
                if matches!(meaning, Act::Field { .. }) {
                    self.bring_into_sight(surface);
                }
                self.perform(surface, meaning, act, gesture)
            }
            _ => Outcome::Stay,
        }
    }

    fn scroll(
        &mut self,
        surface: &str,
        target: ScrollTarget,
        direction: ScrollDirection,
        _space: Size,
    ) {
        if target != ScrollTarget::Content {
            return;
        }
        self.scrolled_by_hand(surface);
        self.scroll_by(
            surface,
            match direction {
                ScrollDirection::Up => -1,
                ScrollDirection::Down => 1,
            },
        );
    }

    fn scroll_to(&mut self, surface: &str, first: usize, _space: Size) {
        self.scrolled_by_hand(surface);
        let furthest = self.rows_drawn(surface).furthest();
        self.scroll_from(surface, first.min(furthest));
    }

    fn measured(&self, surface: &str, rows: ContentRows) {
        self.rows.borrow_mut().insert(surface.to_owned(), rows);
        if self.seeking.borrow_mut().remove(surface) || rows.from_top {
            self.scroll
                .borrow_mut()
                .insert(surface.to_owned(), rows.first);
        }
    }

    fn controls_drawn(&self, surface: &str, drawn: &[crate::view::ControlDrawn]) -> bool {
        self.drew(surface, drawn)
    }

    fn keys_moved(&self, surface: &str) -> bool {
        DeclaredExtension::keys_moved(self, surface)
    }

    fn done_with_the_keys(&self, surface: &str) -> bool {
        DeclaredExtension::done_with_the_keys(self, surface)
    }

    fn another_key(&mut self, surface: &str) {
        DeclaredExtension::another_key(self, surface);
    }

    fn leave_the_keys(&mut self, surface: &str) -> bool {
        DeclaredExtension::leave_the_keys(self, surface)
    }

    fn header_rows(&self, surface: &str) -> u16 {
        let Some((decl, view)) = self.declaration(surface) else {
            return 1;
        };
        let as_written = self.not_here_on(surface).is_none()
            && !self.withheld.contains_key(&decl.source)
            && !matches!(self.data.get(&decl.source), Some(Err(_)))
            && !self.answers_its_view(&decl.source);
        u16::from(!as_written || view.has_header_row())
    }

    fn header_left_out(&self, surface: &str, nodes: &[usize]) {
        let mut left = self.left_out.borrow_mut();
        if nodes.is_empty() {
            left.remove(surface);
        } else {
            left.insert(surface.to_owned(), nodes.to_vec());
        }
    }

    /// Its source is asked again: what the operator allowed may have
    /// changed since it was last asked.
    fn agent_events(&mut self, happened: &[crate::contract::AgentHappened], now: Instant) {
        self.take_agent_events(happened, now);
    }

    fn workspace_sources_withheld(&mut self, reason: Option<&str>) {
        let sources: Vec<String> = self
            .compiled
            .manifest
            .sources
            .iter()
            .filter(|source| {
                matches!(
                    source.kind,
                    uze_contract::SourceKind::Agents | uze_contract::SourceKind::Events(_)
                )
            })
            .map(|source| source.id.clone())
            .collect();
        for source in sources {
            match reason {
                Some(reason) if self.withheld.get(&source).map(String::as_str) != Some(reason) => {
                    self.withhold(source, reason.to_owned());
                }
                None if self.withheld.remove(&source).is_some() => {
                    self.digests.remove(&source);
                    // What it held before it was withheld is handed again.
                    self.agents = serde_json::Value::Null;
                }
                _ => {}
            }
        }
    }

    fn agents(&mut self, agents: &serde_json::Value) {
        if self.authoring.faking_agents {
            self.authoring.real_agents = agents.clone();
            return;
        }
        self.give_agents(agents);
    }

    fn notifications(&mut self) -> Vec<crate::contract::Notify> {
        self.take_outgoing()
    }

    fn requests(&mut self) -> Vec<Outcome> {
        std::mem::take(&mut self.unattended)
            .into_iter()
            .map(|request| Outcome::Agent(Box::new(request)))
            .collect()
    }

    fn configure(&mut self, preferences: &serde_json::Value) {
        let admitted = admitted(&self.compiled.manifest, preferences);
        if admitted != self.preferences {
            self.preferences = admitted;
            // What a build read is no longer what it would read.
            self.generation += 1;
            // The host adds the preferences to a source's input as it asks,
            // so the question remembered here never changes with them: a
            // source that reads them is asked again by forgetting it.
            for source in &self.compiled.manifest.sources {
                if source.with_preferences {
                    self.asked.remove(&source.id);
                }
            }
        }
    }

    fn open(&mut self, surface: &str, checkout: &Checkout) {
        let Some(decl) = self.compiled.manifest.surface(surface) else {
            return;
        };
        self.asked.remove(&decl.source);
        self.chosen.remove(surface);
        self.keys.get_mut().remove(surface);
        self.opened
            .insert(surface.to_owned(), checkout.root.clone());
    }

    /// A question standing on it goes unanswered, so nothing runs.
    fn close(&mut self, surface: &str) {
        self.opened.remove(surface);
        self.chosen.remove(surface);
        // What it drew no longer asks for its pictures.
        self.memo.get_mut().remove(surface);
        self.pending.take_if(|pending| pending.surface == surface);
        self.notices.remove(surface);
    }

    fn focus(&mut self, checkout: Option<&Checkout>) {
        self.in_front = checkout.map(|checkout| checkout.root.clone());
    }

    fn reads_raw_input(&self, surface: &str) -> bool {
        self.reads_raw(surface)
    }

    /// While a field is typed into, a letter is text.
    fn typing(&self, surface: &str) -> bool {
        self.editing(surface, self.last_space(surface)).is_some()
    }

    fn asks(&self, surface: &str) -> bool {
        self.asking(surface).is_some()
    }

    fn paste(&mut self, surface: &str, text: &str, space: Size) {
        let space = self.space_for(surface, space);
        self.paste_into(surface, text, space);
    }

    fn missed(&mut self, surface: &str, _space: Size) {
        self.leave_controls(surface);
    }

    /// A band applies wherever the paths it and its source name are, which
    /// is known without asking the source: its rows are taken from the
    /// agent's pane, and nothing the source answers gives them back.
    fn applies(&self, surface: &str) -> bool {
        match self.compiled.manifest.surface(surface) {
            Some(decl) if decl.slot == uze_contract::Slot::Band => {
                self.path_there(surface) && self.path_of_its_source_there(surface)
            }
            _ => self.surface_applies(surface),
        }
    }

    fn raw_input(&mut self, surface: &str, input: crate::contract::RawInput) {
        self.take_raw_input(surface, input);
    }

    /// Each checkout a source declaring `refresh-on` is shown on, with
    /// what it declares.
    fn watches(&self) -> Vec<CheckoutEvent> {
        let watched = self
            .shown_sources()
            .into_iter()
            .flat_map(|(source, directory, _)| {
                let declared = self.compiled.manifest.source(&source);
                declared
                    .into_iter()
                    .flat_map(|declared| declared.refresh_on.iter().cloned())
                    .map(move |event| (directory.clone(), event))
                    .collect::<Vec<_>>()
            });
        events::merged(watched)
    }

    /// Events are gathered for their window; what it gathered, and every
    /// source in view whose `every` passed, is asked again past what the
    /// host remembers, once a surface showing it is in view.
    fn pass(&mut self, pass: &Pass<'_>) {
        self.now = Some(pass.now);
        self.in_view = Some(pass.visible.to_vec());
        for happened in pass.happened {
            self.gather(happened, pass.now);
        }
        let gathered = self.window.take(pass.now);
        self.due.extend(gathered);
        // A source delivered `each` is asked again for its next event once
        // its last question has been answered.
        let waiting: Vec<String> = self
            .delivery
            .queued
            .keys()
            .filter(|source| {
                self.delivery.waiting(source)
                    && !self.awaiting(source)
                    && !self.window.holds(source)
            })
            .cloned()
            .collect();
        self.due.extend(waiting);
        let in_view = self.sources_in_view(pass.visible);
        let every: Vec<String> = in_view
            .iter()
            .filter(|source| self.every_passed(source, pass.now))
            .cloned()
            .collect();
        self.due.extend(every);
        self.pass_residents(pass.visible, pass.now);
        // A source whose question is still out stays due: asking again
        // now would drop the answer on its way, and a source slower than
        // its `every` would never show one.
        let asked: Vec<String> = self
            .due
            .iter()
            .filter(|source| in_view.contains(*source) && !self.question_out(source))
            .cloned()
            .collect();
        for source in &asked {
            self.due.remove(source);
        }
        self.refresh(&asked, None);
    }

    /// The actions' scripts pressed since, then a question for each source
    /// a surface shows whose latest question was for another directory or
    /// input, that a refresh asked again, or that was never asked.
    fn jobs(&mut self) -> Vec<Job> {
        let mut jobs = self.action_jobs();
        jobs.extend(self.resident_jobs());
        jobs.extend(self.marker_jobs());
        for (source, directory, surface) in self.shown_sources() {
            if !self.source_applies(&source, &directory) {
                continue;
            }
            let local = self
                .compiled
                .manifest
                .source(&source)
                .is_some_and(|declared| {
                    matches!(
                        declared.kind,
                        uze_contract::SourceKind::Events(_)
                            | uze_contract::SourceKind::Agents
                            | uze_contract::SourceKind::Resident(_)
                    )
                });
            if local || self.authoring.fixtured.contains(&source) {
                continue;
            }
            self.capture_selection(&surface);
            let input = self.input_now(&source, &surface);
            let current = self
                .asked
                .get(&source)
                .is_some_and(|asked| asked.directory == directory && asked.input == input);
            if current
                || (!self.stale.contains(&source)
                    && self.not_here.stands(&source, &directory, &input, self.now))
            {
                continue;
            }
            let (asking, by_answer) = match self.stale.take(&source) {
                Some(_) => (Asking::Refresh, self.refreshed_by_answer.remove(&source)),
                None => (Asking::Source, false),
            };
            jobs.push(self.ask(source, directory, input, asking, by_answer));
        }
        let wanted = self.pictures_in_view();
        jobs.extend(self.media.next(
            &wanted,
            &self.compiled.identity,
            &self.compiled.manifest.sprites,
        ));
        jobs
    }

    /// An answer to a question that is no longer the latest is dropped.
    /// A failure is drawn in place of the data, said as the host said it.
    /// What the envelope says beside its data is applied with it.
    fn absorb(&mut self, answer: Opaque) -> Outcome {
        let answer = match answer.0.downcast::<ActionAnswer>() {
            Ok(answered) => return self.absorb_action(*answered),
            Err(other) => other,
        };
        let answer = match answer.downcast::<media::MediaAnswer>() {
            Ok(read) => {
                self.media.absorb(*read);
                return Outcome::Stay;
            }
            Err(other) => other,
        };
        let answer = match answer.downcast::<resident::ResidentAnswer>() {
            Ok(answered) => return self.absorb_resident(*answered),
            Err(other) => other,
        };
        let answer = match answer.downcast::<applies::MarkerAnswer>() {
            Ok(found) => {
                self.absorb_marker(*found);
                return Outcome::Stay;
            }
            Err(other) => other,
        };
        let Ok(answered) = answer.downcast::<SourceAnswer>() else {
            return Outcome::Stay;
        };
        let Some(asked) = self.asked.get(&answered.source) else {
            return Outcome::Stay;
        };
        if asked.number != answered.number {
            return Outcome::Stay;
        }
        let by_answer = asked.by_answer;
        let about = asked.directory.clone();
        let source = answered.source;
        let input = asked.input.clone();
        self.answered.insert(source.clone(), answered.number);
        if !matches!(answered.answer, Answer::NotHere { .. }) {
            self.not_here.remove(&source, &about);
        }
        match answered.answer {
            Answer::Answered { envelope, .. } => {
                self.set_data(source.clone(), Ok(envelope.data.clone()));
                self.answered_for.insert(source.clone(), about);
                // What its program wrote may be a new picture.
                self.media.stale_scratch();
                let surfaces = self.surfaces_showing(&source);
                for surface in &surfaces {
                    self.notices.remove(surface);
                }
                let mut asks = envelope.clone();
                if by_answer {
                    asks.refresh.clear();
                }
                for refreshed in &asks.refresh {
                    self.refreshed_by_answer.insert(refreshed.clone());
                }
                self.apply(&asks, &surfaces, Some(&source))
            }
            Answer::Failed { reason, .. } => {
                self.set_data(source.clone(), Err(reason));
                self.answered_for.insert(source, about);
                Outcome::Stay
            }
            Answer::Withheld { reason } => {
                self.withhold(source, reason);
                Outcome::Stay
            }
            Answer::NotHere { reason } => {
                self.absent_here(source, about, input, reason);
                Outcome::Stay
            }
        }
    }

    fn place(&self, surface: &str) -> Option<Opaque> {
        self.declaration(surface)?;
        Some(Opaque::new(Place {
            ui: self.ui.get(surface).cloned().unwrap_or_default(),
            scroll: self.first_row(surface),
        }))
    }

    fn resume(&mut self, surface: &str, place: Opaque) {
        let Some(place) = place.downcast::<Place>() else {
            return;
        };
        self.ui.insert(surface.to_owned(), place.ui);
        self.scroll_from(surface, place.scroll);
    }

    fn memory(&self) -> Option<Opaque> {
        Some(Opaque::new(Memory {
            recorded: self.recorded.clone(),
        }))
    }

    fn restore_memory(&mut self, memory: Opaque) {
        if let Some(memory) = memory.downcast::<Memory>() {
            let over = memory.recorded.len().saturating_sub(RECORDED_MAX);
            self.recorded = memory.recorded;
            self.recorded.drain(..over);
        }
    }
}

/// Each preference `manifest` declares, as `set` holds it or its default.
fn admitted(manifest: &uze_contract::Manifest, set: &serde_json::Value) -> serde_json::Value {
    manifest
        .preferences
        .iter()
        .map(|decl| (decl.name.clone(), decl.admit(set.get(&decl.name))))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

/// A digest of a source's answer. Only ever compared within one process,
/// so the standard hasher's lack of a stable output does not matter.
fn digest(data: &SourceData) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    match data {
        Ok(value) => {
            0_u8.hash(&mut hasher);
            serde_json::to_string(value)
                .unwrap_or_default()
                .hash(&mut hasher);
        }
        Err(reason) => {
            1_u8.hash(&mut hasher);
            reason.hash(&mut hasher);
        }
    }
    hasher.finish()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod board_tests;

#[cfg(test)]
mod source_tests;

#[cfg(test)]
mod action_tests;

#[cfg(test)]
mod event_tests;

#[cfg(test)]
mod media_tests;

#[cfg(test)]
mod resident_tests;

#[cfg(test)]
mod input_tests;

#[cfg(test)]
mod link_tests;

#[cfg(test)]
mod applies_tests;

#[cfg(test)]
mod authoring_tests;
