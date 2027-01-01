//! The glyph vocabulary — an icon set, referenced by name.
//!
//! Every mark UZE draws as chrome is named here and resolved from the active
//! theme, for the same reason colours are: a glyph written inline is a glyph
//! nobody can change. A theme replaces any of them, which is what makes a
//! pure-ASCII UZE possible on a terminal with no Unicode font.
//!
//! A symbol carries its display width alongside its glyph. Today the widths
//! are implicit in the literals — several call sites lay a column out from
//! the length of the string they typed — so swapping a glyph for a wider one
//! would quietly shear every row that contains it. Resolving the width with
//! the glyph is what makes a replacement safe, and letting a theme override
//! it is the only thing that can be right for a font whose private-use
//! glyphs lie about their own width.

use unicode_width::UnicodeWidthStr;

use crate::vocab::vocabulary;

/// A resolved symbol: what to draw, and how many cells it occupies.
///
/// The frames are the animation. Most symbols have exactly one; a spinner
/// has as many as the theme gave it, so replacing an animation replaces it
/// coherently rather than as ten unrelated entries.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SymbolDef {
    frames: Vec<String>,
    width: u16,
}

impl SymbolDef {
    /// A still symbol, its width measured from the glyph.
    pub fn new(glyph: impl Into<String>) -> Self {
        let glyph = glyph.into();
        let width = glyph.width() as u16;
        Self {
            frames: vec![glyph],
            width,
        }
    }

    /// An animated symbol. Its width is the widest frame, so a row laid out
    /// from it does not change size as the animation runs.
    pub fn animated(frames: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let frames: Vec<String> = frames.into_iter().map(Into::into).collect();
        let width = frames
            .iter()
            .map(|frame| frame.width() as u16)
            .max()
            .unwrap_or(0);
        Self { frames, width }
    }

    /// Overrides the measured width. For a font whose glyph occupies a
    /// different number of cells than Unicode says it should.
    pub fn with_width(mut self, width: u16) -> Self {
        self.width = width;
        self
    }

    /// What to draw when the symbol does not animate, or the animation's
    /// first frame.
    pub fn glyph(&self) -> &str {
        &self.frames[0]
    }

    /// The frame for `tick`, wrapping. A still symbol answers with its one
    /// glyph for every tick.
    pub fn frame(&self, tick: usize) -> &str {
        &self.frames[tick % self.frames.len()]
    }

    /// Cells this symbol occupies. Lay columns out from this, never from
    /// the length of the glyph at the call site.
    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn frames(&self) -> &[String] {
        &self.frames
    }
}

vocabulary! {
    /// A named glyph. Resolved against the active [`Theme`](crate::Theme).
    pub enum Symbol {
        // ── marks: what a thing's standing is ──────────────────────────
        /// A capability delivered through the harness's own mechanism.
        MarkNative = "mark.native",
        /// A package or marketplace UZE vouches for. A *badge*, and only
        /// that: the standing of the thing beside it, awarded by UZE.
        ///
        /// Not the generic affirmative — that is [`Symbol::MarkOk`], and
        /// keeping them apart matters because a set may well draw this one
        /// as a seal. Every place that meant "yes, this is so" used to
        /// draw this one, which was invisible while the default happened
        /// to give both the same check, and became a screen full of seals
        /// the moment a set gave them different glyphs.
        MarkOfficial = "mark.official",
        /// Yes, this is so: ready, configured, present, succeeded.
        ///
        /// A *state* rather than a badge or a step — what it marks is how
        /// the thing beside it currently stands, not something anyone did
        /// to it and not anything UZE vouches for.
        MarkOk = "mark.ok",
        /// Delivered, but not through the harness's own mechanism.
        MarkAdapted = "mark.adapted",
        /// No route exists at all.
        MarkUnsupported = "mark.unsupported",
        /// This needs you: a paused rebase, a capability the environment is
        /// shadowing, an alert worth reading.
        ///
        /// There was a second, pictographic form of this once — `⚠` — and
        /// it was the one glyph in the whole set a terminal drew from its
        /// emoji font, at a width that varied and in a colour that ignored
        /// the hue carrying the meaning. Losing it lost nothing: "needs
        /// attention" is one meaning, so it is one symbol.
        MarkAttention = "mark.attention",
        /// Dismisses what it sits on.
        MarkClose = "mark.close",
        /// Something did not succeed.
        ///
        /// Its own meaning rather than [`MarkClose`](Self::MarkClose),
        /// which those two are drawn alike in the built-in set and are not
        /// the same thing at all: close is a control the reader presses,
        /// and this is an outcome they are being told. A glyph set free to
        /// spell a button differently from a verdict can only do so if the
        /// two are named apart.
        MarkFailed = "mark.failed",
        /// A list bullet in running text.
        MarkDot = "mark.dot",
        /// A file holding changes not yet written, where its close mark
        /// would stand — the editor's own sign for it.
        MarkUnsaved = "mark.unsaved",
        /// More to do with the thing it sits on than the strip has room
        /// to name — the space's own door.
        MarkMore = "mark.more",
        /// Multiplication/removal in a count or a label, not a button.
        MarkCross = "mark.cross",
        /// Something the reader has already done once. Its own meaning
        /// rather than a status or a badge: what it marks is a step in a
        /// list of steps, not the standing of the thing beside it.
        MarkDone = "mark.done",
        /// Something new is created here.
        MarkSparkle = "mark.sparkle",
        /// A file read in a review: a checklist's ticked box, apart from
        /// [`MarkDone`](Self::MarkDone)'s step so a theme can draw a box.
        MarkViewed = "mark.viewed",
        /// A file not yet read in a review: the checklist's empty box.
        MarkUnviewed = "mark.unviewed",
        /// Selectable, currently off.
        MarkToggleOff = "mark.toggle-off",
        /// Selectable, currently on.
        MarkToggleOn = "mark.toggle-on",
        /// Where a thing stands, said by its hue alone. One glyph for every
        /// standing, so a list of them reads as one column of colour
        /// rather than a row of shapes of different weights.
        MarkStanding = "mark.standing",

        // ── what a row of a file tree is ───────────────────────────────
        //
        // A *kind*, never a language: "source code" is a meaning a theme
        // can be asked to draw, and "a Rust file" is not — an icon set
        // per language is an icon theme, a different artifact from this
        // vocabulary, which every set including the ASCII one has to be
        // able to answer completely.
        //
        // The built-in sets leave these blank, and that is the honest
        // answer rather than a gap: plain Unicode has no folder or
        // document mark that a terminal does not draw from its emoji
        // font, and this vocabulary carries no emoji. A set drawn from a
        // patched font has them, which is one of the things installing
        // one buys.
        /// A directory, closed.
        FileDirectory = "file.directory",
        /// A directory whose contents are showing.
        FileDirectoryOpen = "file.directory-open",
        /// A file with nothing more specific to say about it.
        FileDefault = "file.default",
        /// Source in a programming language.
        FileCode = "file.code",
        /// Prose and markup — what a person reads rather than runs.
        FileMarkup = "file.markup",
        /// Configuration: what a tool reads to decide how to behave.
        FileConfig = "file.config",
        /// A resolved lockfile — derived, and not edited by hand.
        FileLock = "file.lock",
        /// Data: a table, a query, a store.
        FileData = "file.data",
        FileImage = "file.image",
        FileArchive = "file.archive",
        /// Git's own files, which are about the repository rather than in
        /// it.
        FileGit = "file.git",
        /// A licence, a notice — the legal half of a repository.
        FileLegal = "file.legal",

        /// Work that is finished and waiting to become a request.
        ///
        /// Its own symbol rather than a borrowed arrow: a task's standing
        /// is not a direction, and a theme repainting the arrows must not
        /// silently repaint it too.
        TaskReady = "task.ready",
        /// Work on the remote with a request open for it: in somebody
        /// else's hands now. Its own symbol for the same reason
        /// `TaskReady` is.
        TaskInReview = "task.review",
        /// Work on the remote with no request yet. Its own symbol rather
        /// than [`ArrowExternal`](Self::ArrowExternal), a link's mark.
        TaskPublished = "task.published",
        /// Work being rebased, checked and merged or pushed. Its own symbol
        /// rather than the text ellipsis, which sits on the baseline.
        TaskDelivering = "task.delivering",
        /// Work that reached its target. Its own symbol rather than
        /// [`ArrowUp`](Self::ArrowUp), which a push waiting also wears.
        TaskDelivered = "task.delivered",
        /// Work an agent left unfinished, set aside. Its own symbol rather
        /// than [`Menu`](Self::Menu), which is a button.
        TaskShelved = "task.shelved",

        // ── an agent's standing in the sidebar ─────────────────────────
        /// Producing output right now. An agent's own animation, which
        /// nothing else wears.
        StatusWorking = "status.working",
        /// Finished while the user was looking elsewhere.
        StatusCompleted = "status.completed",
        /// The tab the user is on, with nothing in flight.
        StatusSelected = "status.selected",
        /// A quiet tab the user is not on.
        StatusIdle = "status.idle",
        /// A shell with a program in its foreground rather than at its
        /// prompt. Still, unlike [`StatusWorking`](Self::StatusWorking):
        /// all a shell can be known to do is run something, not produce
        /// output, and an editor left open runs for hours.
        StatusRunning = "status.running",

        // ── what a declared extension's view is made of ────────────────
        /// The filled part of a progress bar. Its frames are not an
        /// animation but the steps of one cell filling, from the least a
        /// cell can show to a whole one: a set with eight draws a bar to
        /// the eighth of a cell, a set with one draws it to the cell.
        ProgressFill = "progress.fill",
        /// The part of a progress bar not yet filled.
        ProgressTrack = "progress.track",
        /// A progress bar drawn as a thin line (`style="line"`): its filled
        /// part in the bar's role and its track in a quiet one, so a full
        /// bar still reads as a measure.
        ProgressLine = "progress.line",
        // ── icons a plugin names with `Icon` (`extension-icons`): one idea
        // each, drawn in the glyph set the operator chose ─────────────────
        /// Time of day, a duration, a schedule.
        IconClock = "icon.clock",
        /// Time running out: a countdown, an hourglass.
        IconTimer = "icon.timer",
        /// A day, a date, a sprint.
        IconCalendar = "icon.calendar",
        /// Done, passing, accepted.
        IconCheck = "icon.check",
        /// Failed, refused, closed.
        IconCross = "icon.cross",
        /// Needs attention.
        IconWarning = "icon.warning",
        /// A note, more to read.
        IconInfo = "icon.info",
        /// An error, something blocked.
        IconError = "icon.error",
        /// A notification, an alert.
        IconBell = "icon.bell",
        /// A branch.
        IconGitBranch = "icon.git-branch",
        /// A commit.
        IconCommit = "icon.commit",
        /// A merge.
        IconMerge = "icon.merge",
        /// A pull or merge request.
        IconPullRequest = "icon.pull-request",
        /// An issue, a ticket.
        IconIssue = "icon.issue",
        /// A tag, a label, a release.
        IconTag = "icon.tag",
        /// A favourite, a rating.
        IconStar = "icon.star",
        /// Liked, healthy.
        IconHeart = "icon.heart",
        /// A person.
        IconUser = "icon.user",
        /// A directory.
        IconFolder = "icon.folder",
        /// A file.
        IconFile = "icon.file",
        /// Locked, private, secret.
        IconLock = "icon.lock",
        /// A link, a reference.
        IconLink = "icon.link",
        /// Pulled in, received.
        IconDownload = "icon.download",
        /// Pushed out, sent.
        IconUpload = "icon.upload",
        /// Run, start.
        IconPlay = "icon.play",
        /// Paused, held.
        IconPause = "icon.pause",
        /// Stopped.
        IconStop = "icon.stop",
        /// Ask again, sync.
        IconRefresh = "icon.refresh",
        /// Find.
        IconSearch = "icon.search",
        /// Settings, configuration.
        IconSettings = "icon.settings",
        /// Home, the start.
        IconHome = "icon.home",
        /// A shell, a command.
        IconTerminal = "icon.terminal",
        /// Source code.
        IconCode = "icon.code",
        /// A database.
        IconDatabase = "icon.database",
        /// A server, a host.
        IconServer = "icon.server",
        /// A remote, a service.
        IconCloud = "icon.cloud",
        /// A bug.
        IconBug = "icon.bug",
        /// A deploy, a launch.
        IconRocket = "icon.rocket",
        /// Fast, power, an event.
        IconBolt = "icon.bolt",
        /// A chart, a metric.
        IconChart = "icon.chart",
        /// A list.
        IconList = "icon.list",
        /// A message, an inbox.
        IconMail = "icon.mail",
        /// A comment, a reply.
        IconComment = "icon.comment",
        /// Watched, visible.
        IconEye = "icon.eye",
        /// A package, a build.
        IconPackage = "icon.package",
        /// Protected, security.
        IconShield = "icon.shield",
        /// A key, a credential.
        IconKey = "icon.key",
        /// A processor, load.
        IconCpu = "icon.cpu",
        /// A meter, usage.
        IconGauge = "icon.gauge",
        /// What leads UZE's own count of review comments. Its own rather
        /// than [`IconComment`](Self::IconComment): the count names what it
        /// counts, so only a set with a real icon leads it with one.
        ReviewComments = "review.comments",
        /// One of a count's done marks: three of five drawn as five pips.
        PipFilled = "pip.filled",
        /// One of a count's marks still to do.
        PipEmpty = "pip.empty",
        /// One standing among several on the same row, said by its hue: a
        /// phase's discussion, plan and execution side by side. Apart from
        /// [`MarkStanding`](Self::MarkStanding), which is a row's one
        /// standing: a run of these is read as one strip.
        MarkFacet = "mark.facet",
        /// Something an extension says is under way. Animated, and not
        /// [`StatusWorking`](Self::StatusWorking): the pulsing star is an
        /// agent's alone.
        ActivityBusy = "activity.busy",
        /// The same place, with nothing under way.
        ActivityIdle = "activity.idle",
        /// A chart's height, a frame per level from the least a cell can
        /// show to a whole one: a sparkline draws one cell per value at its
        /// level, a bar stacks whole cells and tops them with a level.
        ChartLevel = "chart.level",

        // ── a checkout's history ───────────────────────────────────────
        /// The commit `HEAD` is on.
        CommitHead = "commit.head",
        /// A commit in a checkout's history other than `HEAD`.
        Commit = "commit",

        // ── structure ──────────────────────────────────────────────────
        /// The first tree row in its group, opening the line the rest
        /// hang from. Distinct from [`Symbol::TreeBranch`], whose stem
        /// runs *up* as well: at the top of a group that stem points at
        /// nothing, which reads as a broken line rather than the start of
        /// one.
        TreeFirst = "tree.first",
        /// A tree row with siblings above and below it.
        TreeBranch = "tree.branch",
        /// The last tree row in its group.
        TreeLast = "tree.last",
        /// The line a tree's children hang from.
        TreeVertical = "tree.vertical",
        /// A horizontal rule.
        TreeDivider = "tree.divider",
        /// The vertical rule between two columns.
        TreeColumnDivider = "tree.column-divider",

        // ── bars: a filled edge marking where you are ──────────────────
        //
        // Left-aligned in their cell on purpose: these mark the *edge* of
        // a row, so they sit against it.
        BarThick = "bar.thick",
        BarMedium = "bar.medium",
        BarThin = "bar.thin",
        /// The caret in a text input.
        CursorText = "cursor.text",
        /// One character typed into a field that never shows what was
        /// typed: a secret.
        CursorMasked = "cursor.masked",
        /// A scrollbar's handle: where you are in a list, and how much of
        /// it you can see.
        ///
        /// Not one of the bars above, and the difference is where the
        /// glyph sits in its cell rather than what it means. A handle
        /// drawn on a panel divider has to line up with it, and a bar is
        /// flush left where a divider is centred — so the line jogged
        /// sideways for exactly the rows the handle covered.
        ScrollThumb = "scroll.thumb",

        // ── direction and affordance ───────────────────────────────────
        ArrowUp = "arrow.up",
        ArrowDown = "arrow.down",
        ArrowLeft = "arrow.left",
        ArrowRight = "arrow.right",
        /// Leads somewhere outside UZE.
        ArrowExternal = "arrow.external",
        /// Points from a thing to where it is going — a delivery's target,
        /// a mapping's right-hand side.
        ArrowTo = "arrow.to",
        /// Commits upstream has that the checkout does not — a pull.
        SyncBehind = "sync.behind",
        /// Commits the checkout has that upstream does not — a push.
        SyncAhead = "sync.ahead",
        /// Points at the item under discussion.
        ChevronRight = "chevron.right",
        /// Steps a value back to the previous of its options.
        StepPrevious = "step.previous",
        /// Steps a value on to the next of its options.
        StepNext = "step.next",
        /// Takes one off a number.
        StepDecrease = "step.decrease",
        /// Adds one to a number.
        StepIncrease = "step.increase",
        /// A table ordered by this column, least first.
        SortAscending = "sort.ascending",
        /// A table ordered by this column, most first.
        SortDescending = "sort.descending",
        /// Nothing is wrong with it, and nobody used it in the period
        /// shown.
        MarkUnused = "mark.unused",
        /// Nothing is wrong with it, and it was used: the filled pair of
        /// [`MarkUnused`](Self::MarkUnused).
        MarkInUse = "mark.in-use",
        /// A section that is folded shut.
        ChevronCollapsed = "chevron.collapsed",
        /// A section that is open.
        ChevronExpanded = "chevron.expanded",
        /// Opens a field's list of choices.
        Dropdown = "dropdown",
        /// A menu entry that opens a further menu beside it, rather than
        /// acting. Not `chevron.right`, which points at the item under
        /// discussion.
        Submenu = "submenu",
        /// The prompt caret before an input.
        Prompt = "prompt",
        /// Opens a menu.
        Menu = "menu",
        /// Opens the management modal — the control at the right end of the
        /// bar under the agent area.
        Manage = "manage",
        /// Puts the workspace sidebar away for the focused layout — the
        /// control its header ends in.
        FocusEnter = "focus.enter",
        /// Brings the sidebar back from the focused layout — the control
        /// the top strip begins with there.
        FocusLeave = "focus.leave",
        /// The code of a checkout — what the code surface opens onto.
        Code = "code",
        /// The shape of a project — what the architect surface opens onto.
        Architect = "architect",
        /// What a project intends — the changes, designs and tasks the
        /// spec surface opens onto.
        Spec = "spec",
        /// A space as a whole — its context, plugins, workspace and memory
        /// — which the overview opens onto.
        Overview = "overview",
        /// A checkout drawn as where its lines are — one of the code
        /// surface's halves, beside its files and its changes.
        Map = "map",
        /// What a checkout differs from the branch it started from —
        /// the half the review is read in.
        ///
        /// Its own mark rather than [`Symbol::FileGit`], which says "Git
        /// keeps this file" beside a `.gitignore` in a tree. The two are
        /// near enough to be confused and far enough apart to matter:
        /// one classifies a file, the other names a half of a surface.
        Changes = "changes",
        /// Work still being done — the spec surface's changes in flight.
        InFlight = "in-flight",
        /// What outlives the work that wrote it — the spec surface's
        /// living specs, read as reference.
        Contract = "contract",
        /// Work that was finished and put away — the spec surface's
        /// archive.
        Finished = "finished",
        /// A decision the project keeps — the spec surface's decisions.
        Decision = "decision",

        // ── typography ─────────────────────────────────────────────────
        /// Elided text.
        Ellipsis = "text.ellipsis",
        /// The dash that introduces an aside.
        EmDash = "text.em-dash",
        /// What separates the clauses of a hint line.
        HintSeparator = "text.separator",
        /// A value that is present but not a number, or a range.
        PlusMinus = "text.plus-minus",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_still_symbol_answers_the_same_glyph_for_every_tick() {
        let symbol = SymbolDef::new("●");
        assert_eq!(symbol.glyph(), "●");
        assert_eq!(symbol.frame(0), "●");
        assert_eq!(symbol.frame(97), "●");
        assert_eq!(symbol.width(), 1);
    }

    #[test]
    fn an_animation_wraps_and_keeps_one_width() {
        let symbol = SymbolDef::animated(["⠋", "⠙", "⠹"]);
        assert_eq!(symbol.frame(0), "⠋");
        assert_eq!(symbol.frame(2), "⠹");
        assert_eq!(symbol.frame(3), "⠋");
        assert_eq!(symbol.width(), 1);
    }

    #[test]
    fn width_comes_from_the_glyph_and_can_be_overridden() {
        assert_eq!(SymbolDef::new("├─").width(), 2);
        // A private-use glyph Unicode reports as narrow but a Nerd Font
        // draws double-wide: the only thing that can be right here is what
        // the theme's author says.
        assert_eq!(SymbolDef::new("\u{e0a0}").with_width(2).width(), 2);
    }
}
