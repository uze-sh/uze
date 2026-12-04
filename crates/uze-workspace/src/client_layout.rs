//! What the TUI keeps of its own shape between runs, in both of its modes.
//!
//! The column the sidebar was dragged to, whether the commit timeline is
//! folded, which management screen was open, how each drawer there was
//! left: all preferences, not transients. Every one of them used to be
//! answered by the client on every launch, so each was a choice the user
//! kept making — and made in the one place where the answer is obviously
//! personal rather than per-repository, which is why this is machine-scoped
//! rather than keyed by workspace.
//!
//! One file, one struct, sectioned by who owns each part: the workspace
//! and the management modal over it are one product to the person moving
//! between them, and a preference is remembered by the product, not by
//! whichever surface happened to write it. A surface adds a field to its
//! own section; nothing here decides what a section means.
//!
//! Best-effort by construction: an unreadable or malformed file answers
//! with the defaults. Nothing derives from this, so a TUI that refused to
//! start over its own layout would be trading the product for a preference.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{Result, home::UzeHome, persistence::write_atomic};

/// The client's remembered shape. Every field is what the user last left
/// it at, never what the client computed for itself.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ClientLayout {
    /// The column the workspace sidebar was dragged to. The management modal
    /// has no menu column of its own, so this is the workspace's alone.
    pub sidebar: SidebarLayout,
    pub workspace: WorkspaceLayout,
    pub management: ManagementLayout,
    pub first_steps: FirstStepsLayout,
}

/// What the operator has already done once, and whether they still want to
/// be shown what they have not.
///
/// Progress rather than shape, and here anyway: it is the same kind of
/// thing — machine-scoped, personal, best-effort, and worth nothing to
/// anyone but the client that wrote it. A section of its own because it is
/// one list drawn at the foot of both sidebars, so a step taken in one mode
/// is taken in the other.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct FirstStepsLayout {
    /// Folded to its header. Open on a first run, because a list of what
    /// to try is worth nothing to the person who has not seen it yet.
    pub collapsed: bool,
    /// Put away for good. Offered only once every step has been taken —
    /// a list of things to try is finished when they have been tried, and
    /// until then folding it is the way to set it aside.
    pub closed: bool,
    /// The steps already taken, by the client's own name for each. A name
    /// the client no longer recognises is simply a step that is no longer
    /// listed, so nothing has to be cleaned up when the list changes.
    pub taken: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct SidebarLayout {
    /// The columns the sidebar was dragged to; `None` leaves the width to
    /// the client's responsive default.
    pub width: Option<u16>,
}

/// What the workspace client — the terminal side, with its spaces and
/// agent tabs — keeps of its own arrangement.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct WorkspaceLayout {
    /// Whether the sidebar's commit timeline shows only its header.
    pub timeline_collapsed: bool,
    /// The commit rows the timeline was dragged to; `None` leaves the
    /// height to the client's own default.
    pub timeline_rows: Option<u16>,
    /// The spaces minimized to their header row, by the id the terminal
    /// runtime gives each, which it keeps across a restart and never hands
    /// to another space. The client prunes the ids no space has, so a fold
    /// never outlives its space.
    pub collapsed_spaces: BTreeSet<u64>,
    /// The harness the last agent was started with, by integration id: the
    /// one a new agent offers first.
    pub last_harness: Option<String>,
    /// Whether the sidebar is the rail of agent initials rather than the
    /// full column. Additive. Kept while the sidebar is hidden, so showing
    /// it again returns the form it was hidden from.
    pub sidebar_rail: bool,
    /// Whether the sidebar is hidden and its columns are the pane's.
    /// Additive. Two booleans rather than one enum: a form a newer build
    /// adds is an unknown field here, never a value this build cannot
    /// parse, which would open the whole file's defaults.
    pub sidebar_hidden: bool,
}

impl Default for WorkspaceLayout {
    /// Folded. The sidebar is for the spaces, and an unasked-for history
    /// taking half of it is the client deciding for the user; the header
    /// row stays either way, so opening it is one click away.
    fn default() -> Self {
        Self {
            timeline_collapsed: true,
            timeline_rows: None,
            collapsed_spaces: BTreeSet::new(),
            last_harness: None,
            sidebar_rail: false,
            sidebar_hidden: false,
        }
    }
}

/// What the management client — plugins, extensions, integrations,
/// shortcuts — keeps of its own arrangement.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ManagementLayout {
    /// The screen that was open, by the client's own id for it; `None`,
    /// or an id the client no longer recognizes, opens its default screen.
    pub route: Option<String>,
    /// Where the detail drawers' edge was dragged to; `None` leaves the
    /// width to the client's responsive default. One width for every
    /// screen's drawer, because they are the same column to the person
    /// moving between screens. Only the width: a screen's detail is the
    /// point of the screen, so the drawer is a column of it rather than
    /// something to be opened and closed.
    pub drawer_width: Option<u16>,
    /// The marketplace the plugin catalog was narrowed to, by name;
    /// `None` shows every marketplace's plugins.
    pub plugin_market: Option<String>,
    /// The order the operator gave the extensions whose rows stand in the
    /// workspace sidebar's header, by the key each is switched by. Set on
    /// the Extensions screen; one it does not name stands after those it
    /// does, in the order the extensions were found.
    pub status_order: Vec<String>,
}

/// Best-effort on purpose: what the TUI was left looking like is worth
/// restoring and worth nothing to refuse over, so a layout this build
/// cannot read opens the default rather than stopping the client.
pub fn load(home: &UzeHome) -> ClientLayout {
    uze_document::read::<ClientLayout>(&home.client_layout_path())
        .map(uze_document::Carried::or_default)
        .unwrap_or_default()
}

/// A record: where the operator left every drawer and column. Nothing else
/// on the machine knows it, and no probe brings it back.
impl uze_document::Shaped for ClientLayout {
    const SHAPE: u32 = uze_document::FIRST_SHAPE;
    const KIND: &'static str = "layout";
}

pub fn save(home: &UzeHome, layout: &ClientLayout) -> Result<()> {
    write_atomic(
        &home.client_layout_path(),
        serde_json::to_vec_pretty(layout)
            .expect("a client layout serializes")
            .as_slice(),
    )
}

/// The rungs of this module's record's ladder, for the crate's
/// [`earlier`](crate::earlier) registry.
pub(crate) fn rungs() -> Vec<uze_document::earlier::Earlier> {
    uze_document::earlier::rungs::<ClientLayout>(file!())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{
        ClientLayout, FirstStepsLayout, ManagementLayout, SidebarLayout, WorkspaceLayout, load,
        save,
    };
    use crate::home::UzeHome;

    fn temp_home(label: &str) -> UzeHome {
        UzeHome::at(uze_testkit::temp::scratch(label))
    }

    #[test]
    fn an_unwritten_layout_reads_as_the_default() {
        let home = temp_home("unwritten");

        let layout = load(&home);
        assert_eq!(layout, ClientLayout::default());
        assert!(
            layout.workspace.timeline_collapsed,
            "the column opens on the spaces"
        );
        assert!(
            layout.management.route.is_none(),
            "the management client opens on its own default screen"
        );
    }

    #[test]
    fn what_was_saved_is_what_the_next_run_reads() {
        let home = temp_home("round-trip");
        let layout = ClientLayout {
            sidebar: SidebarLayout { width: Some(34) },
            workspace: WorkspaceLayout {
                timeline_collapsed: false,
                timeline_rows: Some(6),
                collapsed_spaces: BTreeSet::from([3]),
                last_harness: Some("claude-code".to_owned()),
                sidebar_rail: true,
                sidebar_hidden: true,
            },
            management: ManagementLayout {
                route: Some("plugins".to_owned()),
                drawer_width: Some(52),
                plugin_market: Some("uze".to_owned()),
                ..ManagementLayout::default()
            },
            first_steps: FirstStepsLayout {
                collapsed: true,
                closed: true,
                taken: BTreeSet::from(["open-action-index".to_owned()]),
            },
        };

        save(&home, &layout).unwrap();

        assert_eq!(load(&home), layout);
    }

    /// Folds were kept by a space's root before a space had no root. The
    /// field is not this layout's any more, so a file holding it reads
    /// with every space unfolded and everything else as it was.
    #[test]
    fn a_layout_written_before_sidebar_forms_opens_full() {
        let home = temp_home("before-forms");
        std::fs::create_dir_all(home.state_dir()).unwrap();
        std::fs::write(
            home.client_layout_path(),
            br#"{ "sidebar": { "width": 34 }, "workspace": { "timeline_rows": 6 } }"#,
        )
        .unwrap();

        let layout = load(&home);
        assert_eq!(layout.sidebar.width, Some(34));
        assert!(!layout.workspace.sidebar_rail);
        assert!(!layout.workspace.sidebar_hidden);
    }

    #[test]
    fn each_sidebar_form_is_remembered() {
        for (rail, hidden) in [(false, false), (true, false), (false, true), (true, true)] {
            let home = temp_home("forms");
            let mut layout = ClientLayout::default();
            layout.workspace.sidebar_rail = rail;
            layout.workspace.sidebar_hidden = hidden;

            save(&home, &layout).unwrap();

            let read = load(&home).workspace;
            assert_eq!((read.sidebar_rail, read.sidebar_hidden), (rail, hidden));
        }
    }

    /// A form a later build adds is a field this one does not know. It is
    /// ignored, and the width, folds and route are kept.
    #[test]
    fn a_form_this_build_does_not_know_keeps_the_rest_of_the_file() {
        let home = temp_home("unknown-form");
        std::fs::create_dir_all(home.state_dir()).unwrap();
        std::fs::write(
            home.client_layout_path(),
            br#"{ "sidebar": { "width": 36 },
                 "workspace": { "sidebar_hidden": true, "sidebar_floating": "left",
                                "collapsed_spaces": [7] },
                 "management": { "route": "keys" } }"#,
        )
        .unwrap();

        let layout = load(&home);
        assert!(layout.workspace.sidebar_hidden);
        assert_eq!(layout.sidebar.width, Some(36));
        assert_eq!(layout.workspace.collapsed_spaces, BTreeSet::from([7]));
        assert_eq!(layout.management.route.as_deref(), Some("keys"));
    }

    #[test]
    fn folds_kept_by_root_read_as_none() {
        let home = temp_home("folds-by-root");
        std::fs::create_dir_all(home.state_dir()).unwrap();
        std::fs::write(
            home.client_layout_path(),
            br#"{ "sidebar": { "width": 30 }, "workspace": { "collapsed_space_roots": ["/home/someone/work"] } }"#,
        )
        .unwrap();

        let layout = load(&home);
        assert_eq!(layout.sidebar.width, Some(30));
        assert!(layout.workspace.collapsed_spaces.is_empty());
    }

    #[test]
    fn a_section_the_file_does_not_have_reads_as_its_default() {
        let home = temp_home("partial");
        std::fs::create_dir_all(home.state_dir()).unwrap();
        std::fs::write(
            home.client_layout_path(),
            br#"{ "sidebar": { "width": 30 },
                 "management": { "route": "keys", "profile_columns_width": 28 } }"#,
        )
        .unwrap();

        let layout = load(&home);
        assert_eq!(layout.sidebar.width, Some(30));
        assert_eq!(
            layout.management.route.as_deref(),
            Some("keys"),
            "a key an earlier build wrote is dropped, not a reason to forget the rest"
        );
        assert_eq!(layout.workspace, WorkspaceLayout::default());
        assert_eq!(
            layout.management.drawer_width, None,
            "a field the file does not name is the default, not a value"
        );
    }

    #[test]
    fn an_unreadable_layout_is_the_default_rather_than_a_failed_attach() {
        let home = temp_home("unreadable");
        save(&home, &ClientLayout::default()).unwrap();
        std::fs::write(home.client_layout_path(), b"{ not json").unwrap();

        assert_eq!(load(&home), ClientLayout::default());
    }
}
