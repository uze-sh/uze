//! Where an action is live.
//!
//! A scope is one surface of the product — a screen, an overlay, a picker,
//! the pane itself. Callers describe what is currently open as a stack,
//! outermost first, and [`crate::Keymap::resolve`] walks it inward-out.
//!
//! This is the part that used to be an ordering of `match` arms in two
//! dispatchers, with a comment admitting it was easy to get wrong by
//! inserting one in the wrong place — and it *was* wrong: three chords sat
//! above the Git overlay's arm and fired while it was open, while five sat
//! below it and did not. As a stack of values that is a table test, not a
//! reading of the source.
//!
//! Two properties do the work:
//!
//! - A scope that [`Scope::seals`] answers for everything. Nothing outside
//!   it fires, so "what does this key do" has one answer per open surface
//!   rather than one per position in a list. [`Scope::Global`] is the
//!   exception and the only one: leaving and asking for help stay reachable
//!   from anywhere, which is what makes sealing safe.
//! - A scope that [`Scope::consumes_text`] takes ordinary typing as text.
//!   Typing `q` into a filter must never quit, and that is a property of
//!   the filter, not a guard every binding has to remember.

/// Which of uze's two keyboards a surface belongs to.
///
/// The distinction is not cosmetic. In management uze owns the whole
/// keyboard, so an action may hold a bare letter. In the workspace every
/// bare key belongs to the program running in the pane, so an action there
/// must carry a modifier or a function key. `Both` is for the handful of
/// surfaces that mean the same thing in either place.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum Mode {
    Management,
    Workspace,
    Both,
}

impl Mode {
    /// Whether a surface of this mode shares `other`'s keyboard.
    pub fn covers(self, other: Mode) -> bool {
        self == Mode::Both || other == Mode::Both || self == other
    }
}

/// One row per scope: its variant, the name a keymap file writes, how the
/// Keys screen groups it, its keyboard, whether it seals, and whether it
/// takes typing as text.
macro_rules! scopes {
    ($(
        $(#[$doc:meta])*
        $variant:ident => $name:literal, $heading:literal, $mode:ident,
            seals: $seals:literal, text: $consumes_text:literal;
    )*) => {
        /// One surface of the product, as far as the keyboard is concerned.
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
        pub enum Scope {
            $($(#[$doc])* $variant,)*
        }

        /// Every scope this build knows, outermost kinds first.
        pub const ALL_SCOPES: &[Scope] = &[$(Scope::$variant,)*];

        impl Scope {
            /// The name a keymap file writes.
            pub fn name(self) -> &'static str {
                match self {
                    $(Scope::$variant => $name,)*
                }
            }

            /// How the Keys screen groups this surface.
            pub fn heading(self) -> &'static str {
                match self {
                    $(Scope::$variant => $heading,)*
                }
            }

            /// Which keyboard this surface belongs to.
            pub fn mode(self) -> Mode {
                match self {
                    $(Scope::$variant => Mode::$mode,)*
                }
            }

            /// Whether this surface answers for everything below it, so
            /// nothing outside it — [`Scope::Global`] excepted — can fire
            /// while it is open.
            pub fn seals(self) -> bool {
                match self {
                    $(Scope::$variant => $seals,)*
                }
            }

            /// Whether ordinary typing reaches this surface as text rather
            /// than as a chord to resolve.
            pub fn consumes_text(self) -> bool {
                match self {
                    $(Scope::$variant => $consumes_text,)*
                }
            }

            pub fn parse(name: &str) -> Option<Scope> {
                match name {
                    $($name => Some(Scope::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

scopes! {
    /// Live everywhere, including inside a sealed surface.
    Global => "global", "Everywhere", Both, seals: false, text: false;

    /// Management, whatever route is open.
    Management => "management", "Management", Management, seals: false, text: false;
    /// The screen tabs, when they have focus.
    ManagementSidebar => "management-sidebar", "The screen tabs", Management,
        seals: false, text: false;
    Overview => "overview", "Overview", Management, seals: false, text: false;
    Plugins => "plugins", "Marketplace", Management, seals: false, text: false;
    Harnesses => "harnesses", "Integrations", Management, seals: false, text: false;
    /// The Keys screen itself.
    Keys => "keys", "Shortcuts", Management, seals: false, text: false;
    /// The Settings screen: the choices `config.toml` holds — palette,
    /// glyph set, notifications — each chosen on its own.
    Settings => "settings", "Settings", Management, seals: false, text: false;

    /// A list's live filter.
    Filter => "filter", "While searching", Management, seals: true, text: true;
    /// A modal asking for a line of text.
    TextPrompt => "text-prompt", "While typing an answer", Management,
        seals: true, text: true;
    /// An extension's preferences, set row by row: the arrows walk the
    /// rows and step the value of the one the keyboard is on.
    ExtensionPreferences => "extension-preferences", "Setting an extension's preferences",
        Management, seals: true, text: false;
    /// A modal asking a yes/no question, in either mode: the workspace
    /// asks one before running a project's commands.
    Confirm => "confirm", "While being asked", Both, seals: true, text: false;
    /// A question answered by choosing several rows of a list, then once:
    /// the workspace's offer of a project's extensions.
    Choose => "choose", "While choosing", Both, seals: true, text: false;

    /// The workspace client, with nothing of uze's own open.
    Workspace => "workspace", "Workspace", Workspace, seals: false, text: false;
    /// The chords that open the surfaces standing in the pane, live over
    /// the pane and over each of those surfaces alike. Its own scope,
    /// pushed innermost, because a surface seals: bound in the workspace
    /// they would stop at the first surface opened, and bound in each
    /// surface they were written once per surface.
    Surfaces => "surfaces", "Opening a surface", Workspace, seals: false, text: false;
    /// A control of an extension's surface that opens a page, while the host
    /// names the page: it is pointed at, or has the keys.
    Link => "link", "On a link", Workspace, seals: false, text: false;
    /// The code surface: a checkout's changes, its files and a file's
    /// contents, read.
    Code => "code", "Code", Workspace, seals: true, text: false;
    /// The same surface with a file open for typing. Its own scope
    /// because it takes text — nothing behind it may answer a letter.
    CodeEditing => "code-editing", "Editing a file", Workspace, seals: true, text: true;
    /// The review surface: an agent's branch against its target, read
    /// file by file and commented on line by line.
    Review => "review", "Review", Workspace, seals: true, text: false;
    /// The same surface with a comment being written. Its own scope
    /// because it takes text.
    ReviewComposing => "review-composing", "Writing a comment", Workspace, seals: true, text: true;
    /// The architect surface: a diagram on a board that moves under the
    /// keys the way it moves under the pointer.
    Architect => "architect", "Architect", Workspace, seals: true, text: false;
    /// The spec surface: a checkout's changes and specs, read as
    /// documents.
    Spec => "spec", "Spec", Workspace, seals: true, text: false;
    /// A surface an extension declared, open full-frame. One scope for every
    /// declared extension: what its keys mean is the host's generic
    /// vocabulary (select, switch tabs, activate), never the extension's.
    Declared => "declared", "An extension's surface", Workspace, seals: true, text: false;
    /// A space's overview, standing where the pane is. It does not seal:
    /// the sidebar's chords stay live over it, since it is where a space
    /// is landed on.
    SpaceOverview => "space-overview", "Space overview", Workspace, seals: false, text: false;
    /// The overview with a workspace value open for typing.
    SpaceOverviewEditing => "space-overview-editing", "Editing a workspace value", Workspace,
        seals: true, text: true;
    /// The overview's Memory search, while it takes text.
    SpaceOverviewFilter => "space-overview-filter", "Searching memory", Workspace,
        seals: true, text: true;
    /// The directory picker a new space is born from.
    RootPicker => "root-picker", "Choosing a directory", Workspace, seals: true, text: true;
    /// The new agent's overrides step: a line typed into, whose caret the
    /// sideways keys move, over the list of entries to include.
    LaunchOverrides => "launch-overrides", "Adding launch overrides", Workspace,
        seals: true, text: true;
    /// The inline rename buffer over a tab or space label.
    Rename => "rename", "While renaming", Workspace, seals: true, text: true;
    /// The harness picker a new agent is born from.
    AgentPicker => "agent-picker", "Choosing an agent", Workspace, seals: true, text: false;
    /// The sidebar's recent mode: the agents no pane carries. Named for
    /// the surface it was when released, since keys.json binds by name.
    Recent => "preserved-work", "Recent", Workspace, seals: true, text: false;
    /// Recent's search, while it takes text.
    RecentFilter => "recent-filter", "Searching recent", Workspace, seals: true, text: true;
    /// The tab/space context menu.
    ContextMenu => "context-menu", "A tab's actions", Workspace, seals: true, text: false;

    /// A release's notes, read in a modal, in either mode.
    ReleaseNotes => "release-notes", "Reading release notes", Both,
        seals: true, text: false;

    /// The index of everything, in either mode.
    ActionIndex => "action-index", "The index", Both, seals: true, text: true;
    /// The Keys screen waiting for a chord to bind. Takes every keystroke,
    /// including ones that are bound elsewhere — that is the point.
    KeyCapture => "key-capture", "While binding a key", Management, seals: true, text: false;

    /// The program running in a pane. Last, and total: anything unbound
    /// above it belongs to whatever is in there.
    Pane => "pane", "The pane", Workspace, seals: false, text: false;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_surface_of_both_keyboards_shares_either_and_the_two_share_nothing() {
        assert!(Mode::Both.covers(Mode::Management));
        assert!(Mode::Management.covers(Mode::Both));
        assert!(Mode::Workspace.covers(Mode::Workspace));
        assert!(!Mode::Workspace.covers(Mode::Management));
    }

    #[test]
    fn every_scope_names_itself_uniquely_and_reads_back() {
        for scope in ALL_SCOPES {
            assert_eq!(Scope::parse(scope.name()), Some(*scope));
            assert!(!scope.heading().is_empty());
        }
        let names: std::collections::BTreeSet<&str> =
            ALL_SCOPES.iter().map(|scope| scope.name()).collect();
        assert_eq!(names.len(), ALL_SCOPES.len(), "two scopes share a name");
    }

    #[test]
    fn a_surface_that_takes_typing_always_seals() {
        // Otherwise typing `q` into a filter quits, which is the bug this
        // property exists to make impossible rather than remembered.
        for scope in ALL_SCOPES.iter().filter(|scope| scope.consumes_text()) {
            assert!(
                scope.seals(),
                "{} takes text but does not seal",
                scope.name()
            );
        }
    }

    #[test]
    fn the_global_scope_never_seals() {
        assert!(!Scope::Global.seals());
    }
}
