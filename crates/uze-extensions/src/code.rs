//! The workspace TUI's code surface: what the checkout a tab is standing
//! in contains, what happened to it, and what it is *made of*.
//!
//! # What it is for, and what it is not
//!
//! Reading and editing the checkout's files, and finding the one that
//! carries the weight. Judging what an agent's branch adds is the review's
//! (`crate::review`), which used to be this surface's first half and left
//! once it kept work of its own and spoke to the agent; a line marked
//! there opens here at that line ([`Entry::Path`](crate::contract::Entry)),
//! which is the crossing that used to argue for one surface.
//!
//! # The rule that keeps it from rotting
//!
//! No handler branches on the mode to decide what the state *means*. The
//! mode decides who is *asked*; each half answers about the same path and
//! knows nothing about the other. [`files`] answers "the tree containing
//! it", [`editor`] answers "the text of it", [`map`] "where it sits among
//! everything else".
//!
//! This is why the selection is a [`PathBuf`]: a path means the same thing
//! to a tree that lists directories on demand and to a map of every file,
//! which is also what a person means by "this file".
//!
//! [`map`] is here rather than beside the diagrams it was first drawn
//! with. A treemap of a checkout looks like an architecture diagram and is
//! not one: nobody writes it, it says nothing about what the project was
//! meant to be, and every tile on it is a path the tree answers about.
//! Finding the file that carries the weight and then reading it is one
//! seam, and a surface of its own would put a close and an open in the
//! middle of it.
//!
//! # Scope
//!
//! The checkout the active tab is *in*, and nothing else. An agent UZE
//! isolated works in `.worktrees/<name>`, and `git worktree list` answers
//! repository-wide from anywhere inside it, so listing linked worktrees
//! here would put every other agent's files inside a tab that owns
//! exactly one of them.
//!
//! # Nothing here touches a disk
//!
//! The files half asks for what it needs one [`FileRequest`] at a time
//! and the host answers, off the drawing thread; the map's measurement and
//! the timeline are jobs of their own. None of them can reach a buffer
//! someone is typing into.

use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    path::{Path, PathBuf},
};

use crate::view::{Caret, Command, ContentLine, Role, ScrollDirection, Size, Span, ViewHit};

mod editor;
mod exclude;
mod extension;
mod files;
mod history;
mod map;
mod render;
mod request;
mod row_menu;
mod search;
mod treemap;

pub use exclude::Exclusions;
pub use extension::{
    BranchRead, CodeExtension, FILES, FileRead, MeasureRead, SURFACE, TIMELINE, TIMELINE_COMMITS,
    TimelineRead,
};
pub use history::{Commit, CommitDetail, Timeline, commit_detail, timeline, timeline_section};
pub use map::{FileMeasure, Measure, measure};
pub use render::view;
pub use request::{FileAnswer, FileRequest, LoadedFile, fulfill, unanswered};
pub use search::Findings;

use editor::OpenFile;
use files::Files;
use map::{Followed, Map};

/// This extension's registry entry — registered once in
/// `ExtensionRegistry::builtin`; the management TUI's Marketplace
/// renders it.
pub const CATALOG: crate::registry::BuiltinExtension = crate::registry::BuiltinExtension {
    id: "code",
    name: "Code",
    description: "Contents, history and a map of the active checkout.",
    slots: &[uze_contract::Slot::View, uze_contract::Slot::Section],
    usage: "The timeline sits in the sidebar; open the files with Alt+E or the code chip. `m`, or the Map chip, shows the checkout as a map of where its lines are. Ctrl+F searches every file; open files stand as tabs over the content. The changes are the review's, behind the +N -M door.",
    declares: crate::registry::no_preferences,
};

/// Lines kept above a line a search opened, so it is read in its place.
const SEARCH_CONTEXT: usize = 5;

/// What to do after an event reaches an open [`CodeView`]: whether to keep
/// the surface open, and anything it asked of the host on the way.
#[derive(Debug, Eq, PartialEq)]
pub enum CodeOutcome {
    Stay,
    Close,
    /// Put this text on the clipboard. The host's, because the clipboard
    /// is the terminal's and reaching it is a sequence written to it.
    Copy(String),
}

/// Which list stands beside a file. Kept rather than derived from the
/// field: going back to the tree must not cost what a search found.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum NavigatorMode {
    /// The checkout's own tree, listed as it is opened.
    Files,
    /// What a search of every file found.
    Search,
}

/// Which half answers for the selection: the file read as its text or as
/// the document it describes, or the checkout drawn as a map.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ContentMode {
    #[default]
    Contents,
    /// A markdown file as the document it describes, rather than as the
    /// markup that describes it. Offered only for a file that is one.
    Preview,
    /// The checkout drawn as a map — where its lines are and which of
    /// them are hot. The one mode that is not about the selection alone:
    /// it is about where the selection *sits* among everything else,
    /// which is why it takes the whole frame and is toggled rather than
    /// entered by a door of its own.
    Map,
}

/// One of the halves this surface is made of — what the viewer is
/// looking at, as against how it is drawn.
///
/// The three are one extension because the selection has to survive a
/// switch between them (see the module doc), and they are one control
/// for the same reason: they are the same question asked once, and the
/// answer is where you are.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Half {
    /// The checkout's tree, and a file read out of it.
    Files,
    /// What every file holds of a text, and a file read out of that.
    Search,
    /// A picture of where the lines are.
    Map,
}

/// One entry of the control that says how the half on show is *drawn* —
/// a document as its markup or as the document, a measurement in one of
/// three renderings.
///
/// Apart from [`Half`] because they are two questions and the row asked
/// both at once for as long as they shared a control: the map stood
/// beside "Preview" and "Source" and was read as a third way of showing
/// a file, which is what it is not.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Showing {
    /// What was on show before the map, or what is on show now: the
    /// selection, read as the navigator's own half reads it.
    Selection(ContentMode),
    Measured(MapShowing),
}

/// How the measurement is drawn. One axis: the same numbers, rendered
/// three ways.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum MapShowing {
    #[default]
    Unicode,
    Ascii,
    /// The table the map is a picture of: every file by lines.
    Ranking,
}

/// Where the keyboard is. Rendered more strongly than mere selection.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Focus {
    #[default]
    Navigator,
    Content,
}

/// Open state of the code surface, held by [`CodeExtension`].
pub struct CodeView {
    /// The checkout this is scoped to, resolved once at open time from
    /// the active tab's live `cwd`. Inside a linked worktree this is that
    /// worktree, not the primary it hangs off.
    root: PathBuf,
    /// `root` as a person would recognise it, resolved by whoever opened
    /// the surface. Drawing then needs no host at all, which is what lets
    /// the renderer hold none.
    display_root: String,
    /// The branch `root` is on, for the title — the one place a scoped
    /// surface still has to say *which* checkout you are looking at.
    branch: String,
    /// The file every mode is about. The one piece of state both halves
    /// share, and the reason this is one extension.
    selected: Option<PathBuf>,
    content: ContentMode,
    /// The mode the map was opened over, so leaving it returns rather
    /// than guesses.
    before_map: ContentMode,
    /// The checkout measured and laid out as a treemap, once the
    /// measurement has arrived. Absent until then: the map is offered
    /// all the same, and entering it is what asks for the measurement.
    map: Option<Map>,
    /// The checkout could not be measured — it is no repository — so
    /// the map says that rather than that it is on its way.
    unmeasurable: bool,
    map_showing: MapShowing,
    focus: Focus,
    scroll: usize,
    files: Files,
    open: Option<OpenFile>,
    /// Buffers with unsaved changes the viewer moved away from, by path.
    /// Kept rather than refused or dropped, as an editor keeps a changed
    /// file open while another is shown: going back to one picks up the
    /// typing where it was left, scrolled where it was, and only closing
    /// the surface asks.
    parked: BTreeMap<PathBuf, Parked>,
    /// The files open in the content, as tabs, in the order opened.
    tabs: Vec<OpenTab>,
    /// A tab with unsaved changes asked to close, waiting for the second
    /// ask that discards them.
    closing_tab: Option<PathBuf>,
    search: search::Search,
    /// The list beside a file: what the map stands over, and comes back to.
    list: NavigatorMode,
    /// Where the source was being read, while its preview stands in. Its
    /// lines are not the document's rows, so one scroll cannot serve both.
    source_scroll: Option<usize>,
    /// What the host still has to do for the files half, oldest first.
    queue: VecDeque<FileRequest>,
    /// A failure about the surface rather than about one file.
    error: Option<String>,
    /// The last thing that happened, shown at the end of the footer until
    /// the viewer does something else.
    notice: Option<Span>,
    /// A delete waiting for its second keystroke. Deleting is the one
    /// gesture here that cannot be undone, so it is the one that asks.
    confirming_delete: Option<Deleting>,
    /// Closing with unsaved changes, waiting for its second Esc.
    confirming_discard: bool,
    /// The actions open on a row of the tree, if any.
    menu: Option<row_menu::FileMenu>,
    /// A new name being typed for a file or a directory.
    renaming: Option<row_menu::Renaming>,
}

/// Where a viewer was on a checkout's code surface, so that opening it
/// again is returning to it rather than starting over.
///
/// Opaque to the host, which keeps one per checkout: it takes one from
/// [`CodeView::place`] as the surface closes and hands it back to
/// [`CodeView::resuming`] the next time that checkout is opened.
///
/// What it holds is navigation and nothing else — the file being read,
/// the directories opened to reach it, and how far down it. Deliberately
/// not the content mode: the door decides where a fresh opening lands, and
/// a door that remembered where it last led would stop being one.
/// Deliberately not a
/// buffer either: a surface put away with unsaved work is kept whole by
/// the extension (`CodeExtension::kept`), and one closed on a discard the
/// viewer answered must not resurrect the typing.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CodePlace {
    selected: Option<PathBuf>,
    /// Whether the row the cursor was on is a file — the only kind of
    /// row there is anything to read.
    ///
    /// Carried because the tree is not listed yet when a place is
    /// restored, so nothing else can tell: coming back to a directory
    /// asked the host to read one, and the answer to that is "not
    /// readable as text", drawn in the colour of a failure, on a
    /// surface where nothing had gone wrong.
    selected_is_a_file: bool,
    expanded: BTreeSet<PathBuf>,
    scroll: usize,
}

impl CodePlace {
    /// The place `target` is, for a surface rooted at `root` — somewhere
    /// the viewer was *sent* rather than somewhere they had been. Every
    /// directory on the way is opened, so the tree shows where the file
    /// sits; a directory is opened too, and nothing in it is selected.
    pub fn at(root: &Path, target: &Path, is_directory: bool) -> Self {
        let mut expanded: BTreeSet<PathBuf> = target
            .ancestors()
            .skip(1)
            .take_while(|ancestor| ancestor.starts_with(root))
            .map(Path::to_path_buf)
            .collect();
        if is_directory {
            expanded.insert(target.to_path_buf());
        }
        Self {
            selected: (!is_directory).then(|| target.to_path_buf()),
            selected_is_a_file: !is_directory,
            expanded,
            ..Self::default()
        }
    }
}

/// What the code surface keeps for the tab it stands in while another tab
/// is in front: its place, and what [`CodePlace`] leaves to the door — the
/// half on show, the one under the map, how the map is drawn and where the
/// keyboard was. A return is not a door: it puts back what stood.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CodeHeld {
    place: CodePlace,
    content: ContentMode,
    before_map: ContentMode,
    map_showing: MapShowing,
    focus: Focus,
    list: NavigatorMode,
    search: search::Search,
    scroll: usize,
    source_scroll: Option<usize>,
}

impl CodeView {
    /// A surface that has been asked for but not read yet.
    ///
    /// Opening reads a repository, which is exactly the cost a refresh
    /// pays and belongs on exactly the same thread. So it appears the
    /// instant it is asked for, saying it is reading, and fills in when
    /// the host's answers land.
    ///
    /// `mode` is where the door leads: the code chip and `Alt+E` open on
    /// the tree.
    pub fn opening(cwd: PathBuf, display_root: String, mode: ContentMode) -> Self {
        let mut view = Self {
            root: cwd,
            display_root,
            branch: String::new(),
            selected: None,
            content: mode,
            before_map: mode,
            map: None,
            unmeasurable: false,
            map_showing: MapShowing::default(),
            focus: Focus::Navigator,
            scroll: 0,
            files: Files::default(),
            open: None,
            parked: BTreeMap::new(),
            tabs: Vec::new(),
            closing_tab: None,
            search: search::Search::default(),
            list: NavigatorMode::Files,
            source_scroll: None,
            queue: VecDeque::new(),
            error: None,
            notice: None,
            confirming_delete: None,
            confirming_discard: false,
            menu: None,
            renaming: None,
        };
        if view.navigator() == NavigatorMode::Files {
            view.expand(view.root.clone());
        }
        view
    }

    /// The same surface, put back where [`CodePlace`] says the viewer
    /// left this checkout.
    ///
    /// Every restored directory is asked for again rather than assumed:
    /// what a listing said last time is a claim about a tree that has
    /// been under an agent's hands since, and this surface never draws a
    /// read it did not just make. The requests go through the same queue
    /// a click on a disclosure uses, so nothing here touches a disk.
    pub fn resuming(mut self, place: CodePlace) -> Self {
        let CodePlace {
            selected,
            selected_is_a_file,
            expanded,
            scroll,
        } = place;
        // Sorted, so a directory is asked for after the one containing it.
        for directory in expanded {
            self.expand(directory);
        }
        let Some(path) = selected else {
            return self;
        };
        // Through `select`, whatever was open: a surface kept for its unsaved
        // work is resumed too, and that work is parked rather than replaced.
        self.select(path);
        self.read_selection_as_what_it_is();
        match self.navigator() {
            // A directory is where the cursor was, and nothing to read.
            NavigatorMode::Files | NavigatorMode::Search if selected_is_a_file => {
                self.load_selection(None)
            }
            NavigatorMode::Files | NavigatorMode::Search => {}
        }
        // After the read is asked for, not before: opening a file puts the
        // content back at the top, and this is the one case where the top
        // is not where the viewer was.
        self.scroll = scroll;
        self
    }

    /// The same surface, put back as [`CodeHeld`] says it stood when its
    /// tab left the front: the half first, so the place is restored into
    /// the list that goes with it.
    pub fn returning(mut self, held: CodeHeld) -> Self {
        let CodeHeld {
            place,
            content,
            before_map,
            map_showing,
            focus,
            list,
            search,
            scroll,
            source_scroll,
        } = held;
        let was_files = self.navigator() == NavigatorMode::Files;
        self.content = content;
        self.list = list;
        self.search = search;
        if !was_files && self.navigator() == NavigatorMode::Files {
            self.expand(self.root.clone());
        }
        self.before_map = before_map;
        self.map_showing = map_showing;
        self.focus = focus;
        let mut back = self.resuming(place);
        // What stood, whatever a door would decide about the selection.
        back.content = content;
        back.scroll = scroll;
        back.source_scroll = source_scroll;
        back.ask_search_again();
        back
    }

    /// What this surface keeps for its tab, for [`Self::returning`].
    pub fn held(&self) -> CodeHeld {
        CodeHeld {
            place: self.place(),
            content: self.content,
            before_map: self.before_map,
            map_showing: self.map_showing,
            focus: self.focus,
            list: self.list,
            search: self.search.clone(),
            scroll: self.scroll,
            source_scroll: self.source_scroll,
        }
    }

    /// Where the viewer is, for the host to hand back to [`Self::resuming`].
    pub fn place(&self) -> CodePlace {
        let reading = match self.content {
            ContentMode::Map => self.before_map,
            reading => reading,
        };
        CodePlace {
            selected_is_a_file: self.selected_is_a_file(),
            selected: self.selected.clone(),
            expanded: self.files.expanded.clone(),
            // A door opens a document as a preview, where a place in its
            // source is no place at all.
            scroll: match reading == ContentMode::Contents && self.selected_is_markdown() {
                true => 0,
                false => self.scroll,
            },
        }
    }

    /// The list that goes with what the content is showing.
    fn navigator(&self) -> NavigatorMode {
        match self.content {
            ContentMode::Contents | ContentMode::Preview => self.list,
            ContentMode::Map => NavigatorMode::Files,
        }
    }

    /// Which mode the surface is on, so a door pressed twice can tell that
    /// it is the one already open and close instead of doing nothing.
    pub fn showing(&self) -> ContentMode {
        self.content
    }

    /// The checkout this is scoped to, so the host can say which
    /// repository an answer it is holding was read for.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether the selection is a document the preview can render — what
    /// decides whether the mode is offered at all.
    pub(super) fn selected_is_markdown(&self) -> bool {
        self.selected
            .as_deref()
            .is_some_and(crate::shared::markdown::is_markdown)
    }

    /// Whether the selection is a file rather than a directory — what
    /// decides whether editing and deleting are on offer.
    pub(super) fn selected_is_a_file(&self) -> bool {
        self.selected.as_ref().is_some_and(|path| {
            !self
                .files
                .row_at(&self.root, path)
                .is_some_and(|row| row.directory)
        })
    }

    /// Whether a file is open for typing — which scope the host puts the
    /// keyboard in, and the one state where a letter is text rather than
    /// a shortcut.
    pub fn editing(&self) -> bool {
        self.content == ContentMode::Contents
            && self
                .open
                .as_ref()
                .is_some_and(|open| open.editing && open.error.is_none())
    }

    /// Every file with changes not yet written, the one on show first —
    /// what closing the surface would throw away.
    pub(super) fn unsaved(&self) -> Vec<&Path> {
        self.open
            .iter()
            .filter(|open| open.modified)
            .map(|open| open.path.as_path())
            .chain(self.parked.keys().map(PathBuf::as_path))
            .collect()
    }

    /// Whether anything here has changes not yet written.
    pub fn has_unsaved(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.modified) || !self.parked.is_empty()
    }

    /// Whether closing has asked about unsaved work and waits for the
    /// answer.
    pub(super) fn confirming_discard(&self) -> bool {
        self.confirming_discard
    }

    /// Asks, in the footer, before closing over unsaved work.
    pub(super) fn ask_to_discard(&mut self) {
        self.confirming_discard = true;
    }

    /// Throws away every change not yet written, as the viewer asked.
    pub(super) fn discard_unsaved(&mut self) {
        self.parked.clear();
        if self.open.as_ref().is_some_and(|open| open.modified) {
            self.open = None;
        }
    }

    /// Whether `path` has changes not yet written: the buffer on show, or
    /// one kept while another file is.
    pub(super) fn is_unsaved(&self, path: &Path) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| open.modified && open.path == path)
            || self.parked.contains_key(path)
    }

    /// Whether any tab is drawn — the question [`Self::file_tabs`] answers
    /// in full, asked without building them.
    pub(super) fn has_tabs(&self) -> bool {
        !self.tabs.is_empty()
            && matches!(self.content, ContentMode::Contents | ContentMode::Preview)
    }

    /// Whether the file on show is text that could be typed into — what
    /// makes a click on one of its lines start editing there, the way
    /// every editor a person has used puts the caret where they click.
    pub(super) fn editable(&self) -> bool {
        self.content == ContentMode::Contents
            && self
                .open
                .as_ref()
                .is_some_and(|open| open.error.is_none() && !open.loading)
    }

    /// Whether a letter is text here rather than a shortcut: a file open
    /// for typing, or a new name being typed for one.
    pub fn typing(&self) -> bool {
        self.editing() || self.renaming.is_some() || self.typing_a_search()
    }

    /// Whether a new name or a deletion waits on its dialog's answer.
    pub(crate) fn asks(&self) -> bool {
        self.renaming.is_some() || self.confirming_delete.is_some()
    }

    /// Whether keys land in the search's field.
    fn typing_a_search(&self) -> bool {
        self.search.typing && self.navigator() == NavigatorMode::Search
    }

    /// The path the cursor stands on, whichever half it is in.
    pub fn selected(&self) -> Option<&Path> {
        self.selected.as_deref()
    }

    /// The branch the checkout is on, as a read of it found.
    pub fn set_branch(&mut self, branch: String) {
        self.branch = branch;
    }

    /// The next thing the host should do for the files half, or `None`.
    pub fn take_request(&mut self) -> Option<FileRequest> {
        self.queue.pop_front()
    }

    /// The same one, left where it is — so a host that runs some kinds of
    /// request differently can see which kind is next before committing
    /// to it.
    pub fn peek_request(&self) -> Option<&FileRequest> {
        self.queue.front()
    }

    /// Whether anything is still out.
    pub fn waiting(&self) -> bool {
        !self.queue.is_empty()
    }

    /// Installs what the host did about a [`FileRequest`].
    pub fn absorb(&mut self, answer: FileAnswer) {
        match answer {
            FileAnswer::Listed {
                path,
                entries,
                chain,
            } => match entries {
                Ok(entries) => {
                    let first_read = self.files.install(&self.root, path.clone(), entries);
                    for (directory, listed) in chain {
                        if !self.files.listings.contains_key(&directory) {
                            self.files.install(&self.root, directory, listed);
                        }
                    }
                    // A directory opened onto a single directory is drawn
                    // as one row with it (see `files::row_for`), so the
                    // opening carries on down the chain — a row that has
                    // to be opened again after it was opened reads as a
                    // press that did nothing. Only on the first read: a
                    // re-read must not reopen what the viewer folded.
                    if first_read && self.files.expanded.contains(&path) {
                        self.open_chain_below(&path);
                    }
                    if self.selected.is_none() {
                        self.selected = self
                            .files
                            .rows(&self.root)
                            .first()
                            .map(|row| row.path.clone());
                        // Landing on the first row is a selection like any
                        // other, and a tree whose first row is a README is
                        // the commonest way into this surface.
                        self.read_selection_as_what_it_is();
                    }
                }
                Err(message) if path == self.root => self.error = Some(message),
                Err(message) => {
                    // One unreadable directory is not a broken tree: it
                    // folds shut again and says why, and everything else
                    // stays navigable.
                    self.files.expanded.remove(&path);
                    self.notice = Some(Span::new(message, Role::Danger));
                }
            },
            FileAnswer::Excluded(answer) => {
                // Settings that cannot be read hide nothing, and say so:
                // a tree held back on them would be no tree at all.
                let exclusions = answer.unwrap_or_else(|message| {
                    self.notice = Some(Span::new(message, Role::Warning));
                    Exclusions::default()
                });
                if self.files.exclude(&self.root, exclusions) {
                    let listed: Vec<PathBuf> = self.files.listings.keys().cloned().collect();
                    self.queue.extend(listed.into_iter().map(FileRequest::List));
                }
                for directory in self.files.expanded.clone() {
                    self.expand(directory);
                }
            }
            FileAnswer::Read { path, file } => {
                let Some(open) = self.open.as_mut().filter(|open| open.path == path) else {
                    return;
                };
                open.loading = false;
                // A read landing on a buffer someone has typed into since
                // is the save's own re-read arriving a keystroke late.
                // Installing it would silently undo those keystrokes.
                if open.modified {
                    return;
                }
                match file {
                    Ok(loaded) => {
                        let wanted = open.caret.line;
                        open.install(loaded);
                        open.place_caret(wanted);
                    }
                    Err(message) => open.error = Some(message),
                }
                self.colour_the_rest();
            }
            FileAnswer::Pictured { path, picture } => {
                let Some(open) = self.open.as_mut().filter(|open| open.path == path) else {
                    return;
                };
                open.loading = false;
                open.error = Some(crate::Unreadable::NotText);
                open.picture = Some(picture);
            }
            // Nothing is said about a colouring that failed: the file it
            // was about is on screen and readable, and the only thing
            // lost is colour on the part nobody has scrolled to.
            FileAnswer::Coloured { path, file } => {
                let Ok(loaded) = file else {
                    return;
                };
                // Coloured off the queue, so it may have been read before
                // a save and a re-read of the same file: only colour for
                // the text on screen is installed.
                let Some(open) = self.open.as_mut().filter(|open| {
                    open.path == path && !open.modified && !open.loading && open.holds(&loaded.text)
                }) else {
                    return;
                };
                let wanted = open.caret.line;
                open.install(loaded);
                open.place_caret(wanted);
            }
            FileAnswer::Saved { path, outcome } => {
                // The settings the tree is pruned by were just edited
                // here, and the tree should say so now.
                if outcome.is_ok()
                    && path
                        == self
                            .root
                            .join(exclude::SETTINGS_DIRECTORY)
                            .join(exclude::SETTINGS_FILE)
                {
                    self.ask_for_exclusions();
                }
                // The buffer may have been parked while its write was out.
                let parked = !self.open.as_ref().is_some_and(|open| open.path == path);
                let open = match parked {
                    false => self.open.as_mut(),
                    true => self.parked.get_mut(&path).map(|parked| &mut parked.open),
                };
                let written = open.and_then(|open| {
                    let revision = open.saving.pop_front()?;
                    Some((open, revision))
                });
                match outcome {
                    Ok(()) => {
                        self.notice = Some(Span::new(
                            format!("saved {}", file_name(&path)),
                            Role::Success,
                        ));
                        // Only a buffer still holding what was written is
                        // saved: keystrokes that landed while the write was
                        // out are unsaved, and the re-read would undo them.
                        if let Some((open, revision)) = written
                            && open.revision() == revision
                        {
                            open.mark_saved();
                            match parked {
                                // Nothing unsaved is left to keep: the
                                // file opens from the disk next time.
                                true => {
                                    self.parked.remove(&path);
                                }
                                // Re-read what was written: every line
                                // typed since the last read was
                                // highlighted approximately, and this is
                                // where that debt is paid off.
                                false => self.queue.push_back(FileRequest::Read(path)),
                            }
                        }
                    }
                    Err(message) => self.notice = Some(Span::new(message, Role::Danger)),
                }
            }
            FileAnswer::Found { query, outcome } => self.search.absorb(&query, outcome),
            FileAnswer::Deleted { path, outcome } => match outcome {
                Ok(()) => {
                    self.notice = Some(Span::new(
                        format!("deleted {}", file_name(&path)),
                        Role::Success,
                    ));
                    // A directory takes everything under it along.
                    if self
                        .open
                        .as_ref()
                        .is_some_and(|open| open.path.starts_with(&path))
                    {
                        self.open = None;
                    }
                    self.parked.retain(|parked, _| !parked.starts_with(&path));
                    self.tabs.retain(|tab| !tab.path.starts_with(&path));
                    if self
                        .selected
                        .as_ref()
                        .is_some_and(|selected| selected.starts_with(&path))
                    {
                        self.selected = path.parent().map(Path::to_path_buf);
                    }
                    self.files.forget(&path);
                    if let Some(parent) = path.parent() {
                        self.queue
                            .push_back(FileRequest::List(parent.to_path_buf()));
                    }
                }
                Err(message) => self.notice = Some(Span::new(message, Role::Danger)),
            },
            FileAnswer::Renamed { from, to, outcome } => match outcome {
                Ok(()) => {
                    self.notice = Some(Span::new(
                        format!("renamed {} to {}", file_name(&from), file_name(&to)),
                        Role::Success,
                    ));
                    self.files.carry(&from, &to);
                    let reopened: Vec<PathBuf> = self
                        .files
                        .expanded
                        .iter()
                        .filter(|open| open.starts_with(&to))
                        .cloned()
                        .collect();
                    for directory in reopened {
                        self.expand(directory);
                    }
                    let moved =
                        |path: &Path| path.strip_prefix(&from).ok().map(|rest| to.join(rest));
                    if let Some(selected) = self.selected.as_deref().and_then(moved) {
                        self.selected = Some(selected);
                    }
                    for tab in &mut self.tabs {
                        if let Some(path) = moved(&tab.path) {
                            tab.path = path;
                        }
                    }
                    // The open file is read again under its new name; an
                    // unsaved buffer stays where it is rather than be
                    // dropped, and its save then says the old path is gone.
                    if let Some(open) = self.open.as_ref().filter(|open| !open.modified)
                        && let Some(path) = moved(&open.path)
                    {
                        self.open = None;
                        self.selected = Some(path);
                        self.load_selection(None);
                    }
                    if let Some(parent) = to.parent() {
                        self.queue
                            .push_back(FileRequest::List(parent.to_path_buf()));
                    }
                }
                Err(message) => self.notice = Some(Span::new(message, Role::Danger)),
            },
        }
    }

    /// Points the surface at `path`: every mode follows.
    ///
    /// Unsaved work is never lost on the way. The buffer is the one thing
    /// here a person authored, and moving the cursor is not a request to
    /// throw it away — so a changed buffer is parked, and the file it is
    /// of opens from it again rather than from the disk.
    fn select(&mut self, path: PathBuf) {
        if self.selected.as_deref() == Some(path.as_path()) {
            return;
        }
        if let Some(mut open) = self.open.take_if(|open| open.path != path)
            && open.modified
        {
            open.editing = false;
            self.pin_tab(&open.path);
            let scroll = self.scroll;
            self.parked
                .insert(open.path.clone(), Parked { open, scroll });
        }
        self.selected = Some(path);
        self.scroll = 0;
        self.source_scroll = None;
        self.read_selection_as_what_it_is();
    }

    /// Puts the content mode where the new selection wants it: a markdown
    /// file is a document before it is a file, so it is read as one.
    ///
    /// Arriving at a README and being shown its markup is the wrong
    /// default — the markup is what `p` is for, and that choice lasts as
    /// long as the file it was made about.
    fn read_selection_as_what_it_is(&mut self) {
        if self.content == ContentMode::Map {
            return;
        }
        self.content = if self.selected_is_markdown() {
            ContentMode::Preview
        } else {
            ContentMode::Contents
        };
    }

    /// Shows `mode` for whatever is selected, bringing the selection with
    /// it, and the line the reader was on where there is one: a file left
    /// for its preview and back lands where it was read.
    pub fn show(&mut self, mode: ContentMode) {
        if self.content == mode {
            return;
        }
        // The menu was opened on the list this leaves.
        self.menu = None;
        let line = self.line_in_view();
        let from = match self.content {
            ContentMode::Map => self.before_map,
            reading => reading,
        };
        match (from, mode) {
            (ContentMode::Contents, ContentMode::Preview) => {
                self.source_scroll = Some(std::mem::take(&mut self.scroll));
            }
            (ContentMode::Preview, ContentMode::Contents) => {
                self.scroll = self.source_scroll.take().unwrap_or(self.scroll);
            }
            _ => {}
        }
        self.content = mode;
        match mode {
            ContentMode::Contents | ContentMode::Preview => {
                self.reveal_selection();
                self.load_selection(line);
                self.colour_the_rest();
            }
            // Nothing to fetch: the map is already measured, and what it
            // shows is the checkout rather than the selection.
            ContentMode::Map => {}
        }
    }

    /// The checkout, measured — whenever that arrives. It never changes
    /// what is on show: the map is a mode somebody asks for, not an
    /// answer that arrives and takes over.
    pub fn absorb_measure(&mut self, measure: Measure) {
        let map = Map::of(measure);
        if !map.is_empty() {
            self.map = Some(map);
        }
    }

    /// Whether there is a map to show yet.
    pub fn has_map(&self) -> bool {
        self.map.is_some()
    }

    /// Whether the map is on show, so its measurement is worth taking.
    ///
    /// Asked only from inside it: measuring opens every file the checkout
    /// has and walks its history, which on a large repository is seconds
    /// of CPU that opening the surface for a diff must not pay for.
    pub fn wants_measure(&self) -> bool {
        self.content == ContentMode::Map && !self.unmeasurable
    }

    /// The measurement came back empty-handed: the checkout is no
    /// repository, and the map says so instead of waiting.
    pub fn absorb_unmeasurable(&mut self) {
        self.unmeasurable = true;
    }

    pub(super) fn unmeasurable(&self) -> bool {
        self.unmeasurable
    }

    /// The checkout as a person would name it — the last part of the
    /// path they recognise it by, which is what a descent starts from.
    pub(super) fn checkout_name(&self) -> String {
        self.display_root
            .rsplit(['/', '\\'])
            .find(|part| !part.is_empty())
            .unwrap_or(&self.display_root)
            .to_owned()
    }

    pub(super) fn map_showing(&self) -> MapShowing {
        self.map_showing
    }

    /// The ways this surface can show *what is selected*, in the order
    /// the control offers them — and the one list both the chips and the
    /// click that picks one are read from, so an index can never mean
    /// two different things.
    ///
    /// Never the map: that is not a way of showing the selection, it is
    /// another thing to be looking at, and it is offered as one — see
    /// [`Self::subjects`]. Empty where there is no choice to make, which
    /// is most files: a control with one option is a label that can be
    /// clicked.
    pub(super) fn showings(&self) -> Vec<Showing> {
        match self.content {
            ContentMode::Map => vec![
                Showing::Measured(MapShowing::Unicode),
                Showing::Measured(MapShowing::Ascii),
                Showing::Measured(MapShowing::Ranking),
            ],
            _ if self.selected_is_markdown() => vec![
                Showing::Selection(ContentMode::Preview),
                Showing::Selection(ContentMode::Contents),
            ],
            _ => Vec::new(),
        }
    }

    /// The halves this surface has, in the order the nav offers them.
    ///
    /// Always all of them, and always in this order. The row that says
    /// where you are is the one thing on the surface that may not move
    /// when you use it: a control whose members come and go is one you
    /// have to look at again after every press, and the eye was already
    /// on the place the chip used to be.
    pub(super) fn halves(&self) -> [Half; 3] {
        [Half::Files, Half::Search, Half::Map]
    }

    /// Which of them is on show.
    pub(super) fn half(&self) -> Half {
        match self.content {
            ContentMode::Map => Half::Map,
            ContentMode::Contents | ContentMode::Preview => match self.list {
                NavigatorMode::Files => Half::Files,
                NavigatorMode::Search => Half::Search,
            },
        }
    }

    /// Goes to one of them.
    ///
    /// The nav is the whole of this surface's navigation, so every half
    /// is reachable from every other.
    pub(super) fn show_half(&mut self, half: Half) {
        match half {
            // Leaving the map, as whatever the selection is: a document
            // opens as the document it is, which is the same rule arriving
            // at a file any other way follows.
            Half::Files => {
                // From the search only the list changes: the file beside it
                // stays as it was being read.
                if self.content == ContentMode::Map {
                    let mode = match self.selected_is_markdown() {
                        true => ContentMode::Preview,
                        false => ContentMode::Contents,
                    };
                    self.show(mode);
                }
                self.leave_search();
            }
            // Back where it was left, or into the field with nothing yet
            // to go back to.
            Half::Search => {
                self.stand_on_search();
                self.search.typing = self.search.query.is_empty();
            }
            Half::Map => {
                if self.content != ContentMode::Map {
                    self.before_map = self.content;
                    self.show(ContentMode::Map);
                }
            }
        }
    }

    /// One of them, picked.
    pub(super) fn show_this_way(&mut self, showing: Showing) {
        match showing {
            Showing::Selection(mode) => {
                self.before_map = mode;
                self.show(mode);
            }
            Showing::Measured(map_showing) => {
                self.map_showing = map_showing;
                if self.content != ContentMode::Map {
                    self.before_map = self.content;
                    self.show(ContentMode::Map);
                }
            }
        }
    }

    pub(super) fn map_view(&self) -> Option<&Map> {
        self.map.as_ref()
    }

    /// Shows the map, or leaves it for wherever it was opened over. A
    /// toggle rather than a door: it is the same checkout either way, and
    /// "show me this as a map" is a question about what is already open.
    fn toggle_map(&mut self) {
        match self.content {
            ContentMode::Map => self.show(self.before_map),
            _ => self.show_half(Half::Map),
        }
    }

    /// The line of the file the viewer is currently looking at, in the
    /// mode they are in — one-based, as a file's lines are numbered.
    fn line_in_view(&self) -> Option<usize> {
        match self.content {
            ContentMode::Contents | ContentMode::Preview => {
                self.open.as_ref().map(|open| open.caret.line + 1)
            }
            // A map has tiles, not lines: nothing to carry across.
            ContentMode::Map => None,
        }
    }

    /// Opens the directories containing the selection, so the tree can
    /// show a file it has never listed. The selection is authoritative;
    /// the tree catches up to it.
    fn reveal_selection(&mut self) {
        let Some(selected) = self.selected.clone() else {
            return;
        };
        let mut directories = Vec::new();
        let mut walk = selected.parent();
        while let Some(directory) = walk {
            directories.push(directory.to_path_buf());
            if directory == self.root {
                break;
            }
            walk = directory.parent();
        }
        for directory in directories.into_iter().rev() {
            self.expand(directory);
        }
    }

    /// Asks for the rest of the open file's colour.
    ///
    /// Only while the source is what is being read: a document shown as
    /// a document renders its own fenced blocks, and colouring its markup
    /// is a pass for a screen nobody is looking at. Asking to see the
    /// source is what pays for it — which is why this is also called
    /// from [`Self::show`].
    fn colour_the_rest(&mut self) {
        if self.content != ContentMode::Contents {
            return;
        }
        let Some(path) = self
            .open
            .as_ref()
            .filter(|open| open.partial && open.error.is_none() && !open.loading)
            .map(|open| open.path.clone())
        else {
            return;
        };
        let asked = self
            .queue
            .iter()
            .any(|request| matches!(request, FileRequest::Colour(queued) if *queued == path));
        if !asked {
            self.queue.push_back(FileRequest::Colour(path));
        }
    }

    /// Reads the selected file, putting the caret on `line` when it
    /// lands.
    fn load_selection(&mut self, line: Option<usize>) {
        let Some(path) = self.selected.clone() else {
            return;
        };
        // The cursor can stand on a directory; there is nothing in one
        // to read, and asking anyway answers with a failure about a
        // file that was never opened.
        if !self.selected_is_a_file() {
            return;
        }
        if self.open.as_ref().is_some_and(|open| open.path == path) {
            if let Some(line) = line
                && let Some(open) = self.open.as_mut()
            {
                open.place_caret(line.saturating_sub(1));
            }
            return;
        }
        self.scroll = 0;
        self.keep_tab(&path);
        if let Some(Parked { mut open, scroll }) = self.parked.remove(&path) {
            match line {
                Some(line) => open.place_caret(line.saturating_sub(1)),
                None => self.scroll = scroll,
            }
            self.open = Some(open);
            return;
        }
        let mut open = OpenFile::opening(path.clone());
        open.caret = Caret {
            line: line.unwrap_or(1).saturating_sub(1),
            column: 0,
        };
        self.open = Some(open);
        // Whatever was still to be coloured belonged to the file being
        // left, and the answer would be dropped on arrival. Asking for it
        // anyway is a read the viewer waits behind for nothing.
        self.queue
            .retain(|request| !matches!(request, FileRequest::Colour(_)));
        self.queue.push_back(FileRequest::Read(path));
    }

    /// Opens every directory down `directory`'s chain of only children,
    /// and moves a selection on `directory` to the row the chain is drawn
    /// as. The listing brought the chain with it, so this reads nothing
    /// unless the chain ran past what one listing reads.
    fn open_chain_below(&mut self, directory: &Path) {
        let mut deepest = directory.to_path_buf();
        while let Some(only) = files::only_subdirectory(&deepest, &self.files.listings) {
            deepest = deepest.join(&only.name);
            self.expand(deepest.clone());
        }
        if deepest != directory && self.selected.as_deref() == Some(directory) {
            self.selected = Some(deepest);
        }
    }

    /// Opens a directory the viewer asked to open, down its chain of only
    /// children. Already listed, the chain is opened here; otherwise the
    /// listing's own answer does it.
    fn unfold(&mut self, path: PathBuf) {
        let listed = self.files.listings.contains_key(&path);
        self.expand(path.clone());
        if listed {
            self.open_chain_below(&path);
        }
    }

    /// Opens a directory, reading it the first time it is opened.
    fn expand(&mut self, path: PathBuf) {
        // Neither read nor already asked for: a directory opened twice
        // before the first answer lands — which is what resuming a place
        // does to the root — is one read, not two.
        let asked = self
            .queue
            .iter()
            .any(|request| matches!(request, FileRequest::List(queued) if *queued == path));
        if !asked && !self.files.listings.contains_key(&path) {
            match self.files.exclusions {
                Some(_) => self.queue.push_back(FileRequest::List(path.clone())),
                // Listed once they land (see `Files::exclusions`).
                None => self.ask_for_exclusions(),
            }
        }
        self.files.expanded.insert(path);
    }

    fn ask_for_exclusions(&mut self) {
        let asked = self
            .queue
            .iter()
            .any(|request| matches!(request, FileRequest::Exclusions(_)));
        if !asked {
            self.queue
                .push_back(FileRequest::Exclusions(self.root.clone()));
        }
    }

    /// Moves the selection one row in whichever list is showing.
    fn step(&mut self, direction: ScrollDirection) {
        match self.navigator() {
            NavigatorMode::Search => self.search.step(direction == ScrollDirection::Down),
            NavigatorMode::Files => {
                let rows = self.files.rows(&self.root);
                if rows.is_empty() {
                    return;
                }
                let current = self
                    .selected
                    .as_ref()
                    .and_then(|path| rows.iter().position(|row| &row.path == path));
                let next = match (current, direction) {
                    (Some(index), ScrollDirection::Up) => index.saturating_sub(1),
                    (Some(index), ScrollDirection::Down) => (index + 1).min(rows.len() - 1),
                    (None, _) => 0,
                };
                // A tree row may be a directory, which nothing else in
                // this surface can be selected on — moving to it is still
                // right, it just has no diff and no contents.
                let row = &rows[next];
                if row.directory {
                    self.selected = Some(row.path.clone());
                    self.read_selection_as_what_it_is();
                } else {
                    self.select(row.path.clone());
                }
            }
        }
    }

    /// Text pasted while the file is being typed into, placed at the
    /// caret as one edit. Anything else open ignores a paste: there is
    /// nothing in a read-only surface for it to land in.
    pub fn paste(&mut self, text: &str, space: Size) {
        if let Some(open) = self
            .open
            .as_mut()
            .filter(|open| open.editing && open.error.is_none())
        {
            open.insert_text(text);
            self.follow_caret(crate::view::text_height(space));
        }
    }

    fn save(&mut self) {
        let Some(open) = self.open.as_mut().filter(|open| open.error.is_none()) else {
            return;
        };
        if !open.modified {
            self.notice = Some(Span::new("no changes to save", Role::Muted));
            return;
        }
        open.saving.push_back(open.revision());
        self.queue.push_back(FileRequest::Save {
            root: self.root.clone(),
            path: open.path.clone(),
            contents: open.contents(),
        });
    }

    /// Gives `path` a tab, as it opens: in the place of the tab only
    /// passed over, when there is one, so walking the tree leaves one tab
    /// behind it rather than a tab per file.
    fn keep_tab(&mut self, path: &Path) {
        if self.tabs.iter().any(|tab| tab.path == path) {
            return;
        }
        let tab = OpenTab {
            path: path.to_path_buf(),
            preview: true,
        };
        match self.tabs.iter_mut().find(|tab| tab.preview) {
            Some(passed) => *passed = tab,
            None => self.tabs.push(tab),
        }
    }

    /// Keeps `path`'s tab: a file changed is a file being worked on.
    fn pin_tab(&mut self, path: &Path) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.path == path) {
            tab.preview = false;
        }
    }

    /// The tabs as the host draws them. Only beside a file: a diff and the
    /// map are not a file open.
    pub(super) fn file_tabs(&self) -> Vec<crate::view::FileTab> {
        if !self.has_tabs() {
            return Vec::new();
        }
        let names: Vec<String> = self.tabs.iter().map(|tab| file_name(&tab.path)).collect();
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        for name in &names {
            *seen.entry(name).or_default() += 1;
        }
        self.tabs
            .iter()
            .zip(&names)
            .map(|(tab, name)| {
                let modified = self.is_unsaved(&tab.path);
                crate::view::FileTab {
                    name: name.clone(),
                    // Only where two tabs share a name does the directory
                    // earn its room.
                    detail: match seen[name.as_str()] > 1 {
                        true => relative_dir(&self.root, &tab.path),
                        false => String::new(),
                    },
                    active: self.open.as_ref().is_some_and(|open| open.path == tab.path),
                    unsaved: modified,
                }
            })
            .collect()
    }

    /// Shows the file in tab `index`.
    fn show_tab(&mut self, index: usize) {
        let Some(path) = self.tabs.get(index).map(|tab| tab.path.clone()) else {
            return;
        };
        self.select(path);
        self.load_selection(None);
        self.focus = Focus::Content;
    }

    /// The tab beside the one on show, `forward` or back, round the ends.
    fn step_tab(&mut self, forward: bool) {
        let count = self.tabs.len();
        let Some(at) = self.active_tab() else {
            return;
        };
        let next = match forward {
            true => (at + 1) % count,
            false => (at + count - 1) % count,
        };
        self.show_tab(next);
    }

    fn active_tab(&self) -> Option<usize> {
        let open = self.open.as_ref()?;
        self.tabs.iter().position(|tab| tab.path == open.path)
    }

    /// Puts tab `index` away. Unsaved changes are asked about first: the
    /// first ask says so, and a second, with nothing between, discards
    /// them. The tab beside it comes on show when it was the one there.
    fn close_tab(&mut self, index: usize, asked: Option<PathBuf>) {
        let Some(path) = self.tabs.get(index).map(|tab| tab.path.clone()) else {
            return;
        };
        if self.is_unsaved(&path) && asked.as_ref() != Some(&path) {
            self.closing_tab = Some(path);
            return;
        }
        self.parked.remove(&path);
        self.tabs.remove(index);
        if self.open.as_ref().is_some_and(|open| open.path == path) {
            self.open = None;
            let beside = index.min(self.tabs.len().saturating_sub(1));
            if !self.tabs.is_empty() {
                self.show_tab(beside);
            }
        }
    }

    /// Goes to the search and into its field, from anywhere.
    fn find(&mut self) {
        self.stand_on_search();
        self.search.typing = true;
    }

    /// Puts the search in front with the keyboard on its list, from
    /// anywhere, leaving what it holds as it was.
    fn stand_on_search(&mut self) {
        if let Some(open) = self.open.as_mut() {
            open.editing = false;
        }
        self.menu = None;
        let coming_back = self.navigator() != NavigatorMode::Search;
        self.list = NavigatorMode::Search;
        if coming_back {
            self.ask_search_again();
        }
        if self.content == ContentMode::Map {
            self.show(self.before_map);
        }
        self.focus = Focus::Navigator;
    }

    /// Back to the tree, the search kept for coming back to. The tree opens
    /// down to the selection, which a search may have moved to a file in a
    /// directory the tree never had open.
    fn leave_search(&mut self) {
        self.search.typing = false;
        self.list = NavigatorMode::Files;
        self.reveal_selection();
    }

    /// Shows what a door opens: the tree, in `mode` when leaving the map,
    /// and otherwise with the file beside it as it was being read.
    fn go_through_door(&mut self, mode: ContentMode) {
        if self.content == ContentMode::Map {
            self.show(mode);
        }
        self.leave_search();
    }

    /// Empties the field and stays in it, for the next thing to look for.
    fn clear_search(&mut self) {
        self.stand_on_search();
        self.search.query.clear();
        self.search.typing = true;
        self.ask_search();
    }

    /// Asks about what the files hold now, for a search come back to and on
    /// show: they may have changed under an agent's hands, and an answer on
    /// its way when the surface was put away went with it. One not on show
    /// is asked when it is, rather than holding up the file beside it.
    fn ask_search_again(&mut self) {
        if !self.search.query.is_empty() && self.navigator() == NavigatorMode::Search {
            self.ask_search();
        }
    }

    /// Asks again for what the field holds now, in place of any search
    /// still waiting its turn: only the latest one is worth running.
    fn ask_search(&mut self) {
        self.search.typed();
        self.queue
            .retain(|request| !matches!(request, FileRequest::Search { .. }));
        if !self.search.query.is_empty() {
            self.queue.push_back(FileRequest::Search {
                root: self.root.clone(),
                query: self.search.query.clone(),
            });
        }
    }

    /// Opens the line the search's cursor is on, its first match under
    /// the caret, a few lines down from the top so what is around it reads.
    fn open_hit(&mut self, focus_content: bool) {
        let Some((path, line)) = self
            .search
            .cursor
            .and_then(|cursor| self.search.at(cursor))
            .map(|(path, line)| (path.to_path_buf(), line))
        else {
            return;
        };
        self.select(path);
        self.content = ContentMode::Contents;
        self.load_selection(Some(line));
        let column = self.search.cursor.and_then(|(file, hit)| {
            let text = &self.search.files().get(file)?.hits.get(hit)?.text;
            search::occurrences(text, &self.search.query)
                .first()
                .map(|range| range.start)
        });
        if let Some(open) = self.open.as_mut() {
            open.caret = Caret {
                line: line.saturating_sub(1),
                column: column.unwrap_or(0),
            };
        }
        self.scroll = line.saturating_sub(1 + SEARCH_CONTEXT);
        self.focus = match focus_content {
            true => Focus::Content,
            false => Focus::Navigator,
        };
    }

    /// Shows the selected file at `line`, counted from one, with the caret
    /// on it and a little of what comes before above it: where another
    /// surface sent the viewer, as a search result sends them.
    pub fn go_to_line(&mut self, line: usize) {
        let line = line.max(1);
        // A line is a line of the source: on a preview's rows it may lie past
        // the end of what is drawn.
        if self.content == ContentMode::Preview {
            self.show(ContentMode::Contents);
        }
        self.load_selection(Some(line));
        if let Some(open) = self.open.as_mut() {
            open.caret = Caret {
                line: line - 1,
                column: 0,
            };
        }
        self.scroll = line.saturating_sub(1 + SEARCH_CONTEXT);
    }

    /// Keeps the caret on screen after it moved, given how many lines the
    /// host says fit.
    fn follow_caret(&mut self, visible: u16) {
        let Some(open) = self.open.as_ref().filter(|open| open.editing) else {
            return;
        };
        let line = open.caret.line;
        let visible = usize::from(visible.max(1));
        if line < self.scroll {
            self.scroll = line;
        } else if line >= self.scroll.saturating_add(visible) {
            self.scroll = line.saturating_sub(visible - 1);
        }
    }
}

/// A file open in a tab.
#[derive(Clone, Debug, Eq, PartialEq)]
struct OpenTab {
    path: PathBuf,
    /// Opened by passing over it: the next file passed over replaces it,
    /// as in an editor, until it is changed.
    preview: bool,
}

/// A buffer with unsaved changes kept while another file is shown, and
/// where it was scrolled to.
struct Parked {
    open: OpenFile,
    scroll: usize,
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// The directory `path` sits in, as the checkout at `root` names it —
/// empty at the checkout's top.
fn relative_dir(root: &Path, path: &Path) -> String {
    path.parent()
        .and_then(|parent| parent.strip_prefix(root).ok())
        .map(|parent| parent.display().to_string())
        .unwrap_or_default()
}

/// The map answers the keys the tree answers, about tiles rather than
/// rows: the arrows walk it, activate goes in or opens, and the key that
/// closes leaves the level before it leaves the surface. No new binding —
/// the same gestures, asked of whichever half is on show.
fn map_command(view: &mut CodeView, command: Command, space: Size) -> CodeOutcome {
    let cells = (i32::from(space.width), i32::from(space.height));
    let Some(map) = view.map.as_mut() else {
        return match command {
            Command::Close => CodeOutcome::Close,
            _ => CodeOutcome::Stay,
        };
    };
    let toward = |direction| Some(direction);
    let direction = match command {
        Command::SelectPrevious => toward(ScrollDirection::Up),
        Command::SelectNext => toward(ScrollDirection::Down),
        _ => None,
    };
    if let Some(direction) = direction {
        map.pick_toward(
            match direction {
                ScrollDirection::Up => crate::view::PanDirection::Up,
                ScrollDirection::Down => crate::view::PanDirection::Down,
            },
            cells,
        );
        return CodeOutcome::Stay;
    }
    match command {
        Command::Collapse => map.pick_toward(crate::view::PanDirection::Left, cells),
        Command::Expand => map.pick_toward(crate::view::PanDirection::Right, cells),
        Command::Activate => {
            if let Followed::Open(path) = map.follow(cells) {
                let target = view.root.join(path);
                view.select(target);
                view.show(view.before_map);
            }
        }
        // One step out at a time: the selected tile, then the level that
        // was entered, and only with neither left does the map close.
        Command::Close => {
            if !map.let_go() {
                match map.crumbs().len() {
                    0 => view.show(view.before_map),
                    depth => map.back_to(depth - 1),
                }
            }
        }
        Command::ToggleMap => view.toggle_map(),
        Command::NextMode => {
            view.map_showing = match view.map_showing {
                MapShowing::Unicode => MapShowing::Ascii,
                MapShowing::Ascii => MapShowing::Ranking,
                MapShowing::Ranking => MapShowing::Unicode,
            };
        }
        _ => {}
    }
    CodeOutcome::Stay
}

/// One command reaching an open [`CodeView`].
///
/// A command, never a key: which chord reaches this is the host's, the
/// same way which colour a role becomes is. `space` is how much room the
/// content column has, which the host knows and this does not — used for
/// nothing but keeping the caret and the page keys inside the file.
pub fn handle_command(view: &mut CodeView, command: Command, space: Size) -> CodeOutcome {
    view.notice = None;
    let asked = view.closing_tab.take();
    // An editor's own keys, answered wherever the keys are — typing
    // included, since none of them is a letter.
    match command {
        Command::Find => {
            view.find();
            return CodeOutcome::Stay;
        }
        Command::CloseTab => {
            if let Some(index) = view.active_tab() {
                view.close_tab(index, asked);
            }
            return CodeOutcome::Stay;
        }
        Command::NextTab | Command::PreviousTab => {
            view.step_tab(command == Command::NextTab);
            return CodeOutcome::Stay;
        }
        _ => {}
    }
    // Typing is modal, and the host says so by asking in the editing
    // scope. What is left here is the same command set the reading modes
    // answer, plus the two that leave typing.
    if view.editing() {
        let outcome = edit_command(view, command, space);
        view.follow_caret(crate::view::text_height(space));
        return outcome;
    }

    // The map answers before the question about unsaved work below: it
    // has no buffer, and its own `close` is a level rather than the
    // surface.
    if view.content == ContentMode::Map {
        return map_command(view, command, space);
    }
    if view.typing_a_search() {
        search_field_command(view, command);
        return CodeOutcome::Stay;
    }

    if view.renaming.is_some() {
        row_menu::rename_command(view, command);
        return CodeOutcome::Stay;
    }
    if view.menu.is_some() {
        return row_menu::command(view, command);
    }

    // Answered the way the discard question is: the keyboard moves
    // between the two answers, and only an answer closes it.
    if let Some(deleting) = view.confirming_delete.as_mut() {
        match command {
            Command::Activate => {
                let yes = deleting.on_confirm;
                answer_delete(view, yes);
            }
            Command::Close => answer_delete(view, false),
            Command::FocusNext | Command::FocusPrevious | Command::Collapse | Command::Expand => {
                deleting.on_confirm = !deleting.on_confirm;
            }
            _ => {}
        }
        return CodeOutcome::Stay;
    }

    // The search is a level over the tree: the way out of it comes before
    // the way out of the surface, as the map's levels do.
    if command == Command::Close && view.navigator() == NavigatorMode::Search {
        view.leave_search();
        return CodeOutcome::Stay;
    }

    match command {
        Command::Close => {
            // Unsaved work is never closed away on one keystroke. The
            // second press is the answer to a question the footer is now
            // asking — so the flag is read here, before anything clears
            // it, or the question is asked forever and never answered.
            if view.has_unsaved() && !view.confirming_discard {
                view.confirming_discard = true;
                return CodeOutcome::Stay;
            }
            // Answered yes: what was unsaved goes, rather than be kept for
            // the next opening as a surface put away unasked keeps it.
            view.discard_unsaved();
            return CodeOutcome::Close;
        }
        // Anything that is not an answer to the question withdraws it.
        _ => view.confirming_discard = false,
    }

    match command {
        // Its two parts are each other's next and previous.
        Command::FocusNext | Command::FocusPrevious => {
            view.focus = match view.focus {
                Focus::Navigator => Focus::Content,
                Focus::Content => Focus::Navigator,
            };
        }
        Command::SelectPrevious => match view.focus {
            Focus::Navigator => view.step(ScrollDirection::Up),
            Focus::Content => view.scroll = view.scroll.saturating_sub(1),
        },
        Command::SelectNext => match view.focus {
            Focus::Navigator => view.step(ScrollDirection::Down),
            Focus::Content => view.scroll = view.scroll.saturating_add(1),
        },
        Command::Collapse
            if view.focus == Focus::Navigator && view.navigator() == NavigatorMode::Files =>
        {
            fold_tree_row(view)
        }
        Command::Collapse | Command::Expand
            if view.focus == Focus::Navigator && view.navigator() == NavigatorMode::Search =>
        {
            view.search.fold_cursor(command == Command::Expand)
        }
        Command::Expand
            if view.focus == Focus::Navigator && view.navigator() == NavigatorMode::Files =>
        {
            if let Some(row) = view
                .selected
                .clone()
                .and_then(|path| view.files.row_at(&view.root, &path))
                .filter(|row| row.directory)
            {
                view.unfold(row.path);
            }
        }
        Command::Activate if view.focus == Focus::Navigator => activate_selection(view),
        Command::ScrollPageUp => {
            view.scroll = view.scroll.saturating_sub(usize::from(space.height.max(1)))
        }
        Command::ScrollPageDown => {
            view.scroll = view.scroll.saturating_add(usize::from(space.height.max(1)))
        }
        Command::OpenMenu => match view.navigator() {
            NavigatorMode::Search => {}
            NavigatorMode::Files => {
                if let Some(row) = view
                    .selected
                    .clone()
                    .and_then(|path| view.files.row_at(&view.root, &path))
                {
                    row_menu::open_in_tree(view, row.path, row.directory);
                }
            }
        },
        // A search's list is lines of files, not files: nothing to delete.
        Command::Delete if view.navigator() == NavigatorMode::Search => {}
        Command::Edit => {
            view.show(ContentMode::Contents);
            if let Some(open) = view
                .open
                .as_mut()
                .filter(|open| open.error.is_none() && !open.loading)
            {
                open.editing = true;
                view.focus = Focus::Content;
            }
        }
        // Reading a document and editing it are two modes of the same
        // file, so this toggles rather than opening anything.
        Command::TogglePreview if view.selected_is_markdown() => {
            view.show(match view.content {
                ContentMode::Preview => ContentMode::Contents,
                _ => ContentMode::Preview,
            });
        }
        Command::ToggleMap => view.toggle_map(),
        Command::Delete => {
            if let Some(path) = view.selected.clone() {
                let directory = view
                    .files
                    .row_at(&view.root, &path)
                    .is_some_and(|row| row.directory);
                view.confirming_delete = Some(Deleting {
                    path,
                    directory,
                    on_confirm: false,
                });
            }
        }
        _ => {}
    }
    CodeOutcome::Stay
}

/// A command while the search's field has the keys: text edits the query
/// and asks again; the way down, or Enter, goes to what it found.
fn search_field_command(view: &mut CodeView, command: Command) {
    match command {
        Command::Type(character) => {
            view.search.query.push(character);
            view.ask_search();
        }
        Command::EraseBack => {
            view.search.query.pop();
            view.ask_search();
        }
        // Out of the field to what it found, or, with nothing found to go
        // to, out of the search.
        Command::Close if view.search.query.is_empty() => view.leave_search(),
        Command::Close => {
            view.search.typing = false;
            if view.search.cursor.is_none() {
                view.search.step(true);
            }
        }
        Command::SelectNext if view.search.has_lines() => {
            view.search.typing = false;
            view.search.step(true);
        }
        Command::Newline | Command::Activate if view.search.has_lines() => {
            view.search.typing = false;
            view.search.step(true);
            view.open_hit(true);
        }
        Command::FocusNext => {
            view.search.typing = false;
            view.focus = Focus::Content;
        }
        _ => {}
    }
}

/// A file or a directory asked about before it is deleted, and which
/// answer the keyboard is on — the way out until it is moved.
struct Deleting {
    path: PathBuf,
    directory: bool,
    on_confirm: bool,
}

fn answer_delete(view: &mut CodeView, yes: bool) {
    let Some(deleting) = view.confirming_delete.take() else {
        return;
    };
    match yes {
        true => view.queue.push_back(match deleting.directory {
            true => FileRequest::DeleteDirectory {
                root: view.root.clone(),
                path: deleting.path,
            },
            false => FileRequest::Delete {
                root: view.root.clone(),
                path: deleting.path,
            },
        }),
        false => view.notice = Some(Span::new("delete cancelled", Role::Muted)),
    }
}

/// A command while the buffer is being typed into.
fn edit_command(view: &mut CodeView, command: Command, space: Size) -> CodeOutcome {
    if command == Command::Save {
        view.save();
        return CodeOutcome::Stay;
    }
    let Some(open) = view.open.as_mut() else {
        return CodeOutcome::Stay;
    };
    match command {
        // Leaves typing, not the file: the buffer and everything unsaved
        // in it stay exactly as they are, and the next Close is the one
        // that asks about leaving.
        Command::Close => open.editing = false,
        Command::Newline => open.split_line(),
        Command::Indent => open.indent(),
        Command::ScrollPageUp => open.page(usize::from(crate::view::text_height(space)), false),
        Command::ScrollPageDown => open.page(usize::from(crate::view::text_height(space)), true),
        Command::EraseBack => open.backspace(),
        Command::EraseForward => open.delete_forward(),
        Command::Type(character) => open.insert(character),
        Command::CaretLeft
        | Command::CaretRight
        | Command::SelectPrevious
        | Command::SelectNext
        | Command::CaretLineStart
        | Command::CaretLineEnd => open.move_caret(command),
        _ => {}
    }
    CodeOutcome::Stay
}

/// Left in the tree: fold the selected directory, or step out to the one
/// holding the selected file — what Left means in every tree a person has
/// used before this one.
fn fold_tree_row(view: &mut CodeView) {
    let Some(row) = view
        .selected
        .clone()
        .and_then(|path| view.files.row_at(&view.root, &path))
    else {
        return;
    };
    if row.directory && row.expanded {
        view.files.fold(&view.root, &row.path);
    } else if let Some(parent) = view.files.enclosing_row(&view.root, &row.path) {
        view.selected = Some(parent);
    }
}

/// Activate on a navigator row: a directory folds or unfolds, a file
/// becomes the selection and the content follows.
fn activate_selection(view: &mut CodeView) {
    match view.navigator() {
        NavigatorMode::Search => view.open_hit(true),
        NavigatorMode::Files => {
            let Some(row) = view
                .selected
                .clone()
                .and_then(|path| view.files.row_at(&view.root, &path))
            else {
                return;
            };
            if row.directory {
                if row.expanded {
                    view.files.fold(&view.root, &row.path);
                } else {
                    view.unfold(row.path);
                }
                return;
            }
            view.select(row.path);
            view.load_selection(None);
            view.focus = Focus::Content;
        }
    }
}

/// The pointer moved over the surface, without pressing anything.
/// Answers whether the frame has to be drawn again.
pub fn handle_hover(view: &mut CodeView, hit: Option<ViewHit>) -> bool {
    row_menu::hover(view, hit)
}

pub fn handle_mouse(view: &mut CodeView, hit: Option<ViewHit>, space: Size) -> CodeOutcome {
    // A file's line number is the start of its line here: nothing on this
    // surface marks whole lines.
    let hit = hit.map(|hit| match hit {
        ViewHit::LineNumber { line, .. } => ViewHit::PlaceCaret { line, cell: 0 },
        other => other,
    });
    // Only its answers mean anything while the question is open.
    if view.confirming_delete.is_some() {
        if let Some(ViewHit::Answer(yes)) = hit {
            answer_delete(view, yes);
        }
        return CodeOutcome::Stay;
    }
    view.notice = None;
    // Anything but a second close of the same tab withdraws the question.
    let asked = view.closing_tab.take();
    if view.content == ContentMode::Map {
        return map_mouse(view, hit, space);
    }
    if view.renaming.is_some() {
        row_menu::rename_mouse(view, hit);
        return CodeOutcome::Stay;
    }
    if view.menu.is_some() {
        return row_menu::mouse(view, hit);
    }
    // A click anywhere but the field takes the keys out of it.
    if !matches!(hit, Some(ViewHit::FocusField | ViewHit::ClearField)) {
        view.search.typing = false;
    }
    match hit {
        Some(ViewHit::SelectTab(index)) => view.show_tab(index),
        Some(ViewHit::CloseTab(index)) => view.close_tab(index, asked),
        Some(ViewHit::FocusField) => view.find(),
        Some(ViewHit::ClearField) => view.clear_search(),
        Some(ViewHit::OpenMenu(index)) => match view.navigator() {
            NavigatorMode::Search => {}
            NavigatorMode::Files => {
                if let Some(row) = view.files.rows(&view.root).into_iter().nth(index) {
                    row_menu::open_in_tree(view, row.path, row.directory);
                }
            }
        },
        Some(ViewHit::SelectItem(index)) => match view.navigator() {
            // A click shows the line and leaves the keys on the list, so
            // the next line is one arrow away.
            NavigatorMode::Search => {
                view.search.typing = false;
                view.search.cursor = view.search.hit_of(index);
                view.open_hit(false);
            }
            NavigatorMode::Files => {
                if let Some(row) = view.files.rows(&view.root).into_iter().nth(index) {
                    view.select(row.path);
                    view.load_selection(None);
                    view.focus = Focus::Content;
                }
            }
        },
        Some(ViewHit::ToggleGroup(row)) => match view.navigator() {
            NavigatorMode::Search => view.search.toggle(row),
            NavigatorMode::Files => {
                if let Some(row) = view.files.rows(&view.root).into_iter().nth(row) {
                    view.selected = Some(row.path.clone());
                    if row.expanded {
                        view.files.fold(&view.root, &row.path);
                    } else {
                        view.unfold(row.path);
                    }
                }
            }
        },
        // A click in the text is where typing starts: no key first, as in
        // every editor. Esc still leaves typing, and the buffer with it
        // only once asked.
        Some(ViewHit::PlaceCaret { line, cell }) => {
            view.focus = Focus::Content;
            view.search.typing = false;
            let editable = view.editable();
            if let Some(open) = view.open.as_mut().filter(|_| editable) {
                let line = line.min(open.lines.len().saturating_sub(1));
                open.caret = Caret {
                    line,
                    column: open.column_at_cell(line, cell),
                };
                open.editing = true;
                view.confirming_discard = false;
            }
        }
        // The order is `render::modes`' own, and it is the only side
        // that knows it — which is why the hit carries an index rather
        // than a mode the host would have to name.
        Some(ViewHit::SelectMode(index)) => {
            if let Some(showing) = view.showings().get(index).copied() {
                view.show_this_way(showing);
            }
        }
        Some(ViewHit::SelectSubject(index)) => {
            if let Some(half) = view.halves().get(index).copied() {
                view.show_half(half);
            }
        }
        Some(ViewHit::Close) => return CodeOutcome::Close,
        _ => {}
    }
    CodeOutcome::Stay
}

/// A click on the map: a tile is selected, the one already selected is
/// followed, and a step of the breadcrumb goes back to that level.
fn map_mouse(view: &mut CodeView, hit: Option<ViewHit>, space: Size) -> CodeOutcome {
    let cells = (i32::from(space.width), i32::from(space.height));
    match hit {
        Some(ViewHit::Close) => return CodeOutcome::Close,
        Some(ViewHit::SelectMode(index)) => {
            if let Some(showing) = view.showings().get(index).copied() {
                view.show_this_way(showing);
            }
        }
        Some(ViewHit::SelectSubject(index)) => {
            if let Some(half) = view.halves().get(index).copied() {
                view.show_half(half);
            }
        }
        // The first step of the trail is the checkout itself, which the
        // map is already at the top of; the rest are its own levels.
        Some(ViewHit::SelectTrail(step)) => {
            if let Some(map) = view.map.as_mut() {
                map.back_to(step);
            }
        }
        Some(ViewHit::PlaceCaret { line, cell }) => {
            let followed = view
                .map
                .as_mut()
                .map(|map| map.click(cell as i32, line as i32, cells));
            if let Some(Followed::Open(path)) = followed {
                let target = view.root.join(path);
                view.select(target);
                view.show(view.before_map);
            }
        }
        _ => {}
    }
    CodeOutcome::Stay
}

/// Puts the content at `first`, which is what a scrollbar dragged to a
/// position means. Absolute, unlike the wheel: a handle taken hold of
/// says *where*, not *how far*.
pub fn scroll_to(view: &mut CodeView, first: usize) {
    view.scroll = first;
}

/// Mouse-wheel over the content of an open [`CodeView`].
///
/// Only the content: the wheel over a list scrolls that list, and how far
/// a list of rows can scroll is a question about how many fit, which the
/// host answers because the host laid them out.
///
/// `at_end` is whether the host's last frame already drew the content's
/// last line: past it the content scrolls off into blank rows, and every
/// notch taken there is one more to take back. The host says so rather
/// than a line count because it wraps, and only it knows how many rows
/// the last lines took.
pub fn handle_scroll(view: &mut CodeView, direction: ScrollDirection, at_end: bool) {
    view.scroll = match direction {
        ScrollDirection::Up => view.scroll.saturating_sub(3),
        ScrollDirection::Down if at_end => view.scroll,
        ScrollDirection::Down => view.scroll.saturating_add(3),
    };
}

/// The text of `lines` of the content on show, as it reads: a file's as
/// they are in it. What the host copies when a reader marked them; a range
/// past the end gives back only the lines there are, and the map, being
/// a drawing, has none.
pub fn text(view: &CodeView, lines: std::ops::Range<usize>) -> Vec<String> {
    let count = lines.len();
    match view.content {
        ContentMode::Contents => view.open.as_ref().map_or_else(Vec::new, |open| {
            open.lines
                .iter()
                .skip(lines.start)
                .take(count)
                .cloned()
                .collect()
        }),
        ContentMode::Preview => view.open.as_ref().map_or_else(Vec::new, |open| {
            let (_, preview) = open.preview(lines.start, count, None);
            preview.iter().map(ContentLine::text).collect()
        }),
        ContentMode::Map => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
