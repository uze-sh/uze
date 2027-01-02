//! The one contract the host speaks to every extension through.
//!
//! The declared engine implemented it first (`extension-view-engine`), and
//! the built-ins move onto it one at a time (`extension-generic-host`). It
//! carries what the orchestrator did on their behalf when each was wired
//! by hand (A1): which jobs may run together, what a job answers when its
//! thread dies, what happens to an answer whose surface has closed, state
//! that outlives a surface, and the gestures a board answers (H4).

use std::any::Any;
use std::path::PathBuf;
use std::time::Instant;

use uze_contract::WebAddress;

use crate::Host;
use crate::view::{
    Command, ContentRows, ControlDrawn, Layout, ScrollDirection, ScrollTarget, Section, Size, Span,
    View, ViewHit,
};

/// Where a surface is drawn.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SurfaceSlot {
    /// The full frame.
    View,
    /// A collapsible block of the sidebar.
    Section,
    /// A panel along one side of the agent area, beside the pane or
    /// floating over it.
    Drawer(uze_contract::DrawerDecl),
    /// One row of the sidebar's header.
    Status,
    /// `rows` reserved along the top, or the `bottom`, of each agent's
    /// pane, taken before the pane's terminal is sized.
    Band { rows: u8, bottom: bool },
    /// A modal card over the frame, opened by a gesture.
    Overlay,
    /// One item of the bar under the agent area, on its `right` or left.
    Bar { right: bool },
}

/// One surface an extension offers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SurfaceInfo {
    /// The extension's own name for it, handed back in every call about it.
    pub id: String,
    pub slot: SurfaceSlot,
    pub title: String,
    /// The surface of the same extension a click on it opens: a bar
    /// item's, `None` for every other slot.
    pub opens: Option<String>,
}

/// One press of the person's, which the host makes from the event it read
/// and hands down by value: whatever takes it has used it up.
///
/// ```compile_fail,E0599
/// let gesture = uze_extensions::contract::Gesture::of_a_press();
/// let twice = gesture.clone();
/// ```
#[derive(Debug)]
pub struct Gesture(());

impl Gesture {
    /// The host's to call, where it reads a press (`src/ui/gesture.rs`), and
    /// nobody else's: the architecture suite holds both crates to that.
    pub fn of_a_press() -> Self {
        Self(())
    }
}

/// A page about to open in the person's browser. There is none without a
/// press, and a press makes one:
///
/// ```compile_fail,E0451
/// # fn with(address: uze_contract::WebAddress) {
/// let opening = uze_extensions::contract::Opening { address };
/// # }
/// ```
///
/// ```compile_fail,E0382
/// # use uze_extensions::contract::{Gesture, Opening};
/// # fn with(gesture: Gesture, address: uze_contract::WebAddress) {
/// let one = Opening::of(gesture, address.clone());
/// let another = Opening::of(gesture, address);
/// # }
/// ```
///
/// Neither it nor the [`Outcome`] that carries it is copied, so one press is
/// never followed twice:
///
/// ```compile_fail,E0599
/// # fn with(opening: uze_extensions::contract::Opening) {
/// let twice = opening.clone();
/// # }
/// ```
///
/// ```compile_fail,E0599
/// # fn with(outcome: uze_extensions::contract::Outcome) {
/// let twice = outcome.clone();
/// # }
/// ```
///
/// ```
/// # use uze_extensions::contract::{Gesture, Opening, Outcome};
/// # fn with(gesture: Gesture, address: uze_contract::WebAddress) -> Outcome {
/// Outcome::OpenUrl(Opening::of(gesture, address))
/// # }
/// ```
#[derive(Debug, PartialEq)]
pub struct Opening {
    address: WebAddress,
}

impl Opening {
    pub fn of(_gesture: Gesture, address: WebAddress) -> Self {
        Self { address }
    }

    pub fn address(&self) -> &WebAddress {
        &self.address
    }
}

/// What the host does once an extension has answered a gesture.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Stay,
    Close,
    /// Say this at the far end of the footer.
    Notice(Span),
    /// Show `target` on the code surface: where a drawing or a document
    /// ends and the checkout begins. `project` is what the path was
    /// written relative to.
    OpenPath {
        /// The action that asked, as its button says it; `None` for a
        /// bundled surface's own gesture.
        label: Option<String>,
        project: PathBuf,
        target: PathBuf,
        /// The line to show, counted from one, when the path was written
        /// with one.
        line: Option<u32>,
    },
    /// Show the account of commit `hash` of the checkout at `project`,
    /// beside the row it was chosen on: where a history ends and what one
    /// commit did begins.
    OpenCommit {
        project: PathBuf,
        hash: String,
    },
    /// Put this on the clipboard, and say so.
    Copy(String),
    /// Show this page in the person's browser.
    OpenUrl(Opening),
    /// Say this in a toast, which the host attributes to the extension
    /// that said it: what an extension's answer told the viewer.
    Toast(String),
    /// Open this extension's full-frame `surface` on the checkout in
    /// front: a summary in the sidebar sending the viewer to what it
    /// counts.
    Show(String),
    /// Say this went wrong, wherever the viewer is now: a write that
    /// failed must not pass unsaid, even once its surface has closed.
    Failed {
        title: String,
        detail: String,
    },
    /// Do this to an agent, through the host: shown first, refused rather
    /// than queued, limited (`extension-agent-bridge`).
    Agent(Box<AgentRequest>),
    /// Show this extension where the operator answers why it is withheld:
    /// its consent, its enabling here, its held update.
    Consent,
}

/// What an extension's view door says on the tab strip, beside the
/// doors the host names itself: a count rather than a name, because the
/// door is a badge as much as a way in.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DoorBadge {
    pub spans: Vec<Span>,
}

/// What came of a write an extension asked of an agent: typed, refused
/// with the reason, or declined by the operator at the confirmation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AgentWritten {
    Typed,
    Refused(String),
    Declined,
}

/// What an extension asks the host to do to an agent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentRequest {
    pub what: AgentAsk,
    /// The agent's id; `None` for the one the surface stands for.
    pub agent: Option<String>,
    /// The id of the extension's action that asks: what an allowance to
    /// prompt unattended is given to.
    pub action: String,
    /// The action's label, as the confirmation and the notice say it.
    pub label: String,
    /// Sent by an agent's event rather than a gesture.
    pub unattended: bool,
    /// What a bundled extension asks, in the operator's words, for the
    /// confirmation to say instead of the text it types: that text is
    /// UZE's own, written for the agent, and the operator is not who runs
    /// it. A declared extension's is ignored, and what it types is shown whole, since
    /// nothing it types goes unread (D182).
    pub summary: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AgentAsk {
    /// Type `text`, as resolved, after showing it.
    Prompt { text: String },
    /// Type the harness's own invocation of `skill` with `args`.
    Skill { skill: String, args: Vec<String> },
    /// Start the harness on a new conversation, always confirmed.
    Restart,
    /// Put the agent's pane in front.
    Focus,
}

/// Something an agent of the workspace did, as the host learned it.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentHappened {
    pub event: uze_contract::AgentEvent,
    pub agent: String,
    pub harness: String,
    pub checkout: PathBuf,
    /// What else the event says: the tool, a checkout-relative path, the
    /// call's id, its outcome, when.
    pub detail: serde_json::Value,
}

/// What an answer asked to tell the operator outside the frame, under
/// `notify`: a notification, a cue, or both, already let through the
/// extension's rate. The title is the extension's own; the host leads it
/// with the extension's attribution.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notify {
    pub notification: Option<uze_contract::Notification>,
    pub sound: Option<uze_contract::Sound>,
}

/// How a full-frame surface is entered: by one of the doors it offers,
/// sent to a path another surface pointed at, or brought back to the tab
/// it was left standing in.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Entry {
    /// The extension's own name for a way in, which a person chose before
    /// pressing anything: reviewing or navigating.
    Door(String),
    /// `target`, inside the checkout the surface opens on, at `line`
    /// (counted from one) when there is one.
    Path {
        target: PathBuf,
        directory: bool,
        line: Option<u32>,
    },
    /// The tab this surface was put away for came back to the front: what
    /// [`Extension::hold`] took is handed to `resume` right after `open`.
    Return,
}

/// The checkout a full-frame surface opens on, as the host found it in
/// front of the viewer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Checkout {
    pub root: PathBuf,
    /// The checkout as a reader is shown it, for a title: which checkout
    /// is being looked at is known from the first frame, never read.
    pub display: String,
    /// The branch the checkout delivers to, once the host has evaluated
    /// it.
    pub target: Option<String>,
    /// The agent UZE launched whose tab is in front: agents may share a
    /// checkout, so the checkout alone does not say which is being looked
    /// at.
    pub agent: Option<String>,
}

/// Something that happens to a checkout: what an extension asks the host
/// to watch, and what the host tells it happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckoutEvent {
    pub checkout: PathBuf,
    /// For `paths.changed`, the paths watched, or the ones that changed.
    pub event: uze_contract::EventName,
}

/// A key or the pointer, handed as it came to a focused surface that reads
/// them: the resident tier's, the one exception to an extension knowing
/// nothing of the keyboard. The host keeps its escape chord and its pause
/// key, which never arrive here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RawInput {
    /// `key` spelled as the keymap spells it (`up`, `a`, `f5`, `space`),
    /// `mods` among `ctrl`, `alt` and `shift`, in that order.
    Key { key: String, mods: Vec<String> },
    /// A press `x` columns and `y` rows from the surface's top left.
    Pointer { x: u16, y: u16, button: String },
}

/// What the host saw on one pass of its loop.
#[derive(Clone, Copy, Debug)]
pub struct Pass<'a> {
    /// The host's clock, which every interval is counted on.
    pub now: Instant,
    /// The extension's surfaces in view: an open view in front, a section
    /// unfolded in the sidebar, an open drawer.
    pub visible: &'a [String],
    /// What happened to the checkouts it watches since the last pass.
    pub happened: &'a [CheckoutEvent],
}

/// Whether an extension's jobs may run at the same time.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Lanes {
    /// One at a time, in the order asked: a save ahead of the read after it.
    #[default]
    Serial,
    /// Any number at once.
    Parallel,
}

/// A value only the extension that produced it knows the type of.
pub struct Opaque(pub Box<dyn Any + Send>);

impl Opaque {
    pub fn new<T: Any + Send>(value: T) -> Self {
        Self(Box::new(value))
    }

    pub fn downcast<T: Any>(self) -> Option<T> {
        self.0.downcast::<T>().ok().map(|boxed| *boxed)
    }
}

impl std::fmt::Debug for Opaque {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Opaque")
    }
}

/// The work of a [`Job`]: given the host, produce an answer.
pub type JobRun = Box<dyn FnOnce(&dyn Host) -> Opaque + Send>;

/// What a [`Job`] answers if its thread panics.
pub type JobFallback = Box<dyn FnOnce() -> Opaque + Send>;

/// Work that needs the [`Host`], run by the host off the drawing thread.
pub struct Job {
    pub run: JobRun,
    /// What the job answers if its thread panics, so a failed read is drawn
    /// as one instead of leaving the surface waiting forever.
    pub fallback: JobFallback,
}

/// Everything the host asks of an extension.
pub trait Extension: Send {
    /// Who the extension is, as the host attributes it.
    fn identity(&self) -> String;

    fn surfaces(&self) -> Vec<SurfaceInfo>;

    /// The view of `surface` (full-frame, or the drawer's column), or `None`
    /// when it is neither.
    fn view(&self, surface: &str, space: Size) -> Option<View>;

    /// The sidebar section of `surface`, or `None` when it is not one.
    fn section(&self, surface: &str, collapsed: bool) -> Option<Section>;

    /// `gesture` is the press that made the command, `None` for one the host
    /// gives with no press behind it: what opens a page then opens none.
    fn command(
        &mut self,
        surface: &str,
        command: Command,
        space: Size,
        gesture: Option<Gesture>,
    ) -> Outcome;

    /// `gesture`, as for [`Extension::command`].
    fn hit(
        &mut self,
        surface: &str,
        hit: ViewHit,
        space: Size,
        gesture: Option<Gesture>,
    ) -> Outcome;

    fn scroll(
        &mut self,
        surface: &str,
        target: ScrollTarget,
        direction: ScrollDirection,
        space: Size,
    );

    /// The rows the frame just drew `surface`'s content in, told as it is
    /// drawn: what a scroll counted in rows stops at, what a page is, and
    /// where the chosen row brought into sight left it.
    fn measured(&self, _surface: &str, _rows: ContentRows) {}

    /// The controls the frame just drew on `surface`, in the order drawn:
    /// each one a press reaches, or would once scrolled to. One a row had no
    /// columns for is not among them. Answers whether that frame showed the
    /// keys, or the way to them, otherwise than they now are.
    fn controls_drawn(&self, _surface: &str, _drawn: &[ControlDrawn]) -> bool {
        false
    }

    /// Whether the keys on `surface` are no longer where its last frame drew
    /// them, so a key pressed next is read against what is not yet drawn.
    fn keys_moved(&self, _surface: &str) -> bool {
        false
    }

    /// Whether `surface` has no more use for the keys it was lent: the person
    /// scrolled what took them out of sight.
    fn done_with_the_keys(&self, _surface: &str) -> bool {
        false
    }

    /// A key other than Enter was pressed while `surface` had the keys,
    /// whoever it was for.
    fn another_key(&mut self, _surface: &str) {}

    /// The keys are somewhere else: whatever had them on `surface` has them
    /// no more, and not again until the person gives them. Answers whether
    /// anything had.
    fn leave_the_keys(&mut self, _surface: &str) -> bool {
        false
    }

    /// The rows `surface`'s header takes now: none for one its author left
    /// without, which a fitted card asks before it knows its size.
    fn header_rows(&self, _surface: &str) -> u16 {
        1
    }

    /// The nodes of `surface`'s header the frame just drawn had no room
    /// for, by node id.
    fn header_left_out(&self, _surface: &str, _nodes: &[usize]) {}

    /// `surface` is opening full-frame on `checkout`, before any place is
    /// handed back to it.
    fn open(&mut self, _surface: &str, _checkout: &Checkout) {}

    /// The operator's preferences for this extension changed, or were
    /// first read: what its surfaces read as `{pref.<name>}` from now on.
    fn configure(&mut self, _preferences: &serde_json::Value) {}

    /// What the workspace's agents did since the last pass, handed only to
    /// an extension holding `agent:observe`.
    fn agent_events(&mut self, _happened: &[AgentHappened], _now: Instant) {}

    /// The workspace's agents as they stand now, for an `agents` source,
    /// handed only to an extension holding `agent:observe`.
    fn agents(&mut self, _agents: &serde_json::Value) {}

    /// Why the sources the workspace answers itself (`agents`, `events`)
    /// are told nothing, such as `needs consent`, or `None` once they may
    /// be told again. A script's source hears it from its runner; these
    /// have no runner to say it.
    fn workspace_sources_withheld(&mut self, _reason: Option<&str>) {}

    /// What the extension asks of the host on its own, outside any
    /// gesture: an unattended prompt its agent events sent. Taken once.
    fn requests(&mut self) -> Vec<Outcome> {
        Vec::new()
    }

    /// What its answers asked to tell the operator outside the frame since
    /// the last time the host asked, each within the extension's rate.
    /// Taken once.
    fn notifications(&mut self) -> Vec<Notify> {
        Vec::new()
    }

    /// `entry` was used on `surface`: before it opens, it says how it
    /// opens; while it stands, a door pressed again may close it or show
    /// the other half.
    fn enter(&mut self, _surface: &str, _entry: Entry) -> Outcome {
        Outcome::Stay
    }

    /// Whether `surface` applies where it would be drawn now: one that
    /// does not is neither offered nor drawn. Every surface applies unless
    /// its extension says otherwise.
    fn applies(&self, _surface: &str) -> bool {
        true
    }

    /// Whether a letter pressed on `surface` is text rather than a
    /// shortcut: everything behind it is sealed while it is.
    fn typing(&self, _surface: &str) -> bool {
        false
    }

    /// Whether `surface` asks a question (its view's `confirm`): until it
    /// is answered, nothing else on screen answers a gesture.
    fn asks(&self, _surface: &str) -> bool {
        false
    }

    /// Text pasted while `surface` is typing.
    fn paste(&mut self, _surface: &str, _text: &str, _space: Size) {}

    /// Whether `surface`, while focused, reads keys and the pointer raw
    /// rather than as the host's commands.
    fn reads_raw_input(&self, _surface: &str) -> bool {
        false
    }

    /// A key or the pointer on a focused `surface` that reads them raw.
    fn raw_input(&mut self, _surface: &str, _input: RawInput) {}

    /// The checkout in front of the viewer, told on every pass of the
    /// host's loop: what a section about the work in front reads from.
    /// `None` when no agent's checkout is in front, or when the operator
    /// switched the extension off.
    fn focus(&mut self, _checkout: Option<&Checkout>) {}

    /// A press on `surface` landed on nothing it drew: a list it has open
    /// shuts, as a click outside every menu here does.
    fn missed(&mut self, _surface: &str, _space: Size) {}

    /// `surface` was put away; what it held for the viewer may go. Called
    /// after its place was taken.
    fn close(&mut self, _surface: &str) {}

    /// How `surface` is laid out now, which decides the room it is given:
    /// a board takes the frame, a list the column beside its navigator.
    fn layout(&self, _surface: &str) -> Layout {
        Layout::Sidebar
    }

    /// The pointer moved over `surface` without pressing, onto `hit`.
    /// Answers whether the frame has to be drawn again.
    fn hover(&mut self, _surface: &str, _hit: Option<ViewHit>) -> bool {
        false
    }

    /// Whether what `surface` draws is taken hold of and moved: a press on
    /// it is then held until the first movement says whether it was a
    /// click or a drag. One that is not moved has its click at once.
    fn drags(&self, _surface: &str) -> bool {
        false
    }

    /// What `surface` drew was taken hold of and moved by so many cells.
    fn drag(&mut self, _surface: &str, _columns: i32, _rows: i32, _space: Size) {}

    /// A sideways wheel over `surface`, by so many columns.
    fn pan(&mut self, _surface: &str, _columns: i32, _space: Size) {}

    /// The content's scrollbar was pressed or held at the row that shows
    /// line `first` at the top.
    fn scroll_to(&mut self, _surface: &str, _first: usize, _space: Size) {}

    /// The text of `lines` of what `surface` shows, for copying a
    /// selection: asked rather than read off the frame, because a
    /// selection reaches lines scrolled out of what was drawn.
    fn text(&self, _surface: &str, _lines: std::ops::Range<usize>) -> Vec<String> {
        Vec::new()
    }

    /// What may happen to a checkout that the extension would be asked
    /// again for: the host watches these and nothing else, so an event no
    /// extension declared costs nothing.
    fn watches(&self) -> Vec<CheckoutEvent> {
        Vec::new()
    }

    /// One pass of the host's loop, told before [`Extension::jobs`]: the
    /// clock, the surfaces in view, and what happened since.
    fn pass(&mut self, _pass: &Pass<'_>) {}

    /// Work to hand the host now. Empty when there is none.
    fn jobs(&mut self) -> Vec<Job> {
        Vec::new()
    }

    fn lanes(&self) -> Lanes {
        Lanes::Serial
    }

    /// A job's answer, whether or not its surface is still open: one that
    /// closed drops a read that finished, and still says a write that
    /// failed.
    fn absorb(&mut self, _answer: Opaque) -> Outcome {
        Outcome::Stay
    }

    /// Where the viewer was on `surface`, kept per checkout and handed
    /// back when a door opens it there again.
    ///
    /// Arriving is `enter`, then `open`, then `resume`; leaving is `place`
    /// (and `hold`, when the surface is put away for its tab), then
    /// `close`.
    fn place(&self, _surface: &str) -> Option<Opaque> {
        None
    }

    /// Everything `surface` keeps for the tab it stands in, taken as it is
    /// put away because another tab came to the front, never on a close:
    /// handed back to `resume` after [`Entry::Return`]. It may carry what
    /// a door must decide afresh and `place` therefore leaves out. Kept in
    /// memory for the client's run, never written down.
    fn hold(&self, surface: &str) -> Option<Opaque> {
        self.place(surface)
    }

    /// What `place` kept, or after [`Entry::Return`] what `hold` took.
    fn resume(&mut self, _surface: &str, _place: Opaque) {}

    /// State that outlives every surface: a cache, a measure. Kept by the
    /// host while the client runs, apart from any place.
    fn memory(&self) -> Option<Opaque> {
        None
    }

    fn restore_memory(&mut self, _memory: Opaque) {}

    /// A built-in that is told what agents do, as a declared extension
    /// granted `agent:observe` is: which agent works where, and when a turn
    /// ends.
    fn observes_agents(&self) -> bool {
        false
    }

    /// What the door of this extension's view says on the tab strip, for
    /// the checkout it is focused on, or `None` for no door there.
    fn door_badge(&self) -> Option<DoorBadge> {
        None
    }

    /// What came of the write to an agent the extension asked for with
    /// the action `action`: whether it can count it as done.
    fn agent_write(&mut self, _action: &str, _written: AgentWritten) {}

    /// The viewer's text selection over `surface` settled across `lines`
    /// (indices into the content's whole lines), covering `text`.
    fn selected(&mut self, _surface: &str, _lines: std::ops::Range<usize>, _text: &str) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An extension that answers only what the contract requires of it,
    /// keeping a place for every surface.
    struct Plain;

    impl Extension for Plain {
        fn identity(&self) -> String {
            "plain".to_owned()
        }
        fn surfaces(&self) -> Vec<SurfaceInfo> {
            Vec::new()
        }
        fn view(&self, _surface: &str, _space: Size) -> Option<View> {
            None
        }
        fn section(&self, _surface: &str, _collapsed: bool) -> Option<Section> {
            None
        }
        fn command(&mut self, _: &str, _: Command, _: Size, _: Option<Gesture>) -> Outcome {
            Outcome::Stay
        }
        fn hit(&mut self, _: &str, _: ViewHit, _: Size, _: Option<Gesture>) -> Outcome {
            Outcome::Stay
        }
        fn scroll(&mut self, _: &str, _: ScrollTarget, _: ScrollDirection, _: Size) {}
        fn place(&self, _surface: &str) -> Option<Opaque> {
            Some(Opaque::new(7_u8))
        }
    }

    #[test]
    fn an_extension_that_says_nothing_applies_everywhere_and_takes_only_commands() {
        let mut plain = Plain;
        assert!(plain.applies("board"), "every surface applies unless told");
        assert!(!plain.typing("board"), "a letter is a shortcut");
        assert!(!plain.reads_raw_input("board"), "keys arrive as commands");
        assert!(!plain.drags("board"), "a press is a click at once");
        assert!(!plain.hover("board", None), "nothing to draw again");
        assert!(!plain.observes_agents(), "told nothing of the agents");
        assert_eq!(plain.door_badge(), None, "no door on the tab strip");
        assert!(plain.text("board", 0..3).is_empty(), "nothing to copy");
    }

    #[test]
    fn what_a_surface_holds_for_its_tab_is_its_place_unless_it_says_otherwise() {
        let held = Plain.hold("board").expect("the place is held");
        assert_eq!(held.downcast::<u8>(), Some(7));
    }
}
