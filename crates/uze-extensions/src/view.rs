//! What an extension shows, as data.
//!
//! An extension answers with its content; the host draws it. That split is
//! the whole point of this module, and it buys three things at once:
//!
//! - **The host's design system stays the host's.** Chrome colour is a
//!   [`Role`], resolved against the palette the rest of the TUI already
//!   uses, so an extension can neither drift from it nor need a copy of it.
//! - **Geometry has one owner.** The host laid the rows out, so the host
//!   knows which row a click landed on. An extension never computes a
//!   rectangle and never hit-tests.
//! - **Nothing here is tied to this process.** Every type is plain data. If
//!   an extension is ever authored somewhere else, this is already the
//!   contract; today it just happens to be passed by value.
//!
//! The vocabulary is deliberately small and grows only when a *second*
//! extension needs the same primitive. One extension wanting a widget is a
//! special case; two are evidence.

use uze_contract::WebAddress;

/// The space the host has for the view. Advisory: the extension uses it to
/// decide how much to produce, not where to put it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Size {
    pub width: u16,
    pub height: u16,
}

/// Semantic colour. The host maps these onto its own palette, which is why
/// an extension never names one.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Role {
    #[default]
    Default,
    /// De-emphasised supporting text.
    Muted,
    /// A heading or label above content.
    Secondary,
    /// The selected or otherwise foremost item.
    Bright,
    /// An unselected navigable item.
    Inactive,
    Accent,
    /// A level below [`Muted`](Self::Muted): supporting detail *beside*
    /// supporting text, where both are on screen at once and the reader
    /// has to be able to tell which is which.
    Dim,
    /// The faintest legible level — a value nobody reads unless they went
    /// looking for it, such as an age column beside a subject.
    Faint,
    /// The badge hue — distinct from every state colour, so a mark that
    /// classifies rather than warns cannot be misread as one.
    Info,
    Success,
    Warning,
    Danger,
    /// How much, in five steps of one hue, from none ([`Heat0`](Self::Heat0))
    /// to the most ([`Heat4`](Self::Heat4)): a quantity compared by
    /// brightness, where a state hue would say what kind it is.
    Heat0,
    Heat1,
    Heat2,
    Heat3,
    Heat4,
}

/// Colour an extension supplies itself, as `(r, g, b)`.
///
/// Reserved for content that carries its own palette — syntax highlighting
/// comes from a theme the extension ships, the way an image carries its own
/// pixels, and flattening it into [`Role`] would throw the highlighting
/// away. Chrome never uses this: an extension colouring its own borders or
/// selection is exactly the drift [`Role`] exists to prevent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// What makes a link of a [`NodeKind::Text`]: a press on it, or Enter while
/// it has the keys, opens the page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Link {
    pub address: WebAddress,
    /// The same from one frame to the next while it is the same link, and no
    /// other link's.
    pub known_by: u64,
    pub focused: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Span {
    pub text: String,
    pub role: Role,
    pub color: Option<Rgb>,
    /// The role whose hue tints the ground under this span, when
    /// something has to be marked *without* being recoloured. A selected
    /// tile on the map is the case it exists for: its border and its name
    /// already say how hot the file is, and repainting them to say
    /// "selected" costs the reader the one thing the map is drawn to
    /// show. Named as a role and not as a colour, because how much of the
    /// hue reaches the surface is the host's to decide.
    pub ground: Option<Role>,
    pub bold: bool,
    /// Emphasis, in the typographic sense. Here because rendered
    /// markdown has two weights of it and a role cannot carry the
    /// difference: `*this*` and `**this**` mean different things and must
    /// look different, whatever the palette says.
    pub italic: bool,
    /// A press on it acts, as a button's does: in a [`ContentLine`], the
    /// host makes it a target of its own ([`ViewHit::Press`]) and lifts it
    /// under the pointer. Words of a line that act (a comment's `edit`)
    /// are this, never text a press happens to land on.
    pub pressable: bool,
}

impl Span {
    /// A span of text the host or a built-in extension owns. What a declared
    /// extension says is made a span only through [`Span::clean`], which the
    /// architecture suite holds the declared engine to (D7, S14).
    pub fn new(text: impl Into<String>, role: Role) -> Self {
        Self {
            text: text.into(),
            role,
            color: None,
            ground: None,
            bold: false,
            italic: false,
            pressable: false,
        }
    }

    /// A span of text that passed through [`uze_contract::Clean`]: the one
    /// way the declared engine makes a span, so nothing an extension supplied
    /// reaches the terminal raw.
    pub fn clean(text: uze_contract::Clean, role: Role) -> Self {
        Self::new(text.into_string(), role)
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    /// See [`Span::pressable`].
    pub fn pressable(mut self) -> Self {
        self.pressable = true;
        self
    }

    pub fn coloured(mut self, colour: Rgb) -> Self {
        self.color = Some(colour);
        self
    }
}

/// A full-frame extension view: a titled surface with a navigator beside
/// its content and a hint row underneath.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// What this surface is: the label along the top of its frame.
    ///
    /// Spans rather than a string because the extension says which part
    /// is which and the host decides what each looks like, exactly as it
    /// does for every other [`Role`].
    pub title: Vec<Span>,
    /// Where this surface is open: the line along the bottom edge of its
    /// frame — which checkout, and which branch it is at.
    ///
    /// Apart from the title because the two are read at different
    /// moments. The title is read once, on arriving; this is what a
    /// reader comes back to on losing track of which checkout they are
    /// in, and a frame has two edges to put one question on each. Empty
    /// for a surface that is not open on anything.
    pub caption: Vec<Span>,
    /// `None` when there is nothing to navigate — an error leaves the
    /// column empty rather than showing an empty list with a zero beside
    /// it, which reads as "no changes" when the truth is "we could not
    /// look".
    pub navigator: Option<Navigator>,
    pub content: Content,
    /// What this surface can be asked, in the order its footer should
    /// name them. The host prints each with the key that reaches it — an
    /// extension no more writes a key than it writes a colour.
    pub footer: Vec<Command>,
    /// What just happened, or the question a gesture is waiting on, said
    /// at the far end of the footer: a refusal nothing else on screen
    /// would explain is a key that seemed to do nothing. A span, so the
    /// extension says whether it is a warning and the host decides what
    /// one looks like. `None` when there is nothing to say.
    pub notice: Option<Span>,
    /// A question the surface waits on before doing something that cannot
    /// be undone, drawn by the host as a dialog over it. `None` when
    /// nothing is being asked.
    pub confirm: Option<Confirm>,
    /// The ways this surface can show what it is showing, in the order
    /// they should be offered, with the current one marked. Empty when
    /// there is only one way, which is most of the time.
    ///
    /// A *control*, not a hint: the same choice reachable by a key has to
    /// be reachable by pointing at it, and a mode nothing on screen
    /// mentions is a mode only a reader of the keymap knows about.
    pub modes: Vec<Mode>,
    /// What this surface can be *about*, in the order they should be
    /// offered, with the current one marked — a checkout's files or a
    /// map of the whole of it.
    ///
    /// Apart from [`View::modes`] because the two are different
    /// questions, and one row of chips asking both is a row where
    /// neither is read: this is what is being looked at, and that is how
    /// what was found is shown. So they sit at the two ends of the same
    /// row, each over the half it governs — this one where the finding
    /// happens, in place of a heading that only ever named it.
    pub subjects: Vec<Mode>,
    pub layout: Layout,
    /// The descent the viewer is in, outermost first, with the step they
    /// are standing on marked. Empty where what there is to see does not
    /// descend — and that emptiness is the choice between the surface's
    /// two ways of offering its items: a trail is walked, and no trail
    /// means a list to pick from.
    ///
    /// A path rather than a position, which is why it is not the list's
    /// job: the list says what there is, this says where in a descent the
    /// viewer is — and a descent can be walked, in both directions. Steps
    /// after the current one are levels not yet reached but reachable,
    /// which is how a fixed ladder (a model's own levels) differs from a
    /// way in that was made by entering (a directory drilled into).
    pub trail: Vec<TrailStep>,
    /// What the content on show is called, set on the row of the
    /// [`View::modes`] that say how it is drawn: a board's diagram by its
    /// title, which a trail names only by its level. Empty for none.
    pub label: String,
    /// The files open in the content, one tab each, in the order they
    /// were opened. Empty for a surface that shows one thing at a time;
    /// the host draws a strip of them over the content only when there
    /// are some.
    pub tabs: Vec<FileTab>,
}

/// One file open in the content, as a tab: chosen with
/// [`ViewHit::SelectTab`], put away with [`ViewHit::CloseTab`].
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FileTab {
    pub name: String,
    /// What tells two tabs of one name apart — the directory — or empty.
    pub detail: String,
    /// The one on show.
    pub active: bool,
    /// Holding changes not yet written, which the host marks where the
    /// close mark stands, as an editor does.
    pub unsaved: bool,
}

/// A line to type into, standing over a navigator's rows: a search.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Field {
    pub text: String,
    /// What it says while nothing is typed.
    pub placeholder: String,
    /// Whether keys land here, which the host shows with the caret.
    pub focused: bool,
    /// Said under it: what the text found.
    pub summary: Span,
}

/// One step of a [`View::trail`].
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TrailStep {
    pub name: String,
    /// The one the viewer is standing on. Exactly one step is.
    pub current: bool,
    /// What the step on show can be swapped for, itself included: the
    /// other ways down to the same place. Empty where there are none, and
    /// then the step is a label rather than a selector. Chosen through
    /// [`ViewHit::ChooseItem`] and [`ViewHit::SelectItem`], as the item
    /// selector is.
    pub choices: Vec<TrailChoice>,
}

impl TrailStep {
    pub fn new(name: impl Into<String>, current: bool) -> Self {
        Self {
            name: name.into(),
            current,
            choices: Vec::new(),
        }
    }

    pub fn choosing(mut self, choices: Vec<TrailChoice>) -> Self {
        self.choices = choices;
        self
    }
}

/// One of a [`TrailStep::choices`]: the item it opens, by the id a
/// [`ViewHit::SelectItem`] carries, and its name.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TrailChoice {
    pub id: usize,
    pub name: String,
}

impl TrailChoice {
    pub fn new(id: usize, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// How a view's list and its content share the frame.
///
/// A meaning rather than a geometry, like everything else here: the
/// extension says what kind of surface it is, and the host decides what
/// that looks like.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Layout {
    /// A list to work through, with what is selected shown beside it.
    #[default]
    Sidebar,
    /// A drawing larger than the screen. The content is the surface: it
    /// takes the whole frame, and is cut at the edge rather than wrapped,
    /// because a wrapped drawing is noise. The list is how the drawing is
    /// switched, so it becomes a row of tabs above it.
    Board,
}

/// One way of showing the content, offered beside it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Mode {
    pub label: String,
    pub active: bool,
    /// What this one is, for the mark drawn before its name.
    ///
    /// [`RowIcon::None`] where the words are the whole of it: a way of
    /// *drawing* what is already on screen has nothing to be a picture
    /// of, and a mark invented for it would be a second thing to learn.
    /// The host draws none at all in a glyph set that has no icon for
    /// it, so the control reads the same either way.
    pub icon: RowIcon,
}

/// The left-hand list of things to choose between.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Navigator {
    pub heading: String,
    /// Right-aligned beside the heading — a count, usually.
    pub badge: String,
    /// Whether keyboard focus is here, which the host renders more
    /// strongly than mere selection.
    pub focused: bool,
    pub rows: Vec<NavigatorRow>,
    /// The row that must come on screen when it changes — the selection,
    /// usually — or `None` when nothing needs to. The host scrolls to
    /// reveal it, and only then: the extension does not know how many
    /// rows fit, and the host does not know why a row matters. Between
    /// changes the list scrolls freely, so a wheel can look at the rows a
    /// long way from the selection without the selection dragging the
    /// list back.
    pub anchor: Option<usize>,
    /// Which of the two lists a [`Layout::Board`] folds its rows into is
    /// open, and what is highlighted in it. `None` when both are shut.
    /// The extension's to say, like what a fold hides: opening a list is
    /// a state of the surface, and what is highlighted in it a selection.
    pub choosing: Option<Choosing>,
    /// The actions open on one row, or `None`. The extension's state, like
    /// [`Navigator::choosing`]: the host draws it beside the row and hands
    /// a pick back as [`ViewHit::MenuEntry`].
    pub menu: Option<RowMenu>,
    /// A line to type into above the rows — a search — or `None`.
    pub field: Option<Field>,
}

/// Asked before something that cannot be undone: what, of what, what
/// agreeing does, and the word agreeing is said in — "Discard", not "OK".
/// The answer comes back as [`ViewHit::Answer`], or as the commands an
/// open question answers: `Activate` for the one the keyboard is on,
/// `Close` for no, and `FocusNext`, `FocusPrevious`, `Collapse` and
/// `Expand` to move between the two.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Confirm {
    pub title: String,
    pub subject: String,
    pub body: String,
    pub confirm: String,
    /// Whether the keyboard is on the affirmative rather than the way out.
    pub on_confirm: bool,
    /// The text being typed as the answer, when the question asks for
    /// one — a new name. `None` for a yes-or-no. A question that takes
    /// text is not one about something that cannot be undone, and the
    /// host draws it in a calmer tone.
    pub field: Option<String>,
}

/// A short list of what can be done to one navigator row, opened on it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RowMenu {
    /// The `id` of the [`NavigatorRow::Item`] it was opened on — what the
    /// host draws it beside.
    pub row: usize,
    /// Each entry's words, in the order offered.
    pub entries: Vec<String>,
    /// The entry the keyboard is on.
    pub highlighted: usize,
}

/// An open list on a board's menu, by the `id` highlighted in it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Choosing {
    /// The list of groups.
    Group(usize),
    /// The list of the items in the group on show.
    Item(usize),
}

/// What a navigator row *is*, so the host can mark it.
///
/// A kind rather than a glyph, for the same reason every other mark an
/// extension asks for is a kind: an extension that wrote the icon would be
/// writing a glyph nobody can theme, and would have to know whether the
/// terminal in front of it can draw one.
///
/// Deliberately coarse. "Source code" is a meaning a theme can be asked to
/// draw and "a Rust file" is not — per-language icons are an icon theme, a
/// different artifact from the vocabulary every set has to answer in full.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RowIcon {
    /// This list's rows are not files, so it marks them some other way —
    /// the changes list marks status instead, and two marks per row would
    /// be one too many.
    #[default]
    None,
    Directory,
    DirectoryOpen,
    File,
    Code,
    Markup,
    Config,
    Lock,
    Data,
    Image,
    Archive,
    Git,
    Legal,
    /// A checkout drawn as where its lines are.
    Map,
    Search,
    /// What a checkout differs from the branch it started from.
    Changes,
    /// Work still being done.
    InFlight,
    /// What outlives the work that wrote it.
    Contract,
    /// Work that was finished and put away.
    Finished,
    /// A decision the project keeps.
    Decision,
    /// A file read in a review: a checklist's ticked box, in the hue of
    /// what is done.
    Viewed,
    /// A file not yet read in a review: the empty box.
    NotViewed,
    /// A file read in a review whose diff has moved since: the empty box,
    /// in the hue of what waits on the reader.
    ViewedThenChanged,
    /// The one before, in a walk through several: a chip's step back.
    Previous,
    /// The one after: a chip's step on.
    Next,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NavigatorRow {
    /// A heading that divides a list into bands of *standing* — where each
    /// thing under it stands, not what contains it.
    ///
    /// Its own kind rather than a [`NavigatorRow::Group`] at depth zero,
    /// because the two are read differently and have to look it: a group
    /// is one more folder in a tree, walked through at the tree's weight,
    /// and a band is where the eye lands first to find the part of the
    /// list it is after. Drawn at the same weight, a list of bands reads
    /// as one undivided run. It folds like a group, handed back as
    /// [`ViewHit::ToggleGroup`].
    Band {
        /// The extension's own identifier, as for a group.
        id: usize,
        name: String,
        /// How many things stand in it, said beside the name so a folded
        /// band still says what it holds.
        count: usize,
        collapsed: bool,
    },
    /// A row of air, between bands. Nothing is drawn and nothing answers a
    /// click: it is there so the heading below it starts a new block
    /// rather than continuing the one above.
    Gap,
    /// A heading that groups the rows under it. Not selectable, but it
    /// folds: the host draws the mark and hands the gesture back as
    /// [`ViewHit::ToggleGroup`]; which rows a fold hides is the
    /// extension's to decide.
    Group {
        /// The extension's own identifier, handed back verbatim in
        /// [`ViewHit::ToggleGroup`]. Opaque to the host.
        id: usize,
        name: String,
        depth: usize,
        collapsed: bool,
        /// What this row is, for the mark the host draws before its name.
        icon: RowIcon,
    },
    /// A file a search found something in, heading the lines it was found
    /// on: its name, its directory quieter after it, and how many. Folds
    /// as a group does, handed back as [`ViewHit::ToggleGroup`].
    Found {
        id: usize,
        name: String,
        detail: String,
        count: usize,
        collapsed: bool,
        icon: RowIcon,
    },
    /// One line a search found, as spans: what matched carries a ground
    /// of its own. Chosen as an item is, by [`ViewHit::SelectItem`].
    Match {
        id: usize,
        spans: Vec<Span>,
        selected: bool,
    },
    Item {
        /// The extension's own identifier, handed back verbatim in
        /// [`ViewHit::SelectItem`]. Opaque to the host.
        id: usize,
        name: String,
        depth: usize,
        /// A short status mark.
        marker: Span,
        /// Which end of the row the marker stands at.
        marker_side: MarkerSide,
        /// Drawn quieter after the name, for as much as fits: in a flat
        /// list, where the row sits — a `mod.rs` is only told from another
        /// `mod.rs` by its directory — and in a tree, which already says
        /// where, a word about the row's state (`unsaved`). Empty for none.
        detail: String,
        selected: bool,
        /// What this row is, for the mark the host draws before its name.
        icon: RowIcon,
    },
}

/// Where a [`NavigatorRow::Item`]'s marker stands.
///
/// Before the name in a tree, where it holds the column a folder's
/// disclosure mark does and so lines files up with the folders beside
/// them. After it, pinned to the right edge, in a flat list, where there
/// is no such column and a mark before each name would stagger the names
/// by the width of whatever each one says.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MarkerSide {
    #[default]
    Leading,
    Trailing,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Content {
    /// Nothing to show, and why.
    ///
    /// Two levels, because an empty surface has two things to say and one
    /// line cannot carry both: what is the matter, and what to do about
    /// it. A surface that only says "select a file" tells someone who
    /// already knows that, and tells someone who does not nothing at all.
    Message {
        text: String,
        /// What to do next, drawn quieter beneath. `None` when there is
        /// nothing to do — a read still in flight, an error the viewer
        /// cannot act on. What it quotes in backticks is something to
        /// type, and the host draws it apart without the backticks.
        hint: Option<String>,
        role: Role,
    },
    /// Numbered lines with a gutter — a diff, a log, a file.
    Lines {
        heading: String,
        /// First line to show. The host clamps it to what exists.
        scroll: usize,
        /// Where `lines` starts, as an index into the whole content.
        ///
        /// The window would otherwise have to begin at the first line for
        /// `scroll` to mean anything, which is what made drawing the
        /// bottom of a long file cost the whole file: every line above it
        /// was produced to be skipped. Saying where the window sits is
        /// what lets it be one.
        first: usize,
        /// The lines worth drawing right now — a *window*, not the whole
        /// content: producing a large file's every line on every frame is
        /// work nobody sees.
        lines: Vec<ContentLine>,
        /// How many lines exist in total, of which `lines` is the window.
        ///
        /// Separate because only the extension knows it and only the host
        /// needs it: a scrollbar that measured the window would say the
        /// content is exactly as long as the screen, which is the one
        /// thing a scrollbar exists to deny.
        total: usize,
        /// Where the text caret sits, when the viewer is editing rather
        /// than reading. `None` for content nobody is typing into, which
        /// is every view that only shows.
        caret: Option<Caret>,
        /// Whether a click on a line puts a caret there, to type at —
        /// what the host lights a line under the pointer for. False for
        /// lines a click only marks, so nothing that is not clickable
        /// looks it.
        editable: bool,
        /// Whether the lines are text a reader may mark and copy, or a
        /// drawing whose cells are places to point at.
        medium: Medium,
    },
    /// A raster image, fitted to the room there is by the host.
    ///
    /// Pixels rather than cells because how many of them become one cell
    /// depends on the space and the glyphs the host draws with, and both
    /// are the host's.
    Picture { heading: String, picture: Picture },
    /// A tree of laid-out nodes: what a declared extension's view becomes
    /// once bound to its data (`extension-view-engine`).
    ///
    /// The third shape of content, beside lines and a picture, because a
    /// declared view is neither: it is a composition of the catalog's
    /// meanings (a row of marks, a segmented bar, a table), each of which
    /// the host draws in its own palette, and none of which an extension
    /// positions.
    Tree {
        heading: String,
        /// First row to show. The host clamps it to what the tree takes.
        scroll: usize,
        /// The rows of the head the last frame kept, as [`ContentRows::head`]
        /// said them.
        head: usize,
        /// The `List` or `Table` the keys act on, when there is one.
        sight: Option<Sight>,
        /// The row that heads the surface, `None` for one its author left
        /// without.
        header: Option<Header>,
        root: Node,
    },
}

/// The row over a surface's body, which never scrolls. What stands on it is
/// the extension's; where, how wide and what gives way first is the host's.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Header {
    pub title: Heading,
    /// At the row's end, in the order written.
    pub trailing: Vec<Node>,
}

/// What stands at the start of a [`Header`].
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum Heading {
    /// The surface's own title, [`View::title`].
    #[default]
    Surface,
    Text(String),
    Node(Box<Node>),
    Hidden,
}

/// What the keys act on in a tree, which the host looks for as it draws,
/// since only the drawing knows where anything stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Sight {
    pub of: Sought,
    /// Whether to show from the row nearest `scroll` that has it on screen,
    /// rather than only to say whether it is.
    pub bring: bool,
}

/// One thing of a tree the keys act on, by node id.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sought {
    /// The chosen row of a `List` or a `Table`.
    ChosenRow(usize),
    /// The control that has focus.
    Control(usize),
}

/// One node of a [`Content::Tree`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Node {
    /// The engine's own identifier, handed back verbatim in
    /// [`ViewHit::Node`]. Opaque to the host, and unique within one tree.
    pub id: usize,
    pub kind: NodeKind,
    /// Takes the room a row has left, shared with its other growing nodes.
    pub grow: bool,
    /// The fewest cells it is drawn in, so a column of numbers lines up.
    pub min_width: u16,
    /// Kept in sight while what follows it scrolls, when it leads the root's
    /// children; ignored anywhere else.
    pub sticky: bool,
    pub children: Vec<Node>,
}

impl Node {
    pub fn new(id: usize, kind: NodeKind) -> Self {
        Self {
            id,
            kind,
            grow: false,
            min_width: 0,
            sticky: false,
            children: Vec::new(),
        }
    }
}

/// What a [`Node`] means. Each is a kind the host knows how to draw; none
/// says how.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NodeKind {
    /// Its children one above another, `gap` rows apart.
    Stack {
        gap: u16,
    },
    /// An icon in a role, drawn in the glyph set the operator chose.
    Icon {
        glyph: IconGlyph,
        role: Role,
    },
    /// A flex container: its children in a direction, sized, inside its
    /// padding, on a ground and within a border, every colour a role.
    Box(BoxLayout),
    /// Its children side by side, `gap` cells apart.
    Row {
        gap: u16,
        align: Align,
    },
    Text {
        spans: Vec<Span>,
        truncate: bool,
        /// A cut line that never slides: by default one the pointer rests
        /// on slides sideways to show all of itself.
        still: bool,
        /// The page a press on the text opens, when it is a link.
        link: Option<Box<Link>>,
    },
    /// A short label set apart from the text around it.
    Badge {
        text: String,
        role: Role,
    },
    /// A run of marks, each in its role: a row's standing on several axes
    /// at once, such as a phase's discussion, plan and execution.
    Marks(Vec<Role>),
    /// Done of total, as that many marks with the done ones filled.
    Pips {
        done: u16,
        total: u16,
    },
    /// A bar in segments, each as wide as its weight is of their sum and
    /// filled to its own share. One segment is a plain progress bar.
    Progress {
        segments: Vec<Segment>,
        /// Drawn as a thin line over a quiet track rather than in blocks.
        line: bool,
    },
    /// Its children as rows to choose between; `selected` is the index of
    /// the chosen one, if any.
    List {
        selected: Option<usize>,
        /// Said when there are no rows, instead of an empty space.
        empty: Option<String>,
        /// The blank rows between two of them, which belong to neither.
        gap: u16,
    },
    /// Its children are rows whose children are the cells under these
    /// headings.
    Table {
        columns: Vec<String>,
        empty: Option<String>,
        /// Whether its rows are chosen and pressed as a [`Self::List`]'s
        /// are, `selected` the index of the chosen one. One that does not
        /// answers nothing.
        choosable: bool,
        selected: Option<usize>,
    },
    /// A choice of what is shown, one of them active. The choice is the
    /// host's state; the engine reports which tab it holds.
    Tabs {
        tabs: Vec<Tab>,
    },
    Toggle {
        label: String,
        on: bool,
        focused: bool,
    },
    Button {
        label: String,
        /// The one button a surface means to be pressed next, drawn in
        /// the accent rather than the neutral of every other button.
        primary: bool,
        focused: bool,
    },
    /// A mark the host animates while `busy`, on its own clock.
    Activity {
        busy: bool,
    },
    /// The time since `since_ms` (milliseconds of the Unix epoch), or,
    /// with `until_ms`, what is left until then as a clock, ticked by the
    /// host; nothing when neither is there.
    Elapsed {
        since_ms: Option<u64>,
        until_ms: Option<u64>,
        role: Role,
    },
    Log {
        lines: Vec<Span>,
    },
    /// Something the engine itself has to say inside the tree, such as a
    /// view folded at its node cap.
    Notice {
        text: String,
        role: Role,
    },
    /// Why the surface's source is told nothing (it needs consent, or
    /// enabling here, or its update is held), with the way to where the
    /// operator answers it: [`NodeAct::Review`].
    Withheld {
        text: String,
    },
    /// A hairline across the width, with a label when there is one.
    Rule {
        label: Option<String>,
        role: Role,
    },
    /// Key/value pairs, its children each an [`NodeKind::Entry`].
    Details,
    /// One pair of a [`NodeKind::Details`].
    Entry {
        key: String,
        value: String,
        role: Role,
    },
    /// Markdown, folded to the width it is drawn at.
    Markdown {
        text: String,
    },
    /// Code, highlighted for `language` and cut at the width.
    Code {
        text: String,
        language: String,
    },
    /// A labelled meter, filled to `filled` thousandths, in the role its
    /// thresholds chose.
    Gauge {
        label: String,
        filled: u16,
        role: Role,
    },
    /// A series of numbers, each as thousandths of the largest.
    Chart {
        kind: ChartKind,
        levels: Vec<u16>,
        height: u16,
        role: Role,
    },
    /// A figure and its label, with a change beside it.
    Stat {
        value: String,
        label: String,
        delta: Option<String>,
        role: Role,
    },
    /// A figure in large block digits: `text`, or, with `until_ms`, what
    /// is left until then as a clock, ticked by the host.
    Digits {
        text: String,
        until_ms: Option<u64>,
        role: Role,
    },
    /// A key, drawn as the host draws its own.
    Kbd {
        key: String,
    },
    /// Its children as tiles, as many columns as fit their `min-width`.
    Grid {
        gap: u16,
    },
    /// A grid of characters, each in one of the host's roles, with
    /// rectangles of it that answer a click ([`NodeAct::Region`]).
    Cells {
        rows: Vec<Vec<CellGlyph>>,
        regions: Vec<CellRegion>,
    },
    /// A picture fitted to `height` rows. Until it is decoded, or when it
    /// was refused, the first row says so instead.
    Image {
        picture: Option<Picture>,
        alt: String,
        /// Why there is no picture, naming the bound it broke.
        refused: Option<String>,
        height: u16,
    },
    /// A sprite's state: its frames, played from `since` on the host's
    /// clock (see [`sprite_frame`]), fitted to `height` rows.
    Sprite {
        frames: Vec<Picture>,
        fps: u16,
        looped: bool,
        /// When the state began playing; `None` plays it from the clock's
        /// own phase.
        since: Option<std::time::Instant>,
        height: u16,
        refused: Option<String>,
    },
    /// One of `options` chosen: pressed outright where they stand side by
    /// side ([`NodeAct::Choose`]), stepped where they do not
    /// ([`NodeAct::Step`]), or with Enter while it has focus.
    Select {
        label: String,
        options: Vec<String>,
        chosen: usize,
        focused: bool,
    },
    /// A line of text the host holds while the operator types into it
    /// ([`NodeAct::Edit`] starts that).
    Field {
        label: String,
        value: String,
        placeholder: String,
        focused: bool,
        editing: bool,
    },
    /// Its children, then the button that sends them ([`NodeAct::Press`]).
    Form {
        submit: String,
        focused: bool,
    },
}

/// What an [`NodeKind::Icon`] draws: one of the host's, by name, or one
/// the extension declares in every glyph set; the host picks the operator's.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IconGlyph {
    /// One of [`uze_contract::icons::ICONS`], by its name there.
    Host(String),
    /// A symbol of the theme's by its whole name, for what UZE's own
    /// surfaces draw and no extension may name.
    Own(&'static str),
    Declared {
        nerd: String,
        unicode: String,
        ascii: String,
    },
    /// A name the data gave that is neither: drawn as nothing.
    Unknown,
}

/// How a [`NodeKind::Box`] lays out and paints its children.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BoxLayout {
    /// Side by side rather than one under another.
    pub row: bool,
    /// In a row, the children that do not fit go onto a next line.
    pub wrap: bool,
    pub gap: u16,
    /// Its own width, of what holds it; its natural width when `None`.
    pub width: Option<uze_contract::catalog::Size>,
    /// Its own rows; as many as its children take when `None`.
    pub height: Option<u16>,
    pub pad_x: u16,
    pub pad_y: u16,
    pub justify: Justify,
    pub ground: Option<Ground>,
    pub border: Option<Border>,
}

/// Where a line of a box's children sits along it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    /// The space left shared between the children.
    Between,
}

/// A box's ground: a role's hue, solid or lightened toward the surface.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Ground {
    pub role: Role,
    pub soft: bool,
}

/// A frame the host draws inside a box, in a role.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Border {
    pub style: BorderStyle,
    pub role: Role,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BorderStyle {
    Line,
    Round,
    Heavy,
}

/// One character of a [`NodeKind::Cells`], in a role: never a colour.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CellGlyph {
    pub ch: char,
    pub role: Role,
}

/// A rectangle of a [`NodeKind::Cells`], in its own cells from its
/// top-left: what a click inside answers with its index.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CellRegion {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

/// Which of `count` frames played at `fps` shows `elapsed` into a state:
/// the clock's frame, wrapping when the state loops and held on its last
/// frame when it does not.
pub fn sprite_frame(count: usize, fps: u16, looped: bool, elapsed: std::time::Duration) -> usize {
    if count == 0 {
        return 0;
    }
    let played = elapsed.as_millis() * u128::from(fps) / 1000;
    let played = usize::try_from(played).unwrap_or(usize::MAX);
    match looped {
        true => played % count,
        false => played.min(count - 1),
    }
}

/// Whether a sprite `elapsed` into its state still has a frame to show
/// after the one it shows: what asks the host for the next frame.
pub fn sprite_moves(count: usize, fps: u16, looped: bool, elapsed: std::time::Duration) -> bool {
    count > 1 && fps > 0 && (looped || sprite_frame(count, fps, looped, elapsed) < count - 1)
}

/// How a [`NodeKind::Chart`] draws its series.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ChartKind {
    /// One row, a level per value.
    #[default]
    Sparkline,
    /// A column per value, `height` rows tall.
    Bar,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

/// One part of a [`NodeKind::Progress`] bar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Segment {
    /// Its share of the bar's width, against the other segments' weights.
    pub weight: u32,
    /// How much of it is filled, in thousandths: a whole number, so the
    /// view stays comparable and two equal bars are equal.
    pub filled: u16,
    pub role: Role,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tab {
    pub label: String,
    pub active: bool,
}

/// What was done to one [`Node`], handed back with its id in
/// [`ViewHit::Node`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NodeAct {
    /// A tab of a [`NodeKind::Tabs`], by its index.
    Tab(usize),
    /// A [`NodeKind::Toggle`], flipped.
    Toggle,
    /// A [`NodeKind::Button`], pressed.
    Press,
    /// A row of a [`NodeKind::List`] or of a choosable [`NodeKind::Table`],
    /// by its index.
    Row(usize),
    /// A region of a [`NodeKind::Cells`], by its index.
    Region(usize),
    /// A [`NodeKind::Select`] stepped to its next option, or back.
    Step { forward: bool },
    /// A [`NodeKind::Select`]'s option chosen outright, by its index: a
    /// press on it where the options stand side by side.
    Choose(usize),
    /// A [`NodeKind::Field`] taken to type into.
    Edit,
    /// A [`NodeKind::Withheld`] followed to where it is answered.
    Review,
    /// A cut [`NodeKind::Text`] the pointer rests on, to slide it: a
    /// target for the pointer only, which a press does nothing with.
    Read,
}

/// An image as straight-alpha RGBA, row by row from the top-left.
///
/// Alpha is kept rather than flattened because only the host knows the
/// ground a transparent pixel shows through to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// `width * height` pixels. Shared, because the view is built again
    /// on every frame and an image is the one content that is megabytes.
    pub pixels: std::sync::Arc<[[u8; 4]]>,
}

/// What [`Content::Lines`] are made of, which decides what a drag over
/// them means.
///
/// Said by the extension because nothing else can tell: a diagram and a
/// file are both lines of glyphs, but a press on a box is a choice and a
/// press on a word is the start of a selection, and the host would
/// otherwise have to guess from the glyphs which one it is drawing.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Medium {
    /// Read as text: pressing and dragging marks it, and the release
    /// copies what was marked — the host does both, asking the extension
    /// only for the text of the lines the marking covers.
    #[default]
    Text,
    /// A picture drawn in glyphs — a diagram, a map. Pointing at it is a
    /// click on whatever is drawn there, and copying its box-drawing
    /// characters would hand over nothing anyone could paste.
    Drawing,
}

/// The caret in editable [`Content::Lines`].
///
/// Counted in characters of the line it names, not in columns of the
/// screen: the extension owns the text and knows nothing about how wide a
/// glyph is drawn or where a long line wrapped, and the host owns exactly
/// that. Naming the position in the text is the only form both sides can
/// agree on.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Caret {
    /// Index into the `lines` beside it.
    pub line: usize,
    /// Characters before the caret on that line.
    pub column: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContentLine {
    /// One character before the number: `+`, `-`, or blank — or empty,
    /// for lines that never carry one (a file's own), which the host then
    /// draws without the column, closer to the edge. It may lead with
    /// [`COMMENT_MARK`], which the host draws in the hue of what waits on
    /// the reader: a line someone commented on.
    pub gutter: String,
    pub number: String,
    pub tone: LineTone,
    pub spans: Vec<Span>,
    /// Marked by the reader, as a run to act on: drawn on the selection's
    /// ground, over whatever wash its tone has, with its number lit.
    pub marked: bool,
}

impl ContentLine {
    /// The line's text as it reads, without its gutter or its number —
    /// what a reader who marked the whole of it meant to take.
    pub fn text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }
}

/// What leads a [`ContentLine::gutter`] on a line that carries a comment.
pub const COMMENT_MARK: char = '◆';

/// What a line means, which the host turns into a background wash. Naming
/// the meaning rather than the colour is what keeps the wash consistent
/// with the rest of the TUI's surfaces.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LineTone {
    #[default]
    Neutral,
    Added,
    Removed,
    /// A line of a card standing in the content, a comment: its text on
    /// a raised ground with a rule down its left in the role's hue, so it
    /// reads apart from the file around it; the gutter stays the
    /// content's. The rule is the host's to draw, over the line's first
    /// cell, which the extension leaves blank.
    Card(Role),
}

/// A collapsible section an extension contributes to one of the host's
/// own columns — the sidebar, today.
///
/// The second shape this module describes, after [`View`], and it exists
/// for the same reason that one does. The host used to draw this from the
/// extension's raw data, which meant the palette, the eliding and the hit
/// rectangles were all decided on the host's side of a boundary whose
/// entire point is that they are not — a section was half an extension.
///
/// Advisory throughout: an extension says what the section *is*, never
/// how tall it may be, how many rows fit, or where it sits in the column.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Section {
    pub title: String,
    /// Right-aligned beside the title — the branch, a count.
    pub caption: Span,
    /// Folded shut. The host draws the marker and owns the gesture that
    /// changes this; the extension only reports what it was told.
    pub collapsed: bool,
    /// First row to show. The host clamps it to what actually fits, the
    /// same way it clamps [`Content::Lines::scroll`].
    pub scroll: usize,
    pub rows: Vec<SectionRow>,
    /// A declared extension's section is a tree of nodes rather than rows.
    /// When present it is drawn instead of [`Section::rows`].
    pub tree: Option<Node>,
    /// Rows that stand for what the extension shows full-frame now, lit
    /// as a row under the pointer is.
    pub lit: Vec<usize>,
}

/// What a [`SectionRow`]'s mark stands for, so the host can draw it.
///
/// A kind rather than a glyph, for the reason [`RowIcon`] is one: a glyph
/// an extension wrote is a glyph no theme can change.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowMark {
    /// The commit `HEAD` is on.
    Head,
    /// Any other commit.
    Commit,
    /// A step in a list of steps. One not yet done is drawn blank, as wide
    /// as a done one, so the names beside both line up.
    Step { done: bool },
}

/// One row of a [`Section`]: a mark, a name, and a value at the far edge.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SectionRow {
    /// Before the name — the row's standing.
    pub mark: RowMark,
    /// The hue the mark is drawn in.
    pub mark_role: Role,
    pub name: Span,
    /// Right-aligned. Gives way last: the host elides the name to make
    /// room for it, because a row that only half-says *what* still says
    /// what, and the column that says *when* has to stay a column.
    pub trailing: Span,
}

/// Something the viewer did, in the view's own terms. The host produces
/// these from what it drew, so an extension never sees a coordinate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewHit {
    /// The `id` of a [`NavigatorRow::Item`], or the index of a
    /// [`SectionRow`].
    SelectItem(usize),
    /// The `id` of a [`NavigatorRow::Group`], clicked to fold or unfold it.
    ToggleGroup(usize),
    /// The `id` of a [`NavigatorRow::Item`], asked for its actions — the
    /// secondary button, where a pointer has one.
    OpenMenu(usize),
    /// An entry of the open [`RowMenu`], by its index.
    MenuEntry(usize),
    /// An answer to the open [`Confirm`]: `true` for the affirmative.
    Answer(bool),
    /// One of the [`View::tabs`], by its index, chosen.
    SelectTab(usize),
    /// One of them, put away.
    CloseTab(usize),
    /// The navigator's [`Field`], pointed at to type into.
    FocusField,
    /// Its clear mark: empty it.
    ClearField,
    /// The selector that offers the groups, pressed: open the list of
    /// them, or shut it.
    ChooseGroup,
    /// The same, for the selector that offers the items of the group on
    /// show.
    ChooseItem,
    /// A step of the [`View::trail`], by its index: go there. Back, for
    /// a step already walked; on, for one the descent reaches but the
    /// viewer has not.
    SelectTrail(usize),
    /// A click inside [`Content::Lines`], as far as the host can resolve
    /// it: which line, and how many display cells into that line's text
    /// the pointer landed.
    ///
    /// The split is the same one the rest of this module makes. Only the
    /// host knows where the line wrapped and where the text column
    /// starts, so it answers in *cells*. Only the extension knows what
    /// the text is, so it turns cells into a character position — a
    /// double-width glyph occupies two cells and one character, and
    /// nothing on the host's side of the boundary can know which is
    /// which.
    PlaceCaret {
        /// Index into the `lines` the extension supplied.
        line: usize,
        /// Display cells from the start of that line's text.
        cell: usize,
    },
    /// One of the [`View::modes`] offered, chosen — by its index into
    /// that list, which is the extension's own order.
    SelectMode(usize),
    /// The same, for one of the [`View::subjects`]. Its own hit rather
    /// than one index space over both, because the two lists are the
    /// extension's own orders and nothing but the extension can say
    /// where one ends.
    SelectSubject(usize),
    /// The edge between navigator and content, taken hold of.
    ///
    /// One target for two gestures, because the edge is one line and
    /// carries both: the split moves sideways and the list scrolls down.
    /// Which of the two a press turns out to be is not known when it
    /// lands, so the host does not decide then — it waits for the first
    /// movement and lets the direction say. A press that never moves is a
    /// click, and a click on a scrollbar means "show me here".
    GrabNavigatorEdge,
    /// The content's scrollbar, taken hold of. Unambiguous — nothing else
    /// lives on that column — so it is a scroll from the first event.
    ///
    /// A handle rather than a position: where the pointer *goes* is the
    /// answer, and it is not known until it is released or moved, so the
    /// host resolves it from the track it drew.
    DragContentScrollbar,
    /// The number of a line of [`Content::Lines`], pressed: mark that
    /// line, or with `extend`, carry the mark from where it stands to it
    /// (a drag down the numbers, or a press with shift held). Apart from
    /// [`ViewHit::PlaceCaret`] because a press on a line's text selects
    /// text, and a press on its number is about the line.
    LineNumber {
        line: usize,
        extend: bool,
    },
    /// A [`Span::pressable`] span of a content line, pressed: by the
    /// line's index and the span's, in the order the extension gave them.
    Press {
        line: usize,
        span: usize,
    },
    /// A [`Content::Tree`] node, acted on — by the node's own id.
    Node {
        node: usize,
        act: NodeAct,
    },
    /// A [`Section`]'s header, which folds it.
    ToggleSection,
    Close,
}

/// Which half of the view the pointer was over. Routing a wheel by where
/// the cursor is rather than by keyboard focus is what everything else
/// does; resolving *where* is the host's job, since it owns the layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScrollTarget {
    Navigator,
    Content,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScrollDirection {
    Up,
    Down,
}

/// The rows a frame drew a surface's content in: the first it showed, how
/// many at once, of how many there are. All nought for content that fits,
/// which has nowhere to scroll.
///
/// The host's to say: how many rows a tree takes is settled by the width
/// its text wrapped at, which only the drawing knows.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ContentRows {
    pub first: usize,
    pub visible: usize,
    pub total: usize,
    /// Whether what the keys act on, the chosen row of a list or the
    /// control that has focus, is out of sight or cut at an edge.
    pub chosen_hidden: bool,
    /// The rows of the head kept over the ones that scroll, none of them
    /// counted above.
    pub head: usize,
    /// Whether the frame showed the view from its top of its own accord: the
    /// head it kept outgrew the room, and what was pressed there would have
    /// left the screen with it.
    pub from_top: bool,
}

/// A control of a tree the frame drew a target for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ControlDrawn {
    pub node: usize,
    /// Whether its line is on screen, rather than scrolled past an edge. A
    /// field's is the one its caret is on.
    pub in_sight: bool,
}

impl ContentRows {
    /// The first row shown when the last one is on screen.
    pub fn furthest(self) -> usize {
        self.total.saturating_sub(self.visible)
    }

    /// What a page moves by: the rows shown less one, so the row read last
    /// is still there to read on from.
    pub fn page(self) -> usize {
        self.visible.saturating_sub(1).max(1)
    }
}

/// How many cells a tab takes on screen.
///
/// A contract rather than a detail of either side: the host draws a tab
/// this wide, and an extension turning a click's cell back into a column
/// has to count it the same, or every click after an indented tab lands
/// that many characters off. Fixed rather than stop-aligned, because a
/// tab is almost always leading indentation, where the two agree.
pub const TAB_WIDTH: usize = 4;

/// The character `cell` display cells into `text`, clamped to its end: the
/// extension's half of [`ViewHit::PlaceCaret`], since only it knows the text.
pub(crate) fn column_at_cell(text: &str, cell: usize) -> usize {
    let mut cells = 0usize;
    for (column, character) in text.chars().enumerate() {
        let width = match character {
            '\t' => TAB_WIDTH,
            _ => unicode_width::UnicodeWidthChar::width(character)
                .unwrap_or(1)
                .max(1),
        };
        // Landing anywhere inside a wide glyph means that glyph, not
        // the one after it.
        if cell < cells + width {
            return column;
        }
        cells += width;
    }
    text.chars().count()
}

/// Margin on each side of unnumbered content.
///
/// A numbered line already starts a gutter's width in, and ends well
/// short of the edge because code is short; that is where every other
/// mode's breathing room comes from. A rendered document has neither — it
/// has no gutter, and its paragraphs wrap to the full width — so without
/// this it runs into both borders. Two columns, the same as the
/// management screens' own content inset, so the two surfaces indent
/// their text by the same amount.
///
/// A contract for the same reason [`TAB_WIDTH`] is: a document laid out
/// ahead of the host (a table fitted to its columns) has to know the
/// width the host will draw it in.
pub const PROSE_INSET: u16 = 2;

/// The columns prose is drawn in, within a content area `space` wide.
pub fn prose_width(space: Size) -> usize {
    usize::from(space.width.saturating_sub(PROSE_INSET.saturating_mul(2)))
}

/// Blank rows above and below text content, so its first line does not
/// sit against the heading and its last against the footer. Text only: a
/// drawing is laid out in the whole room it is given.
///
/// A contract because an extension that keeps a caret in view has to
/// know how many rows the host will draw it in.
pub const TEXT_PADDING: u16 = 1;

/// The rows text is drawn in, within a content area `space` tall: less
/// the heading's row and the padding on either side.
pub fn text_height(space: Size) -> u16 {
    space
        .height
        .saturating_sub(1 + TEXT_PADDING.saturating_mul(2))
}

/// Something the host asks an extension's own surface to do.
///
/// An extension answers a *meaning*, never a key — the same relationship
/// it has with drawing, where it answers a [`View`] and never a colour.
/// The host owns the keymap and translates; this vocabulary is what an
/// extension's surface can be asked, and it is deliberately small enough
/// that a second extension reuses it rather than growing it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    /// Leave the surface.
    Close,
    /// Move to the next part of it.
    FocusNext,
    /// Move to the part before. Where a surface has only two it is the
    /// other one, as [`Command::FocusNext`] is.
    FocusPrevious,
    SelectNext,
    SelectPrevious,
    /// Fold the selection away.
    Collapse,
    /// Unfold it.
    Expand,
    /// Act on the selection.
    Activate,
    /// Open what can be done to the selection, as a [`RowMenu`].
    OpenMenu,
    ScrollPageUp,
    ScrollPageDown,

    // --- Asked of a surface that can be typed into ----------------------
    //
    // The vocabulary grew here because a second surface needed it, which
    // is the bar this module sets. An editor cannot be expressed in
    // "select next" and "activate": a caret moves by character, text
    // arrives one character at a time (see [`Command::Type`]), and both
    // are meanings rather than keys, exactly like the rest.
    /// Start typing into what is selected.
    Edit,
    /// Show a document as what it describes, rather than as its markup —
    /// and back.
    TogglePreview,
    /// Write what was typed back.
    Save,
    /// Remove what is selected. The host asks before this is acted on.
    Delete,
    /// One character of text, resolved by the host from a key it does not
    /// interpret any further.
    Type(char),
    CaretLeft,
    CaretRight,
    CaretLineStart,
    CaretLineEnd,
    /// Split the line at the caret.
    Newline,
    /// One level of indentation at the caret, in the file's own kind.
    Indent,
    /// Delete the character before the caret.
    EraseBack,
    /// Delete the character under it.
    EraseForward,

    // --- Asked of a board -----------------------------------------------
    //
    // A third kind of surface, and the same bar: a board is moved, which
    // neither "select next" nor a caret can say.
    /// Show what lies further this way.
    Pan(PanDirection),
    /// The next entry of the list, from wherever focus is.
    NextView,
    PreviousView,
    /// The next of the [`View::modes`] offered.
    NextMode,
    /// Open the list of groups, or shut it.
    ChooseGroup,
    /// Open the list of the items in the group on show, or shut it.
    ChooseItem,
    /// Select what lies this way from what is selected — on a board,
    /// where things are beside one another rather than in a list.
    SelectToward(PanDirection),
    /// Leave what was entered, for where it was entered from.
    Back,
    /// Show the checkout as a map, or leave the map for whatever was on
    /// show before it.
    ToggleMap,

    // --- Asked of a review -----------------------------------------------
    //
    // A fourth kind of surface: one that is written on, line by line, and
    // that hands what was written to someone else.
    /// Write a comment on what is marked.
    Comment,
    /// Keep the comment being written.
    AddComment,
    /// Hand what was written to whoever it is for.
    Send,
    /// Mark what is on show as read, and go on to the next not read.
    MarkViewed,
    /// Show the marked line where it can be edited.
    OpenInCode,
    /// Put an answered comment away.
    Resolve,
    /// Carry the mark one line further this way.
    ExtendMark(ScrollDirection),
    /// Go to the next open thread, in whichever file it is.
    NextThread,
    /// Go to the open thread before.
    PreviousThread,

    // --- Asked of a surface with files open in tabs ----------------------
    /// Search, wherever the search lives — and into its field.
    Find,
    /// Put the tab on show away.
    CloseTab,
    NextTab,
    PreviousTab,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PanDirection {
    Left,
    Right,
    Up,
    Down,
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_looped_state_wraps_and_a_held_one_stops_on_its_last_frame() {
        let at = Duration::from_millis;
        assert_eq!(sprite_frame(4, 10, true, at(0)), 0);
        assert_eq!(sprite_frame(4, 10, true, at(250)), 2, "2.5 frames in");
        assert_eq!(sprite_frame(4, 10, true, at(450)), 0, "wrapped");
        assert_eq!(sprite_frame(4, 10, false, at(250)), 2);
        assert_eq!(sprite_frame(4, 10, false, at(10_000)), 3, "held");
        assert_eq!(sprite_frame(0, 10, true, at(500)), 0);
    }

    #[test]
    fn a_sprite_asks_for_a_frame_while_it_has_one_to_show() {
        let at = Duration::from_millis;
        assert!(sprite_moves(4, 10, true, at(10_000)), "a loop never ends");
        assert!(sprite_moves(4, 10, false, at(250)));
        assert!(!sprite_moves(4, 10, false, at(300)), "on its last frame");
        assert!(!sprite_moves(1, 10, true, at(0)), "one frame never moves");
        assert!(
            !sprite_moves(4, 0, false, at(0)),
            "nor a sprite with no rate"
        );
    }

    #[test]
    fn a_tab_takes_its_fixed_width_when_a_cell_is_turned_into_a_column() {
        assert_eq!(column_at_cell("\tx", TAB_WIDTH - 1), 0, "inside the tab");
        assert_eq!(column_at_cell("\tx", TAB_WIDTH), 1, "the letter after it");
    }

    #[test]
    fn prose_is_inset_on_both_sides_and_text_leaves_the_heading_and_padding() {
        let space = Size {
            width: 40,
            height: 20,
        };
        assert_eq!(prose_width(space), 36);
        assert_eq!(text_height(space), 17);
    }
}
