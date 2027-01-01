//! Workspace client for the persistent local terminal runtime (ADR-038).
//!
//! Presentation deliberately shares the management surface's palette and
//! layout conventions (hairline dividers, no filled panels) so the modal
//! it opens over itself reads as one product, not two.

use super::tui_application;
use crate::ui::SidebarForm;
use crate::ui::extension_host::{EngineHost, WorkspaceHost};
use crate::ui::extension_view;
use crate::ui::root_picker::RootPicker;
use crate::ui::selection::{self, Selection};
use crate::ui::theme::{self, Symbol, Token};
use crate::ui::widget::ToastKind;
use crate::ui::widget::{action_index, text};
use crossterm::event::{
    self, Event, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};
use ratatui::{
    layout::{Constraint, Direction, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, Padding, Paragraph, Wrap},
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    io::{self, BufReader},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use uze_application::AgentIdentity;
use uze_application::path::Canonical as _;
use uze_application::{
    AgentView, DeliveryOutcome, DeliveryReport, Evaluation, TargetSyncReport, UpstreamSync,
    WorkStateView,
};
use uze_application::{Result, UzeError, UzeHome};
use uze_extensions::bits;
use uze_extensions::{
    ExtensionHit, architect, code, review, spec,
    view::{ScrollDirection, ViewHit},
};
use uze_keys::{Action, Chord, Key};
use uze_terminal::{
    Attached, CellAttributes, ClientEvent, ClientRequest, Cursor, PROTOCOL_VERSION, PaneDamage,
    PaneId, PaneSnapshot, RenderCell, Replaced, Session, Space, SpaceId, Tab, TabId, TerminalColor,
    answer_to_attach, attach, read_event, send_request,
};

mod gestures;
mod launch_overrides;
mod pickers;
mod surfaces;
mod tabs;

use gestures::*;
use launch_overrides::*;
use pickers::*;
use surfaces::*;
pub(super) use tabs::*;

mod reads;

pub(super) use reads::*;

mod activity;
mod agents;
use agents::StatusAnswer;
mod answers;
mod approval;
mod declared;
mod extension_offer;
use declared::*;
mod events;
mod front;
mod interrupt;
mod lanes;
mod notices;
mod overview_question;
mod pane_link;
mod proposal;
mod space_issues;
mod space_overview;
mod worktree_removal;

/// Input/redraw cadence. Unlike the pane content itself — which the server
/// now pushes on PTY output instead of the client polling for it (see
/// ADR-038 follow-up: the previous per-frame `Refresh` request serialized
/// every cell of every pane up to 60x/sec regardless of activity, which is
/// what made typing feel like it hung under any real system load) — this
/// timeout only bounds keyboard/mouse latency.
const POLL: Duration = Duration::from_millis(16);
/// The most input events handled between two frames, so a flood of input
/// cannot hold the frame back indefinitely.
const EVENTS_PER_FRAME: usize = 64;
/// How long the menu of agents stays after the last key that walked the
/// spaces or agents.
const MENU_FOLLOW: Duration = Duration::from_millis(1200);

/// The theme's `status.working` frames configure the hidden `indicatif`
/// spinner that schedules this animation. Ratatui owns the alternate screen,
/// so it paints the frame instead of letting indicatif write to stderr.
const AGENT_ACTIVITY_TICK: Duration = Duration::from_millis(120);

/// How long a pressed control wears its pressed skin. Long enough to be
/// seen at a glance, short enough that it reads as the press itself and
/// never as a state the control got stuck in.
const PRESS_FLASH: Duration = Duration::from_millis(140);

/// How long after the workspace opens the machine Overview is first
/// collected in the background: past the opening's own reads.
const MACHINE_SYNC_FIRST: Duration = Duration::from_secs(20);

/// How often the machine Overview is collected in the background from then
/// on: often enough to read a harness's records before it deletes them.
const MACHINE_SYNC: Duration = crate::ui::machine::SYNC_EVERY;
/// The least time between two rings of the bell. Agents started together
/// tend to finish together, and one sound says "go look" as well as four.
const CHIME_COOLDOWN: Duration = Duration::from_secs(4);
/// How long a finished turn must stay finished before it rings. The turn
/// detector calls a turn over after [`AGENT_QUIET_AFTER`] without a
/// repaint, which a long tool call or a pause to think also reaches; the
/// sidebar can afford that, because a spinner that comes back costs
/// nothing, but a bell that sounds on every pause is the one thing this
/// feature must not be. A pause the agent resumes from inside this window
/// never rings; one it does not — finished, or waiting on the operator —
/// is exactly what the bell is for.
const CHIME_SETTLE: Duration = Duration::from_secs(10);
/// How long an agent pane must stay quiet before its work reads as
/// finished. Counted in missed beats: at the once-a-second a harness
/// keeps while it waits, this is five of them, which a phase change
/// between tools does not reach and a finished turn passes straight
/// through. Agent harnesses animate while they work — a spinner, an
/// elapsed-token counter — so a pane that is genuinely busy keeps emitting
/// damage well inside this window even across a slow tool call, and a pane
/// that stops emitting has stopped working. Long enough to ride out a
/// harness that redraws less eagerly, short enough that "done" arrives
/// while the user still cares; unlike the previous 10s window, guessing
/// low is no longer terminal because renewed output re-enters `Working`
/// on its own (see [`WorkspaceModel::note_agent_output`]).
const AGENT_QUIET_AFTER: Duration = Duration::from_secs(5);
/// How long a shell must stay at its prompt before its program counts as
/// finished. Longer than the runtime's once-a-second status probe: a
/// sequence (`make && ./run`, a loop) hands the terminal back to the shell
/// between its commands, and a probe landing in that gap must be followed
/// by one that sees the next command before the first reads as done.
const SHELL_SETTLE: Duration = Duration::from_secs(2);

/// What a pane's repainting has to look like before it reads as an agent
/// at work: a *beat*, not a rate.
///
/// A harness running a turn keeps its own clock on screen — a spinner
/// while it thinks, an elapsed counter while it waits on a tool — and the
/// slowest of those ticks about once a second. An idle one repaints too,
/// but sporadically: a rotating hint, a status line, a pasted image being
/// laid out. What tells them apart is the *rhythm*, and this used to ask
/// the wrong question of it: five frames inside one second, which only a
/// spinner mid-animation can answer. A harness sitting on `· 1m 23s`
/// while a tool call runs paints once a second, never reaches five, and
/// read as stopped — with the terminal moving the whole time.
///
/// So: enough beats to be a rhythm ([`AGENT_BEATS`]) inside a window
/// short enough that only a rhythm fits in it
/// ([`AGENT_BEAT_WINDOW`]), spanning long enough not to be one frame
/// arriving in pieces ([`AGENT_BEAT_SPAN`]). A once-a-second counter
/// passes. A hint that turns over every half minute does not, which is
/// what the old threshold was protecting against — treating any single
/// repaint as work is what left merely-open agents spinning forever.
///
/// Counted, deliberately, rather than measured against the widest gap in
/// the window. Judging the gaps was tried and is worse: a harness that
/// pauses two seconds between phases puts one wide pair in the window,
/// and every call for as long as that pair is retained fails on it — the
/// status dropped out of `Working` and came back once the pair aged off,
/// which is a flicker where the old rule at least held still. A count
/// over a short window says the same thing about cadence and cannot be
/// poisoned by one hiccup.
const AGENT_BEAT_WINDOW: Duration = Duration::from_millis(3500);
const AGENT_BEAT_SPAN: Duration = Duration::from_millis(900);
const AGENT_BEATS: usize = 3;

/// A pane echoes what the user types or pastes, and that echo is damage
/// like any other. Damage inside the window that input opens is treated
/// as that echo, not as the agent working — otherwise composing a prompt,
/// or dropping an image into one, would light the sidebar up as busy.
/// Enter is exempt: it marks the pane busy explicitly. A paste gets the
/// longer window because the harness reflows its whole prompt box around
/// the pasted content, well after the bytes themselves landed.
const AGENT_ECHO_GRACE: Duration = Duration::from_millis(150);
const AGENT_PASTE_GRACE: Duration = Duration::from_millis(750);

/// A pane the client just resized — on attach, on a tab switch, on a
/// terminal resize — redraws because we asked it to, and that redraw is
/// not the agent working either.
///
/// A fixed window could not say how long that takes. Re-laying out a long
/// conversation runs well past a second, so the window shut in the middle
/// of the redraw and the rest of it read as a beat: selecting a finished
/// agent put it straight back on the spinner, which is the one thing
/// looking at it was supposed to settle. So the window *follows* the
/// redraw — each frame pushes it out by [`AGENT_SETTLE_QUIET`] — and
/// [`AGENT_SETTLE_CAP`] is the promise that it ends: past that, a pane
/// still painting is painting for itself, and a turn running through a
/// resize is understated once rather than muted for as long as it runs.
const AGENT_REDRAW_GRACE: Duration = Duration::from_millis(1000);
const AGENT_SETTLE_QUIET: Duration = Duration::from_millis(400);
const AGENT_SETTLE_CAP: Duration = Duration::from_millis(2500);

use approval::*;
use extension_offer::*;
use interrupt::*;
use overview_question::*;
use proposal::*;
use space_issues::*;
use space_overview::*;
use worktree_removal::*;
mod input;
mod recent;
mod render;
pub(super) mod session;
use input::*;
use recent::*;
use render::*;
use session::*;

/// Why an attach ended.
pub(crate) enum WorkspaceExit {
    /// The terminal runtime stopped answering. `super::run` attaches
    /// again rather than leaving the operator with a frozen session.
    Disconnected,
    Quit,
    /// The operator asked to restart into the installed release.
    Restart,
}

/// How often every visible repository's tasks are re-read even when no
/// pane went quiet — a task delivered from another client, a branch
/// integrated by hand, a checkout removed.
const TASK_REFRESH: Duration = Duration::from_secs(20);

/// How often each checkout on screen is asked whether Git recorded
/// anything in it. A handful of `stat`s per checkout and no process, so a
/// commit an agent makes mid-turn is drawn within about this long rather
/// than on the next [`TASK_REFRESH`].
const CHECKOUT_WATCH: Duration = Duration::from_secs(1);

/// How often each visible project's target is brought in line with its
/// remote, and therefore how far behind the team a new agent can start.
/// A network round trip, so far less often than [`TASK_REFRESH`]; a
/// delivery fetches for itself and never trusts this one.
const TARGET_SYNC: Duration = Duration::from_secs(3 * 60);

/// The widest a notice may draw in the header. Past this it is elided:
/// the chip shares one row with the tabs, and a message that pushes them
/// off the strip costs more than it says.
const NOTICE_WIDTH: usize = 34;
/// How long an outcome stays on screen before it leaves on its own. Longer
/// than a glance and shorter than a distraction; one that must be answered
/// is not on this clock at all.
const TOAST_TTL: Duration = Duration::from_secs(6);
/// How many outcomes the stack holds. Past this the oldest goes: the
/// reader is looking at the newest, and a column tall enough to need
/// scrolling has stopped being a transient message.
const MAX_TOASTS: usize = 4;

/// An agent's tab, and the space it opens in.
struct AgentTab {
    space: SpaceId,
    label: String,
    command: Vec<String>,
    cwd: PathBuf,
    agent: String,
    /// The secret the placement issued this launch (`UZE_AGENT_KEY`).
    launch_key: String,
    /// Variables the launch carries beside its identity: the agent's
    /// overrides, when no UZE launcher carries them.
    env: Vec<(String, String)>,
    size: (u16, u16),
}

/// Everything reachable with `scopes` open, each with the key that
/// reaches it, and then what was `offered` there without one. The
/// workspace's counterpart to the management model's own
/// `action_index_rows` — the same question, read from the same keymap, so
/// the two surfaces cannot describe themselves differently.
fn action_index_rows(
    scopes: &[uze_keys::Scope],
    offered: &[uze_keys::Action],
    filter: &str,
    disabled: &std::collections::BTreeSet<String>,
) -> Vec<(uze_keys::Action, Option<uze_keys::Chord>)> {
    let keymap = uze_keys::active();
    let mut rows = keymap.available(scopes);
    for action in offered {
        if !rows.iter().any(|(listed, _)| listed == action) {
            rows.push((*action, keymap.chord_for(*action, scopes)));
        }
    }
    rows.retain(|(action, _)| super::extension_switch::offered(*action, disabled));
    action_index::narrowed(rows, filter)
}

/// The open index of everything, in the workspace client.
///
/// Carries the scopes it was opened over: what is reachable is a question
/// about what was open underneath, not about the index itself.
struct ActionIndexOverlay {
    scopes: Vec<uze_keys::Scope>,
    /// What was on offer underneath that holds no key — a work row's rarer
    /// moves, delivering a whole space — which the index is the keyboard's
    /// way to.
    offered: Vec<uze_keys::Action>,
    filter: String,
    selected: usize,
    /// Whether the pointer holds its scrollbar, from the press on the
    /// track to the release: a drag moves the list only then.
    grabbed: bool,
}

/// What an evaluation of `cwd` is reserved under.
///
/// The repository a slot hangs off — [`uze_application::slot_key`], which
/// is where the rule that every slot of a repository is one answer lives.
/// Kept as a name here because it reads as the *key* at every call site,
/// and a reader following one should land on the rule rather than on a
/// path helper.
fn evaluation_key(cwd: &Path) -> PathBuf {
    uze_application::slot_key(cwd)
}

/// What a delivery leaves on screen: the ending, in as few words as name
/// it. No label of its own — whoever shows it decides whether the task it
/// is about still needs naming (see `WorkspaceModel::notice_chip`) — and
/// no restatement of what the pane it came from already says at length.
fn describe_delivery(report: &DeliveryReport) -> String {
    let outcome = describe_delivery_outcome(report);
    match report.warnings.as_slice() {
        [] => outcome,
        warnings => format!("{outcome} · {}", warnings.join(" · ")),
    }
}

fn describe_delivery_outcome(report: &DeliveryReport) -> String {
    match &report.outcome {
        DeliveryOutcome::Merged => format!(
            "merged {} {}",
            theme::glyph(Symbol::ArrowTo),
            report.task.target
        ),
        DeliveryOutcome::Published {
            request: Some(request),
            ..
        } => format!("synced {} #{request}", theme::glyph(Symbol::ArrowTo)),
        DeliveryOutcome::Published { request: None, .. } => "published".to_owned(),
        DeliveryOutcome::Refused(reason) => reason.clone(),
        DeliveryOutcome::AwaitingApproval(_) => "gate awaits approval".to_owned(),
        DeliveryOutcome::Conflicted { .. } => "conflict".to_owned(),
        DeliveryOutcome::Failed { .. } => "checks failed".to_owned(),
    }
}

/// What starting `uze` in a directory asks of the workspace.
///
/// A project somebody chose is a request: `cd` into it, start uze, and the
/// space working there is in front, opened when none is. The home
/// directory is not a choice — it is where a shell starts when nobody said
/// otherwise — so starting there lands where the session already is and
/// adds nothing. Without the distinction, every launch from home would
/// open another space.
///
/// This never leaves the workspace empty: a server with nothing persisted
/// bootstraps a space at the seat it was started with, before any client
/// attaches.
fn seating_at(seat: uze_terminal::SpaceSeat) -> uze_terminal::Seating {
    if uze_platform::home::is_home(&seat.project) {
        return uze_terminal::Seating::WhereItLeftOff;
    }
    uze_terminal::Seating::Open(seat)
}

/// Whether this attach asks the server for the space working in the
/// launch directory's project.
///
/// Only the process's first attach does. An attach after the runtime went
/// away is a fresh attach of the *same* run, and asking again there would
/// reopen a space the operator closed in between — the launch directory
/// would resurrect it, and closing it would look broken rather than
/// deliberate.
///
/// Even the first attach only *asks*; whether asking may create is
/// [`seating_at`]'s question.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Landing {
    /// The run's first attach: the directory `uze` was started in gets a
    /// space, created when none is open for it.
    AtLaunchDirectory,
    /// An attach after the first: the session already knows where the
    /// operator was, and a space they closed stays closed.
    WhereItLeftOff,
}

/// The active theme, in the shape the terminal runtime speaks: plain
/// triples, since that crate holds no opinion about appearance.
fn active_palette() -> uze_terminal::Palette {
    let theme = uze_theme::active();
    let triple = |token| {
        let rgb = theme.color(token);
        (rgb.0, rgb.1, rgb.2)
    };
    let background = theme.color(Token::SurfaceBackground);
    uze_terminal::Palette {
        scheme: if background.is_light() {
            uze_terminal::Scheme::Light
        } else {
            uze_terminal::Scheme::Dark
        },
        foreground: triple(Token::TextPrimary),
        background: triple(Token::SurfaceBackground),
        ansi: std::array::from_fn(|index| triple(Token::ANSI[index])),
    }
}

pub(crate) fn attach_workspace(
    terminal: &mut super::TerminalSession,
    // The directory `uze` was started in and the kind its space is created
    // as when this client is the one to create it — decided before the
    // attach, once per run of the loop: one Git read on the way in, never
    // inside it.
    launch: &uze_terminal::SpaceSeat,
    layout: &mut uze_application::ClientLayout,
    memory: &mut WorkspaceMemory,
    home: &UzeHome,
    manage: &mut super::management::ManagementMemory,
    landing: Landing,
) -> Result<WorkspaceExit> {
    // The handshake below must ship the real terminal size: it sizes the PTY
    // used for the session's *already-selected* pane (e.g. a tab restored
    // from a prior attach), and the per-frame resize further down only
    // corrects the size actually visible in that loop's compute_layout call.
    // A placeholder here previously left a stale-selected pane pinned to a
    // wrong fixed size until something happened to trigger a fresh resize.
    // `layout.sidebar.width` carries over whatever the user last dragged
    // it to, so the pane starts at its real width immediately instead of
    // assuming the sidebar's responsive default.
    let size = terminal.size()?;
    // No drawer: which one stands open belongs to the space this client
    // lands in, which the server has not said yet; the first frame's
    // resize narrows the pane if one does.
    let geometry = compute_layout(
        Rect::new(0, 0, size.width, size.height),
        layout.sidebar.width,
        render::Reserved {
            bar: true,
            sidebar: handshake_form(&layout.workspace),
            ..render::Reserved::default()
        },
    );
    let (columns, rows) = (geometry.pane.width, geometry.pane.height);

    // One server per user; what the launch directory decides is which
    // space this client lands in, and only on the run's first attach (see
    // `Landing`). Resolving the project *before* attaching is what makes a
    // repository and a subdirectory of it land in the same space.
    let seat = uze_terminal::SpaceSeat {
        project: uze_application::project_root_of(&launch.project),
    };
    let Attached {
        mut stream,
        replaced,
    } = attach(&seat, &active_palette()).map_err(runtime_error)?;
    let mut reader = BufReader::new(stream.try_clone().map_err(io_error)?);
    send_request(
        &mut stream,
        &ClientRequest::Attach {
            version: PROTOCOL_VERSION,
            columns,
            rows,
            seating: match landing {
                Landing::AtLaunchDirectory => seating_at(seat),
                Landing::WhereItLeftOff => uze_terminal::Seating::WhereItLeftOff,
            },
            key: uze_terminal::server_key(),
        },
    )
    .map_err(runtime_error)?;
    // Read before anything else is sent: a server that turns this client
    // away says why and hangs up, and the reason is what the person reads,
    // never the broken pipe the palette below would have met.
    let taken_on = answer_to_attach(&mut reader).map_err(runtime_error)?;
    // The server owns what a pane's program is told when it asks the
    // terminal what colours it is drawn in, but not what those colours are —
    // this client does. Sent on every attach, because the server outlives
    // any one client and must not keep answering with a palette nobody is
    // drawing any more.
    send_request(&mut stream, &ClientRequest::SetPalette(active_palette()))
        .map_err(runtime_error)?;
    let (events, receiver) = mpsc::channel();
    for event in taken_on {
        let _ = events.send(event);
    }
    let parent = tracing::Span::current();
    thread::spawn(move || {
        let _span = tracing::debug_span!(parent: &parent, "tui.terminal_events").entered();
        while let Ok(Some(event)) = read_event(&mut reader) {
            if events.send(event).is_err() {
                break;
            }
        }
    });
    // Keyed on the root of the space the prompt was typed in — the same
    // answer the management Overview reads against. Writes run on their
    // own thread so a keystroke never waits on the filesystem, and the
    // thread ends when `model` drops its sender at the end of this attach.
    let (prompt_recorder, recorded_prompts) =
        mpsc::channel::<(PathBuf, uze_application::PromptOrigin, String)>();
    let parent = tracing::Span::current();
    thread::spawn({
        let home = home.clone();
        move || {
            let _span = tracing::info_span!(parent: &parent, "tui.attach_workspace").entered();
            let app = writer_application(home);
            while let Ok((root, origin, prompt)) = recorded_prompts.recv() {
                // Its failure is traced by the service itself.
                if let Some(app) = &app {
                    let _ = app.workspace().record_prompt(&root, &origin, &prompt);
                }
            }
        }
    });
    // This client's own shape, written the same way and for the same
    // reason: folding a section is a click, and a click never waits on the
    // filesystem. The thread writes the whole layout from the copy it was
    // handed, and every section of it — the modal's included — arrives
    // in the shape, so the copy is exact.
    let (layout_recorder, remembered_layouts) = mpsc::channel::<WorkspaceShape>();
    let parent = tracing::Span::current();
    let layout_writer = thread::spawn({
        let home = home.clone();
        let mut layout = layout.clone();
        move || {
            let _span = tracing::info_span!(parent: &parent, "tui.attach_workspace").entered();
            let app = writer_application(home);
            while let Ok(shape) = remembered_layouts.recv() {
                shape.apply_to(&mut layout);
                // Its failure is traced by the service itself.
                if let Some(app) = &app {
                    let _ = app.workspace().save_client_layout(&layout);
                }
            }
        }
    });
    let mut model = WorkspaceModel {
        dirty: true,
        last_size: (columns, rows),
        sidebar_width: layout.sidebar.width,
        first_steps_collapsed: layout.first_steps.collapsed,
        first_steps_closed: layout.first_steps.closed,
        steps_taken: layout.first_steps.taken.clone(),
        disabled_extensions: super::extension_switch::disabled(),
        registered_keys: BTreeMap::new(),
        timeline_collapsed: layout.workspace.timeline_collapsed,
        timeline_rows: layout.workspace.timeline_rows,
        collapsed_spaces: layout.workspace.collapsed_spaces.clone(),
        last_harness: layout.workspace.last_harness.clone(),
        focus: layout.workspace.focus_mode,
        prompt_recorder: Some(prompt_recorder),
        layout_recorder: Some(layout_recorder),
        management_layout: layout.management.clone(),
        remembered: std::mem::take(&mut memory.remembered),
        ..WorkspaceModel::default()
    };
    if let Some(replaced) = replaced {
        model.raise_toast(
            ToastKind::Told,
            "runtime replaced",
            replaced_detail(replaced),
            None,
        );
    }
    // A registered harness set doesn't change mid-session, so this is built
    // once per attach.
    let identities = agent_identities(home);
    let activity_spinner = ProgressBar::new_spinner();
    activity_spinner.set_draw_target(ProgressDrawTarget::hidden());
    let activity_frames = theme::frames(Symbol::StatusWorking);
    let activity_ticks: Vec<&str> = activity_frames.iter().map(String::as_str).collect();
    activity_spinner.set_style(ProgressStyle::default_spinner().tick_strings(&activity_ticks));
    let next_activity_tick = Instant::now();
    // The server's session/pane state is persistent — attaching again
    // finds the same shells exactly as they were left. But the client's
    // view of that session and its panes always starts empty (only what it
    // resolved on its own carries over, see `WorkspaceMemory`), so without
    // this wait the very first frame renders before the server's initial
    // `Snapshot` reply lands, flashing the "starting shell…"
    // placeholder and repainting the whole pane a moment later — reading
    // as a lost/reset session even though nothing server-side ever was. A
    // generous timeout is still a safety net, not the expected path: this
    // is a local Unix socket round trip, normally sub-millisecond, and the
    // alternate screen is already open (see `super::TerminalSession`), so
    // this blocks inside a continuously open uze, not a flash back to the
    // shell.
    while model.session.is_none() || model.panes.is_empty() {
        match receiver.recv_timeout(Duration::from_millis(500)) {
            Ok(event) => model.apply(event, &identities),
            Err(_) => break,
        }
    }
    // Attaching makes the whole workspace repaint: the client has no
    // baseline to diff against, and the panes it inherits are mid-screen.
    // None of that is an agent starting a turn, which is what made every
    // open agent spin for a few seconds each time uze was reopened.
    model.note_attach_redraw();
    // The loop's own state, gathered into one value so an event handler
    // reaches for a field instead of closing over a dozen locals — see
    // `session::Attach`.
    let mut attach = Attach {
        model,
        stream,
        home,
        identities,
        // The answer channels outlive this attach with the rest of the
        // memory: a read still running when the runtime goes away lands
        // after the client attaches again.
        channels: &memory.channels,
        spinner: activity_spinner,
        next_tick: next_activity_tick,
        asked_for_a_tab: false,
        manage_memory: manage,
        keyboard: terminal.keyboard(),
        theme_generation: uze_theme::generation(),
        asker: crate::asker::asker(),
    };
    // Every way out of the loop — a quit, a runtime gone, an error — must
    // hand the model's memory back, so the loop runs inside one call whose
    // result is read only after that handover.
    // An event read while draining a burst and put back for after the
    // frame (see the drain at the end of the loop).
    let mut held: Option<Event> = None;
    let mut painter = crate::ui::graphics::Painter::default();
    // Which terminal this is decides how a notification is shown in it,
    // and it does not change while the client runs.
    let term_program = std::env::var("TERM_PROGRAM").ok();
    let outcome: Result<WorkspaceExit> = (|| loop {
        if let Flow::Exit(exit) = attach.pump(&receiver) {
            return Ok(exit);
        }
        attach.model.settle_menu(Instant::now());
        let size = terminal.size()?;
        let geometry = compute_layout(
            Rect::new(0, 0, size.width, size.height),
            attach.model.sidebar_width,
            attach.model.reserved(),
        );
        let viewport = Viewport {
            size,
            columns: geometry.pane.width,
            rows: geometry.pane.height,
            layout: geometry,
        };
        if (viewport.columns, viewport.rows) != attach.model.last_size {
            attach.model.last_size = (viewport.columns, viewport.rows);
            attach.model.dirty = true;
            let focused = attach.model.focused_pane();
            resize_pane(
                &mut attach.stream,
                &mut attach.model,
                focused,
                viewport.columns,
                viewport.rows,
            );
        }
        // The copy reaches the terminal before the frame that says it was
        // made, so nobody reading "copied" can find the clipboard unwritten.
        if let Some(text) = attach.model.clipboard.take() {
            terminal.emit(&selection::osc52(&text));
        }
        if attach.model.dirty {
            let mut hits = Vec::new();
            let mut metrics = render::FrameMetrics::default();
            let model = &attach.model;
            let identities = &attach.identities;
            let mut uncovered = Vec::new();
            terminal.draw(|frame| {
                crate::ui::graphics::take_placed();
                render(frame, model, identities, &mut hits, &mut metrics);
                uncovered = crate::ui::graphics::take_placed();
                uncovered.retain(|(_, placement)| placement.uncovered_in(frame.buffer_mut()));
            })?;
            for pixels in painter.after_frame(&uncovered) {
                terminal.emit(&pixels);
            }
            attach.model.hits = hits;
            attach.model.marquee = metrics.marquee;
            attach.model.tree_overflow = metrics.tree_overflow;
            attach.model.remembered.tree_scroll = attach
                .model
                .remembered
                .tree_scroll
                .min(metrics.tree_overflow);
            if let Some(rendered) = metrics.surface {
                attach.model.navigator_scroll = rendered.navigator_scroll;
                attach.model.surface_frame = rendered;
            }
            if let Some(frame) = metrics.recent {
                attach.model.recent.scroll = frame.scroll;
                attach.model.recent.bar = frame.bar;
            }
            attach.model.absorb_overview_frame(metrics.overview);
            attach.model.absorb_manage_frame(metrics.manage);
            attach.model.dirty = false;
            attach.model.settle_after_the_frame();
        }
        for pixels in painter.take_ready() {
            terminal.emit(&pixels);
        }
        attach
            .model
            .follow_extension_switch(super::extension_switch::disabled());
        if attach
            .model
            .take_ring(super::chime::current(), Instant::now())
            | super::chime::take_preview()
        {
            terminal.ring();
        }
        attach.follow_review();
        for outgoing in attach.model.take_notifications() {
            send_notification(
                &outgoing,
                term_program.as_deref(),
                &mut |bytes| terminal.emit(bytes),
                &mut spawn_desktop,
            );
        }
        // Everything already waiting is handled before the next frame: a
        // burst of keys or wheel ticks is one frame, not one per event.
        let mut timeout = POLL;
        let mut handled = 0;
        while handled < EVENTS_PER_FRAME {
            let event = match held.take() {
                Some(event) => event,
                None => {
                    if !event::poll(timeout).map_err(io_error)? {
                        break;
                    }
                    event::read().map_err(io_error)?
                }
            };
            timeout = Duration::ZERO;
            let moved = attach.model.keys_await_a_frame();
            let admitted = burst_admits(handled, &event, attach.model.dirty, moved);
            if admitted == Admit::Hold {
                held = Some(event);
                break;
            }
            handled += 1;
            if let Flow::Exit(exit) = attach.handle(event, &viewport) {
                return Ok(exit);
            }
            if admitted == Admit::HandleAndDraw {
                break;
            }
        }
    })();
    // The modal is closed on the way out so what it arranged is in the
    // shape, and the shape is handed back so the next attach — or the
    // next run — opens on it.
    attach.close_manage();
    // Put away rather than dropped: the next attach's first session gives
    // it back to its tab, and the engine is not left holding a view no
    // client draws.
    attach.model.suspend_surface();
    attach.model.shape().apply_to(layout);
    // The recorder may still be writing an older shape, and `super::run`
    // writes the final one as soon as this returns: the older write must
    // not land after it.
    drop(attach.model.layout_recorder.take());
    let _ = layout_writer.join();
    memory.remembered = attach.model.remembered;
    outcome
}

/// The form the first frame will draw, from the saved layout: the model
/// that answers it per frame does not exist yet when the pane is sized.
fn handshake_form(workspace: &uze_application::WorkspaceLayout) -> SidebarForm {
    SidebarForm::remembered(workspace.focus_mode)
}

/// What a burst of input does with the next event it reads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Admit {
    Handle,
    /// Handled, and then the frame is drawn before anything else is.
    HandleAndDraw,
    /// Put back for after the frame.
    Hold,
}

/// A resize ends a burst, since what follows it is measured against a
/// viewport only the next turn computes; a pointer event arriving after
/// something already changed the screen waits for it, since it is aimed
/// at what the next frame draws and would be resolved against the hits of
/// the last one. So does what is typed once the keys `moved` on an
/// extension's surface: it is meant for the control the person went to, and
/// only the next frame shows it there.
fn burst_admits(handled: usize, event: &Event, dirty: bool, moved: bool) -> Admit {
    match event {
        Event::Key(_) | Event::Paste(_) if handled > 0 && dirty && moved => Admit::Hold,
        Event::Mouse(_) if handled > 0 && dirty => Admit::Hold,
        Event::Resize(..) => Admit::HandleAndDraw,
        _ => Admit::Handle,
    }
}

/// The client's layout as it stands: the sidebar column, the workspace's
/// own section, the first-steps list, and the management modal's. Sent to
/// the recorder thread on every change and handed back to `super::run`
/// when the attach ends.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WorkspaceShape {
    pub(crate) sidebar: uze_application::SidebarLayout,
    pub(crate) workspace: uze_application::WorkspaceLayout,
    pub(crate) first_steps: uze_application::FirstStepsLayout,
    pub(crate) management: uze_application::ManagementLayout,
}

impl WorkspaceShape {
    fn apply_to(self, layout: &mut uze_application::ClientLayout) {
        layout.sidebar = self.sidebar;
        layout.workspace = self.workspace;
        layout.first_steps = self.first_steps;
        layout.management = self.management;
    }
}

/// `pub(super)` (not private) so `uze_extensions::code` — a crate
/// this one depends on, not a child module of `orchestrator` — can
/// construct `ExtensionHit`s from its own render function; `Extension`
/// below wraps them into the same `hits` vec every other overlay already
/// shares, rather than this workspace client threading a second, parallel
/// hit-testing vec just for one extension.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum WorkspaceHit {
    /// One of recent's rows, by its place in the list.
    RecentRow(usize),
    /// The handle of recent's scrollbar, on the sidebar's divider.
    RecentScrollGrab,
    /// One of the answers to the question recent's row is asking: `true`
    /// for going ahead.
    RecentAnswer(bool),
    /// Recent's search row, which a click starts typing into.
    RecentSearch,
    /// The key beside the search that lists every agent or only the
    /// named ones.
    RecentShowAll,
    /// The sidebar header's name, the way in and out of recent.
    ToggleRecent,
    SelectTab(TabId),
    /// The project an agent's row names. Drawn after that row's
    /// `SelectTab`, so every gesture but a double click lands on the row.
    ProjectName(TabId),
    CloseTab(TabId),
    NewTab,
    /// Opens the new agent's directory step
    /// (`WorkspaceModel::directory_step`) — the "new" on the selected
    /// space's header in the sidebar, creating a new agent tab inside that
    /// space.
    NewAgentMenu,
    /// One row of the open agent picker, by index into its `options`.
    PickAgent(usize),
    /// The agent picker's only row when no harness is set up — opens the
    /// modal on Integrations, where one is.
    SetUpAgent,
    /// A space's header row in the sidebar — click selects it (switching
    /// which space's tabs the tab strip and pane show).
    SelectSpace(SpaceId),
    /// The fold in front of a space's name — minimizes the space to its
    /// header, or opens it again (see `Remembered::collapsed_spaces`).
    ToggleSpaceCollapsed(SpaceId),
    /// The "resume" behind an agent row whose checkout was removed from
    /// under it (see `WorkspaceModel::lost_checkouts`) — opens the agent
    /// picker to put the task it was running back into a slot of its own.
    ResumeLostCheckout(TabId),
    /// One row of the open [`ContextMenu`], by index into its `items` —
    /// generic over whatever action that row is, same pattern
    /// [`WorkspaceHit::PickAgent`] uses for the agent picker.
    ContextMenuAction(usize),
    /// One row of the open menu's submenu, by index into its group.
    ContextSubmenuAction(usize),
    /// A toast's offer to read a project's commands that wait for the
    /// operator's approval: opens the question about them.
    ReviewCommands,
    /// The toast's way to an extension the project offers to enable:
    /// opens the question about it.
    ReviewExtensions,
    /// The bar's warning that extensions need the operator: opens the
    /// Extensions screen on the first of them.
    ReviewAttention,
    /// The bar's restart into the installed release: what
    /// [`Action::RestartUze`] does.
    RestartIntoRelease,
    /// The toast's way to plugin updates that wait for the operator:
    /// opens the plugins screen, where each is updated with its consent.
    ReviewPluginUpdates,
    /// An answer to that question: allow and enable, or put it away.
    ExtensionOfferAnswer(bool),
    /// A row of its list, by index: marks it.
    ExtensionOfferRow(usize),
    /// A row's mark, by index: switches the row.
    ExtensionOfferMark(usize),
    /// The field saying where the answer holds: switches it.
    ExtensionOfferWhere,
    /// The subject's "switch all": every row on, or none once all are.
    ExtensionOfferAll,
    /// The way to everything the marked row asks for, and back.
    ExtensionOfferWhole,
    /// A row of the list's scrollbar: the first row it asks to see.
    ExtensionOfferBar(usize),
    /// The question itself, which a click does not put away.
    ExtensionOfferBody,
    /// An answer to an extension's prompt question: true types it.
    AgentWriteAnswer(bool),
    AgentWriteBody,
    /// One of the answers to that question: `true` approves.
    ApprovalAnswer(bool),
    /// The question itself, which a click on answers nothing.
    ApprovalBody,
    /// One of the answers to whether to interrupt an agent mid-turn to
    /// continue it on another harness: `true` interrupts.
    InterruptAnswer(bool),
    /// That question itself, which a click on answers nothing.
    InterruptBody,
    /// The new agent's popup outside its rows — the line typed into, its
    /// title, its border — which a click on keeps open and answers
    /// nothing.
    NewAgentBody,
    /// A toast's offer to read a machine fact an agent proposed.
    ReviewProposal,
    /// One of the answers to that question.
    ProposalAnswer(ProposalChoice),
    /// That question itself, which a click on answers nothing.
    ProposalBody,
    /// The sidebar's "+ space" control — opens a space and the prompt
    /// that names it.
    NewSpace,
    /// One row of the new agent's directory step, by index into its
    /// current matches — same pattern [`WorkspaceHit::PickAgent`] uses for
    /// the harness step.
    PickDirectory(usize),
    /// One row of the overrides step's list, by its place in the list:
    /// a click takes a completion, as Enter on it marked does, and marks a
    /// choice, as the arrows do.
    OverrideRow(usize),
    /// The `◉`/`○` mark of a choice, by its place among the choices:
    /// switches it, as space on it marked does.
    OverrideToggle(usize),
    /// The close mark of a choice, by its place among the choices: leaves
    /// it out of the launch and forgets one used before, as Delete on it
    /// marked does.
    OverrideClose(usize),
    /// The overrides list's scrollbar, on the popup's edge.
    OverridesScroll,
    /// The tab strip's count of what the focused checkout's upstream has
    /// that it lacks: pulls the target, by fast-forward only. Drawn only
    /// on the target, where the count is.
    PullTarget,
    /// The tab strip's right-corner button — opens the Git extension's
    /// changes of the active tab's checkout — the code surface
    /// hosted in its slot, opened on its diff.
    OpenChanges,
    /// The tab strip's code button — the same surface, opened on the
    /// checkout's file tree.
    ///
    /// Both are drawn unconditionally. A control that comes and goes with
    /// the work is one the operator has to go looking for; what the
    /// changes chip *says* still varies, which is where that signal
    /// lives now.
    OpenFiles,
    /// The tab strip's architect button, beside the code one.
    OpenArchitect,
    /// The tab strip's spec button, first of the three.
    OpenSpec,
    /// A tab strip button for a view a plugin declared, by its slot.
    OpenDeclared(SlotId),
    /// A tab strip button for a drawer a plugin declared, by its slot:
    /// opens it beside the pane, or closes it.
    ToggleDrawer(SlotId),
    /// The docked drawer's left edge, dragged to resize it.
    ResizeDock,
    /// The docked drawer itself, behind what it drew: a click there lends
    /// it the navigation keys and does nothing else.
    DockBody,
    /// The mark that closes a plugin's drawer.
    CloseDrawer,
    /// A plugin's overlay itself, behind what it drew: a click there keeps
    /// it open and does nothing else.
    OverlayBody,
    /// The mark that closes a plugin's overlay.
    CloseOverlay,
    /// The tab strip's overview button, before the three: the space's
    /// overview, lit while it stands in the pane.
    OpenOverview,
    /// A tab of the overview's section bar, by position.
    OverviewSection(usize),
    /// A row of the overview's section in front, by position.
    OverviewRow(usize),
    /// The Memory section's search.
    OverviewMemorySearch,
    /// A number's − or + in the overview's Workspace section: its row, and
    /// whether it adds.
    OverviewStep(usize, bool),
    /// One option of a segmented choice in the overview's Settings form:
    /// its row, and the option's position.
    OverviewChoice(usize, usize),
    /// One of the paths a list's field offers, by position.
    OverviewPick(usize),
    /// The rule along the overview's drawer, or the inspector's, dragged
    /// to resize it: the workspace's drawers share one width.
    ResizeOverviewDrawer,
    /// The text of the overview's drawer: the wheel scrolls it rather than
    /// the section, and a click on it does nothing.
    OverviewDrawer,
    /// The inspector beside a declared view: the wheel scrolls it rather
    /// than the view, and a click on it lends it the moves.
    Inspector,
    /// One of the inspector's tools, by its place among
    /// `WorkspaceModel::inspector_tools`.
    InspectorTool(usize),
    /// The overview's question about the project's commands.
    OverviewReview,
    /// Dropping the overview's workspace edits `agents.yaml` refused.
    OverviewDiscard,
    /// The Remove button under a free worktree in the overview's drawer.
    OverviewRemoveWorktree,
    /// One of the answers to the overview's question: `true` takes the
    /// thing away.
    OverviewAnswer(bool),
    /// The overview's question itself, which a click on answers nothing.
    OverviewQuestionBody,
    /// The overview foot's count of what to check, which lists it.
    OverviewIssues,
    /// The list of the space's issues, which a click on closes nothing.
    OverviewIssuesBody,
    /// A prompt listed in the overview's Agent section, by position.
    DrawerPrompt(usize),
    /// The task mark on a sidebar agent row — opens the catalog of what
    /// every glyph in both columns means, anchored to the mark. A status
    /// column is a wordless vocabulary; this is where it is written down.
    OpenStatusCatalog(Rect),
    /// The tab strip's work-state status when a click answers it (see
    /// `WorkspaceModel::status_answer`): delivers ready work, or sends the
    /// instruction declared for the state to the selected tab's agent.
    StatusAction(TabId),
    /// The same status when nothing answers it. A click does nothing; it
    /// is a target only so the pointer resting on it is told what the
    /// state means.
    StatusReport(TabId),
    /// A hit the open extension's own render pass produced (a file row, a
    /// worktree header, its tree/diff resize handle, its close button —
    /// see `uze_extensions::ExtensionHit`), wrapped instead of given its
    /// own `WorkspaceHit` variant per extension. The one Git extension
    /// today owns every `ExtensionHit` variant that exists; a second
    /// extension adds to that enum, not to this one.
    Extension(ExtensionHit),
    /// The sidebar header's trailing control — opens the management
    /// modal (`WorkspaceModel::manage`), the same as the `SwitchMode`
    /// action does.
    OpenManage,
    /// The open management modal itself. A click inside it is the
    /// modal's to answer against its own hit list; one outside closes it.
    ManageSurface,
    /// One toast's own offer, by its place in the stack as drawn.
    ToastAction(usize),
    /// The mark that puts one toast away.
    DismissToast(usize),
    /// The mark on the modal's title that closes it.
    CloseManage,
    /// The first-steps section's header, which folds it.
    ToggleFirstSteps,
    /// The mark on that header, which puts the section away for good.
    CloseFirstSteps,
    /// The release notice's row, which opens that release's notes.
    OpenReleaseNotes,
    /// The mark on the notice's header, which puts it away.
    DismissRelease,
    /// The mark on an extension's notice, which puts it away.
    DismissExtensionNotice,
    /// One entry of the sidebar's quick strip — performed exactly as the
    /// keyboard performs it, which is why it carries the action rather
    /// than naming a surface: a control that took its own path to the
    /// same place is a second implementation to keep agreeing.
    QuickAction(Action),
    /// A key a hint names, performed the same way. Apart from
    /// [`WorkspaceHit::QuickAction`] only so pointing at one does not
    /// light the other where both offer the same action.
    HintAction(Action),
    /// A view a popup's top border names, reached by the key that opens
    /// it. Apart from [`WorkspaceHit::HintAction`] so pointing at the view
    /// does not light the foot's hint for the same key.
    ViewAction(Action),
    /// An arrow of the new agent's harness field, by the way it moves the
    /// harness (`-1` back, `1` on). Its own target rather than the arrow
    /// keys' hint: on the overrides view those keys move the caret, and
    /// the arrows still change the harness there.
    HarnessArrow(isize),
    /// The new agent popup's line typed into, on either view: a click on
    /// it puts the keys back on the line, leaving nothing marked below.
    PopupLine,
    /// One row of the open index, by position in it.
    ActionIndexEntry(usize),
    /// A row of the index's scrollbar track: the selection that brings its
    /// window there.
    ActionIndexScroll(usize),
    /// The release notes modal's own area: a click on it is reading, and
    /// only one outside it closes the modal.
    ReleaseNotesBody,
    ResizeSidebar,
    /// The sidebar header's mark that puts it away for the focused layout.
    EnterFocus,
    /// The top strip's mark, in the focused layout: brings the sidebar back.
    LeaveFocus,
    /// The top strip's space and agent, in the focused layout: opens the
    /// menu of agents.
    OpenAgentMenu,
    /// The menu of agents' own ground: a press there is the menu's.
    AgentMenuSurface,
}

impl WorkspaceHit {
    /// Whether this is one of recent's own targets, its way in and out
    /// among them.
    pub(super) fn is_recents(self) -> bool {
        matches!(
            self,
            WorkspaceHit::RecentRow(_)
                | WorkspaceHit::RecentScrollGrab
                | WorkspaceHit::RecentAnswer(_)
                | WorkspaceHit::RecentSearch
                | WorkspaceHit::RecentShowAll
                | WorkspaceHit::ToggleRecent
        )
    }
}

/// Resolved entirely through the generic `IntegrationPort` contract
/// (`.id()`/`.display_name()`/`.aliases()`) — never a hardcoded vendor list,
/// which `src/` is not allowed to hold (see
/// `tests/integrations/identity.rs::cli_and_tui_never_names_a_vendor_harness`).
/// A registry that fails to construct (rare — see `src/shim.rs`'s identical
/// `.ok()` fallback) just yields no identities rather than failing the
/// whole workspace session.
fn agent_identities(home: &UzeHome) -> Vec<AgentIdentity> {
    tui_application(home.clone())
        .map(|app| app.workspace().agent_identities())
        .unwrap_or_default()
}

/// The application a writer thread keeps for as long as it runs, built
/// once rather than per message: composing the integrations is the
/// expensive half of a write that is otherwise one small file. A thread
/// that could not build it writes nothing, and says so once.
fn writer_application(home: UzeHome) -> Option<uze_application::UzeApplication> {
    tui_application(home)
        .inspect_err(|error| tracing::warn!(%error, "the client's writes are off this attach"))
        .ok()
}

/// The harnesses the agent picker offers — one row per configured
/// [`AgentIdentity`], `command` set to the program that identity says an
/// agent of it is launched by.
fn agent_options(home: &UzeHome) -> Vec<AgentOption> {
    options_of(&agent_identities(home))
}

/// The harnesses among `identities` set up for the workspace, as a
/// harness field offers them.
fn options_of(identities: &[AgentIdentity]) -> Vec<AgentOption> {
    identities
        .iter()
        .filter(|identity| identity.configured)
        .map(|identity| AgentOption {
            display_name: identity.display_name.to_owned(),
            integration: identity.integration.to_owned(),
            command: TabCommand::of(identity),
            continuity_gap: identity.continuity_gap.clone(),
            overrides: identity.overrides,
        })
        .collect()
}

/// The recognized agent, if any, running in `tab`'s pane — matched against
/// `identities` by the live foreground process name (a shim-launched
/// process reports its invoked alias there via `UZE_SHIM_NAME`, not its raw
/// `comm` — see `uze_terminal::PaneRuntime::foreground_status`). Returns
/// the harness's short binary/alias name (`claude`, `codex`, …) — what
/// decides whether a tab lists under "agents" or "shell" at all.
fn agent_identity_for_tab<'a>(identities: &'a [AgentIdentity], tab: &Tab) -> Option<&'a str> {
    agent_for_tab(identities, tab).map(|identity| identity.binary)
}

/// Whether `tab` is an agent's own: launched for one, or found running one.
/// The launch stamp answers from the tab's first frame; the process name
/// only once the server's probe has seen the harness, which on a slow
/// machine is after a person has already opened a shell beside it — and a
/// shell opened then must still belong to the agent, not to the space.
fn is_agent_tab(identities: &[AgentIdentity], tab: &Tab) -> bool {
    launched_agent_id(tab).is_some() || agent_identity_for_tab(identities, tab).is_some()
}

/// The harness running in `tab`, as [`agent_identity_for_tab`] recognizes
/// it — the whole identity, for a caller that names it to a person.
fn agent_for_tab<'a>(identities: &'a [AgentIdentity], tab: &Tab) -> Option<&'a AgentIdentity> {
    identities
        .iter()
        .find(|identity| tab.pane.process.eq_ignore_ascii_case(identity.binary))
}

/// What the sidebar shows beside one agent tab. These four states are the
/// whole vocabulary, and they are mutually exclusive by the precedence
/// encoded in [`WorkspaceModel::agent_tab_status`] — the single place that
/// decides, so the glyph can never disagree with the model that produced
/// it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AgentTabStatus {
    /// The agent is producing output right now.
    Working,
    /// The agent finished while the user was looking somewhere else, and
    /// the user has not opened the tab since.
    Completed,
    /// The tab the user is on, with nothing in flight.
    Selected,
    /// A quiet agent tab the user is not on.
    Idle,
}

impl AgentTabStatus {
    /// The indicator column, including its trailing space. `tick` only
    /// matters for [`AgentTabStatus::Working`], whose glyph animates.
    pub(super) fn glyph(self, tick: usize) -> String {
        match self {
            AgentTabStatus::Working => format!("{} ", agent_activity_frame(tick)),
            AgentTabStatus::Completed => format!("{} ", theme::glyph(Symbol::StatusCompleted)),
            AgentTabStatus::Selected => format!("{} ", theme::glyph(Symbol::StatusSelected)),
            AgentTabStatus::Idle => format!("{} ", theme::glyph(Symbol::StatusIdle)),
        }
    }

    /// Idle is the only state drawn faint: the other three all report
    /// something the user asked for or needs to notice. Completed is the
    /// one that says something worked, so it alone wears success.
    pub(super) fn color(self) -> Color {
        match self {
            AgentTabStatus::Idle => theme::color(Token::TextFaint),
            AgentTabStatus::Completed => theme::color(Token::StateSuccess),
            AgentTabStatus::Working | AgentTabStatus::Selected => theme::color(Token::Accent),
        }
    }
}

/// How long damage in a pane still reads as something the client asked
/// for rather than the agent working: the deadline now, and the furthest
/// it may ever be pushed to.
///
/// Two instants because the window has to answer two things at once — a
/// redraw is over when the painting stops, and no redraw runs forever.
#[derive(Clone, Copy, Debug)]
struct EchoWindow {
    until: Instant,
    cap: Instant,
}

/// One agent pane's recent repaints and the deadline its busy state runs
/// to. Both halves are load-bearing: the repaints are the evidence that
/// the pane keeps a beat rather than having blinked once, and the
/// deadline is what carries "working" across the gaps in that beat.
#[derive(Debug, Default)]
struct AgentActivity {
    repaints: VecDeque<Instant>,
    working_until: Option<Instant>,
}

impl AgentActivity {
    fn is_working(&self) -> bool {
        self.working_until.is_some()
    }

    /// Records one repaint and reports whether the pane is now keeping a
    /// beat — the shape a harness paints in while a turn is running (see
    /// [`AGENT_BEATS`]).
    fn note_repaint(&mut self, now: Instant) -> bool {
        self.forget_repaints_before(now);
        self.repaints.push_back(now);
        let Some(oldest) = self.repaints.front() else {
            return false;
        };
        let spread = now.duration_since(*oldest);
        self.repaints.len() >= AGENT_BEATS && spread >= AGENT_BEAT_SPAN
    }

    /// Drops the deadline once it has passed, reporting whether this call
    /// is the one that ended the pane's turn, and forgets repaints too old
    /// to still be evidence of animation.
    fn expire(&mut self, now: Instant) -> bool {
        let ended = self.working_until.is_some_and(|deadline| now >= deadline);
        if ended {
            self.working_until = None;
        }
        self.forget_repaints_before(now);
        ended
    }

    fn forget_repaints_before(&mut self, now: Instant) {
        while self
            .repaints
            .front()
            .is_some_and(|at| now.duration_since(*at) >= AGENT_BEAT_WINDOW)
        {
            self.repaints.pop_front();
        }
    }
}

/// Resizes one pane and records that whatever it repaints next is the
/// harness reacting to us. Every resize path goes through here: a pane
/// redrawing on our command is the client's own doing, and counting it as
/// activity is what made every open agent spin for a moment whenever the
/// workspace was opened, a tab selected, or the terminal resized.
fn resize_pane<W: io::Write>(
    stream: &mut W,
    model: &mut WorkspaceModel,
    pane: PaneId,
    columns: u16,
    rows: u16,
) {
    let _ = send_request(
        stream,
        &ClientRequest::Resize {
            pane,
            columns,
            rows,
        },
    );
    model.note_pane_redraw(pane);
}

/// Whether this damage describes an agent painting a frame at all. Damage
/// that redescribes the entire grid is the server having no comparable
/// baseline to diff against — the first push after an attach, or a resize —
/// and counting those is what lit every open agent up as busy for a few
/// seconds whenever the workspace was reopened.
fn is_incremental_repaint(damage: &PaneDamage) -> bool {
    let grid = usize::from(damage.columns) * usize::from(damage.rows);
    !damage.changed.is_empty() && damage.changed.len() < grid
}

/// Whether a creature is still greeting the operator for being selected.
fn workspace_has_a_greeting(model: &WorkspaceModel) -> bool {
    model.greeting_under_way().is_some()
}

/// Whether an agent finished while nobody looked and its creature is
/// drawn: its eyes open and close until somebody opens it, so the clock
/// turns for it. Without the creatures the status dot says it, still.
fn workspace_has_unseen_completion(model: &WorkspaceModel, identities: &[AgentIdentity]) -> bool {
    model.draws_creatures()
        && model.tabs().any(|tab| {
            agent_identity_for_tab(identities, tab).is_some()
                && model.remembered.completed_panes.contains(&tab.pane.id)
        })
}

fn workspace_has_active_agent_operation(
    model: &WorkspaceModel,
    identities: &[AgentIdentity],
) -> bool {
    model.tabs().any(|tab| {
        agent_identity_for_tab(identities, tab).is_some() && model.agent_is_working(tab.pane.id)
    })
}

/// The agent the workspace is *about*, paired with that agent's own
/// pane's working directory.
///
/// The context agent ([`context_agent`]), never whichever tab is
/// selected: a shell opened alongside an agent is part of that agent's
/// context — the whole reason the strip it sits on is the agent's own —
/// so stepping into one must not take the "✦" away and must not change
/// which agent the support dropdown is about. Reading the selected tab
/// instead made the badge blink out on every hop to a shell and back.
///
/// `None` is the one context with no agent to support: the space's own
/// row, which holds shells and nothing else.
fn selected_agent_context(
    model: &WorkspaceModel,
    identities: &[AgentIdentity],
) -> Option<SupportKey> {
    let session = model.session.as_ref()?;
    let agent = context_agent(model, identities)?;
    let tab = session
        .selected_space()
        .tabs
        .iter()
        .find(|tab| tab.id == agent)?;
    let identity = agent_for_tab(identities, tab)?;
    Some((identity.integration.to_owned(), tab.pane.cwd.clone()))
}

/// The overview's Agent section for the agent whose context is in front:
/// the prompts it was given, and the support of its harness — the same
/// agent [`selected_agent_context`] resolves. `None` with no agent in
/// front, where there is no overview to open.
fn agent_panel_in_front(
    model: &WorkspaceModel,
    identities: &[AgentIdentity],
) -> Option<AgentSupportDropdown> {
    let tab = model.tab(context_agent(model, identities)?)?;
    let directory = named_checkout(&tab.pane.cwd);
    let key = selected_agent_context(model, identities);
    let support = key.as_ref().and_then(|key| {
        model
            .remembered
            .agent_support
            .as_ref()
            .filter(|resolution| resolution.key == *key)
            .and_then(|resolution| resolution.support.clone())
    });
    let prompts = launched_agent_id(tab)
        .zip(model.projects.get(&directory))
        .map(|(agent, project)| PromptsOf {
            project: project.clone(),
            agent: agent.to_owned(),
        });
    Some(AgentSupportDropdown {
        support,
        tab: tab.id,
        prompts,
        path: crate::ui::display_project_path(&directory),
        overrides: None,
        key,
        selected: 0,
    })
}

/// Every live agent pane as `(integration, directory)` — the same pair
/// [`selected_agent_context`] resolves, for every tab rather than for the
/// one the workspace is about, since an agent nobody is looking at is
/// exactly the one whose conversation would otherwise go unrecorded.
fn agent_contexts(model: &WorkspaceModel, identities: &[AgentIdentity]) -> Vec<LaunchedAgent> {
    model
        .tabs()
        .filter_map(|tab| {
            let integration = agent_for_tab(identities, tab)?.integration;
            let id = launched_agent_id(tab)?.to_owned();
            // The directory as it was given, not the kernel's note about
            // what became of it: a removed checkout is still where the
            // record says the agent is.
            let cwd = named_checkout(&tab.pane.cwd);
            Some(LaunchedAgent {
                integration: integration.to_owned(),
                id,
                key: launch_variable(tab, uze_terminal::launch::AGENT_KEY_VARIABLE)
                    .unwrap_or_default()
                    .to_owned(),
                cwd,
            })
        })
        .collect()
}

/// Every agent UZE launched across the open spaces, as the extension
/// bridge tells them.
fn bridged_agents(model: &WorkspaceModel, identities: &[AgentIdentity]) -> Vec<BridgedAgent> {
    model
        .session
        .iter()
        .flat_map(|session| &session.workspace.spaces)
        .flat_map(|space| space.tabs.iter().map(move |tab| (space, tab)))
        .filter_map(|(space, tab)| {
            let identity = agent_for_tab(identities, tab)?;
            Some(BridgedAgent {
                harness: identity.integration.to_owned(),
                skill_prefix: identity.skill_prefix,
                id: launched_agent_id(tab)?.to_owned(),
                label: tab.label.clone(),
                space: space.label.clone(),
                checkout: named_checkout(&tab.pane.cwd),
                pane: tab.pane.id,
            })
        })
        .collect()
}

/// The agent a tab was launched for, as the server echoes the launch: the
/// identity the client stamped when it created the tab. `None` for a
/// shell, and for a tab whose agent exited and was respawned as one.
fn launched_agent_id(tab: &Tab) -> Option<&str> {
    launch_variable(tab, uze_terminal::launch::AGENT_IDENTITY_VARIABLE)
}

/// One variable of the launch a tab was created with, as the server echoes it.
fn launch_variable<'a>(tab: &'a Tab, variable: &str) -> Option<&'a str> {
    tab.env
        .iter()
        .find(|(name, _)| name == variable)
        .map(|(_, value)| value.as_str())
}

/// What the header is saying: the work in flight, and nothing else.
///
/// One line, one slot, no clock. It is about something that is happening
/// now, so there is only ever one of them and it goes when the work does
/// — everything that *happened* is a toast, which stacks and retires
/// itself (see [`RaisedToast`]).
/// A short message on screen, and — for one about a single task — enough
/// to tell whether that task is the one currently in front of the
/// operator.
struct Notice {
    text: String,
}

/// An outcome raised for the reader, with the clock that retires it.
///
/// Kept apart from [`Notice`] on purpose: a notice is about work *in
/// flight* and lives in the header for as long as that takes, while this
/// is about work that finished and leaves on its own. Collapsing them
/// would mean one of the two rules — "no deadline" and "gone in six
/// seconds" — winning over a case it is wrong for.
struct RaisedToast {
    kind: crate::ui::widget::ToastKind,
    text: String,
    /// The line under the title: which task, which remote, what the reason
    /// was.
    detail: String,
    raised: Instant,
    /// What the reader may do about it, and what that means. `None` for an
    /// outcome there is nothing to do about.
    offer: Option<(String, WorkspaceHit)>,
    /// Whether it leaves on a clock. An outcome the reader has to answer
    /// stays until they do.
    stays: bool,
}

/// The active notice as the header draws it, in the message zone left of
/// the actions — text and whether it is still running, and nothing about
/// placement: what the workspace says never decides where a button sits.
pub(super) struct NoticeChip {
    /// Already elided to [`NOTICE_WIDTH`], and already carrying the label
    /// of the task it is about when that is not the task on screen.
    pub(super) text: String,
    pub(super) busy: bool,
}

/// One background read's answer channel, kept as a pair so the two ends
/// live and die together.
struct Answers<T> {
    sender: mpsc::Sender<T>,
    receiver: mpsc::Receiver<T>,
}

impl<T> Default for Answers<T> {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self { sender, receiver }
    }
}

/// What the workspace client keeps between attaches.
///
/// Owned by `super::run` for the life of the process, not by one call to
/// [`attach_workspace`]: an attach after the runtime went away is a fresh
/// attach, and everything this client had resolved on its own — every
/// task, branch, badge and agent status in the sidebar — used to leave
/// with the model that held it. The next attach then redrew
/// every agent row from its bare working directory and filled the captions
/// in again one answer at a time, reading as the whole workspace being
/// resolved from scratch. What comes from the server (the session, the
/// pane grids) is deliberately *not* here: the attach re-reads it, and a
/// stale copy would be worse than a short wait for the real one. Nor is
/// the client's own shape — the sidebar's width, the timeline's fold —
/// which is a preference rather than a resolution, and lives in the
/// `uze_application::ClientLayout` both surfaces share.
#[derive(Default)]
pub(crate) struct WorkspaceMemory {
    /// The model's own remembered half, moved into the attach's model and
    /// handed back when it ends.
    remembered: Remembered,
    channels: Channels,
}

impl WorkspaceMemory {
    /// Ends what the client's extensions still run, as the workspace
    /// closes: a read under way on a thread would outlast this memory.
    pub(crate) fn close(&self) {
        self.remembered.declared.runner.close();
    }
}

/// The channels background reads answer on, one per kind of answer.
///
/// Kept with the memory rather than with one attach, so a read still
/// running when the user leaves lands after they come back instead of
/// vanishing with a dropped receiver — which would also have left its key
/// reserved in the pending sets forever.
#[derive(Default)]
struct Channels {
    support: Answers<SupportResolution>,
    /// The agent drawer's prompt history, read and cleared.
    prompts: Answers<PromptHistoryResolution>,
    /// The overrides the agent in the overview was launched with.
    agent_overrides: Answers<AgentOverridesResolution>,
    /// The sets of overrides used lately, for the new agent's popup.
    recent_overrides: Answers<RecentOverridesRead>,
    tasks: Answers<WorkResolution>,
    deliveries: Answers<DeliveryResolution>,
    /// Finishing and discarding a preserved task. Off-thread for the same
    /// reason a delivery is: a discard is `git worktree remove` and a
    /// recursive directory removal.
    mutations: Answers<MutationResolution>,
    commit_details: Answers<CommitDetailResolution>,
    release_notes: Answers<ReleaseNotesResolution>,
    /// Preserved work across the machine. Off-thread like every other
    /// read: it opens `$UZE_HOME` and walks every project UZE has
    /// recorded, which is not something a frame may wait on.
    preserved: Answers<PreservedResolution>,
    /// Every checkout of a project, measured: a walk of every directory.
    checkouts: Answers<CheckoutsResolution>,
    /// Joining a subagent's checkout into its agent.
    joins: Answers<JoinResolution>,
    /// Recording a name typed over an agent's tab on the agent itself.
    labels: Answers<LabelResolution>,
    occupancy: Answers<OccupancyResolution>,
    placements: Answers<PlacementResolution>,
    /// The declared extensions installed plugins carry: found, compiled and
    /// their fixtures read, or one of them compiled again after a save.
    extension_jobs: Answers<ExtensionAnswer>,
    /// The linked ones' stamps, polled on [`DECLARED_POLL`].
    extension_stamps: Answers<StampsAnswer>,
    /// What hosted engines' jobs answered, each for the slot that asked.
    engine_answers: Answers<EngineAnswer>,
    /// A fixture the inspector switched a source to, and a session's
    /// events it recorded.
    inspector: Answers<InspectorAnswer>,
    /// Keeping each project's `AGENTS.md` workspace section in step.
    leftover_regions: Answers<RetiredRegionsNotice>,
    /// Bringing each project's target in line with its remote.
    target_syncs: Answers<TargetSyncReport>,
    /// Pulling the target the operator asked for.
    pulls: Answers<PullResolution>,
    /// What each checkout on screen last recorded, polled on
    /// [`CHECKOUT_WATCH`].
    checkout_stamps: Answers<StampResolution>,
    /// A project's gates this machine cannot run, read where it opens.
    unspelled_gates: Answers<UnspelledGates>,
    /// A project's commands that wait for the operator's approval, read
    /// where it opens.
    commands_awaiting: Answers<AwaitingRead>,
    /// Recording an approval, and the setup it lets run.
    approvals: Answers<ApprovalResolution>,
    /// The places the agents stand in, as extensions are enabled in them.
    extension_places: Answers<ExtensionPlaceRead>,
    /// What a project offers to enable, read where it opens.
    extension_offers: Answers<ExtensionOffersRead>,
    /// Answering one of those offers.
    extension_offer_answers: Answers<ExtensionOfferResolution>,
    /// The machine facts agents proposed, read on the evaluation clock.
    proposals: Answers<ProposalsResolution>,
    /// Accepting or discarding one.
    proposal_answers: Answers<ProposalAnswerResolution>,
    /// The names a harness launched through a shim runs under, asked once.
    launchers: Answers<Vec<String>>,
    /// The machine Overview, collected in the background on [`MACHINE_SYNC`].
    machine_syncs: Answers<MachineSynced>,
    /// The operator's names for projects, read when the client opens and
    /// again after one is written.
    project_labels: Answers<ProjectLabelsRead>,
    /// Writing one, which may wait on `config.toml`'s lock.
    project_label_writes: Answers<ProjectLabelResolution>,
    /// A space's overview, and what its drawer and its edits ask.
    space_overviews: Answers<SpaceOverviewResolution>,
    /// The worktrees its Worktrees section shows, measured.
    space_worktrees: Answers<WorktreesResolution>,
    fact_bodies: Answers<FactBodyResolution>,
    declaration_saves: Answers<DeclarationSaveResolution>,
    /// Removing a free worktree the operator answered for.
    worktree_removals: Answers<RemovalResolution>,
    /// Whether a path written in a pane is there, asked while the pointer
    /// rests on it with ctrl held.
    path_checks: Answers<PathCheck>,
}

/// The half of [`WorkspaceModel`] that outlives one attach. Everything
/// else belongs to one attach: the server's view of the session,
/// presentation state such as open overlays and drags, and per-attach
/// transients like echo windows and hit rects.
#[derive(Default)]
struct Remembered {
    /// The machine facts agents proposed, as last read.
    memory_proposals: Vec<uze_application::application::memory::Entry>,
    /// Which of them a toast already said wait, this session.
    memory_proposals_told: std::collections::BTreeSet<String>,
    /// A read of them is out.
    memory_proposals_pending: bool,
    /// Per-agent-pane repaint evidence and busy deadline. A pane starts
    /// working either because the user submitted a line into it or because
    /// it started animating on its own — an agent that resumes work with
    /// nothing typed (a hook, a queued turn, a subagent reporting back) is
    /// working just as much as one answering a prompt. Sustained repainting
    /// extends the deadline; a pane that only blinks does not, which is why
    /// merely having an agent process open — or reattaching to one — is
    /// deliberately not activity.
    agent_activity: BTreeMap<PaneId, AgentActivity>,
    /// Panes that finished while the user was looking somewhere else: an
    /// agent that stopped working, or a shell whose program returned to
    /// the prompt. Their tab keeps a check until it is actually on screen,
    /// making completion discoverable without leaving a stale busy mark.
    completed_panes: BTreeSet<PaneId>,
    /// The most recently resolved agent support answer, tagged with the
    /// `(harness, cwd)` it answers — never assumed to apply to a different
    /// selection.
    agent_support: Option<SupportResolution>,
    /// The key a background resolution is currently in flight for, so the
    /// per-frame check cannot queue the same read repeatedly.
    agent_support_pending: Option<SupportKey>,
    /// The last prompt history the overview read, tagged with whose it is.
    drawer_prompts: Option<PromptHistoryResolution>,
    /// Whose prompt history a read is out for, so opening the overview
    /// again before it answers does not queue another.
    prompt_history_pending: Option<PromptsOf>,
    /// Whose recorded overrides a read is out for.
    agent_overrides_pending: Option<OverridesOf>,
    /// Per-pane reconstruction of the line being typed, flushed on Enter.
    prompt_buffers: BTreeMap<PaneId, PromptBuffer>,
    /// The surfaces plugins declare, each with the engine that answers for
    /// it, and where the viewer was on each per checkout.
    declared: HostedExtensions,
    /// Preserved work across the machine, as last swept. The last good
    /// answer stays drawn while a new one is in flight, so opening the
    /// list never shows an empty one it is about to fill.
    preserved_work: Vec<uze_application::PreservedWork>,
    /// Whether a sweep is out, so the list asks once rather than once per
    /// frame.
    preserved_pending: bool,
    /// How many checkouts reads were asked for: only the answer to a
    /// project's last one is drawn, so a read that began before a change
    /// landed never replaces the one that began after it.
    checkouts_asked: u64,
    /// Whether a join is out: it removes a checkout, and a second one
    /// started beside it would inspect what the first is removing.
    join_pending: bool,
    /// Every repository's tasks as last evaluated, keyed by its primary
    /// checkout. Display state: the truth is Git and the task store.
    tasks: BTreeMap<PathBuf, Vec<AgentView>>,
    /// What each project's `workspace.actions` left out, as last said, so
    /// an unchanged set is not said again on every evaluation.
    ignored_actions: BTreeMap<PathBuf, Vec<String>>,
    /// The branch checked out at each evaluation key (see
    /// [`evaluation_key`]) — the primary's for every slot of a repository,
    /// a directory's own outside any slot. Read for an agent outside any
    /// slot, whose caption has no task to take a branch from.
    branches: BTreeMap<PathBuf, String>,
    /// The delivery target of the repository at each evaluation key —
    /// what the timeline marks a commit as ahead of.
    targets: BTreeMap<PathBuf, String>,
    /// How the branch in [`Self::branches`] stands against its upstream,
    /// under the same key, for the keys where that branch is the delivery
    /// target and tracks something. Read for an agent outside any slot:
    /// the operator's own tree is the one a pull or a push is due on.
    upstream_syncs: BTreeMap<PathBuf, UpstreamSync>,
    /// Repositories an evaluation is in flight for, so a quiet pane and
    /// the clock cannot queue the same read twice.
    task_eval_pending: BTreeSet<PathBuf>,
    /// Repositories asked about again while their read was in flight, by
    /// the directory asked from. That read may have started before the
    /// push or pull the second question was about, so its answer is not
    /// the last word: the question is asked once more when it lands.
    task_eval_again: BTreeMap<PathBuf, PathBuf>,
    /// The directories an evaluation has answered for at least once,
    /// whatever it found — a directory that is no repository is answered
    /// too, and must not be asked again on every frame.
    evaluated: BTreeSet<PathBuf>,
    /// The directories a space has opened in this session, by the
    /// repository each is evaluated as: read once for what a project asks
    /// where it opens, whether or not an evaluation reached it first.
    opened: BTreeSet<PathBuf>,
    /// Shell tabs told to take an agent label, and the label each was
    /// told, until the session confirms it — so two updates arriving
    /// before the rename lands do not ask twice.
    label_adoptions: BTreeMap<TabId, String>,
    /// What [`adopt_task_names`] last put on each tab. Its own ledger
    /// rather than a second use of `label_adoptions`: that one is retained
    /// against a *shell* label still being generated, which would drop
    /// these the moment they land.
    task_name_adoptions: BTreeMap<TabId, String>,
    last_task_refresh: Option<Instant>,
    /// The conversation refresh still running, if one is: the next pass
    /// waits for it rather than stacking a harness process per agent on it.
    conversation_refresh: Option<std::thread::JoinHandle<()>>,
    last_target_sync: Option<Instant>,
    /// The target sync still running, if one is: a fetch from a remote that
    /// hangs outlives the clock, and a second one would only queue behind it.
    target_sync: Option<std::thread::JoinHandle<()>>,
    /// Each checkout's [`StampResolution`] as last read, and when the next
    /// read was asked for; a checkout whose stamp moves is evaluated.
    checkout_stamps: BTreeMap<PathBuf, u64>,
    /// The stamp of what the open overview's project declares, with that
    /// project, as the checkout watch last read it.
    declaration_stamp: Option<(PathBuf, u64)>,
    last_checkout_watch: Option<Instant>,
    checkout_watch_pending: bool,
    /// A pull the operator asked for is running.
    pull_pending: bool,
    /// The count [`WorkspaceModel::schedule_evaluation`] numbers each
    /// evaluation with, and the newest absorbed per key: an evaluation's
    /// remote half is applied only when no later one has been.
    evaluation_generation: u64,
    absorbed_generation: BTreeMap<PathBuf, u64>,
    /// Projects whose target sync last said new agents start behind, so
    /// it is said once rather than on every pass.
    target_sync_behind: BTreeSet<PathBuf>,
    /// Tasks a delivery is in flight for.
    delivery_pending: BTreeSet<String>,
    /// Tasks a finish or a discard is in flight for. Its own set rather
    /// than a flag: what a second Enter must not start is a second
    /// removal of *this* task, and the answer arrives keyed by the task
    /// it was asked about.
    task_mutation_pending: BTreeSet<String>,
    /// A one-line message and when it appeared.
    notice: Option<Notice>,
    /// Outcomes waiting to be read, newest last. A queue rather than one
    /// slot, because two things finishing at once is the ordinary case and
    /// the notice's single slot loses one of them.
    toasts: VecDeque<RaisedToast>,
    /// The `AGENTS.md` files already reported as holding a workspace section
    /// edited by hand, so the report is made once a session rather than on
    /// every refresh.
    leftover_regions_reported: BTreeSet<PathBuf>,
    /// The projects already said to have a gate this machine cannot run,
    /// so it is said once a session.
    unspelled_gates_reported: BTreeSet<PathBuf>,
    /// Each project whose commands wait for the operator's approval, with
    /// the lines they would approve. Said once a session per project; the
    /// question stays here until it is answered yes.
    commands_awaiting: BTreeMap<PathBuf, uze_application::CommandsAwaitingApproval>,
    /// Each project the workspace offered extensions to enable in, with
    /// those not answered yet. Said once a session per project; putting
    /// one away is also remembered on the machine, so it is not offered
    /// again on the next opening.
    extension_offers: BTreeMap<PathBuf, Vec<uze_application::ExtensionReport>>,
    /// The names a harness launched through the workspace's shim runs
    /// under, once the registry has answered, and whether it was asked.
    launchers: Option<Vec<String>>,
    launchers_asked: bool,
    /// When the machine Overview is next collected in the background, and
    /// whether a collection is out.
    machine_sync_due: Option<Instant>,
    machine_sync_pending: bool,
    /// The operator's names for projects, by root; how many times they
    /// were asked for, so only the latest answer is kept; and whether they
    /// were found unreadable, which is said once.
    project_labels: uze_application::ProjectLabels,
    project_labels_asked: u64,
    project_labels_reported: bool,
    /// Whether a name is being written, and those confirmed meanwhile, the
    /// latest per root: writes go one at a time, so the last name confirmed
    /// is the last one written rather than whichever thread took the
    /// file's lock last.
    project_label_writing: bool,
    project_labels_queued: VecDeque<(PathBuf, String)>,
    /// The root of each project path a read handed over (recent's work,
    /// a project's commands), resolved in that read: the domain spells a
    /// project as its record does, and a label is kept under the root
    /// every surface resolves alike.
    project_roots: BTreeMap<PathBuf, PathBuf>,
    /// Panes already told their harness bypassed the shim, so it is said
    /// once rather than on every status tick.
    bypass_reported: BTreeSet<uze_terminal::PaneId>,
    /// The checkout each open pane was first seen in — a pane's slot does
    /// not change when it `cd`s. A directory fact, and the only thing it
    /// answers is slot occupancy; which agent a pane is for is what the
    /// session's tab says (see [`launched_agent_id`]).
    pane_checkouts: BTreeMap<PaneId, PathBuf>,
    /// The slot directories a pane still holds. A checkout that leaves this
    /// set lost its last pane, which is what ends the task running there.
    occupied_checkouts: BTreeSet<PathBuf>,
    /// The agents a tab still echoes. An agent that leaves this set lost
    /// its last tab, which is what ends an agent in the root: it holds no
    /// checkout, so nothing in `occupied_checkouts` would say so.
    echoed_agents: BTreeSet<String>,
    /// Panes whose checkout is gone from under them — removed outside UZE
    /// while the agent ran. The process is still there, standing in a
    /// directory that no longer exists; its row says so instead of
    /// showing the kernel's own `(deleted)` path.
    lost_checkouts: BTreeSet<PaneId>,
    /// Whether the sweep for tasks nobody's session restored has run.
    slots_swept: bool,
    /// Repositories whose last pass found an agent no pane holds still
    /// with something working in its checkout, and when to ask again.
    /// Nothing else would: the pane set has already stopped changing.
    occupancy_retry: Option<OccupancyRetry>,
    /// Which tab each agent was last left on: the agent's own tab, or one
    /// of the shells opened beside it in its strip.
    ///
    /// A space holds one `selected_tab`, so walking from agent A to agent
    /// B and back used to land on A's own tab — the shell the user had
    /// been working in beside it was forgotten the moment they looked at
    /// something else. This is what puts them back where they were.
    /// Rebuilt from every session update rather than maintained by hand,
    /// so an agent that closes takes its entry with it.
    strip_selection: BTreeMap<TabId, TabId>,
    /// The first row of the space tree the sidebar shows — where the wheel
    /// over it has scrolled to. Held to `tree_overflow`, so the tree can
    /// never be scrolled off its own foot.
    tree_scroll: u16,
}

/// A section header at the sidebar's foot held by the pointer.
#[derive(Clone, Copy, Debug)]
struct FootGrab {
    /// The rows between the held header and the timeline's own: zero on
    /// the timeline's, the spec section's height on its, and so on up the
    /// foot. Fixed while held, since only the timeline changes height.
    offset: u16,
    /// The row the header was pressed on, so a press that never left it
    /// is told from a drag.
    pressed_at: u16,
    moved: bool,
    /// The header's own click, run on release when the press never moved.
    fold: WorkspaceHit,
}

/// When an agent became the selected one, on the activity clock, and
/// which selection it was: each greets differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Greeting {
    tab: TabId,
    since: usize,
    serial: u64,
}

impl Greeting {
    /// `tab` noted as the agent in front with its greeting already over:
    /// what a selection made while the creatures are off leaves, so that
    /// switching them on later greets nobody for a selection long made.
    fn over(tab: TabId, tick: usize, serial: u64) -> Self {
        Self {
            tab,
            since: tick.wrapping_sub(bits::GREETING_TICKS),
            serial,
        }
    }
}

#[derive(Default)]
struct WorkspaceModel {
    /// What this client resolved on its own and keeps across attaches
    /// (see [`WorkspaceMemory`]).
    remembered: Remembered,
    session: Option<Session>,
    panes: BTreeMap<PaneId, PaneSnapshot>,
    last_size: (u16, u16),
    error: Option<String>,
    tick: usize,
    /// The agent last made the selected one, and the tick it was: its
    /// creature greets the operator for as long as that greeting lasts
    /// (at most `bits::GREETING_TICKS`) from then, and the activity
    /// clock turns that long for it.
    greeting: Option<Greeting>,
    /// Greetings given so far: each one's serial, so no two selections
    /// greet alike.
    greetings: u64,
    /// Until when each pane's own repaints are the echo of input we
    /// forwarded to it, rather than the agent working (see
    /// [`AGENT_ECHO_GRACE`] and [`AGENT_PASTE_GRACE`]).
    input_echo_until: BTreeMap<PaneId, EchoWindow>,
    /// Shells seen back at their prompt after running a program, and
    /// since when: a finish until [`SHELL_SETTLE`] says otherwise.
    settling_shells: BTreeMap<PaneId, Instant>,
    hits: Vec<(Rect, WorkspaceHit)>,
    /// Whether the last frame drew a caption sliding under the pointer
    /// (see `render::FrameMetrics::marquee`). The clock turns for it the
    /// way it turns for a spinner — without this the caption moved one
    /// column and then stopped, because nothing else asked for the next
    /// frame.
    marquee: bool,
    /// The piece of chrome the pointer is over, read from the same hit
    /// list a click reads. Only ever set while no modal is open: what
    /// sits under an overlay is not what the pointer is on.
    hovered: Option<WorkspaceHit>,
    /// The beat of the workspace clock the pointer came to rest on
    /// `hovered`: what a caption sliding under it counts from, so it can
    /// hold still before it moves.
    hovered_since: usize,
    /// The last control pressed, and when. A press flashes for
    /// [`PRESS_FLASH`] so pressing is visible in itself — most of these
    /// buttons answer somewhere else on the frame, or after a round trip,
    /// and a control that looks identical the instant after it is pressed
    /// is one the operator presses again.
    pressed: Option<(WorkspaceHit, Instant)>,
    /// Set whenever applying an event (or a resize) changes what should be
    /// on screen; the input loop only redraws when this is true. Redrawing
    /// unconditionally at the input-poll rate was the other half of the
    /// workspace client's earlier CPU/latency problem (see [`POLL`]):
    /// ratatui re-copying and diffing a full grid ~60x/sec regardless of
    /// whether anything changed.
    dirty: bool,
    /// User-dragged sidebar width; `None` falls back to `sidebar_width_for`.
    /// Client-local presentation state — never sent to the server.
    sidebar_width: Option<u16>,
    /// Whether the workspace is in its focused layout: no sidebar column,
    /// the pane takes its columns. Remembered.
    focus: bool,
    /// The menu of agents is open over the pane, in the focused layout:
    /// the sidebar's own tree, floating. Never remembered.
    menu_open: bool,
    /// The menu was opened by walking the spaces or agents with the keys,
    /// and closes once the walking stops: a terminal reports no key
    /// release, so a short quiet is what ends it. Any press makes the menu
    /// the operator's, which then stays.
    menu_following_until: Option<Instant>,
    /// The menu was opened by Recent, so leaving Recent closes it (a menu
    /// the operator opened stays).
    recent_menu: bool,
    /// The menu was opened for a rename and closes with it.
    rename_menu: bool,
    /// What the sidebar's foot says about releases, as of `release_revision`.
    release: Option<crate::self_update::Notice>,
    release_revision: u64,
    /// The last thing an extension notified, attributed, until put away:
    /// drawn where the release notice is, ahead of it, since it is newer
    /// news. A desktop notification is gone once read; this stays until
    /// the operator has seen it here.
    extension_notice: Option<(String, String)>,
    /// The extension a click on why it is withheld asked to review: the
    /// session opens the Extensions screen on it, on its next pass.
    review_extension: Option<uze_application::ExtensionIdentity>,
    /// The spaces minimized to their header row, by id, flipped by the
    /// fold in front of the name. A view of the column, not of the work:
    /// the space's agents keep running and the chords still reach them.
    /// A preference rather than a resolution, so it is kept in the shared
    /// `uze_application::ClientLayout` — the sidebar's width and the
    /// timeline's fold are the same kind of thing, and a fold the
    /// operator has to make again on every launch is not remembered at
    /// all.
    collapsed_spaces: BTreeSet<u64>,
    /// The harness the last agent was started with: the one the new
    /// agent's popup offers first, kept in the layout for the next run.
    last_harness: Option<String>,
    /// The project each directory an agent stood in belongs to, resolved
    /// once: what [`WorkspaceModel::space_projects`] is read from.
    projects: BTreeMap<PathBuf, PathBuf>,
    /// The projects each space's agents work in, read again whenever the
    /// session moves rather than while a frame is drawn.
    space_projects: BTreeMap<SpaceId, Vec<PathBuf>>,
    /// The directory each space's most recently started agent stands in.
    latest_directories: BTreeMap<SpaceId, PathBuf>,
    /// Projects no agent works in any more, since the last sweep took them:
    /// the one an agent left is still the one to reconcile.
    left_projects: BTreeSet<PathBuf>,
    /// The directory of the agent whose context is in front, read again
    /// with the session: what everything about a project is drawn for.
    agent_in_front: Option<PathBuf>,
    /// That agent's tab: the one pane a band is laid over while it is the
    /// tab selected.
    agent_tab_in_front: Option<TabId>,
    /// Whether the sidebar's first-steps section is folded to its header.
    first_steps_collapsed: bool,
    /// Whether the sidebar's spec section is open. Folded until asked,
    /// and not remembered across launches yet: the other two sections'
    /// folds live in a record, and a record grows by a shape.
    spec_summary_open: bool,
    /// Whether it has been put away for good, which is offered only once
    /// every step has been taken.
    first_steps_closed: bool,
    /// The steps already taken, by action name — shared with the
    /// management modal, because it is one list drawn at the foot of both
    /// sidebars and a step taken in one surface is taken.
    steps_taken: std::collections::BTreeSet<String>,
    /// The extensions switched off, as this client last took them from
    /// `extension_switch`. Everything that offers an extension — a key, a
    /// button, an entry in the index, a sidebar section, the reads that
    /// feed one — asks this, so switching one off is one place changing.
    disabled_extensions: std::collections::BTreeSet<String>,
    /// What this client registered with the keyboard for the declared
    /// extensions it hosts, by owner: an extension disabled or gone is
    /// taken back from what is here.
    registered_keys: BTreeMap<String, uze_keys::ExtensionTable>,
    dragging_sidebar: bool,
    /// What's being renamed (a tab or a space) and its live edit buffer.
    /// While set, all keyboard input edits this instead of reaching the
    /// pane, and any click elsewhere cancels it (same "click outside
    /// discards" rule the management modal's dialogs use).
    renaming: Option<(RenameTarget, RenameBuffer)>,
    /// Open state of the new agent's first step — the directory it runs
    /// in, chosen from a live listing that narrows as it is typed. Same
    /// "click outside discards" rule as `renaming`.
    directory_step: Option<DirectoryStep>,
    /// The spaces there were when "+ space" asked for one, until the
    /// session shows the space it created: that one is then put up for
    /// its name.
    naming_new_space: Option<BTreeSet<SpaceId>>,
    last_click: Option<(std::time::Instant, WorkspaceHit)>,
    /// Open state of the "+ new agent" popup; `None` when closed. Same
    /// "click outside discards" rule as `renaming`.
    agent_picker: Option<AgentPicker>,
    /// The open status catalog and the glyph it hangs off — the legend for
    /// the two status columns a sidebar agent row carries. Informational
    /// and anchored, like the agent picker: any click or key dismisses
    /// it. Just the anchor, since the catalog itself is generated from the
    /// same tables the sidebar draws with and holds no state of its own.
    status_catalog: Option<Rect>,
    /// Open state of the right-click close-confirmation popup; `None` when
    /// closed. Same "click outside discards" rule as `renaming`.
    context_menu: Option<ContextMenu>,
    /// The open question about a project's commands (see `approval`).
    /// Seals the client while it is open: an answer only ever comes from
    /// the operator's own click or keystroke.
    approval: Option<ApprovalDialog>,
    /// The open question about enabling an extension in a project (see
    /// `extension_offer`). Seals the client like the approval does.
    extension_offer: Option<ExtensionOfferDialog>,
    /// A prompt an extension would type into an agent, shown first
    /// (`extension-agent-bridge`). Seals the client like the offer does.
    agent_write: Option<AgentWriteDialog>,
    /// The agent's tab an extension asked to put in front.
    agent_focus: Option<TabId>,
    /// The open question about interrupting an agent mid-turn to continue
    /// it on another harness (see `interrupt`). Seals the client like the
    /// approval does.
    interrupt: Option<InterruptDialog>,
    /// The open question about a machine fact an agent proposed (see
    /// `proposal`). Seals the client like the approval does.
    proposal: Option<ProposalDialog>,
    /// The view standing in the pane, by its slot, and the checkout it was
    /// opened on — what its place is remembered under. Every view, built-in
    /// or declared, stands in a slot, and the frame around it — the
    /// navigator width, its scroll, the scrollbars — is the host's, kept
    /// below, since only one view is open at a time.
    open_slot: Option<SlotId>,
    open_root: Option<PathBuf>,
    /// The agent directory in front when it opened, kept with it when it
    /// is put away for its agent.
    open_context: Option<PathBuf>,
    /// Whether the inspector stands beside it.
    inspecting: bool,
    /// Where the author is in the inspector.
    inspector: InspectorState,
    /// The width a plugin's docked drawer was dragged to, kept for the
    /// rest of the run. Apart from the overview's drawer width because the
    /// inspector, which shares that one, can stand open beside it.
    dock_width: Option<u16>,
    /// The rows a drawer along the top or bottom was dragged to, kept the
    /// same way: apart from its width, so a drawer on another side keeps
    /// its own.
    dock_rows: Option<u16>,
    /// The same two for a drawer floating over the pane, apart from a
    /// docked one's: a card dragged wide over the agent must not open the
    /// next docked drawer squeezing the agent to its narrowest.
    float_width: Option<u16>,
    float_rows: Option<u16>,
    /// The card the drawer stood in on the last frame: a floating drawer
    /// that fits what it holds is only sized while it is drawn, and the
    /// wheel and a drag of its edge are measured against what was seen.
    dock_drawn: std::cell::Cell<Option<Rect>>,
    /// Whether the docked drawer's edge is held by the pointer.
    dragging_dock: bool,
    /// Whether the docked drawer's scrollbar is held by the pointer.
    dragging_dock_content: bool,
    /// The docked drawer's scrollbar on the last frame, and the first row
    /// it showed: what a press or a drag on its track is measured against.
    dock_bar: std::cell::Cell<Option<(crate::ui::widget::Scrollbar, usize)>>,
    /// Where the operator stood when their last gesture was in the docked
    /// drawer, which has the navigation keys while they stand there still.
    /// Lent by [`session::Attach::settle_drawer_keys`] alone, and taken
    /// back there or as soon as they stand elsewhere
    /// ([`WorkspaceModel::settle_the_keys`]).
    dock_lent: Option<declared::DrawerStand>,
    /// Whether the frame being drawn left an extension's keys elsewhere than
    /// it drew them, so another has to be. Behind a cell because drawing
    /// says so, through `&self`.
    keys_redrawn: std::cell::Cell<bool>,
    /// Whether the last gesture still waiting for its extension's answer
    /// was made in the drawer rather than the pane's view: where the
    /// answer is said, when one extension has both open.
    asked_in_drawer: bool,
    /// What the drawer's engine last asked to say, along its foot.
    dock_notice: Option<uze_extensions::view::Span>,
    /// The room the drawer's view had on the last frame: what its engine
    /// is told it has when a key or a click reaches it.
    dock_space: std::cell::Cell<uze_extensions::view::Size>,
    /// How far down the inspector is scrolled, settled by the frame so its
    /// last line stops at its foot.
    inspector_scroll: std::cell::Cell<u16>,
    /// The rows the inspector showed at once on the last frame: what a
    /// page key moves it by.
    inspector_rows: std::cell::Cell<u16>,
    /// What its engine last asked to say at the end of its footer.
    open_notice: Option<uze_extensions::view::Span>,
    /// The overlay a declared extension opened over the frame, by its
    /// slot: modal while it stands, and put away by Esc or a click
    /// outside it.
    open_overlay: Option<SlotId>,
    /// What the overlay's engine last asked to say at the end of its
    /// footer.
    overlay_notice: Option<uze_extensions::view::Span>,
    /// The focused resident surface was let go of with Esc: its keys and
    /// the pointer are the host's again until it is pressed on or opened
    /// anew.
    resident_released: bool,
    /// Where the overlay's content stood on the last frame: what a press
    /// on a resident overlay is told relative to.
    overlay_area: std::cell::Cell<Rect>,
    /// The room each status row, band and overlay had on the last frame:
    /// what its engine is told it has when a click reaches it.
    slot_spaces: std::cell::RefCell<BTreeMap<SlotId, uze_extensions::view::Size>>,
    /// The tab the pane was last settled for, and the agent the open
    /// surface stands in for. It is drawn where that tab's pane is, about
    /// that agent's checkout, so another agent coming to the front —
    /// however it got there — puts it away for this one rather than
    /// leaving it answering for a checkout nobody is looking at.
    extension_tab: Option<InFront>,
    /// The overview of a space, standing where the pane is. It belongs to
    /// its space rather than to [`Self::extension_tab`]: the broadcast that
    /// confirms the space changes the tab in front.
    space_overview: Option<SpaceOverviewView>,
    /// The selection moved to another agent while the overview was up: it
    /// is opened again on that agent, which reads what reaches it and the
    /// prompts it was given — work the client, not the model, asks for.
    overview_follows: bool,
    /// Each space's overview as it was left when put away — its section,
    /// the rows it was on, edits not yet saved — so opening it again
    /// returns to it rather than starting over.
    put_away_overviews: std::collections::BTreeMap<SpaceId, SpaceOverviewView>,
    /// The width the overview's drawer, or the inspector, was dragged to,
    /// kept across openings for the rest of the attach: one width for the
    /// workspace's drawers, as manage's share one.
    overview_drawer_width: Option<u16>,
    /// Whether the drawer's rule is held by the pointer.
    dragging_overview_drawer: bool,
    /// The open board held by the pointer. A press on it is not yet a
    /// click or a drag — the first movement says which, as it does for
    /// [`EdgeDrag`] — so the click it might turn out to be is kept here
    /// until release.
    board_grab: Option<DiagramGrab>,
    /// A press landed on a line's number and the button is still down:
    /// every row the pointer is dragged over carries the mark to it.
    marking_lines: bool,
    /// User-dragged navigator width; `None` falls back to its own
    /// responsive default. Mirrors `sidebar_width`/`dragging_sidebar`
    /// above, kept on the model rather than on the view itself so it
    /// survives closing and reopening the surface within the same
    /// session, the same way the sidebar's width survives switching tabs.
    navigator_width: Option<u16>,
    /// Where the navigator is scrolled to. The host's, not the
    /// extension's, for the reason the width is: how far a list of rows
    /// can scroll is a question about how many fit, and only the render
    /// knows — which is also why a frame hands it back settled (see
    /// `render::FrameMetrics`).
    navigator_scroll: extension_view::NavigatorScroll,
    /// The scrollbars the last frame drew, so a drag can answer *where in
    /// the content* the pointer went. Geometry belongs to the render, so
    /// it travels from there rather than being derived twice.
    surface_frame: extension_view::Rendered,
    /// Where the pointer asked for the open view's row menu, which is
    /// where it opens. `None` when the keyboard asked, and the menu opens
    /// under its row instead.
    menu_at: Option<Rect>,
    /// A press on the navigator's edge, waiting to find out what it is.
    edge_drag: Option<EdgeDrag>,
    /// Whether the content's own scrollbar is being held. Unambiguous, so
    /// it needs nothing but a flag.
    dragging_content: bool,
    /// Whether the pointer is held since a press on a toast, so the rest
    /// of that gesture is the toast's and reaches nothing beneath it.
    pressing_toast: bool,
    /// Text being selected with the pointer — in a pane, or in what an
    /// open surface drew — and, once released, the selection still drawn
    /// until the next press or key.
    selection: Option<Selection>,
    /// Paths written in the panes, underlined under the pointer with ctrl
    /// held and opened in the code surface by ctrl+click.
    pane_links: pane_link::PaneLinks,
    /// What a release selected, waiting for the frame loop to hand it to
    /// the host terminal's clipboard through the handle the frames go
    /// through, so it cannot land inside one.
    clipboard: Option<String>,
    /// An in-progress tab-reorder drag; `None` when no tab is being
    /// dragged. Client-local presentation state — nothing is sent to the
    /// server until release (see `TabDragGroup`/`DraggingTab`).
    dragging_tab: Option<DraggingTab>,
    /// An in-progress space-reorder drag, begun on a space's header row;
    /// sent to the server on release, like `dragging_tab`.
    dragging_space: Option<DraggingSpace>,
    /// The commit a background `git show` is out for; see
    /// [`CommitDetailResolution`] for why the answer names it back.
    commit_detail_pending: Option<String>,
    /// Sink for recorded prompts. `None` leaves the history untouched —
    /// the default, so tests exercise the submission path without writing
    /// to a real UZE home.
    prompt_recorder: Option<mpsc::Sender<(PathBuf, uze_application::PromptOrigin, String)>>,
    /// Sink for the sidebar's own remembered shape, written when the user
    /// changes it. `None` leaves the stored layout untouched — the
    /// default, so tests fold and drag without writing to a real UZE home.
    layout_recorder: Option<mpsc::Sender<WorkspaceShape>>,
    /// Agent panes that went quiet since the last tick — the moment
    /// readiness is re-read.
    recently_quiet: Vec<PaneId>,
    /// Agent panes whose turn ended and has not yet stayed ended for
    /// [`CHIME_SETTLE`], by when it ended.
    unsettled_turns: BTreeMap<PaneId, Instant>,
    /// When the bell last rang, for [`CHIME_COOLDOWN`].
    chimed_at: Option<Instant>,
    /// The sidebar's recent mode, and what it remembers while closed.
    recent: Recent,
    /// Everything that can be done here, each with the key that reaches
    /// it. The workspace had no help surface at all — `alt+shift+i`
    /// delivers every task in a space, and there was no way to find that
    /// out — so this is the one place that answers "what can I do", in the
    /// mode where the keyboard mostly belongs to something else.
    action_index: Option<ActionIndexOverlay>,
    /// The notes of the release the sidebar's notice names, open over
    /// everything; `None` when closed.
    release_notes: Option<crate::ui::release_notes::ReleaseNotesModal>,
    /// What each root the picker landed on allows, once a worker answered:
    /// asked once per root and kept for the attach, so walking back over a
    /// directory never asks Git again.
    /// Whether the pane set has moved since occupancy was last worked out.
    ///
    /// The loop runs at 60Hz and the pane set changes when a tab opens or
    /// closes — a few times a session. Without this the sweep below cloned
    /// every pane's path and rebuilt two collections on every one of those
    /// ticks, to conclude nothing had happened.
    occupancy_stale: bool,
    /// Whether a reconciliation is out; only one at a time, and never on
    /// this thread — it releases slots and collects garbage, both of which
    /// ask Git.
    occupancy_pending: bool,
    /// Whether a slot is being acquired for a new agent. One at a time:
    /// two acquisitions racing over the same pool is how two agents end
    /// up in one checkout.
    placement_pending: bool,
    /// Whether the sidebar's timeline section shows only its header —
    /// folded by clicking that header (see `ViewHit::ToggleSection`).
    /// A preference, kept in the shared `ClientLayout` rather than in
    /// this attach's memory (see `shape`).
    timeline_collapsed: bool,
    /// How many commit rows the user dragged the timeline section to;
    /// `None` leaves it to `render::timeline_height`'s own default.
    /// Mirrors `sidebar_width`/`dragging_sidebar`, kept like
    /// `timeline_collapsed`.
    timeline_rows: Option<u16>,
    /// A section header at the sidebar's foot held by the pointer (see
    /// `grab_foot`).
    timeline_grab: Option<FootGrab>,
    /// The first commit the timeline section shows — where the wheel has
    /// scrolled it to. Clamped when drawn, so a history that shrank under
    /// it still shows its tail rather than nothing.
    timeline_scroll: usize,
    /// Rows of the tree the last frame could not show (see
    /// `render::FrameMetrics`). Zero while the whole tree fits, which is
    /// also what makes the wheel a no-op there.
    tree_overflow: u16,
    /// The open commit popup and the timeline row it hangs off (see
    /// `ViewHit::SelectItem`). Informational and anchored like
    /// `support_dropdown`: any click or key dismisses it.
    commit_detail: Option<CommitDetailPopup>,
    /// The management modal, while it is open. Sealed: every key and
    /// every click inside it is the modal's, and the workspace behind it
    /// keeps drawing but answers nothing.
    manage: Option<super::model::TuiModel>,
    /// Where the last frame drew the modal, for the click that lands
    /// beside it — or on its close mark — to be told apart from one
    /// inside.
    manage_chrome: Option<super::widget::modal::Chrome>,
    /// Whether the pointer is on the modal's close mark. Kept apart from
    /// `hovered` because the modal seals the client: its motion never
    /// reaches the hover the rest of the chrome reads.
    manage_close_hovered: bool,
    /// The modal's shape as it was last closed, kept here so the layout
    /// file is written from this model alone (see `shape`).
    management_layout: uze_application::ManagementLayout,
    /// A line waiting for the shell this client asked the server to open:
    /// the first pane the session reports beyond `known` is that shell.
    typing: Option<PendingTyping>,
    /// The line `typing` resolved to its pane, for the session to write.
    typed: Option<(PaneId, Vec<u8>)>,
}

/// A command typed into a shell that is about to open, never run: the
/// person reads it and presses Enter, in their own shell.
struct PendingTyping {
    known: std::collections::BTreeSet<PaneId>,
    text: String,
}

/// What [`WorkspaceModel::commit_detail`] holds while a commit is open —
/// the account itself, the timeline row it was opened from, and how far
/// its text has been scrolled.
pub(super) struct CommitDetailPopup {
    pub(super) detail: code::CommitDetail,
    /// The repository's delivery target, so the popup can single its
    /// label out among the refs standing at the commit.
    pub(super) target: Option<String>,
    pub(super) anchor: Rect,
    pub(super) scroll: u16,
}

/// Client-side reconstruction of what the user typed into a pane before
/// Enter.
///
/// UZE forwards keystrokes to a PTY whose line editor it cannot observe, so
/// this models only an ordinary single-line edit: printable characters,
/// backspace/delete, and horizontal cursor movement. Anything that could
/// rewrite the line invisibly — history recall, completion, a kill ring, a
/// control chord this does not encode — marks the buffer untrusted, and an
/// untrusted buffer is discarded at Enter. Recording nothing is always
/// preferable to recording a prompt the user never typed.
///
/// The keys a harness spends on itself rather than on its input (a mode,
/// scrolling back) put nothing on an empty line, and counting them would
/// hold an instruction back over a key pressed long before it. Esc is not
/// one of them: an interrupt may hand the prompt back to the line, and a
/// second one may open a picker.
struct PromptBuffer {
    characters: Vec<char>,
    cursor: usize,
    trusted: bool,
    /// Text was on the line while it could not be vouched for, so erasing
    /// `characters` afterwards says nothing about the line: what the harness
    /// made of it is not what was modelled. Only Enter or Ctrl-C ends this.
    over_text: bool,
}

impl Default for PromptBuffer {
    fn default() -> Self {
        Self {
            characters: Vec::new(),
            cursor: 0,
            trusted: true,
            over_text: false,
        }
    }
}

impl PromptBuffer {
    /// Mirrors one keystroke into the buffer. Takes a chord rather than a
    /// key event because reconstructing what someone typed is the same
    /// vocabulary question as binding it — and a buffer that read keys
    /// directly would be a second place the keyboard is understood.
    fn apply(&mut self, chord: Chord) {
        if chord.mods.ctrl || chord.mods.alt {
            self.stop_vouching(chord);
            return;
        }
        match chord.key {
            Key::PageUp | Key::PageDown if self.characters.is_empty() => {}
            Key::Tab if chord.mods.shift && self.characters.is_empty() => {}
            Key::Char(character) => {
                // The chord vocabulary folds case, so the buffer takes the
                // character as it was typed rather than as it was bound.
                let character = if chord.mods.shift {
                    character.to_ascii_uppercase()
                } else {
                    character
                };
                self.characters.insert(self.cursor, character);
                self.cursor += 1;
            }
            Key::Space => {
                self.characters.insert(self.cursor, ' ');
                self.cursor += 1;
            }
            Key::Backspace => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    self.characters.remove(self.cursor);
                }
            }
            Key::Delete => {
                if self.cursor < self.characters.len() {
                    self.characters.remove(self.cursor);
                }
            }
            Key::Left => self.cursor = self.cursor.saturating_sub(1),
            Key::Right => self.cursor = (self.cursor + 1).min(self.characters.len()),
            Key::Home => self.cursor = 0,
            Key::End => self.cursor = self.characters.len(),
            _ => self.stop_vouching(chord),
        }
        self.note_text_over_unknown_line();
    }

    fn note_text_over_unknown_line(&mut self) {
        self.over_text |= !self.trusted && !self.characters.is_empty();
    }

    /// Says which key cost the line its trust: nothing on screen can, and
    /// an instruction may be refused over it long afterwards. Only a key
    /// that is not text arrives here, so what was typed never reaches the
    /// log.
    fn stop_vouching(&mut self, chord: Chord) {
        if self.trusted {
            tracing::info!(key = %chord, "the agent's input line is no longer known");
        }
        self.trusted = false;
        self.note_text_over_unknown_line();
    }

    fn paste(&mut self, text: &str) {
        for character in text.chars().map(|c| if c == '\r' { '\n' } else { c }) {
            self.characters.insert(self.cursor, character);
            self.cursor += 1;
        }
        self.note_text_over_unknown_line();
    }

    /// The text to record, or `None` when there is nothing trustworthy to
    /// record — including the line-continuation case, where the Enter
    /// inserts a newline instead of submitting and the buffer must survive.
    fn submit(&mut self) -> Option<String> {
        if self.trusted && self.cursor > 0 && self.characters[self.cursor - 1] == '\\' {
            self.characters[self.cursor - 1] = '\n';
            return None;
        }
        let flushed = std::mem::take(self);
        flushed
            .trusted
            .then(|| flushed.characters.into_iter().collect())
    }
}

/// Whether a pane may take a submission of UZE's now, and why not when it
/// may not.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Submission {
    Ok,
    /// The agent is mid-turn.
    Busy,
    /// The operator has text in the agent's input, unsent.
    Typed,
    /// Something was typed this client cannot reconstruct — a history
    /// recall, a chord — so what is on the line is unknown until the
    /// operator's next Enter or Ctrl-C.
    Unknown,
    /// As `Unknown`, over text the operator is known to have typed: theirs,
    /// so no answer sends it along.
    UnknownOverText,
}

impl Submission {
    fn title(self) -> Option<&'static str> {
        match self {
            Self::Ok => None,
            Self::Busy => Some("agent is busy"),
            Self::Typed => Some("you have text typed"),
            Self::Unknown | Self::UnknownOverText => Some("can't tell what's typed"),
        }
    }

    /// What the operator can do about it, where there is something to say.
    fn remedy(self) -> Option<&'static str> {
        matches!(self, Self::Unknown | Self::UnknownOverText)
            .then_some("ctrl-c if it holds text, else enter")
    }

    /// The toast a refusal says, as its title and detail.
    fn refusal(self, label: &str) -> Option<(&'static str, String)> {
        let title = self.title()?;
        Some((title, self.remedy().unwrap_or(label).to_owned()))
    }

    /// Why it refuses, for where that is said beside a label of its own.
    fn reason(self) -> Option<Refusal> {
        Some(Refusal {
            what: self.title()?.to_owned(),
            remedy: self.remedy(),
        })
    }
}

/// Why something was not typed into an agent: what stopped it, and what the
/// operator can do about it where there is something to say.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Refusal {
    what: String,
    remedy: Option<&'static str>,
}

impl Refusal {
    /// A refusal with nothing for the operator to do.
    fn because(what: impl Into<String>) -> Self {
        Self {
            what: what.into(),
            remedy: None,
        }
    }

    /// The title and detail of a toast saying `outcome` of what `who` asked.
    /// With a remedy the whole is wider than a toast, so what happened takes
    /// the title and the remedy leads the detail, where only `who` can be
    /// the part cut.
    fn toast(&self, outcome: &str, who: &str) -> (String, String) {
        match self.remedy {
            Some(remedy) => (
                format!("{outcome}: {}", self.what),
                format!("{remedy} · {who}"),
            ),
            None => (outcome.to_owned(), format!("{who}: {}", self.what)),
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.remedy {
            Some(remedy) => write!(formatter, "{}: {remedy}", self.what),
            None => formatter.write_str(&self.what),
        }
    }
}

/// The keys a hint drew, as targets.
fn hint_targets(keys: Vec<(Rect, Action)>) -> impl Iterator<Item = (Rect, WorkspaceHit)> {
    keys.into_iter()
        .map(|(rect, action)| (rect, WorkspaceHit::HintAction(action)))
}

impl WorkspaceModel {
    /// Beats of the workspace clock since the pointer came to rest on what
    /// it is over.
    pub(super) fn hovered_for(&self) -> usize {
        self.tick.wrapping_sub(self.hovered_since)
    }

    /// The action of the hint key under the pointer, which every hint
    /// line is drawn lit for.
    pub(super) fn hovered_hint(&self) -> Option<Action> {
        match self.hovered {
            Some(WorkspaceHit::HintAction(action)) => Some(action),
            _ => None,
        }
    }

    /// Records, for every open space, which tab its context agent is
    /// currently on — the agent's own tab, or a shell opened beside it.
    ///
    /// Rebuilt wholesale from the session rather than updated at the point
    /// of each selection: selection also moves for reasons this client
    /// never sees a click for (a tab opening, a tab closing, another
    /// client attached to the same session), and a map maintained by hand
    /// would quietly drift from all three. Agents that no longer exist are
    /// dropped in the same pass.
    fn note_strip_selection(&mut self, identities: &[AgentIdentity]) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let mut live = BTreeMap::new();
        for space in &session.workspace.spaces {
            if let Some(agent) = space_context_agent(space, identities) {
                live.insert(agent, space.selected_tab);
            }
        }
        // A space the user is not looking at keeps whatever it had: only
        // the spaces this update actually described are re-stated, and an
        // agent that has gone is one no space names any more.
        let known: BTreeSet<TabId> = self.tabs().map(|tab| tab.id).collect();
        self.remembered
            .strip_selection
            .retain(|agent, _| known.contains(agent));
        self.remembered.strip_selection.extend(live);
    }

    /// Whether `tab` is the agent its own space is currently in context of
    /// — true while the user is inside that agent, including from one of
    /// the shells opened beside it.
    fn is_context_agent(&self, tab: TabId, identities: &[AgentIdentity]) -> bool {
        self.session.as_ref().is_some_and(|session| {
            session.workspace.spaces.iter().any(|space| {
                space.tabs.iter().any(|candidate| candidate.id == tab)
                    && space_context_agent(space, identities) == Some(tab)
            })
        })
    }

    /// Whether `tab` is the agent in front: the one the selected space is
    /// working with.
    fn is_agent_in_front(&self, tab: TabId, identities: &[AgentIdentity]) -> bool {
        self.session.as_ref().is_some_and(|session| {
            space_context_agent(session.selected_space(), identities) == Some(tab)
        })
    }

    /// Where selecting `agent` from the sidebar should actually land — the
    /// tab it was last left on, when that tab is still open beside it, and
    /// otherwise the agent itself.
    fn strip_tab_for(&self, agent: TabId, identities: &[AgentIdentity]) -> TabId {
        let Some(remembered) = self.remembered.strip_selection.get(&agent).copied() else {
            return agent;
        };
        if remembered == agent {
            return agent;
        }
        // Only a tab the agent's strip still draws: a shell can be dragged
        // into another strip, or have a harness started in it and become an
        // agent of its own, and following it either way would land every
        // click on this agent's row in a different agent.
        let belongs = self.session.as_ref().is_some_and(|session| {
            session.workspace.spaces.iter().any(|space| {
                strip_tabs(space, Some(agent), identities)
                    .iter()
                    .any(|tab| tab.id == remembered)
            })
        });
        if belongs { remembered } else { agent }
    }
    /// None of the modal overlays that own mouse input while they're open
    /// (rename buffer, new agent's directory step, agent picker, support
    /// dropdown, status catalog, isolation tip,
    /// context menu, Git overlay) are
    /// currently up — the precondition for forwarding a drag/release/scroll
    /// that isn't already claimed by one of them straight into the focused
    /// pane's PTY instead of dropping it.
    fn no_modal_open(&self) -> bool {
        self.chrome_answers() && self.open_slot.is_none()
    }

    /// Whether the sidebar and the strip answer the pointer: nothing is
    /// drawn over them. An open extension is not — it stands where the
    /// pane is, and only the pane is covered.
    fn chrome_answers(&self) -> bool {
        self.action_index.is_none() && self.nothing_over_but_the_index()
    }

    /// [`Self::chrome_answers`], whether or not the action index is open.
    fn nothing_over_but_the_index(&self) -> bool {
        self.renaming.is_none()
            && self.directory_step.is_none()
            && self.agent_picker.is_none()
            && self.status_catalog.is_none()
            && !self.recent.has_keys()
            && self.context_menu.is_none()
            && self.approval.is_none()
            && self.extension_offer.is_none()
            && self.agent_write.is_none()
            && self.interrupt.is_none()
            && self.proposal.is_none()
            && !self.asks_overview_question()
            && self.release_notes.is_none()
            && self.manage.is_none()
            && !self.commit_detail_open()
            && self.open_overlay.is_none()
    }

    /// Takes hold of the foot of the sidebar by the section header at
    /// `header`, whose own click is `fold`. Answers whether it took hold.
    ///
    /// The sections at the foot share one container, and the timeline is
    /// the only one whose height is not its content's: whichever header
    /// is pulled, the timeline is what gives or takes the rows, so the
    /// whole foot follows the pointer. A press that never moves is the
    /// header's click after all, run on release. Nothing to hold while
    /// the timeline is folded or absent — then a header only folds.
    fn grab_foot(&mut self, header: Rect, fold: WorkspaceHit) -> bool {
        if self.timeline_collapsed {
            return false;
        }
        let timeline = self.hits.iter().find_map(|(rect, hit)| match hit {
            WorkspaceHit::Extension(ExtensionHit {
                slot,
                hit: ViewHit::ToggleSection,
            }) if self.is_timeline(*slot) => Some(rect.y),
            _ => None,
        });
        let Some(timeline) = timeline else {
            return false;
        };
        self.timeline_grab = Some(FootGrab {
            offset: timeline.saturating_sub(header.y),
            pressed_at: header.y,
            moved: false,
            fold,
        });
        true
    }

    /// Whether `at` lies on the project `tab`'s row names, which the row's
    /// own hit covers for every gesture but a double click.
    fn on_project_name(&self, tab: TabId, at: Position) -> bool {
        self.hits
            .iter()
            .any(|(rect, hit)| *hit == WorkspaceHit::ProjectName(tab) && rect.contains(at))
    }

    fn hit_at(&self, column: u16, row: u16) -> Option<WorkspaceHit> {
        self.hit_rect_at(column, row).map(|(_, hit)| hit)
    }

    /// The same hit, with the rectangle the last frame drew it into.
    ///
    /// Several answers anchor a popup to that rectangle, so the geometry
    /// travels with the hit rather than being re-derived by whoever needs
    /// it — the split that let the renderer and the input loop disagree
    /// about where a row was.
    fn hit_rect_at(&self, column: u16, row: u16) -> Option<(Rect, WorkspaceHit)> {
        self.hits
            .iter()
            .find(|(rect, _)| rect.contains(Position::new(column, row)))
            .map(|(rect, hit)| (*rect, *hit))
    }

    /// The control still wearing its pressed skin, if any. Read at draw
    /// time rather than cleared at press time, so the flash ends with the
    /// clock instead of with whatever the press went on to do.
    /// What the pointer is doing to `hit`.
    pub(super) fn pointer_on(&self, hit: WorkspaceHit) -> crate::ui::widget::ChipState {
        use crate::ui::widget::ChipState;
        if self.pressed_hit() == Some(hit) {
            ChipState::Pressed
        } else if self.hovered == Some(hit) {
            ChipState::Hovered
        } else {
            ChipState::Resting
        }
    }

    fn pressed_hit(&self) -> Option<WorkspaceHit> {
        self.pressed
            .filter(|(_, at)| at.elapsed() < PRESS_FLASH)
            .map(|(hit, _)| hit)
    }

    /// Drops a press whose flash has run out, and says whether that
    /// changed the frame — the one repaint the flash needs to end on,
    /// since nothing else is necessarily moving when it does.
    fn expire_press(&mut self, now: Instant) -> bool {
        let expired = self
            .pressed
            .is_some_and(|(_, at)| now.duration_since(at) >= PRESS_FLASH);
        if expired {
            self.pressed = None;
        }
        expired
    }

    /// Whether `(column, row)` is over the sidebar's timeline section —
    /// any of its rows, since the wheel over a section scrolls that
    /// section wherever inside it the pointer happens to be.
    fn over_timeline(&self, column: u16, row: u16) -> bool {
        matches!(
            self.hit_at(column, row),
            Some(WorkspaceHit::Extension(ExtensionHit { slot, .. }))
                if self.is_timeline(slot)
        )
    }

    /// How many commit rows the timeline drew last frame — what the wheel
    /// scrolls by pages of, read off the hits rather than re-laid-out.
    fn timeline_rows_shown(&self) -> usize {
        self.hits
            .iter()
            .filter(|(_, hit)| {
                matches!(
                    hit,
                    WorkspaceHit::Extension(ExtensionHit {
                        slot,
                        hit: ViewHit::SelectItem(_),
                    }) if self.is_timeline(*slot)
                )
            })
            .count()
    }
    fn focused_pane(&self) -> PaneId {
        self.session
            .as_ref()
            .map(|session| session.selected_tab().pane.id)
            .unwrap_or(PaneId(1))
    }
    /// Starts a greeting when the agent in front changes: the one place
    /// a selection lands, whoever asked for it.
    ///
    /// With the creatures off the selection is still noted, its greeting
    /// spent, so nobody is greeted when they come back on.
    fn note_greeting(&mut self, identities: &[AgentIdentity]) {
        let Some(current) = context_agent(self, identities) else {
            return;
        };
        if self
            .greeting
            .is_some_and(|greeting| greeting.tab == current)
        {
            return;
        }
        self.greeting = Some(if self.draws_creatures() {
            self.greetings = self.greetings.wrapping_add(1);
            Greeting {
                tab: current,
                since: self.tick,
                serial: self.greetings,
            }
        } else {
            Greeting::over(current, self.tick, self.greetings)
        });
    }

    /// Ends the greeting in flight, as the creatures are switched off: it
    /// must not keep the clock turning, nor resume if they come back.
    fn end_greeting(&mut self) {
        if let Some(greeting) = self.greeting {
            self.greeting = Some(Greeting::over(greeting.tab, self.tick, greeting.serial));
        }
    }

    /// Whether the agent rows draw their creatures: the `bits`
    /// extension is switched on.
    pub(super) fn draws_creatures(&self) -> bool {
        self.offers_extension(bits::CATALOG.id)
    }

    /// The greeting in progress, while it lasts, as its creature is told
    /// of it. None while the creatures are off: nothing would draw it.
    fn greeting_under_way(&self) -> Option<(TabId, bits::Greeted)> {
        let greeting = self.greeting.filter(|_| self.draws_creatures())?;
        let age = self.tick.wrapping_sub(greeting.since);
        (age < bits::greeting_ticks(greeting.tab.0, greeting.serial)).then_some((
            greeting.tab,
            bits::Greeted {
                age,
                serial: greeting.serial,
            },
        ))
    }

    /// [`Self::greeting_under_way`], for `tab`'s creature alone.
    pub(super) fn greeting_of(&self, tab: TabId) -> Option<bits::Greeted> {
        self.greeting_under_way()
            .filter(|(greeted, _)| *greeted == tab)
            .map(|(_, greeting)| greeting)
    }

    fn selected_tab(&self) -> Option<TabId> {
        self.session
            .as_ref()
            .map(|session| session.selected_tab().id)
    }
    /// Whether a space is minimized to its header row.
    pub(super) fn space_folded(&self, space: &Space) -> bool {
        self.collapsed_spaces.contains(&space.id.0)
    }

    /// Puts the space "+ space" asked for up for its name, once the
    /// session shows it: the server selects the space it created for the
    /// client that asked, so it is the space in front that was not there
    /// when it was asked for — never one another client or a launch in a
    /// pane opened meanwhile. The buffer starts empty, so a name left blank
    /// keeps the label the server gave it.
    fn name_the_new_space(&mut self) {
        let Some(known) = &self.naming_new_space else {
            return;
        };
        let Some(created) = self
            .session
            .as_ref()
            .map(|session| session.workspace.selected_space)
            .filter(|space| !known.contains(space))
        else {
            return;
        };
        self.naming_new_space = None;
        self.renaming = Some((
            RenameTarget::Space(created),
            RenameBuffer::new(String::new()),
        ));
    }

    /// Lets go of the folds of spaces the session no longer has, so the
    /// layout keeps nothing a closed space left behind.
    fn forget_folds_of_closed_spaces(&mut self) {
        let Some(session) = &self.session else {
            return;
        };
        let before = self.collapsed_spaces.len();
        self.collapsed_spaces
            .retain(|space| session.space(SpaceId(*space)).is_some());
        if self.collapsed_spaces.len() != before {
            self.remember_sidebar();
        }
    }

    /// Every tab of every space, in the order the session lists them.
    pub(super) fn tabs(&self) -> impl Iterator<Item = &Tab> {
        self.session
            .iter()
            .flat_map(|session| &session.workspace.spaces)
            .flat_map(|space| &space.tabs)
    }

    pub(super) fn tab(&self, id: TabId) -> Option<&Tab> {
        self.tabs().find(|tab| tab.id == id)
    }

    fn tab_of_pane(&self, pane: PaneId) -> Option<&Tab> {
        self.tabs().find(|tab| tab.pane.id == pane)
    }

    /// The pane a tab — and the sidebar row standing for it — shows.
    pub(super) fn pane_for_tab(&self, tab: TabId) -> Option<PaneId> {
        self.tab(tab).map(|tab| tab.pane.id)
    }
    /// The list at the foot of the sidebar, as it stands.
    fn first_steps(&self) -> crate::ui::FirstSteps<'_> {
        crate::ui::FirstSteps {
            steps: render::FIRST_STEPS
                .into_iter()
                .filter(|action| self.offers_action(*action))
                .collect(),
            taken: &self.steps_taken,
            collapsed: self.first_steps_collapsed,
            closed: self.first_steps_closed,
            scopes: render::FIRST_STEP_SCOPES,
        }
    }

    /// Records that a step was taken, whichever way it was reached.
    fn note_step(&mut self, action: Action) -> bool {
        render::FIRST_STEPS.contains(&action) && self.steps_taken.insert(action.name())
    }

    /// What this client owns of the shared layout, as it stands.
    fn shape(&self) -> WorkspaceShape {
        WorkspaceShape {
            sidebar: uze_application::SidebarLayout {
                width: self.sidebar_width,
            },
            workspace: uze_application::WorkspaceLayout {
                timeline_collapsed: self.timeline_collapsed,
                timeline_rows: self.timeline_rows,
                collapsed_spaces: self.collapsed_spaces.clone(),
                last_harness: self.last_harness.clone(),
                focus_mode: self.focus,
            },
            first_steps: uze_application::FirstStepsLayout {
                collapsed: self.first_steps_collapsed,
                closed: self.first_steps_closed,
                taken: self.steps_taken.clone(),
            },
            // Live while the modal is open, last-closed otherwise: a
            // drawer dragged in the modal is in the file the moment the
            // next fold or drag anywhere sends a shape.
            management: self.manage.as_ref().map_or_else(
                || self.management_layout.clone(),
                |manage| manage.management_layout(),
            ),
        }
    }

    /// What the last frame drew of the modal — its hit list goes to the
    /// modal's own model, where its clicks are resolved, and its geometry
    /// stays here, where the click beside it is.
    fn absorb_manage_frame(&mut self, frame: Option<ManageFrame>) {
        match (frame, self.manage.as_mut()) {
            (Some(frame), Some(manage)) => {
                manage.hits = frame.hits;
                self.manage_chrome = Some(frame.chrome);
            }
            _ => self.manage_chrome = None,
        }
    }

    /// The layout the workspace is drawn in now, the one place this is
    /// decided, so the layout, the render and the hits cannot disagree.
    pub(in crate::ui::orchestrator) fn sidebar_form(&self) -> SidebarForm {
        SidebarForm::remembered(self.focus)
    }

    /// What the top strip's left edge says in the focused layout: the space
    /// in front, and whether an agent other than the one in front finished
    /// while the operator looked elsewhere. Shells are left out: one that
    /// returns to its prompt is not somebody waiting.
    pub(in crate::ui::orchestrator) fn agent_chip(
        &self,
        identities: &[AgentIdentity],
    ) -> Option<(String, bool)> {
        if !self.focus {
            return None;
        }
        let session = self.session.as_ref()?;
        let in_front = session.selected_tab().pane.id;
        let attention = session.workspace.spaces.iter().any(|space| {
            render::agent_tabs_of(space, identities)
                .into_iter()
                .any(|tab| {
                    tab.pane.id != in_front
                        && self.remembered.completed_panes.contains(&tab.pane.id)
                })
        });
        Some((session.selected_space().label.clone(), attention))
    }

    /// Whether something drawn over the workspace answers a press before
    /// the workspace does: a dialog, a popup, a menu, a question. What
    /// such a thing answers is its own, and moves nothing beneath it.
    pub(in crate::ui::orchestrator) fn something_is_over_the_workspace(&self) -> bool {
        self.approval.is_some()
            || self.extension_offer.is_some()
            || self.agent_write.is_some()
            || self.interrupt.is_some()
            || self.proposal.is_some()
            || self.asks_overview_question()
            || self.shows_space_issues()
            || self.release_notes.is_some()
            || self.action_index.is_some()
            || self.renaming.is_some()
            || self.directory_step.is_some()
            || self.agent_picker.is_some()
            || self.context_menu.is_some()
            || self.commit_detail_open()
            || self.status_catalog.is_some()
    }

    /// Puts the sidebar away: the pane takes its columns and the agents are
    /// reached from the top strip. Remembered. Recent is drawn in the
    /// column, so it goes with it.
    pub(in crate::ui::orchestrator) fn enter_focus(&mut self) {
        self.close_menu();
        self.close_recent_in_the_column();
        self.focus = true;
        self.dirty = true;
        self.remember_sidebar();
    }

    /// Brings the sidebar back.
    pub(in crate::ui::orchestrator) fn leave_focus(&mut self) {
        self.close_menu();
        self.focus = false;
        self.dirty = true;
        self.remember_sidebar();
    }

    /// The focused layout when it is not on, the sidebar when it is.
    pub(in crate::ui::orchestrator) fn toggle_focus(&mut self) {
        if self.focus {
            self.leave_focus();
        } else {
            self.enter_focus();
        }
    }

    /// Opens the menu of agents over the pane, in the focused layout.
    pub(in crate::ui::orchestrator) fn open_menu(&mut self) {
        if self.focus && !self.menu_open {
            self.menu_open = true;
            self.dirty = true;
        }
    }

    /// Puts the menu away, and with it Recent, which would otherwise stay
    /// open in a menu that is no longer drawn.
    pub(in crate::ui::orchestrator) fn close_menu(&mut self) {
        self.menu_following_until = None;
        if self.menu_open {
            self.menu_open = false;
            self.recent_menu = false;
            self.rename_menu = false;
            self.close_recent_in_the_column();
            self.dirty = true;
        }
    }

    fn close_recent_in_the_column(&mut self) {
        if self.recent.open {
            self.recent.open = false;
            self.recent.keys_elsewhere = false;
            self.recent.asking = false;
            self.dirty = true;
        }
    }

    /// A rename draws over a row of the tree, so it opens the menu when the
    /// tree is not drawn, and closes it when the edit ends.
    pub(in crate::ui::orchestrator) fn open_menu_for_rename(&mut self) {
        if self.focus && !self.menu_open {
            self.open_menu();
            self.rename_menu = true;
        }
    }

    /// Puts away a menu whose reason has ended.
    pub(in crate::ui::orchestrator) fn settle_menu(&mut self, now: Instant) {
        if self.rename_menu && self.renaming.is_none() {
            self.close_menu();
        }
        if let Some(until) = self.menu_following_until {
            if self.renaming.is_some()
                || self.directory_step.is_some()
                || self.context_menu.is_some()
                || self.agent_picker.is_some()
                || self.recent.open
            {
                self.menu_following_until = None;
            } else if now >= until {
                self.close_menu();
            }
        }
    }

    /// Shows the menu while the operator walks the spaces or agents with
    /// the keys, so the walk is seen; it closes once the walking stops.
    /// A menu the operator opened is left as it is.
    pub(in crate::ui::orchestrator) fn follow_navigation(&mut self, now: Instant) {
        if !self.focus {
            return;
        }
        if !self.menu_open {
            self.open_menu();
            self.menu_following_until = Some(now + MENU_FOLLOW);
        } else if self.menu_following_until.is_some() {
            self.menu_following_until = Some(now + MENU_FOLLOW);
        }
    }

    /// Keeps the sidebar's shape for the next run — sent, never written
    /// here, so a fold costs a channel send on the input path (see
    /// `layout_recorder`).
    fn remember_sidebar(&self) {
        if let Some(recorder) = self.layout_recorder.as_ref() {
            let _ = recorder.send(self.shape());
        }
    }
}

// --- Layout --------------------------------------------------------------

// --- Rendering -------------------------------------------------------------

fn io_error(source: io::Error) -> UzeError {
    UzeError::Write {
        path: "terminal".into(),
        source,
    }
}
fn runtime_error(error: uze_terminal::RuntimeError) -> UzeError {
    UzeError::TerminalRuntime(error.to_string())
}

/// What retiring a server on the way in cost, said once and within a
/// toast's one line: the tabs came back from the persisted workspace, and
/// every agent in them was relaunched rather than kept.
fn replaced_detail(replaced: Replaced) -> &'static str {
    match replaced {
        Replaced::AnotherProtocol => "older release; agents restarted",
        Replaced::Unreachable => "it stopped; agents restarted",
        Replaced::Orphaned => "its workspace was deleted",
        Replaced::StartedInsidePane => "started from a pane; agents restarted",
    }
}

#[cfg(test)]
mod tests;
