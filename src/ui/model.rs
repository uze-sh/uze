//! TUI — navigation, selection, and overlay state.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use ratatui::layout::Rect;
use uze_application::{ExtensionSlot, ExtensionSummary, ManagementLayout, RecommendedExtensions};
use uze_extensions::registry::BuiltinExtension;

use uze_application::application::offers::ActionOffer;
use uze_application::application::{
    ContextPlan, DoctorReport, HarnessHealth, MarketplacePluginDetail, MarketplacePluginSummary,
    MarketplaceSummary, OverviewWorkspaceSummary, PluginCapability, PluginInspection,
    PluginSummary, ProjectContextStatus, ProjectEnvironmentState,
};

use super::hit::Hit;
use super::marketplace::Kind;
use super::view::health::{Alert, actionable_alerts};

// --- Routes -----------------------------------------------------------------

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Route {
    Overview,
    /// What every marketplace offers and what of it runs here: plugins,
    /// delivered to harnesses, and extensions of the workspace itself.
    Marketplace,
    Harnesses,
    /// The keyboard itself: every action, the key that reaches it, and
    /// whether this terminal can deliver that key at all. Called
    /// *Shortcuts* on screen — "keys" is what a harness authenticates with,
    /// and the product already says shortcut everywhere else.
    Keys,
    /// The choices `config.toml` holds: the palette, the glyph set — each
    /// shown drawn in its own marks, because the only way to answer "can
    /// this terminal render that?" is to look at it — and when finished
    /// agents ring.
    Settings,
}

/// Sidebar order, and it is an argument rather than a list: what UZE
/// delivers, then who receives it, then UZE's own surface.
pub(crate) const ROUTES: [Route; 5] = [
    Route::Overview,
    Route::Marketplace,
    Route::Harnesses,
    Route::Keys,
    Route::Settings,
];

/// The screens this build offers, in sidebar order.
pub(crate) fn routes() -> Vec<Route> {
    ROUTES.to_vec()
}

impl Route {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Route::Overview => "Overview",
            Route::Marketplace => "Marketplace",
            Route::Harnesses => "Integrations",
            Route::Keys => "Shortcuts",
            Route::Settings => "Settings",
        }
    }

    /// What the route is about, in two words under its name on the
    /// screen's own header — two because every route says it the same way.
    pub(crate) fn subtitle(self) -> &'static str {
        match self {
            Route::Overview => "resources & usage",
            Route::Marketplace => "plugins & extensions",
            Route::Harnesses => "detected agents",
            Route::Keys => "key bindings",
            Route::Settings => "theme & notifications",
        }
    }

    /// The keyboard surfaces this screen answers for: its own first, then
    /// any surface that exists only inside it.
    ///
    /// One place says which scopes belong to which screen — the stack a
    /// keystroke is resolved against reads it, and so does the question
    /// of whether this build offers the surface at all.
    pub(crate) fn scopes(self) -> &'static [uze_keys::Scope] {
        use uze_keys::Scope;
        match self {
            Route::Overview => &[Scope::Overview],
            Route::Marketplace => &[Scope::Plugins],
            Route::Harnesses => &[Scope::Harnesses],
            Route::Keys => &[Scope::Keys],
            Route::Settings => &[Scope::Settings],
        }
    }

    /// The scope this screen puts on the stack while it is the one open.
    pub(crate) fn scope(self) -> uze_keys::Scope {
        self.scopes()
            .first()
            .copied()
            .expect("every screen answers for a scope of its own")
    }

    /// The screen the modal opens on when it remembers none this build
    /// offers: the first in sidebar order.
    pub(crate) fn first_offered() -> Route {
        routes().first().copied().unwrap_or(Route::Marketplace)
    }

    /// Where this screen sits among the ones on offer. A screen this
    /// build hides answers zero rather than panicking: the sidebar is
    /// drawn from `routes()`, so being asked about one at all is already
    /// a path that should not exist.
    pub(crate) fn index(self) -> usize {
        routes()
            .iter()
            .position(|route| *route == self)
            .unwrap_or(0)
    }

    /// The route one step along the tab strip, wrapping at either end. Only
    /// the direction of `delta` counts.
    pub(crate) fn neighbour(self, delta: isize) -> Self {
        let offered = routes();
        let count = offered.len();
        let step = if delta > 0 { 1 } else { count - 1 };
        offered[(self.index() + step) % count]
    }

    /// The name this route is remembered by between runs (see
    /// `ManagementLayout::route`). The user-facing one, so the file reads
    /// the way the sidebar does; stable, so a variant renamed in code
    /// does not forget where the operator was.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Route::Overview => "overview",
            Route::Marketplace => "plugins",
            Route::Harnesses => "integrations",
            Route::Keys => "keys",
            Route::Settings => "settings",
        }
    }

    /// The screen a remembered id names, or `None` — including for one
    /// this build does not offer, so a layout written by a development
    /// build opens a downloaded one on its default screen.
    pub(crate) fn from_id(id: &str) -> Option<Self> {
        routes().into_iter().find(|route| route.id() == id)
    }
}

/// A content-level divider in the Manage UI, kept separate from the
/// sidebar width.
///
/// Every screen's detail drawer is one divider: the drawers are the same
/// column to the person moving between screens, so a width dragged on one
/// is the width every other one opens at.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ResizablePanel {
    Drawer,
}

impl ResizablePanel {
    /// Where this divider was last dragged to, or `None` for its default.
    pub(crate) fn width(self, model: &TuiModel) -> Option<u16> {
        match self {
            Self::Drawer => model.drawer_width,
        }
    }

    pub(crate) fn width_mut(self, model: &mut TuiModel) -> &mut Option<u16> {
        match self {
            Self::Drawer => &mut model.drawer_width,
        }
    }
}

/// One list screen's own state: its search and where its selection is.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ListScreen {
    /// Live substring filter, typed while `TuiModel::filtering` is true.
    pub(crate) filter: String,
    /// A position in the list as it is filtered now.
    pub(crate) selected: usize,
    /// Where the list is scrolled to, in its drawn lines. The wheel moves
    /// it and only the keys moving the selection pull it back; a cell
    /// because the frame is what settles it, and the frame reads the model.
    pub(crate) scroll: std::cell::Cell<crate::ui::extension_view::NavigatorScroll>,
}

impl ListScreen {
    /// The screen as a new visit finds it: with no search — leaving a
    /// search puts the list back.
    fn reopen(&mut self) {
        self.filter.clear();
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Focus {
    Sidebar,
    Content,
}

/// One rebindable line of the Keys screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct KeyRow {
    pub(crate) scope: uze_keys::Scope,
    pub(crate) action: uze_keys::Action,
    pub(crate) chord: Option<uze_keys::Chord>,
    pub(crate) default_chord: Option<uze_keys::Chord>,
}

impl KeyRow {
    /// Whether this line is the operator's own choice rather than what
    /// uze shipped with.
    pub(crate) fn custom(&self) -> bool {
        self.chord != self.default_chord
    }
}

/// One line of the Settings screen. Two groups in one list, because the
/// two choices are one question — what this machine looks like — even
/// though neither decides the other.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum SettingsRow {
    /// A group's title. Never selectable: it is a label, not a choice.
    Heading(&'static str),
    Theme {
        id: String,
        active: bool,
        /// `None` for a theme UZE carries rather than one someone wrote.
        path: Option<std::path::PathBuf>,
    },
    GlyphSet {
        id: String,
        active: bool,
    },
    /// Which finished agent turns ring the bell. Here rather than on a
    /// screen of its own because it is one more thing about how this
    /// machine's client presents itself, and a screen with one choice on
    /// it is a screen nobody finds.
    Chime {
        chime: uze_application::Chime,
        active: bool,
    },
}

impl SettingsRow {
    pub(crate) fn selectable(&self) -> bool {
        !matches!(self, SettingsRow::Heading(_))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Overlay {
    None,
    /// Everything that can be done here, each with the key that reaches
    /// it. Help and command palette are one surface because they answer
    /// the same question — building two would guarantee they disagree.
    ///
    /// Carries the scopes it was opened over: what is reachable is a
    /// question about the screen underneath, not about the index itself.
    ActionIndex {
        scopes: Vec<uze_keys::Scope>,
        filter: String,
        selected: usize,
    },
    /// The notes of the release the sidebar's notice names, and of every
    /// other the changelog carries.
    ReleaseNotes(crate::ui::release_notes::ReleaseNotesModal),
    /// What the footer's health status stands for: each problem an
    /// operator can act on, read and then put away.
    Health,
    /// The Harnesses screen's own glossary — what each status/delivery/
    /// compatibility label actually means. Reference material about what
    /// the data *means*, which is a different question from what can be
    /// done here, so it is a surface of its own rather than a section of
    /// the index.
    HarnessHelp,
    /// A question the operator answers, or a notice they dismiss. `focus`
    /// is which answer the keyboard is on — 0 the way out, 1 the
    /// affirmative — for the destructive questions that let it move.
    Confirm {
        kind: Confirmation,
        focus: Option<usize>,
    },
    /// Free-text input, appended to on every character key and popped on
    /// backspace — see `TuiModel::overlay_key`'s `AddMarketplace` arms.
    AddMarketplace(String),
}

/// Whose preferences are being set: a built-in by its id, a declared
/// extension by its identity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum PreferenceOwner {
    Builtin(&'static str),
    Declared(uze_application::ExtensionIdentity),
}

impl PreferenceOwner {
    pub(crate) fn of(extension: ExtensionEntry<'_>) -> Self {
        match extension {
            ExtensionEntry::Builtin(builtin) => Self::Builtin(builtin.id),
            ExtensionEntry::Declared(summary) => Self::Declared(summary.identity.clone()),
        }
    }
}

/// The preferences of one extension, being set in its drawer: while there
/// is one, the keys are on its rows rather than the cards.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PreferencesEditor {
    pub(crate) owner: PreferenceOwner,
    pub(crate) name: String,
    pub(crate) rows: Vec<uze_application::PreferenceRow>,
    pub(crate) selected: usize,
    /// What is typed for the selected row, while one is.
    pub(crate) typing: Option<String>,
}

/// What a confirmation is about, and so what agreeing to it does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Confirmation {
    /// Consent to what a declared extension wants, then enabling it in
    /// this project: the grants are read before anything runs.
    EnableExtension {
        here: ExtensionHere,
        attribution: String,
        grants: Vec<String>,
        /// What a held update wants beyond what was accepted.
        new_grants: Vec<String>,
        /// The programs it runs, asked on a step of their own once these
        /// grants are allowed.
        programs: Option<ProgramsStep>,
        /// The rows its bands take over each agent's pane, when it has any.
        band_rows: Option<u8>,
    },
    /// The `exec:` grants of an extension being allowed, after the rest:
    /// each program with where it was pinned, and whether it runs confined.
    AllowPrograms {
        here: ExtensionHere,
        attribution: String,
        step: ProgramsStep,
    },
    RemovePlugin(String),
    RemoveExtension(uze_application::ExtensionIdentity),
    RemoveMarketplace(String),
    UpdatePlugin(String),
    InstallPlugin {
        name: String,
        marketplace: String,
    },
    ApplyContext,
    /// A mutation needs consent it wasn't given non-interactively. Confirming
    /// re-runs the *same* action with explicit trust — never a silent
    /// bypass; the operator sees exactly what would newly execute.
    Trust {
        plugin: String,
        detail: String,
        retry: TrustedRetry,
    },
}

/// The programs a consent step asks about.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProgramsStep {
    pub(crate) programs: Vec<uze_application::ProgramPin>,
    pub(crate) confined: bool,
}

impl ProgramsStep {
    /// The step `standing` owes, when it runs programs.
    pub(crate) fn of(standing: &uze_application::ExtensionReport) -> Option<Self> {
        (!standing.programs.is_empty()).then(|| Self {
            programs: standing.programs.clone(),
            confined: standing.confined.unwrap_or(false),
        })
    }
}

/// A declared extension switched in one project: consented to first when
/// `consent`, then enabled or disabled there.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ExtensionHere {
    pub(crate) identity: uze_application::ExtensionIdentity,
    pub(crate) name: String,
    pub(crate) project: PathBuf,
    pub(crate) consent: bool,
    pub(crate) enable: bool,
    /// Also turn on the machine's switch, which was off.
    pub(crate) switch_on: bool,
    /// The digest of the files the operator was shown, which consent
    /// covers and nothing else.
    pub(crate) shown: Option<String>,
    /// It reaches agents, so enabling it holds for `project` alone rather
    /// than for every project.
    pub(crate) reaches_agents: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TrustedRetry {
    Install { name: String, marketplace: String },
    Update(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Status {
    Idle,
    Working(String),
    Success(String),
    Error(String),
}

// --- Model --------------------------------------------------------------

/// One extension of the Marketplace: bundled with uze, or declared by a
/// marketplace. Both are switched by the same key.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ExtensionEntry<'a> {
    Builtin(&'a BuiltinExtension),
    Declared(&'a ExtensionSummary),
}

impl<'a> ExtensionEntry<'a> {
    /// The key it is switched on and off by.
    pub(crate) fn id(self) -> String {
        match self {
            Self::Builtin(extension) => extension.id.to_owned(),
            Self::Declared(summary) => summary.identity.to_string(),
        }
    }

    pub(crate) fn name(self) -> &'a str {
        match self {
            Self::Builtin(extension) => extension.name,
            Self::Declared(summary) => &summary.listing.name,
        }
    }

    pub(crate) fn description(self) -> &'a str {
        match self {
            Self::Builtin(extension) => extension.description,
            Self::Declared(summary) => &summary.listing.description,
        }
    }

    /// The places of the workspace its surfaces take.
    pub(crate) fn slots(self) -> Vec<ExtensionSlot> {
        match self {
            Self::Builtin(extension) => extension.slots.to_vec(),
            Self::Declared(summary) => summary
                .listing
                .surfaces
                .iter()
                .map(|surface| surface.slot)
                .collect(),
        }
    }
}

/// Whether `summary` is here and draws a row of the sidebar's header.
fn draws_a_status(summary: &ExtensionSummary) -> bool {
    summary.installed
        && summary
            .listing
            .surfaces
            .iter()
            .any(|surface| surface.slot == ExtensionSlot::Status)
}

#[derive(Clone, Debug, Default)]
pub(crate) struct RefreshData {
    /// What the reading was about. What it says of a place is shown only
    /// over that place.
    pub(crate) read_for: super::worker::Context,
    /// The plugins' revision ([`super::extension_switch::plugins_revision`])
    /// when the reading began: an answer older than one already shown is
    /// not shown over it.
    pub(crate) plugins_revision: u64,
    pub(crate) plugins: Vec<PluginSummary>,
    pub(crate) doctor: Option<DoctorReport>,
    pub(crate) marketplace_plugins: Vec<MarketplacePluginSummary>,
    pub(crate) marketplaces: Vec<MarketplaceSummary>,
    pub(crate) declared_extensions: Vec<ExtensionSummary>,
    /// Where each installed one stands, and the place it was judged for
    /// (`None` over no agent).
    pub(crate) extension_standings: Vec<uze_application::ExtensionReport>,
    pub(crate) extension_project: Option<PathBuf>,
    /// What that place recommends.
    pub(crate) recommended: RecommendedExtensions,
    /// Each built-in's preferences as its drawer lists them, by id.
    pub(crate) builtin_preferences: BTreeMap<String, Vec<uze_application::PreferenceRow>>,
    pub(crate) context_status: Option<ProjectContextStatus>,
    /// The Overview's workspace-aware read model — present from the very
    /// first refresh onward (there is always a kind, even `NoWorkspace`).
    pub(crate) workspace: Option<OverviewWorkspaceSummary>,
    /// Qualified ids of the plugins the startup worker updated on its own
    /// this session. Only ever non-empty on the one startup refresh; every
    /// later refresh reports nothing, so badges already raised are never
    /// disturbed by an ordinary reload.
    pub(crate) auto_updated: Vec<String>,
}

/// A "just updated" mark on one plugin row, raised by the startup
/// auto-update and dropped once it has had its moment on screen.
#[derive(Clone, Debug)]
pub(crate) struct UpdateBadge {
    /// The qualified plugin id (`name@marketplace`) the badge belongs to.
    pub(crate) plugin: String,
    /// When the operator first had the Marketplace open in front of
    /// them with this badge on it. `None` until then: a badge that timed
    /// out while they were on another route would have told nobody
    /// anything, which is the whole point of raising it.
    pub(crate) seen_at: Option<Instant>,
}

/// How long an "Updated" badge stays up once it has actually been seen.
pub(crate) const UPDATE_BADGE_TTL: Duration = Duration::from_secs(10);

pub(crate) struct TuiModel {
    pub(crate) route: Route,
    pub(crate) focus: Focus,
    pub(crate) overlay: Overlay,
    /// The selected extension's preferences while the keys are on them in
    /// its drawer.
    pub(crate) preferences: Option<PreferencesEditor>,
    pub(crate) status: Status,
    pub(crate) status_expires_at: Option<Instant>,
    /// What each mutation asked for and not yet answered is doing, oldest
    /// first: they run one at a time, in the order asked (see
    /// `worker::in_mutation_lane`), so the first is the one running.
    pub(crate) mutations: VecDeque<(MutationTicket, String)>,
    /// At most one health/maintenance worker is allowed at a time. Refresh
    /// intents while it runs are deliberately coalesced rather than spawning
    /// competing inspections against the same receipt ledger.
    pub(crate) maintenance_in_flight: bool,

    /// What the last visit resolved and where in it the operator was.
    pub(crate) remembered: Remembered,
    pub(crate) plugin_detail: Option<PluginInspection>,

    /// The Keys list.
    pub(crate) key_screen: ListScreen,
    /// Where every screen's detail drawer edge was dragged to; `None` for
    /// its default.
    pub(crate) drawer_width: Option<u16>,
    /// The Settings screen's selected row, and the lists it is choosing
    /// from. Carried rather than read per frame: the themes are a
    /// directory listing, and a list that changed between two frames would
    /// move the selection out from under the operator.
    pub(crate) settings_selected: usize,
    pub(crate) settings_themes: Vec<uze_application::application::ThemeSummary>,
    pub(crate) settings_glyph_sets: Vec<uze_application::application::GlyphSetSummary>,
    pub(crate) settings_chime: uze_application::Chime,
    /// Each theme's own colours, by id — resolved once with the list rather
    /// than per frame, because resolving one reads files. A theme absent
    /// from here resolved to nothing drawable and shows no swatches, which
    /// is the honest answer for a file with a typo in it.
    pub(crate) settings_palettes: std::collections::BTreeMap<String, Vec<uze_theme::Rgb>>,
    /// The two themes the adaptive selection draws in, light then dark.
    pub(crate) settings_adaptive: Option<(String, String)>,
    /// Whether the two lists have been read this visit — true even when a
    /// read found nothing, so an empty machine is not asked again every
    /// frame.
    pub(crate) settings_read: bool,
    /// Why the last rebinding was refused, in words — a conflict, a chord
    /// that is another key, or one this terminal cannot send.
    pub(crate) keys_problem: Option<String>,
    /// What the probe last saw. No table can enumerate every emulator,
    /// multiplexer and connection; pressing a key and being told what
    /// arrived is the answer for the machine in front of you.
    pub(crate) keys_probe: Option<String>,
    /// Whether a rebinding is waiting for its key. Its own state because it
    /// is the one moment the keyboard means nothing at all: every keystroke
    /// is the answer.
    pub(crate) keys_capture: bool,
    /// What this terminal turned out to be able to deliver.
    pub(crate) keyboard: super::keys::KeyboardSupport,
    pub(crate) marketplace_detail: Option<MarketplacePluginDetail>,
    /// The inspection the worker is currently answering for the drawer,
    /// so the per-frame `drawer_inspect_intent` check cannot queue the
    /// same fetch again while it is still running. Cleared when its
    /// answer, success or failure, lands.
    pub(crate) inspection_in_flight: Option<super::worker::Intent>,
    /// When a key or the wheel last moved a list selection; the drawer asks for
    /// a row's detail only once the selection has rested on it.
    pub(crate) selection_moved_at: Option<std::time::Instant>,
    /// Whether the active list screen's filter is taking text.
    pub(crate) filtering: bool,
    /// The order of the extensions whose rows stand in the workspace
    /// sidebar's header, as Move up and Move down left it.
    pub(crate) status_order: Vec<String>,
    /// Every plugin's resources the drawer has been told this session, by
    /// qualified id: the listing only counts them, and reading every
    /// plugin for them per frame would put it on the render path.
    pub(crate) plugin_resources: BTreeMap<String, Vec<PluginCapability>>,

    /// The official uze extensions catalog, from
    /// `uze_extensions::registry::ExtensionRegistry`.
    pub(crate) extensions: Vec<BuiltinExtension>,
    /// What to select in the Marketplace once its list holds it, by its
    /// kind and id: what another surface asked to be shown.
    pub(crate) revealing: Option<(Kind, String)>,
    /// Every extension a marketplace offers or this machine has, as the
    /// last refresh found them, listed after the built-ins.
    pub(crate) declared_extensions: Vec<ExtensionSummary>,
    /// Where each of them stands in [`Self::extension_project`]: consent,
    /// enabling, a held update, what of it needs a checkout.
    pub(crate) extension_standings: Vec<uze_application::ExtensionReport>,
    /// The place those were judged for: the project of the agent the screen
    /// was opened over, or its folder where it is in none. `None` over no
    /// agent.
    pub(crate) extension_project: Option<PathBuf>,
    /// What that place recommends.
    pub(crate) recommended: RecommendedExtensions,
    /// The screen stands over a place those were not read for yet: none of
    /// them is known, so nothing of theirs is switched.
    pub(crate) standings_unread: bool,
    /// Each built-in's preferences, by id, as the last refresh read them.
    pub(crate) builtin_preferences: BTreeMap<String, Vec<uze_application::PreferenceRow>>,
    /// The ids of those the operator switched off, as last written: a
    /// built-in by its id, a declared one by
    /// `id@marketplace`.
    pub(crate) disabled_extensions: BTreeSet<String>,

    pub(crate) context_root: PathBuf,
    /// Where the agent this was opened over stands, when there is one.
    pub(crate) agent_at: Option<PathBuf>,

    /// Whether the pointer is on the footer's version, which opens this
    /// release's notes. Colour is the only answer a terminal has to hover.
    pub(crate) version_hovered: bool,
    /// Whether the pointer is on the footer's health status.
    pub(crate) health_hovered: bool,
    /// The detail drawer's button under the pointer, if any.
    pub(crate) hovered_offer: Option<uze_keys::Action>,
    /// What the pointer is over, so a list lights the row under it
    /// without choosing it.
    pub(crate) hovered: Option<Hit>,
    /// The frame row the pointer is on, for a list whose lines share a
    /// target — a group's blank lines answer for its heading — and so
    /// cannot tell the line under the pointer by its target alone.
    pub(crate) pointer_row: Option<u16>,
    /// Where the Settings catalogue is scrolled to, in whole bands — a
    /// heading, a gap or a line of cards — rather than lines, so it never
    /// stops inside a card. See [`ListScreen::scroll`].
    pub(crate) settings_scroll: std::cell::Cell<crate::ui::extension_view::NavigatorScroll>,

    /// Frame counter for spinner animation while background work is pending.
    pub(crate) tick: usize,

    /// Mouse hit targets for the frame just drawn, rebuilt every render.
    /// Kept in one place rather than recomputed ad hoc from coordinates
    /// scattered through render functions.
    pub(crate) hits: Vec<(Rect, Hit)>,

    pub(crate) dragging_panel: Option<ResizablePanel>,
    /// The Keys list's scroll track while it is being dragged, kept from
    /// the mousedown that armed it so every following drag maps against
    /// the geometry the gesture started on.
    pub(crate) dragging_keys_track: Option<Rect>,
    /// Whether the pointer holds the help index's scrollbar, from the press
    /// on its track to the release.
    pub(crate) dragging_index_track: bool,
    /// Whether the sidebar's first-steps section is folded to its header.
    pub(crate) first_steps_collapsed: bool,
    /// Whether it has been put away for good, which is offered only once
    /// every step has been taken.
    pub(crate) first_steps_closed: bool,
    /// The steps already taken, by action name — shared with the workspace
    /// client, because it is one list drawn at the foot of both sidebars
    /// and a step taken in one surface is taken.
    pub(crate) steps_taken: std::collections::BTreeSet<String>,
}

impl Default for TuiModel {
    /// A model with nothing resolved, shaped as `ManagementLayout`'s own
    /// default — the widths a screen opens with are stated once, there.
    fn default() -> Self {
        Self::recall(None, &ManagementLayout::default())
    }
}

/// The fields of [`TuiModel`] that outlive one visit to the management
/// client — the machine state it resolved and where in it the operator
/// was. Everything not here belongs to one visit: the open overlay, the
/// status line, work in flight, and per-frame transients such as hit rects
/// and the spinner tick. The screen that was open and how its drawers were
/// left outlive the *process*, and every visit is shaped from the
/// `ManagementLayout` that keeps them (see [`TuiModel::recall`]).
///
/// The modal is opened and closed constantly, and rebuilding a default
/// model each time meant an empty screen — no plugins, no harnesses —
/// under a "Refreshing environment…" line, for as long as a full
/// resolution took. What the last visit resolved is still the truth about
/// the machine, so it is what the next one draws while a refresh confirms
/// it behind the frame.
#[derive(Default)]
pub(crate) struct Remembered {
    pub(crate) plugins: Vec<PluginSummary>,
    pub(crate) doctor: Option<DoctorReport>,
    /// When the state here was last resolved, or `None` while the
    /// session's first resolution is still on its way. Opening the modal
    /// reads it to decide whether it is looking at an answer or at
    /// nothing yet — see `management::RESOLUTION_STANDS_FOR`.
    pub(crate) resolved_at: Option<Instant>,
    /// Every registered marketplace, by the name its plugins carry —
    /// what the plugin drawer resolves a source link through.
    pub(crate) marketplaces: Vec<MarketplaceSummary>,
    pub(crate) marketplace_plugins: Vec<MarketplacePluginSummary>,
    pub(crate) context_status: Option<ProjectContextStatus>,
    pub(crate) context_plan: Option<ContextPlan>,
    /// The detected UZE workspace (`agents.yaml`/`marketplace.json`), loaded on
    /// the first refresh. `None` only before the startup worker returns.
    pub(crate) workspace: Option<OverviewWorkspaceSummary>,
    /// Plugins updated automatically this session, badged as "Updated" on
    /// the Marketplace until [`UPDATE_BADGE_TTL`] after the operator has
    /// actually had that screen in front of them.
    pub(crate) update_badges: Vec<UpdateBadge>,
    /// The Marketplace: what it lists, and where the keyboard was in it.
    pub(crate) market: super::marketplace::MarketScreen,
    pub(crate) harness_screen: ListScreen,
    /// The plugins' revision the reading on screen began at.
    pub(crate) plugins_revision: u64,
    /// The extensions and where they stand, as the last refresh read them:
    /// a reopening inside [`super::management::RESOLUTION_STANDS_FOR`]
    /// asks nothing again, so without these it listed only the built-ins.
    pub(crate) declared_extensions: Vec<ExtensionSummary>,
    pub(crate) extension_standings: Vec<uze_application::ExtensionReport>,
    pub(crate) extension_project: Option<PathBuf>,
    pub(crate) recommended: RecommendedExtensions,
    /// What those standings were read for: over anything else, their place
    /// is not where an extension would be enabled.
    pub(crate) extensions_read_for: Option<super::worker::Context>,
    /// The Overview: what the machine's harnesses carry, as last collected.
    pub(crate) machine: super::machine::MachineScreen,
}

/// Which asked mutation an answer is for. An answer is paired with its
/// question by this, never by the order answers arrive in: one path that
/// asked without answering would otherwise put every later label on the
/// wrong mutation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MutationTicket(u64);

impl TuiModel {
    /// A mutation asked for: it runs after those already asked, and the
    /// line says what runs and how many wait. The ticket goes with the
    /// work, and comes back with its answer.
    pub(crate) fn mutation_asked(&mut self, doing: String) -> MutationTicket {
        static ISSUED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let ticket = MutationTicket(ISSUED.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        self.mutations.push_back((ticket, doing));
        self.status = Status::Working(self.mutations_in_flight());
        ticket
    }

    /// The mutation `ticket` answered with `outcome`. An outcome that leaves
    /// nothing to say on its own shares the line with the work still to run;
    /// an error has it to itself until the next answer.
    pub(crate) fn mutation_answered(&mut self, ticket: MutationTicket, outcome: Status) {
        self.mutations.retain(|(asked, _)| *asked != ticket);
        self.status = match outcome {
            _ if self.mutations.is_empty() => outcome,
            Status::Success(said) => {
                Status::Working(format!("{said} · {}", self.mutations_in_flight()))
            }
            Status::Idle | Status::Working(_) => Status::Working(self.mutations_in_flight()),
            error @ Status::Error(_) => error,
        };
    }

    fn mutations_in_flight(&self) -> String {
        let running = self
            .mutations
            .front()
            .map(|(_, doing)| doing.clone())
            .unwrap_or_default();
        match self.mutations.len() {
            0 | 1 => running,
            many => format!("{running} · {} queued", many - 1),
        }
    }

    /// A model opening the management modal shaped as `layout` says —
    /// the screen, the drawers, the folds — with what the previous visit
    /// left behind. `None` is the first visit of the process, which has
    /// nothing resolved yet.
    pub(crate) fn recall(remembered: Option<Remembered>, layout: &ManagementLayout) -> Self {
        let mut remembered = remembered.unwrap_or_default();
        let declared_extensions = std::mem::take(&mut remembered.declared_extensions);
        let extension_standings = std::mem::take(&mut remembered.extension_standings);
        let extension_project = remembered.extension_project.take();
        let recommended = std::mem::take(&mut remembered.recommended);
        let mut model = Self {
            route: layout
                .route
                .as_deref()
                .and_then(Route::from_id)
                .filter(|route| routes().contains(route))
                .unwrap_or_else(Route::first_offered),
            focus: Focus::Sidebar,
            overlay: Overlay::None,
            preferences: None,
            key_screen: ListScreen::default(),
            drawer_width: layout.drawer_width,
            settings_selected: 0,
            settings_themes: Vec::new(),
            settings_glyph_sets: Vec::new(),
            settings_chime: uze_application::Chime::default(),
            settings_palettes: std::collections::BTreeMap::new(),
            settings_adaptive: None,
            settings_read: false,
            keys_capture: false,
            keys_problem: None,
            keys_probe: None,
            keyboard: super::keys::KeyboardSupport::default(),
            status: Status::Idle,
            status_expires_at: None,
            mutations: VecDeque::new(),
            maintenance_in_flight: false,
            remembered,
            plugin_detail: None,
            marketplace_detail: None,
            inspection_in_flight: None,
            selection_moved_at: None,
            filtering: false,
            status_order: layout.status_order.clone(),
            plugin_resources: BTreeMap::new(),
            extensions: uze_extensions::registry::ExtensionRegistry::builtin()
                .all()
                .to_vec(),
            declared_extensions,
            revealing: None,
            extension_standings,
            extension_project,
            recommended,
            standings_unread: false,
            builtin_preferences: BTreeMap::new(),
            disabled_extensions: super::extension_switch::disabled(),
            context_root: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            agent_at: None,
            version_hovered: false,
            health_hovered: false,
            hovered_offer: None,
            hovered: None,
            pointer_row: None,
            settings_scroll: Default::default(),
            tick: 0,
            hits: Vec::new(),
            dragging_panel: None,
            dragging_keys_track: None,
            dragging_index_track: false,
            first_steps_collapsed: false,
            first_steps_closed: false,
            steps_taken: std::collections::BTreeSet::new(),
        };
        let remembered = &mut model.remembered;
        remembered.market.list.reopen();
        remembered.harness_screen.reopen();
        model
    }

    /// The shape this opening leaves the management modal in, for the
    /// next visit and the next run alike.
    pub(crate) fn management_layout(&self) -> ManagementLayout {
        ManagementLayout {
            route: Some(self.route.id().to_owned()),
            drawer_width: self.drawer_width,
            status_order: self.status_order.clone(),
        }
    }

    /// What this visit leaves for the next one.
    pub(crate) fn remember(self) -> Remembered {
        Remembered {
            declared_extensions: self.declared_extensions,
            extension_standings: self.extension_standings,
            extension_project: self.extension_project,
            recommended: self.recommended,
            ..self.remembered
        }
    }

    /// Says something for a few seconds and then goes quiet. For the
    /// answers that are not a result — "there is nothing here to do that
    /// to" — which are what a key must give when the screen it was pressed
    /// on has nothing for it. A key that answers nothing at all is
    /// indistinguishable from a key that is broken.
    pub(crate) fn say(&mut self, message: impl Into<String>) {
        self.status = Status::Success(message.into());
        self.status_expires_at = Some(Instant::now() + Duration::from_secs(3));
    }

    /// Whether a status went quiet.
    pub(crate) fn expire_status(&mut self) -> bool {
        let expired = self
            .status_expires_at
            .is_some_and(|expires| Instant::now() >= expires);
        if expired {
            self.status = Status::Idle;
            self.status_expires_at = None;
        }
        expired
    }

    /// Ages the "Updated" badges by one frame: any badge on screen right
    /// now starts (or continues) its countdown, and one whose time is up
    /// comes down.
    ///
    /// The countdown starts on first *sight*, not on the update itself —
    /// auto-updates land during startup, while the operator is usually
    /// still on Overview, so a badge timed from the update would routinely
    /// expire before the screen carrying it was ever opened.
    ///
    /// Answers whether a badge came down.
    pub(crate) fn expire_update_badges(&mut self) -> bool {
        if self.remembered.update_badges.is_empty() {
            return false;
        }
        let before = self.remembered.update_badges.len();
        let now = Instant::now();
        if self.route == Route::Marketplace && self.market().kind == Kind::Plugins {
            for badge in &mut self.remembered.update_badges {
                badge.seen_at.get_or_insert(now);
            }
        }
        self.remembered.update_badges.retain(|badge| {
            badge
                .seen_at
                .is_none_or(|seen| now - seen < UPDATE_BADGE_TTL)
        });
        self.remembered.update_badges.len() != before
    }

    /// Whether this plugin carries a live "Updated" badge. Takes the
    /// qualified id every card resolves to (`marketplace_plugin_id`), so a
    /// direct install and a catalogue's entry of the same package answer
    /// identically.
    pub(crate) fn was_just_updated(&self, plugin_id: &str) -> bool {
        self.remembered
            .update_badges
            .iter()
            .any(|badge| badge.plugin == plugin_id)
    }

    /// Every extension the screen lists: the built-ins, then the ones
    /// marketplaces offer.
    pub(crate) fn extension_entries(&self) -> Vec<ExtensionEntry<'_>> {
        self.extensions
            .iter()
            .map(ExtensionEntry::Builtin)
            .chain(
                self.declared_extensions
                    .iter()
                    .map(ExtensionEntry::Declared),
            )
            .collect()
    }

    /// Whether the place in front recommends `identity`.
    pub(crate) fn recommended(&self, identity: &uze_application::ExtensionIdentity) -> bool {
        self.recommended.extensions.contains(identity)
    }

    pub(crate) fn extension_enabled(&self, id: &str) -> bool {
        !self.disabled_extensions.contains(id)
    }

    /// Where a declared extension stands in the project the screen was
    /// opened in, as the last refresh judged it.
    pub(crate) fn extension_standing(
        &self,
        identity: &uze_application::ExtensionIdentity,
    ) -> Option<&uze_application::ExtensionReport> {
        self.extension_standings
            .iter()
            .find(|standing| standing.identity() == *identity)
    }

    /// The standing of an entry that runs code: what decides that its
    /// Enable and Disable are this place's.
    fn standing_of_code(
        &self,
        extension: ExtensionEntry<'_>,
    ) -> Option<&uze_application::ExtensionReport> {
        use uze_application::ExtensionCondition as Condition;
        let ExtensionEntry::Declared(summary) = extension else {
            return None;
        };
        self.extension_standing(&summary.identity)
            .filter(|standing| {
                matches!(
                    standing.condition,
                    Condition::NeedsConsent
                        | Condition::NeedsEnabling
                        | Condition::Enabled
                        | Condition::Held
                )
            })
    }

    pub(crate) fn extension_offers(
        &self,
        extension: ExtensionEntry<'_>,
    ) -> Vec<uze_application::application::offers::ActionOffer> {
        let switched_on = self.extension_enabled(&extension.id());
        match extension {
            ExtensionEntry::Builtin(builtin) => {
                // With the keys already on its preferences, there is
                // nowhere further for the button to take them.
                let editing = self
                    .preferences
                    .as_ref()
                    .is_some_and(|editor| editor.owner == PreferenceOwner::Builtin(builtin.id));
                uze_application::application::offers::builtin_extension_offers(
                    switched_on,
                    !editing && !self.preference_rows(extension).is_empty(),
                )
            }
            ExtensionEntry::Declared(summary) => {
                let mut standing = if self.standings_unread {
                    uze_application::application::offers::unread_extension_offers()
                } else {
                    uze_application::application::offers::standing_offers(
                        switched_on,
                        self.extension_standing(&summary.identity),
                        self.extension_project.is_some(),
                    )
                };
                // With the keys already on its preferences, there is nowhere
                // further for the button to take them.
                if self.preferences.as_ref().is_some_and(|editor| {
                    editor.owner == PreferenceOwner::Declared(summary.identity.clone())
                }) {
                    standing.retain(|offer| offer.action != uze_keys::Action::EditPreferences);
                }
                if draws_a_status(summary) {
                    let keys = self.status_keys();
                    let (up, down) = super::status_order::can_move(
                        &self.status_order,
                        keys.iter().map(String::as_str),
                        &extension.id(),
                    );
                    standing.extend(uze_application::application::offers::status_order_offers(
                        up, down,
                    ));
                }
                summary.offers(standing)
            }
        }
    }

    /// The extensions that draw a row in the sidebar's header, in the
    /// order they were found: by identity, as the workspace hosts them.
    pub(crate) fn status_keys(&self) -> Vec<String> {
        let mut drawing: Vec<&ExtensionSummary> = self
            .declared_extensions
            .iter()
            .filter(|summary| draws_a_status(summary))
            .collect();
        drawing.sort_by(|one, other| one.identity.cmp(&other.identity));
        drawing
            .into_iter()
            .map(|summary| summary.identity.to_string())
            .collect()
    }

    /// Moves the selected extension's row in the sidebar's header one
    /// place, when that is offered. The workspace draws the new order on
    /// its next frame, and the layout keeps it.
    pub(crate) fn move_selected_status(&mut self, up: bool) -> crate::ui::worker::Intent {
        let Some(key) = self
            .selected_extension()
            .filter(|extension| {
                matches!(extension, ExtensionEntry::Declared(summary) if draws_a_status(summary))
            })
            .map(|extension| extension.id())
        else {
            return crate::ui::worker::Intent::None;
        };
        let keys = self.status_keys();
        if let Some(order) = super::status_order::moved(
            &self.status_order,
            keys.iter().map(String::as_str),
            &key,
            up,
        ) {
            self.status_order = order;
        }
        crate::ui::worker::Intent::None
    }

    /// What the screens are read for.
    pub(crate) fn context(&self) -> crate::ui::worker::Context {
        crate::ui::worker::Context {
            root: self.context_root.clone(),
            agent_at: self.agent_at.clone(),
        }
    }

    /// Whether `extension` runs code and nothing says where it would be
    /// enabled: the screen was opened over no agent.
    pub(crate) fn extension_waits_for_an_agent(&self, extension: ExtensionEntry<'_>) -> bool {
        use uze_application::ExtensionCondition as Condition;
        self.extension_project.is_none()
            && self.extension_enabled(&extension.id())
            && self.standing_of_code(extension).is_some_and(|standing| {
                matches!(
                    standing.condition,
                    Condition::NeedsConsent | Condition::NeedsEnabling | Condition::Held
                )
            })
    }

    /// Switching the selected extension to `enabled`, or nothing when it
    /// already is — an offer that is not available answers no key. One
    /// that runs code is switched for the machine, as this screen's every
    /// switch is: everywhere, or in this place alone when it reaches
    /// agents. Enabling it asks for its grants first when nobody accepted
    /// them.
    pub(crate) fn switch_selected_extension(&mut self, enabled: bool) -> crate::ui::worker::Intent {
        use crate::ui::worker::Intent;
        use uze_application::ExtensionCondition as Condition;
        let Some(extension) = self.selected_extension() else {
            return Intent::None;
        };
        let offered = self.extension_offers(extension).into_iter().any(|offer| {
            offer.is_available()
                && offer.action
                    == if enabled {
                        uze_keys::Action::EnableExtension
                    } else {
                        uze_keys::Action::DisableExtension
                    }
        });
        if !offered {
            return Intent::None;
        }
        let switched_on = self.extension_enabled(&extension.id());
        let (Some(standing), Some(project)) = (
            self.standing_of_code(extension).cloned(),
            self.extension_project.clone(),
        ) else {
            return Intent::SwitchExtension {
                id: extension.id(),
                name: extension.name().to_owned(),
                enabled,
            };
        };
        let here = ExtensionHere {
            identity: standing.identity(),
            name: extension.name().to_owned(),
            project,
            consent: false,
            enable: enabled,
            switch_on: enabled && !switched_on,
            shown: standing.digest.clone(),
            reaches_agents: standing.reaches_agents,
        };
        match standing.condition {
            Condition::NeedsConsent | Condition::Held if enabled => {
                let here = ExtensionHere {
                    consent: true,
                    ..here
                };
                let programs = ProgramsStep::of(&standing);
                let is_program = |grant: &String| grant.starts_with("exec:");
                let asked: Vec<String> = if standing.new_grants.is_empty() {
                    standing.grants.clone()
                } else {
                    standing.new_grants.clone()
                };
                let kind = match programs {
                    // Nothing to ask before the programs: their step is the first.
                    Some(step) if asked.iter().all(is_program) => Confirmation::AllowPrograms {
                        here,
                        attribution: standing.identity().to_string(),
                        step,
                    },
                    programs => Confirmation::EnableExtension {
                        here,
                        attribution: standing.identity().to_string(),
                        grants: standing
                            .grants
                            .iter()
                            .filter(|grant| !is_program(grant))
                            .cloned()
                            .collect(),
                        new_grants: standing
                            .new_grants
                            .iter()
                            .filter(|grant| !is_program(grant))
                            .cloned()
                            .collect(),
                        programs,
                        band_rows: standing.band_rows,
                    },
                };
                self.overlay = Overlay::Confirm {
                    kind,
                    focus: Some(1),
                };
                Intent::None
            }
            _ => Intent::ExtensionHere(here),
        }
    }

    /// Putting the keys on the selected extension's preferences, when it
    /// declares any.
    pub(crate) fn edit_selected_preferences(&mut self) -> crate::ui::worker::Intent {
        use crate::ui::worker::Intent;
        let Some(extension) = self.selected_extension() else {
            return Intent::None;
        };
        // Preferences are the machine's, so whichever condition it stands
        // in, as the drawer's Preferences offer has it.
        let rows = self.preference_rows(extension).to_vec();
        if rows.is_empty() || self.preferences.is_some() {
            return Intent::None;
        }
        self.preferences = Some(PreferencesEditor {
            owner: PreferenceOwner::of(extension),
            name: extension.name().to_owned(),
            rows,
            selected: 0,
            typing: None,
        });
        Intent::None
    }

    /// `extension`'s preferences as the last refresh read them.
    pub(crate) fn preference_rows(
        &self,
        extension: ExtensionEntry<'_>,
    ) -> &[uze_application::PreferenceRow] {
        match extension {
            ExtensionEntry::Builtin(builtin) => self
                .builtin_preferences
                .get(builtin.id)
                .map_or(&[], Vec::as_slice),
            ExtensionEntry::Declared(summary) => self
                .extension_standing(&summary.identity)
                .map_or(&[], |standing| standing.preferences.as_slice()),
        }
    }

    /// Finding the selected extension's programs again, when that is
    /// offered: after the operator installed one it wants.
    pub(crate) fn resolve_selected_programs(&mut self) -> crate::ui::worker::Intent {
        use crate::ui::worker::Intent;
        let Some(extension) = self.selected_extension() else {
            return Intent::None;
        };
        let offered = self
            .extension_offers(extension)
            .into_iter()
            .any(|offer| offer.is_available() && offer.action == uze_keys::Action::ResolvePrograms);
        let Some(standing) = self.standing_of_code(extension).filter(|_| offered) else {
            return Intent::None;
        };
        Intent::ResolvePrograms {
            identity: standing.identity(),
            name: extension.name().to_owned(),
        }
    }

    /// The fetch the Marketplace drawer is missing right now, or
    /// `Intent::None`. The list arrives from a background refresh, so a
    /// row can be selected without any navigation event having asked for
    /// its detail — this is checked every frame so the drawer never sits
    /// on "loading…" waiting for a click that would only re-request what
    /// it already needs.
    pub(crate) fn drawer_inspect_intent(&self) -> super::worker::Intent {
        if self.route != Route::Marketplace {
            return super::worker::Intent::None;
        }
        let intent = self.plugin_inspect_intent();
        if self.inspection_in_flight.as_ref() == Some(&intent) {
            return super::worker::Intent::None;
        }
        intent
    }

    /// Whether the selection is still moving at `now`, so a detail asked
    /// for now would be for a row about to be left.
    pub(crate) fn selection_settling(&self, now: std::time::Instant) -> bool {
        const SETTLE: std::time::Duration = std::time::Duration::from_millis(120);
        self.selection_moved_at
            .is_some_and(|moved| now.saturating_duration_since(moved) < SETTLE)
    }

    pub(crate) fn harness_visible_indices(&self) -> Vec<usize> {
        let needle = self.remembered.harness_screen.filter.trim().to_lowercase();
        let Some(doctor) = &self.remembered.doctor else {
            return Vec::new();
        };
        doctor
            .harnesses
            .iter()
            .enumerate()
            .filter(|(_, harness)| {
                needle.is_empty()
                    || harness.display_name.to_lowercase().contains(&needle)
                    || harness.integration.to_lowercase().contains(&needle)
                    || harness.description.to_lowercase().contains(&needle)
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Types one character into whatever is taking text — a text prompt
    /// first, then the active route's live filter. Which surface that is
    /// was already decided by the keymap (`Scope::consumes_text`); this
    /// only says where the character lands.
    pub(crate) fn type_character(&mut self, character: char) -> super::worker::Intent {
        if self.overlay == Overlay::None
            && let Some(PreferencesEditor {
                typing: Some(input),
                ..
            }) = &mut self.preferences
        {
            input.push(character);
            return super::worker::Intent::None;
        }
        match &mut self.overlay {
            Overlay::ActionIndex {
                filter, selected, ..
            } => {
                filter.push(character);
                *selected = 0;
            }
            Overlay::AddMarketplace(input) => input.push(character),
            _ => self.edit_filter(|filter| filter.push(character)),
        }
        super::worker::Intent::None
    }

    /// Erases the character before the cursor of whatever is taking text.
    pub(crate) fn erase_character(&mut self) -> super::worker::Intent {
        match &mut self.overlay {
            Overlay::ActionIndex {
                filter, selected, ..
            } => {
                filter.pop();
                *selected = 0;
            }
            Overlay::AddMarketplace(input) => {
                input.pop();
            }
            _ => self.edit_filter(|filter| {
                filter.pop();
            }),
        }
        super::worker::Intent::None
    }

    /// Forgets the active route's filter. Leaving a search puts the list
    /// back the way it was found.
    pub(crate) fn clear_filter(&mut self) {
        self.edit_filter(String::clear);
    }

    /// Changes the active list screen's filter, and keeps its selection on
    /// the list the filter leaves — a narrowed list can be shorter than
    /// wherever the selection was.
    fn edit_filter(&mut self, edit: impl FnOnce(&mut String)) {
        let route = self.route;
        let Some(screen) = self.list_mut(route) else {
            return;
        };
        edit(&mut screen.filter);
        self.clamp_list_selection(route);
    }

    pub(crate) fn clamp_list_selection(&mut self, route: Route) {
        let len = self.list_len(route);
        if let Some(screen) = self.list_mut(route) {
            screen.selected = screen.selected.min(len.saturating_sub(1));
        }
    }

    /// The list screen `route` is, if it is one: every screen but
    /// Settings, a catalogue nobody searches.
    pub(crate) fn list(&self, route: Route) -> Option<&ListScreen> {
        match route {
            Route::Marketplace => Some(&self.remembered.market.list),
            Route::Harnesses => Some(&self.remembered.harness_screen),
            Route::Keys => Some(&self.key_screen),
            Route::Overview => Some(&self.remembered.machine.list),
            Route::Settings => None,
        }
    }

    pub(crate) fn list_mut(&mut self, route: Route) -> Option<&mut ListScreen> {
        match route {
            Route::Marketplace => Some(&mut self.remembered.market.list),
            Route::Harnesses => Some(&mut self.remembered.harness_screen),
            Route::Keys => Some(&mut self.key_screen),
            Route::Overview => Some(&mut self.remembered.machine.list),
            Route::Settings => None,
        }
    }

    /// How many rows `route`'s list shows as it is filtered now.
    pub(crate) fn list_len(&self, route: Route) -> usize {
        match route {
            Route::Marketplace => self.listed().len(),
            Route::Harnesses => self.harness_visible_indices().len(),
            Route::Keys => self.key_rows().len(),
            Route::Overview => self.machine_lines().len(),
            Route::Settings => 0,
        }
    }

    /// Whether this screen has a search field.
    pub(crate) fn has_filter(&self) -> bool {
        self.list(self.route).is_some()
    }

    /// Records that a step was taken, whichever way it was reached. Called
    /// from the one place every action passes through, so a step cannot be
    /// performed without the list noticing.
    pub(crate) fn note_step(&mut self, action: uze_keys::Action) {
        if super::management::FIRST_STEPS.contains(&action) {
            self.steps_taken.insert(action.name());
        }
    }

    /// Scrolls the Keys list to where a point on its track puts the window,
    /// leaving the selection where it is.
    pub(crate) fn scroll_keys_to(&mut self, track: Rect, row: u16) {
        // In drawn lines, as the window is: every group after the first
        // opens with a blank, and each with its heading.
        let rows = self.key_rows();
        let groups = rows
            .windows(2)
            .filter(|pair| pair[0].scope != pair[1].scope)
            .count()
            + usize::from(!rows.is_empty());
        let rows = rows.len() + groups * 2 - usize::from(groups > 0);
        let Some(bar) = super::widget::Scrollbar::measure(track, usize::from(track.height), rows)
        else {
            return;
        };
        let scroll = self.key_screen.scroll.get();
        self.key_screen
            .scroll
            .set(crate::ui::extension_view::NavigatorScroll {
                first: bar.first_at(row),
                ..scroll
            });
    }

    /// Takes a keystroke as the new binding for the selected line.
    ///
    /// Everything that could be wrong with it is said before anything is
    /// written: a chord that is another key on a terminal, one this
    /// terminal cannot send, and one that already means something else in
    /// the same keyboard. A screen that let you lock yourself out would be
    /// worse than one that had no rebinding at all.
    pub(crate) fn capture_chord(&mut self, chord: uze_keys::Chord) -> super::worker::Intent {
        let Some(row) = self.selected_key_row() else {
            self.keys_capture = false;
            return super::worker::Intent::None;
        };
        // The probe, and it costs nothing: capturing a key is already
        // asking the terminal what it sends, so saying what arrived is
        // the honest answer no compatibility table can give.
        self.keys_probe = Some(format!("`{chord}` arrived here — {}", chord.tier().label()));
        // The grammar's own refusals, run against what arrived: under an
        // enhanced protocol a terminal really can report `ctrl+i`, and
        // binding it would take Tab away everywhere.
        if let Err(problem) = uze_keys::Chord::parse(&chord.to_string()) {
            self.keys_problem = Some(problem.to_string());
            return super::worker::Intent::None;
        }
        if !self.keyboard.can_deliver(chord.tier()) {
            self.keys_problem = Some(format!(
                "`{chord}` {} — this terminal cannot send it",
                chord.tier().label()
            ));
            return super::worker::Intent::None;
        }
        match uze_keys::active().rebind(row.action, row.scope, Some(chord)) {
            Ok(keymap) => {
                uze_keys::set_active(keymap);
                self.keys_capture = false;
                self.keys_problem = None;
                super::worker::Intent::PersistKeymap
            }
            Err(conflicts) => {
                self.keys_problem = conflicts.first().map(ToString::to_string);
                super::worker::Intent::None
            }
        }
    }

    /// Puts back what uze ships with, for the selected line.
    pub(crate) fn reset_selected_key(&mut self) -> super::worker::Intent {
        let Some(row) = self.selected_key_row().filter(KeyRow::custom) else {
            return super::worker::Intent::None;
        };
        match uze_keys::active().rebind(row.action, row.scope, row.default_chord) {
            Ok(keymap) => {
                uze_keys::set_active(keymap);
                self.keys_capture = false;
                self.keys_problem = None;
                super::worker::Intent::PersistKeymap
            }
            Err(conflicts) => {
                // Reaching this means the operator moved uze's own default
                // onto something else. Say so rather than silently
                // refusing: the way out is to free that key first.
                self.keys_problem = conflicts.first().map(ToString::to_string);
                super::worker::Intent::None
            }
        }
    }

    /// The Settings screen's lines, both groups in reading order.
    pub(crate) fn settings_rows(&self) -> Vec<SettingsRow> {
        let mut rows = vec![SettingsRow::Heading("Theme")];
        rows.extend(self.settings_themes.iter().map(|theme| SettingsRow::Theme {
            id: theme.id.clone(),
            active: theme.active,
            path: theme.path.clone(),
        }));
        rows.push(SettingsRow::Heading("Glyphs"));
        rows.extend(
            self.settings_glyph_sets
                .iter()
                .map(|set| SettingsRow::GlyphSet {
                    id: set.id.clone(),
                    active: set.active,
                }),
        );
        rows.push(SettingsRow::Heading("Notifications"));
        rows.extend(
            uze_application::Chime::ALL
                .into_iter()
                .map(|chime| SettingsRow::Chime {
                    chime,
                    active: chime == self.settings_chime,
                }),
        );
        rows
    }

    /// The row the keyboard is on, skipping headings — a selection that
    /// landed on a label would have nothing to activate.
    pub(crate) fn selected_settings_row(&self) -> Option<SettingsRow> {
        let rows = self.settings_rows();
        rows.get(self.settings_selected)
            .filter(|row| row.selectable())
            .cloned()
    }

    /// One line of the Keys screen: an action, where it is live, and the
    /// key that reaches it there.
    ///
    /// Built from the keymap in force rather than from the default, so an
    /// unbinding leaves the row rather than the row disappearing with the
    /// key — you have to be able to see what you turned off.
    pub(crate) fn key_rows(&self) -> Vec<KeyRow> {
        let active = uze_keys::active();
        let default = uze_keys::default_keymap();
        let mut pairs: Vec<(uze_keys::Scope, uze_keys::Action)> = default
            .bindings()
            .iter()
            .chain(active.bindings())
            .map(|binding| (binding.scope, binding.action))
            .collect();
        pairs.sort_by_key(|(scope, action)| {
            (
                uze_keys::ALL_SCOPES
                    .iter()
                    .position(|candidate| candidate == scope)
                    .unwrap_or(usize::MAX),
                uze_keys::ALL_ACTIONS
                    .iter()
                    .position(|candidate| candidate == action)
                    .unwrap_or(usize::MAX),
            )
        });
        pairs.dedup();
        let chord_in = |keymap: &uze_keys::Keymap, scope, action| {
            keymap
                .bindings()
                .iter()
                .find(|binding| binding.scope == scope && binding.action == action)
                .map(|binding| binding.chord)
        };
        let needle = self.key_screen.filter.trim().to_lowercase();
        pairs
            .into_iter()
            .map(|(scope, action)| KeyRow {
                scope,
                action,
                chord: chord_in(&active, scope, action),
                default_chord: chord_in(default, scope, action),
            })
            .filter(|row| {
                needle.is_empty()
                    || row.action.label().to_lowercase().contains(&needle)
                    || row.action.description().to_lowercase().contains(&needle)
                    || row.scope.heading().to_lowercase().contains(&needle)
                    || row
                        .chord
                        .is_some_and(|chord| chord.to_string().contains(&needle))
            })
            .collect()
    }

    pub(crate) fn selected_key_row(&self) -> Option<KeyRow> {
        self.key_rows().get(self.key_screen.selected).copied()
    }

    /// Everything reachable from here, each with the key that reaches it.
    ///
    /// Two sources, because "reachable" has two halves: what the keymap
    /// binds in the scopes underneath the index, and what the selected row
    /// offers — which includes actions that deliberately hold no chord at
    /// all. An action with no key is a finished design, and the index is
    /// where someone finds it.
    pub(crate) fn action_index_rows(
        &self,
        scopes: &[uze_keys::Scope],
        filter: &str,
    ) -> Vec<(uze_keys::Action, Option<uze_keys::Chord>)> {
        let keymap = uze_keys::active();
        let mut rows = keymap.available(scopes);
        let offered = self
            .selected_offers()
            .into_iter()
            .filter(ActionOffer::is_available)
            .map(|offer| offer.action)
            .chain(self.screen_actions());
        for offered in offered {
            if !rows.iter().any(|(action, _)| *action == offered) {
                rows.push((offered, keymap.chord_for(offered, scopes)));
            }
        }
        crate::ui::widget::action_index::narrowed(rows, filter)
    }

    /// What this screen can do that is about no row of it, and holds no
    /// key: the index is the keyboard's way to it.
    fn screen_actions(&self) -> Vec<uze_keys::Action> {
        match self.route {
            Route::Harnesses => {
                let mut actions = vec![uze_keys::Action::AnalyzeContext];
                if self
                    .remembered
                    .context_plan
                    .as_ref()
                    .is_some_and(ContextPlan::has_changes)
                {
                    actions.push(uze_keys::Action::ApplyContextPlan);
                }
                actions
            }
            _ => Vec::new(),
        }
    }

    /// What can be done to whatever is selected on this screen.
    ///
    /// Read from the entity itself, never decided here: the drawer's
    /// buttons and the index both ask this, which is what keeps them from
    /// disagreeing about whether a plugin can be updated.
    pub(crate) fn selected_offers(&self) -> Vec<ActionOffer> {
        match self.route {
            Route::Marketplace => self.market_offers(),
            Route::Harnesses => self
                .selected_harness()
                .map(HarnessHealth::offers)
                .unwrap_or_default(),
            Route::Keys => self
                .selected_key_row()
                .map(|row| uze_application::application::offers::key_offers(row.custom()))
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn selected_harness(&self) -> Option<&HarnessHealth> {
        let index = *self
            .harness_visible_indices()
            .get(self.remembered.harness_screen.selected)?;
        self.remembered.doctor.as_ref()?.harnesses.get(index)
    }

    /// The read the Settings screen is missing, or `Intent::None`.
    ///
    /// Arriving asks for it (see [`Self::set_route`]), but arriving is not
    /// the only way onto the screen: the management modal reopens on the
    /// screen it was left on, restored without passing through a route
    /// change, and that screen used to stay empty until clicked again.
    pub(crate) fn settings_intent(&self) -> super::worker::Intent {
        if self.route == Route::Settings && !self.settings_read {
            super::worker::Intent::LoadSettings
        } else {
            super::worker::Intent::None
        }
    }

    /// Walks the Settings list, stepping over headings rather than
    /// landing on them: a selection sitting on a label has nothing to
    /// activate, and pressing Enter there would do nothing with no reason
    /// visible on screen.
    pub(crate) fn move_settings_selection(&mut self, delta: isize) {
        let rows = self.settings_rows();
        if rows.is_empty() || delta == 0 {
            return;
        }
        let step = delta.signum();
        let mut index = self.settings_selected.min(rows.len() - 1);
        for _ in 0..delta.unsigned_abs() {
            let next_choice = std::iter::successors(Some(index), |row| {
                row.checked_add_signed(step)
                    .filter(|next| *next < rows.len())
            })
            .skip(1)
            .find(|row| rows[*row].selectable());
            match next_choice {
                Some(row) => index = row,
                None => break,
            }
        }
        self.settings_selected = index;
    }

    /// Puts the selection on the theme in force, or on the first thing that
    /// can be chosen when none is. The list opens with a heading, so
    /// starting at zero would start on a label.
    ///
    /// The theme in force rather than the first card, because the client
    /// forgets this screen's selection between visits: landing on `default`
    /// every time read as the chosen theme having been lost.
    pub(crate) fn settle_settings_selection(&mut self) {
        let rows = self.settings_rows();
        if rows
            .get(self.settings_selected)
            .is_some_and(|row| row.selectable())
        {
            return;
        }
        self.settings_selected = rows
            .iter()
            .position(|row| matches!(row, SettingsRow::Theme { active: true, .. }))
            .or_else(|| rows.iter().position(SettingsRow::selectable))
            .unwrap_or(0);
    }

    /// Chooses whatever the selection is on. Which axis it belongs to is
    /// the row's own answer, so there is no mode to be in.
    pub(crate) fn activate_settings(&mut self) -> crate::ui::worker::Intent {
        match self.selected_settings_row() {
            Some(SettingsRow::Theme { id, .. }) => crate::ui::worker::Intent::SelectTheme(id),
            Some(SettingsRow::GlyphSet { id, .. }) => crate::ui::worker::Intent::SelectGlyphSet(id),
            Some(SettingsRow::Chime { chime, .. }) => crate::ui::worker::Intent::SelectChime(chime),
            _ => crate::ui::worker::Intent::None,
        }
    }

    pub(crate) fn move_selection(&mut self, delta: isize) {
        let route = self.route;
        let len = self.list_len(route);
        let Some(screen) = self.list_mut(route) else {
            return;
        };
        screen.selected = step_within(screen.selected, delta, len);
    }

    pub(crate) fn refreshed(&mut self, data: RefreshData) {
        if data.plugins_revision < self.remembered.plugins_revision {
            return;
        }
        let here = data.read_for == self.context();
        let same_root = data.read_for.root == self.context_root;
        let card = self.selected_id();
        self.remembered.plugins_revision = data.plugins_revision;
        self.remembered.plugins = data.plugins;
        self.remembered.doctor = data.doctor;
        self.remembered.resolved_at = Some(Instant::now());
        self.clamp_list_selection(Route::Harnesses);
        self.offer_plugins(data.marketplace_plugins);
        self.remembered.marketplaces = data.marketplaces;
        self.declared_extensions = data.declared_extensions;
        if here {
            self.extension_standings = data.extension_standings;
            self.extension_project = data.extension_project;
            self.recommended = data.recommended;
            self.standings_unread = false;
            self.remembered.extensions_read_for = Some(data.read_for);
        }
        self.builtin_preferences = data.builtin_preferences;
        self.select_id(card.as_deref());
        // The keys stay on preferences only while the drawer still shows
        // the extension they belong to.
        let still_shown = |editor: &PreferencesEditor| {
            self.selected_extension()
                .is_some_and(|extension| PreferenceOwner::of(extension) == editor.owner)
        };
        if self
            .preferences
            .as_ref()
            .is_some_and(|editor| !still_shown(editor))
        {
            self.preferences = None;
        }
        self.reveal_pending();
        if same_root && data.context_status.is_some() {
            self.remembered.context_status = data.context_status;
        }
        if same_root && data.workspace.is_some() {
            self.remembered.workspace = data.workspace;
        }
        // Additive, never a replacement: only the startup refresh carries
        // auto-updates, so an ordinary reload (or a mutation's own refresh)
        // must leave badges already raised exactly where they are.
        for plugin in data.auto_updated {
            if !self.was_just_updated(&plugin) {
                self.remembered.update_badges.push(UpdateBadge {
                    plugin,
                    seen_at: None,
                });
            }
        }
        if here {
            self.status = Status::Idle;
        }
    }

    /// The path the workspace-aware read models resolve against: the
    /// detected workspace root when there is one, else the same answer
    /// resolved directly.
    ///
    /// The fallback resolves rather than handing back the raw cwd, because
    /// this keys UZE-owned state — the prompt history a screen clears is
    /// the one it is listing, and that listing is seeded before the
    /// workspace summary lands (see `worker::recent_prompts`). Reached
    /// only from a key press, never from a frame.
    pub(crate) fn workspace_root(&self) -> PathBuf {
        self.remembered
            .workspace
            .as_ref()
            .map(|workspace| workspace.root.clone())
            .unwrap_or_else(|| uze_application::anchor_root_or_self(&self.context_root))
    }

    /// `Some(root)` exactly when the Application reports the project
    /// environment as `InstallRequired` — the only state the Overview may
    /// offer `i install` in. The state is the Application's verdict, never
    /// re-derived here from lock bytes.
    pub(crate) fn overview_install_path(&self) -> Option<PathBuf> {
        let workspace = self.remembered.workspace.as_ref()?;
        if workspace.project.environment == ProjectEnvironmentState::InstallRequired {
            Some(workspace.root.clone())
        } else {
            None
        }
    }

    pub(crate) fn alerts(&self) -> Vec<Alert> {
        actionable_alerts(self.remembered.doctor.as_ref())
    }

    /// The Overview's table, as it is drawn now.
    pub(crate) fn machine_lines(&self) -> Vec<super::machine::Line> {
        self.remembered.machine.lines(self.alerts().len())
    }

    /// The Overview row the table's selection is on.
    pub(crate) fn machine_line(&self) -> Option<super::machine::Line> {
        self.machine_lines()
            .get(self.remembered.machine.list.selected)
            .copied()
    }

    /// What the Overview asks of the machine this turn of the clock: a
    /// collection once it has stood in front long enough and the last one
    /// no longer stands. Any other screen in front stops one in flight.
    pub(crate) fn machine_intent(&mut self, now: Instant) -> crate::ui::worker::Intent {
        if self.route != Route::Overview {
            self.remembered.machine.leave();
            return crate::ui::worker::Intent::None;
        }
        self.collect_machine(now, false)
    }

    pub(crate) fn collect_machine(
        &mut self,
        now: Instant,
        force: bool,
    ) -> crate::ui::worker::Intent {
        match self.remembered.machine.wanted(now, force) {
            Some((id, cancel, force)) => {
                crate::ui::worker::Intent::CollectMachineOverview { id, cancel, force }
            }
            None => crate::ui::worker::Intent::None,
        }
    }

    pub(crate) fn set_route(&mut self, route: Route) -> crate::ui::worker::Intent {
        self.filtering = false;
        // Harnesses opens straight onto its first entry's detail — the list
        // is short and every row *is* the point of the screen, unlike the
        // Marketplace, which needs browsing before a selection means
        // anything.
        if route == Route::Harnesses {
            self.remembered.harness_screen.selected = 0;
        }
        self.route = route;
        // Settings reads its two lists on arrival rather than per frame:
        // a list that changed between two frames would move the selection
        // out from under the operator, which is the same reason the theme
        // picker carries its own.
        if route == Route::Settings {
            return crate::ui::worker::Intent::LoadSettings;
        }
        crate::ui::worker::Intent::None
    }
}

/// `current` moved by `delta` and held inside a list of `len` rows; `0` for
/// an empty list.
pub(crate) fn step_within(current: usize, delta: isize, len: usize) -> usize {
    len.checked_sub(1)
        .map_or(0, |last| current.saturating_add_signed(delta).min(last))
}
