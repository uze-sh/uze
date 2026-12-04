//! The sidebar's three forms: the columns each gives the pane, and that
//! nothing is anchored to a column that is not drawn.

use super::WorkspaceHit;
use super::render::compute_layout;
use super::support::*;
use crate::ui::{RAIL_WIDTH, SidebarForm};
use ratatui::layout::Rect;
use uze_application::UzeHome;

const AREA: Rect = Rect::new(0, 0, 120, 40);

fn pane_width(form: SidebarForm) -> (u16, u16) {
    let layout = compute_layout(
        AREA,
        None,
        super::render::Reserved {
            sidebar: form,
            ..Default::default()
        },
    );
    (layout.sidebar.width, layout.pane.width)
}

#[test]
fn each_form_gives_the_pane_the_columns_the_sidebar_leaves() {
    let (full, full_pane) = pane_width(SidebarForm::Full);
    let (rail, rail_pane) = pane_width(SidebarForm::Rail);
    let (hidden, hidden_pane) = pane_width(SidebarForm::Hidden);

    assert_eq!((rail, hidden), (RAIL_WIDTH, 0));
    assert!(full > rail, "the rail is narrower than the full column");
    assert_eq!(rail_pane - full_pane, full - rail);
    assert_eq!(hidden_pane - full_pane, full);
}

#[test]
fn a_peek_is_drawn_full_whatever_form_it_hides_from() {
    let mut model = model_of(session("/tmp"));
    model.sidebar_hidden = true;
    model.sidebar_rail = true;
    assert_eq!(model.sidebar_form(), SidebarForm::Hidden);

    model.peeking = true;
    assert_eq!(model.sidebar_form(), SidebarForm::Full);
    assert_eq!(model.reserved().sidebar, SidebarForm::Full);

    model.peeking = false;
    model.sidebar_hidden = false;
    assert_eq!(model.sidebar_form(), SidebarForm::Rail);
}

#[test]
fn a_hidden_sidebar_registers_no_divider_and_no_row() {
    let home = UzeHome::at(uze_testkit::temp::scratch("forms-hidden"));
    let mut model = agent_session_in("/repo");
    model.sidebar_hidden = true;
    let mut driven = driven(model, &home);
    driven.frame();

    let hits = &driven.attach.model.hits;
    assert!(
        !hits
            .iter()
            .any(|(_, hit)| matches!(hit, WorkspaceHit::ResizeSidebar)),
        "there is no divider to drag"
    );
    let drawn = compute_layout(driven.area, None, driven.attach.model.reserved());
    assert_eq!(drawn.sidebar.width, 0);
    assert_eq!(drawn.pane.x, 0, "the pane has the columns the sidebar left");
}

#[test]
fn the_pane_is_sized_to_what_is_drawn_in_every_form() {
    for (hidden, rail) in [(false, false), (false, true), (true, false)] {
        let mut model = model_of(session("/tmp"));
        model.sidebar_hidden = hidden;
        model.sidebar_rail = rail;
        let drawn = compute_layout(AREA, model.sidebar_width, model.reserved());

        assert_eq!(
            drawn.pane.x,
            drawn.sidebar.right(),
            "the pane begins where the sidebar ends"
        );
    }
}

/// The pane is sized before any model exists, from the saved layout, and
/// again each frame from the model: the two must say one size, or the first
/// frame resizes a pane that was just made.
#[test]
fn the_handshake_sizes_the_pane_as_the_frame_does() {
    for (hidden, rail) in [(false, false), (false, true), (true, false), (true, true)] {
        let saved = uze_application::WorkspaceLayout {
            sidebar_hidden: hidden,
            sidebar_rail: rail,
            ..Default::default()
        };
        let at_handshake = compute_layout(
            AREA,
            None,
            super::render::Reserved {
                bar: true,
                sidebar: super::handshake_form(&saved),
                ..Default::default()
            },
        );

        let mut model = model_of(session("/tmp"));
        model.sidebar_hidden = hidden;
        model.sidebar_rail = rail;
        let in_frame = compute_layout(AREA, None, model.reserved());

        assert_eq!(
            at_handshake.pane, in_frame.pane,
            "hidden {hidden}, rail {rail}"
        );
    }
}

#[test]
fn the_bar_stands_in_every_form() {
    for (hidden, rail) in [(false, false), (false, true), (true, false)] {
        let mut model = model_of(session("/tmp"));
        model.sidebar_hidden = hidden;
        model.sidebar_rail = rail;
        assert!(model.reserved().bar, "hidden {hidden}, rail {rail}");
    }
}
