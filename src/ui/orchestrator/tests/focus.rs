//! The workspace's two layouts: the sidebar, and the focused layout that
//! gives its columns to the pane and reaches the agents from a menu on the
//! top strip. What each gives the pane, and that nothing is anchored to a
//! column that is not drawn.

use super::WorkspaceHit;
use super::WorkspaceModel;
use super::render::compute_layout;
use super::support::*;
use crate::ui::SidebarForm;
use crate::ui::theme::{self, Symbol};
use crossterm::event::MouseEventKind;
use ratatui::layout::Rect;
use std::path::PathBuf;
use uze_application::UzeHome;
use uze_terminal::ClientRequest;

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

fn focused() -> WorkspaceModel {
    let mut model = two_agent_session("/repo", "/repo");
    model.focus = true;
    model
}

fn hit_of(driven: &Driven<'_>, wanted: WorkspaceHit) -> Rect {
    driven.hit(|hit| *hit == wanted)
}

/// The chip's first door: the space, which the agent's own chevron follows.
fn chip(driven: &Driven<'_>) -> Rect {
    driven
        .attach
        .model
        .hits
        .iter()
        .find_map(|(rect, hit)| (*hit == WorkspaceHit::OpenAgentMenu).then_some(*rect))
        .expect("the chip")
}

fn open_menu(driven: &mut Driven<'_>) {
    driven.frame();
    let chip = chip(driven);
    driven.press(chip.x, chip.y);
    driven.frame();
}

#[test]
fn focus_gives_the_pane_the_columns_the_sidebar_leaves() {
    let (full, full_pane) = pane_width(SidebarForm::Full);
    let (focus, focus_pane) = pane_width(SidebarForm::Focus);

    assert_eq!(focus, 0);
    assert_eq!(focus_pane - full_pane, full);
}

#[test]
fn a_focused_layout_registers_no_divider_and_no_sidebar_row() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-none"));
    let mut driven = driven(focused(), &home);
    driven.frame();

    assert!(
        !driven
            .attach
            .model
            .hits
            .iter()
            .any(|(_, hit)| matches!(hit, WorkspaceHit::ResizeSidebar)),
        "there is no divider to drag"
    );
    let drawn = compute_layout(driven.area, None, driven.attach.model.reserved());
    assert_eq!(drawn.sidebar.width, 0);
    assert_eq!(drawn.pane.x, 0, "the pane has the columns the sidebar left");
}

/// The pane is sized before any model exists, from the saved layout, and
/// again each frame from the model: the two must say one size, or the first
/// frame resizes a pane that was just made.
#[test]
fn the_handshake_sizes_the_pane_as_the_frame_does() {
    for focus in [false, true] {
        let saved = uze_application::WorkspaceLayout {
            focus_mode: focus,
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
        model.focus = focus;
        let in_frame = compute_layout(AREA, None, model.reserved());

        assert_eq!(at_handshake.pane, in_frame.pane, "focus {focus}");
    }
}

#[test]
fn the_bar_stands_in_both_layouts() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-bar"));
    for focus in [false, true] {
        let mut model = two_agent_session("/repo", "/repo");
        model.focus = focus;
        let mut driven = driven(model, &home);
        driven.frame();
        assert!(driven.attach.model.reserved().bar, "focus {focus}");
        hit_of(&driven, WorkspaceHit::OpenManage);
    }
}

#[test]
fn the_strip_begins_with_the_way_back_and_names_the_space_in_front() {
    let mut model = focused();
    let rows = frame_rows(&mut model);
    let label = model
        .session
        .as_ref()
        .unwrap()
        .selected_space()
        .label
        .clone();

    let strip = rows[0].trim_start();
    assert!(
        strip.starts_with(&theme::glyph(Symbol::FocusLeave)),
        "the way back leads: {strip:?}"
    );
    assert!(strip.contains(&label), "the space is named: {strip:?}");
    assert!(
        strip.contains(&theme::glyph(Symbol::Dropdown)),
        "the agent in front carries the menu's chevron: {strip:?}"
    );
}

#[test]
fn another_agent_finishing_marks_the_chip_and_a_shell_never_does() {
    let mut model = focused();
    let identities = identities_fixture();
    assert_eq!(model.agent_chip(&identities).map(|c| c.1), Some(false));

    model
        .remembered
        .completed_panes
        .insert(uze_terminal::PaneId(2));
    assert_eq!(model.agent_chip(&identities).map(|c| c.1), Some(true));

    let (mut with_shells, first, _second) = two_agents_with_shells();
    with_shells.focus = true;
    let shell_pane = with_shells.session.as_ref().unwrap().workspace.spaces[0]
        .tabs
        .iter()
        .find(|tab| tab.label.ends_with("shell"))
        .map(|tab| tab.pane.id)
        .expect("a shell");
    select_tab(&mut with_shells, first);
    with_shells.remembered.completed_panes.insert(shell_pane);
    assert_eq!(
        with_shells.agent_chip(&identities).map(|c| c.1),
        Some(false),
        "a shell returning to its prompt is not an agent waiting"
    );
}

#[test]
fn the_sidebar_has_no_chip() {
    let model = two_agent_session("/repo", "/repo");
    assert!(model.agent_chip(&identities_fixture()).is_none());
}

#[test]
fn pressing_the_chip_opens_the_menu_of_agents_over_the_pane() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-open"));
    let mut driven = driven(focused(), &home);
    open_menu(&mut driven);

    assert!(driven.attach.model.menu_open);
    let layout = compute_layout(driven.area, None, driven.attach.model.reserved());
    assert!(layout.sidebar.height > 0, "the menu has a rectangle");
    assert_eq!(
        layout.pane.x, 0,
        "it floats: the pane keeps every column it had"
    );
    assert!(
        driven
            .attach
            .model
            .hits
            .iter()
            .any(|(_, hit)| matches!(hit, WorkspaceHit::SelectTab(super::TabId(2)))),
        "the other agent is a row of the menu"
    );
}

#[test]
fn the_menu_lists_the_spaces_and_their_agents() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-list"));
    let mut driven = driven(focused(), &home);
    open_menu(&mut driven);
    let area = driven.area;
    let rows = frame_rows_at(&mut driven.attach.model, area);
    let space = driven
        .attach
        .model
        .session
        .as_ref()
        .unwrap()
        .selected_space()
        .label
        .clone();

    assert!(
        rows.iter().skip(2).any(|row| row.contains(&space)),
        "the space heads its agents: {rows:#?}"
    );
    assert!(
        rows.iter().any(|row| row.contains("+ space")),
        "the foot offers a new space"
    );
}

/// The wheel over the menu walks its tree, whatever the menu hangs over.
#[test]
fn the_wheel_over_the_menu_scrolls_it_and_nothing_under() {
    for over in ["the pane", "the overview", "a view"] {
        let home = UzeHome::at(uze_testkit::temp::scratch("focus-wheel"));
        let mut driven = driven(focused(), &home);
        match over {
            "the overview" => driven.attach.toggle_space_overview(),
            "a view" => super::open_code(&mut driven.attach.model, uze_extensions::code::FILES),
            _ => {}
        }
        driven.attach.model.menu_open = true;
        driven.frame();
        let model = &mut driven.attach.model;
        // More agents than the menu has rows for.
        model.tree_overflow = 5;
        let scrolls = |model: &WorkspaceModel| {
            let overview = model
                .space_overview
                .as_ref()
                .map(|overview| overview.scroll);
            (overview, model.navigator_scroll)
        };
        let before = scrolls(model);
        let card = compute_layout(driven.area, None, model.reserved()).sidebar;
        let _ = driven.sent();
        driven.mouse(card.x + 2, card.y + 1, MouseEventKind::ScrollDown);
        let under_the_card = (card.x + 2, card.bottom());
        assert!(under_the_card.1 < driven.area.height, "{card:?}");
        let model = &driven.attach.model;
        assert_eq!(model.remembered.tree_scroll, 1, "{over}");
        assert_eq!(scrolls(model), before, "{over}");
        let scrolled = |request: &ClientRequest| matches!(request, ClientRequest::Scroll { .. });
        assert!(!driven.sent().iter().any(scrolled), "{over}");

        let (x, y) = under_the_card;
        driven.mouse(x, y, MouseEventKind::ScrollDown);
        let model = &driven.attach.model;
        assert_eq!(model.remembered.tree_scroll, 1, "{over}: beside the menu");
    }
}

#[test]
fn choosing_another_agent_selects_it_and_puts_the_menu_away() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-choose"));
    let mut driven = driven(focused(), &home);
    open_menu(&mut driven);
    let front = driven.attach.model.selected_tab();
    let (row, chosen) = driven
        .attach
        .model
        .hits
        .iter()
        .find_map(|(rect, hit)| match hit {
            WorkspaceHit::SelectTab(tab) if Some(*tab) != front && rect.y > 1 => {
                Some((*rect, *tab))
            }
            _ => None,
        })
        .expect("another agent's row");
    driven.press(row.x + 2, row.y);

    assert!(
        driven
            .sent()
            .iter()
            .any(|request| matches!(request, ClientRequest::SelectTab { tab } if *tab == chosen)),
        "the agent came to the front"
    );
    assert!(!driven.attach.model.menu_open);
    assert!(driven.attach.model.focus, "still the focused layout");
}

#[test]
fn a_press_in_the_pane_puts_the_menu_away_and_still_reaches_the_pane() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-away"));
    let mut driven = driven(focused(), &home);
    open_menu(&mut driven);

    let pane = compute_layout(driven.area, None, driven.attach.model.reserved()).pane;
    driven.press(pane.x + pane.width - 2, pane.y + pane.height - 2);

    assert!(!driven.attach.model.menu_open);
    assert!(
        driven.attach.model.selection.is_some(),
        "the pane took the press"
    );
}

#[test]
fn pressing_the_chip_again_puts_the_menu_away() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-again"));
    let mut driven = driven(focused(), &home);
    open_menu(&mut driven);
    let chip = chip(&driven);
    driven.press(chip.x, chip.y);
    assert!(!driven.attach.model.menu_open);
}

#[test]
fn what_a_popup_answers_does_not_close_the_menu() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-popup"));
    let mut model = focused();
    model.menu_open = true;
    model.renaming = Some((
        super::RenameTarget::Tab(super::TabId(1)),
        super::RenameBuffer::new("x".into()),
    ));
    let mut driven = driven(model, &home);
    driven.frame();
    let pane = compute_layout(driven.area, None, driven.attach.model.reserved()).pane;
    driven.press(pane.x + 3, pane.y + pane.height - 3);

    assert!(driven.attach.model.menu_open, "the rename answered");
}

#[test]
fn escape_is_the_agents_with_the_menu_open() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-escape"));
    let mut model = focused();
    model.menu_open = true;
    let mut driven = driven(model, &home);
    driven.press_key(key_event(uze_keys::Chord::parse("esc").unwrap()));
    assert!(driven.attach.model.menu_open, "the menu binds no key");
    assert!(
        driven.sent().iter().any(
            |request| matches!(request, ClientRequest::Input { bytes, .. } if bytes == b"\x1b")
        ),
        "Esc reached the agent's pane"
    );
}

#[test]
fn the_marks_enter_and_leave_the_focused_layout_and_it_is_remembered() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-marks"));
    let mut driven = driven(two_agent_session("/repo", "/repo"), &home);
    driven.frame();
    let enter = hit_of(&driven, WorkspaceHit::EnterFocus);
    driven.press(enter.x, enter.y);
    assert!(driven.attach.model.focus);
    assert!(driven.attach.model.shape().workspace.focus_mode);

    driven.frame();
    let leave = hit_of(&driven, WorkspaceHit::LeaveFocus);
    driven.press(leave.x, leave.y);
    assert!(!driven.attach.model.focus);
    assert!(!driven.attach.model.shape().workspace.focus_mode);
}

#[test]
fn the_menu_is_not_remembered() {
    let mut model = focused();
    let closed = format!("{:?}", model.shape());
    model.menu_open = true;
    assert_eq!(
        closed,
        format!("{:?}", model.shape()),
        "the menu is no part of the shape"
    );
    assert!(
        model.shape().workspace.focus_mode,
        "a restart starts focused"
    );
}

#[test]
fn toggling_enters_and_leaves_focus_and_closes_the_menu() {
    let mut model = two_agent_session("/repo", "/repo");
    model.toggle_focus();
    assert_eq!(model.sidebar_form(), SidebarForm::Focus);
    model.open_menu();
    assert!(model.menu_open);
    model.toggle_focus();
    assert_eq!(model.sidebar_form(), SidebarForm::Full);
    assert!(!model.menu_open);
}

#[test]
fn an_error_is_a_toast_in_the_focused_layout() {
    let mut focus = focused();
    focus.apply(
        uze_terminal::ClientEvent::Error {
            message: "no room".into(),
        },
        &identities_fixture(),
    );
    assert!(!focus.remembered.toasts.is_empty(), "said as a toast");

    let mut full = two_agent_session("/repo", "/repo");
    full.apply(
        uze_terminal::ClientEvent::Error {
            message: "no room".into(),
        },
        &identities_fixture(),
    );
    assert!(
        full.remembered.toasts.is_empty(),
        "the column says it itself"
    );
}

#[test]
fn recent_opens_in_the_menu_and_leaving_it_puts_the_menu_away() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-recent"));
    let mut driven = driven(focused(), &home);

    driven.attach.open_recent();
    assert!(driven.attach.model.menu_open && driven.attach.model.recent.open);
    driven.attach.close_recent();
    assert!(
        !driven.attach.model.menu_open,
        "Recent opened it, so leaving ends it"
    );

    driven.attach.model.open_menu();
    driven.attach.open_recent();
    driven.attach.close_recent();
    assert!(
        driven.attach.model.menu_open,
        "a menu the operator opened stays"
    );

    driven.attach.open_recent();
    driven.attach.model.enter_focus();
    assert!(
        !driven.attach.model.recent.open,
        "never open in a menu not drawn"
    );
}

#[test]
fn renaming_opens_the_menu_for_the_edit_and_closes_it_with_the_edit() {
    let mut model = focused();
    model.renaming = Some((
        super::RenameTarget::Tab(super::TabId(1)),
        super::RenameBuffer::new("x".into()),
    ));
    model.open_menu_for_rename();
    assert!(model.menu_open && model.rename_menu);
    model.settle_menu(std::time::Instant::now());
    assert!(model.menu_open, "while the edit stands");
    model.renaming = None;
    model.settle_menu(std::time::Instant::now());
    assert!(!model.menu_open);
}

#[test]
fn the_new_agent_popup_never_anchors_at_the_screens_corner() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-anchor"));
    let mut driven = driven(focused(), &home);
    driven.frame();
    let anchor = driven.attach.new_agent_anchor();
    assert_ne!(anchor, Rect::default());
}

#[test]
fn the_bar_draws_no_index_hint_in_either_layout() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-index"));
    for mut driven in [driven(focused(), &home), driven_full(&home)] {
        driven.frame();
        assert!(
            !driven
                .attach
                .model
                .hits
                .iter()
                .any(|(_, hit)| matches!(hit, WorkspaceHit::HintAction(_))),
            "the bar carries shortcuts a plugin declares, not words of UZE's"
        );
    }
}

fn driven_full(home: &UzeHome) -> Driven<'_> {
    driven(two_agent_session("/repo", "/repo"), home)
}

#[test]
fn dragging_the_divider_resizes_the_sidebar_without_a_snap() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-drag"));
    let mut model = two_agent_session("/repo", "/repo");
    model.sidebar_width = Some(36);
    let mut driven = driven(model, &home);
    driven.frame();
    let handle = hit_of(&driven, WorkspaceHit::ResizeSidebar);
    driven.press(handle.x, handle.y);

    driven.mouse(
        4,
        5,
        crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Left),
    );
    assert_eq!(
        driven.attach.model.sidebar_width,
        Some(28),
        "never narrower than a row needs"
    );
    assert!(!driven.attach.model.focus);

    driven.mouse(
        31,
        5,
        crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Left),
    );
    assert_eq!(driven.attach.model.sidebar_width, Some(31));
}

#[test]
fn the_menu_keeps_its_height_whatever_the_tree_holds() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-height"));
    let mut driven = driven(focused(), &home).on_a_roomy_terminal();
    open_menu(&mut driven);
    let foot_of = |driven: &mut Driven<'_>| {
        let area = driven.area;
        frame_rows_at(&mut driven.attach.model, area)
            .iter()
            .position(|row| row.contains("+ space"))
            .expect("the card's foot")
    };
    let open = foot_of(&mut driven);

    let fold = hit_of(
        &driven,
        WorkspaceHit::ToggleSpaceCollapsed(
            driven
                .attach
                .model
                .session
                .as_ref()
                .expect("session")
                .selected_space()
                .id,
        ),
    );
    driven.press(fold.x, fold.y);
    driven.frame();

    assert!(
        !driven.attach.model.collapsed_spaces.is_empty(),
        "the space folded"
    );
    assert_eq!(open, foot_of(&mut driven), "folding a space moves nothing");
}

#[test]
fn what_hangs_off_a_row_of_the_menu_works_and_stands_over_it() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-actions"));
    let mut driven = driven(focused(), &home).on_a_roomy_terminal();
    open_menu(&mut driven);

    // `new` on the space asks for an agent: its popup opens and the menu stays.
    let new = hit_of(&driven, WorkspaceHit::NewAgentMenu);
    driven.press(new.x, new.y);
    assert!(
        driven.attach.model.directory_step.is_some(),
        "the popup opened"
    );
    assert!(driven.attach.model.menu_open, "the menu stays under it");
    driven.frame();
    let popup = driven
        .attach
        .model
        .hits
        .iter()
        .rev()
        .find_map(|(rect, hit)| matches!(hit, WorkspaceHit::NewAgentBody).then_some(*rect))
        .expect("the popup's body");
    let card = hit_of(&driven, WorkspaceHit::AgentMenuSurface);
    assert!(
        popup.x >= card.right(),
        "the popup stands beside the menu's card ({popup:?} vs {card:?}), not over it"
    );
    assert!(
        popup.y <= new.y + 1,
        "its first row is level with the `new` that asked"
    );
}

#[test]
fn a_right_click_on_a_row_of_the_menu_opens_its_context_menu() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-context"));
    let mut driven = driven(focused(), &home).on_a_roomy_terminal();
    open_menu(&mut driven);
    let row = driven
        .attach
        .model
        .hits
        .iter()
        .find_map(|(rect, hit)| {
            (matches!(hit, WorkspaceHit::SelectTab(_)) && rect.y > 1).then_some(*rect)
        })
        .expect("an agent's row");
    driven.mouse(
        row.x + 2,
        row.y,
        crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Right),
    );
    assert!(driven.attach.model.context_menu.is_some());
    assert!(driven.attach.model.menu_open, "the menu stays under it");
}

#[test]
fn a_double_click_on_a_row_of_the_menu_renames_it() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-rename"));
    let mut driven = driven(focused(), &home).on_a_roomy_terminal();
    open_menu(&mut driven);
    let front = driven.attach.model.selected_tab();
    let row = driven
        .attach
        .model
        .hits
        .iter()
        .find_map(|(rect, hit)| {
            matches!(hit, WorkspaceHit::SelectTab(tab) if Some(*tab) == front && rect.y > 1)
                .then_some(*rect)
        })
        .expect("the agent in front's row");
    driven.press(row.x + 2, row.y);
    driven.press(row.x + 2, row.y);
    assert!(driven.attach.model.renaming.is_some(), "the edit opened");
    assert!(
        driven.attach.model.menu_open,
        "in the menu, where it is drawn"
    );
}

#[test]
fn every_dropdown_hangs_over_a_veil_on_the_agents_column() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-veil"));
    let mut driven = driven(focused(), &home).on_a_roomy_terminal();
    driven.frame();
    let area = driven.area;
    // The strip's own cell: the column's top edge, level with the bar's row.
    let strip = hit_of(&driven, WorkspaceHit::LeaveFocus);
    let before = frame_buffer_at(&mut driven.attach.model, area)[(strip.x, strip.y)].fg;

    open_menu(&mut driven);
    let area = driven.area;
    let open = frame_buffer_at(&mut driven.attach.model, area)[(strip.x, strip.y)].fg;

    assert_ne!(before, open, "the strip recedes under the menu");
    let modal = crate::ui::theme::scrimmed(before, crate::ui::theme::Token::TextPrimary);
    assert_ne!(open, modal, "a light veil, not a modal's scrim");
}

#[test]
fn a_surface_in_the_pane_takes_the_space_off_the_strip() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-surface"));
    let mut driven = driven(focused(), &home).on_a_roomy_terminal();
    driven.frame();
    assert!(
        driven
            .attach
            .model
            .hits
            .iter()
            .any(|(_, hit)| *hit == WorkspaceHit::OpenAgentMenu)
    );

    crate::ui::orchestrator::surfaces::open_code(
        &mut driven.attach.model,
        uze_extensions::code::FILES,
    );
    driven.frame();

    assert!(
        !driven
            .attach
            .model
            .hits
            .iter()
            .any(|(_, hit)| *hit == WorkspaceHit::OpenAgentMenu),
        "the space would read as a breadcrumb that opens the agents"
    );
    assert!(
        driven
            .attach
            .model
            .hits
            .iter()
            .any(|(_, hit)| *hit == WorkspaceHit::LeaveFocus),
        "the way back stays"
    );
}

#[test]
fn landing_on_a_space_in_focus_enters_it_by_its_agent_not_its_shell() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-land"));
    let mut session = session("/one");
    let pane = session.selected_tab().pane.id;
    session.update_pane_status(pane, "/one".into(), "agent".into());
    session.create_space(Some("two".into()), PathBuf::from("/two"), 80, 24);
    let space = session.selected_space().id;
    let shell = session.selected_tab().id;
    let opened = session.add_tab(space, "agent".into(), None, 80, 24, PathBuf::from("/two"));
    session.update_pane_status(opened, PathBuf::from("/two"), "agent".into());
    let agent = session
        .selected_space()
        .tabs
        .iter()
        .find(|tab| tab.pane.id == opened)
        .map(|tab| tab.id)
        .expect("the agent tab");
    session.select_tab(shell);
    let mut model = model_of(session);
    model.focus = true;
    let mut driven = driven(model, &home);
    driven.attach.land_on_space(space, 80, 24);

    assert!(
        driven
            .sent()
            .iter()
            .any(|request| matches!(request, ClientRequest::SelectTab { tab } if *tab == agent)),
        "the space is entered by its agent"
    );
}

#[test]
fn walking_with_the_keys_shows_the_menu_and_it_closes_when_the_walk_stops() {
    let start = std::time::Instant::now();
    let mut model = focused();
    model.follow_navigation(start);
    assert!(model.menu_open, "the walk is seen");

    model.settle_menu(start);
    assert!(model.menu_open, "it stays while the walk is recent");

    model.settle_menu(start + super::MENU_FOLLOW);
    assert!(!model.menu_open, "and goes once the walking stops");
}

#[test]
fn another_step_keeps_the_followed_menu_open() {
    let start = std::time::Instant::now();
    let mut model = focused();
    model.follow_navigation(start);
    let later = start + super::MENU_FOLLOW / 2;
    model.follow_navigation(later);

    model.settle_menu(start + super::MENU_FOLLOW);
    assert!(model.menu_open, "the deadline moved with the second step");
}

#[test]
fn a_menu_the_operator_opened_stays_through_a_walk() {
    let start = std::time::Instant::now();
    let mut model = focused();
    model.open_menu();
    model.follow_navigation(start);
    assert!(model.menu_following_until.is_none());
    model.settle_menu(start + super::MENU_FOLLOW * 10);
    assert!(model.menu_open);
}

#[test]
fn what_opens_from_a_followed_menu_makes_it_the_operators() {
    let start = std::time::Instant::now();
    let late = start + super::MENU_FOLLOW * 2;

    let mut renaming = focused();
    renaming.follow_navigation(start);
    renaming.renaming = Some((
        super::RenameTarget::Tab(renaming.session.as_ref().unwrap().selected_tab().id),
        super::RenameBuffer::new(String::new()),
    ));
    renaming.settle_menu(late);
    assert!(renaming.menu_open, "a rename in the menu is not cut short");

    let mut recent = focused();
    recent.follow_navigation(start);
    recent.recent.open = true;
    recent.settle_menu(late);
    assert!(recent.menu_open, "nor is Recent, with its typed search");
}

#[test]
fn a_menu_opened_on_a_short_terminal_has_its_height_when_it_grows() {
    let mut model = focused();
    model.menu_open = true;
    let short = compute_layout(Rect::new(0, 0, 80, 8), None, model.reserved()).sidebar;
    let tall = compute_layout(Rect::new(0, 0, 80, 60), None, model.reserved()).sidebar;

    assert!(short.height < tall.height);
    assert_eq!(tall.height, super::render::menu::MENU_ROWS);
}

#[test]
fn only_a_left_press_makes_a_followed_menu_the_operators() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-follow-press"));
    let mut driven = driven(focused(), &home).on_a_roomy_terminal();
    driven
        .attach
        .model
        .follow_navigation(std::time::Instant::now());
    driven.frame();
    let pane = compute_layout(driven.area, None, driven.attach.model.reserved()).pane;

    driven.mouse(
        pane.right() - 2,
        pane.y + 2,
        crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Right),
    );
    assert!(
        driven.attach.model.menu_following_until.is_some(),
        "a right press leaves the walk's menu to close on its own"
    );
}

#[test]
fn a_menu_row_answers_over_an_open_surface() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-surface-menu"));
    let mut driven = driven(focused(), &home).on_a_roomy_terminal();
    driven.frame();
    crate::ui::orchestrator::surfaces::open_code(
        &mut driven.attach.model,
        uze_extensions::code::FILES,
    );
    driven
        .attach
        .model
        .follow_navigation(std::time::Instant::now());
    driven.frame();
    let front = driven.attach.model.selected_tab();
    let other = driven
        .attach
        .model
        .hits
        .iter()
        .find_map(|(rect, hit)| match hit {
            WorkspaceHit::SelectTab(tab) if Some(*tab) != front && rect.y > 1 => {
                Some((*rect, *tab))
            }
            _ => None,
        })
        .expect("another agent's row in the menu");
    driven.press(other.0.x + 2, other.0.y);

    assert!(
        driven
            .sent()
            .iter()
            .any(|request| matches!(request, ClientRequest::SelectTab { tab } if *tab == other.1)),
        "the click chose the agent"
    );
    assert!(!driven.attach.model.menu_open);
}

#[test]
fn an_agent_name_lights_under_the_pointer_in_the_menu_and_the_sidebar() {
    let home = UzeHome::at(uze_testkit::temp::scratch("focus-hover"));
    let mut driven = driven(focused(), &home).on_a_roomy_terminal();
    open_menu(&mut driven);
    let front = driven.attach.model.selected_tab();
    let row = driven
        .attach
        .model
        .hits
        .iter()
        .find_map(|(rect, hit)| {
            matches!(hit, WorkspaceHit::SelectTab(tab) if Some(*tab) != front && rect.y > 1)
                .then_some(*rect)
        })
        .expect("another agent's row");
    let area = driven.area;
    let at = (row.x + 6 + FACE_COLUMNS, row.y);
    let resting = frame_buffer_at(&mut driven.attach.model, area)[at].fg;

    driven.mouse(at.0, at.1, crossterm::event::MouseEventKind::Moved);
    driven.frame();
    let area = driven.area;
    let lit = frame_buffer_at(&mut driven.attach.model, area)[at].fg;

    assert_ne!(resting, lit, "the name under the pointer lights");
}

#[test]
fn an_agent_name_lights_under_the_pointer_in_the_sidebar_too() {
    let home = UzeHome::at(uze_testkit::temp::scratch("sidebar-hover"));
    let mut driven = driven_full(&home).on_a_roomy_terminal();
    driven.frame();
    let front = driven.attach.model.selected_tab();
    let row = driven
        .attach
        .model
        .hits
        .iter()
        .find_map(|(rect, hit)| {
            matches!(hit, WorkspaceHit::SelectTab(tab) if Some(*tab) != front && rect.x < 30 && rect.y > 1)
                .then_some(*rect)
        })
        .expect("another agent's row in the sidebar");
    let area = driven.area;
    let at = (row.x + 6 + FACE_COLUMNS, row.y);
    let resting = frame_buffer_at(&mut driven.attach.model, area)[at].fg;

    driven.mouse(at.0, at.1, crossterm::event::MouseEventKind::Moved);
    driven.frame();
    let area = driven.area;
    let lit = frame_buffer_at(&mut driven.attach.model, area)[at].fg;

    assert_ne!(resting, lit);
}
