//! The sidebar's three forms: the columns each gives the pane, and that
//! nothing is anchored to a column that is not drawn.

use super::WorkspaceHit;
use super::WorkspaceModel;
use super::render::compute_layout;
use super::support::*;
use crate::ui::theme::{self, Symbol};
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

fn hidden_with_two_agents() -> WorkspaceModel {
    let mut model = two_agent_session("/repo", "/repo");
    model.sidebar_hidden = true;
    model
}

fn hit_of(driven: &Driven<'_>, wanted: WorkspaceHit) -> Rect {
    driven.hit(|hit| *hit == wanted)
}

#[test]
fn a_hidden_sidebar_leaves_the_space_in_front_as_the_way_back() {
    let mut model = hidden_with_two_agents();
    let rows = frame_rows(&mut model);
    let label = model
        .session
        .as_ref()
        .unwrap()
        .selected_space()
        .label
        .clone();

    assert!(
        rows[0]
            .trim_start()
            .starts_with(&format!("{} {label}", theme::glyph(Symbol::SidebarPeek))),
        "the top bar begins with the control: {:?}",
        rows[0]
    );
}

#[test]
fn choosing_an_agent_from_a_peek_keeps_the_sidebar_until_the_pane_is_pressed() {
    let home = UzeHome::at(uze_testkit::temp::scratch("forms-choose"));
    let mut driven = driven(hidden_with_two_agents(), &home);
    driven.frame();
    let control = hit_of(&driven, WorkspaceHit::PeekSidebar);
    driven.press(control.x, control.y);
    assert!(driven.attach.model.peeking);
    driven.frame();

    let row = driven
        .attach
        .model
        .hits
        .iter()
        .find_map(|(rect, hit)| (*hit == WorkspaceHit::SelectTab(super::TabId(2))).then_some(*rect))
        .expect("the second agent's row");
    driven.press(row.x + 2, row.y);

    assert!(
        driven.attach.model.peeking,
        "the operator is still in the sidebar"
    );
    driven.frame();

    let pane = compute_layout(driven.area, None, driven.attach.model.reserved()).pane;
    driven.press(pane.x + 2, pane.y + 2);
    assert!(!driven.attach.model.peeking);
    assert!(
        driven.attach.model.sidebar_hidden,
        "it is hidden again, not shown"
    );
}

#[test]
fn the_divider_of_a_peek_drags_and_the_peek_stays() {
    let home = UzeHome::at(uze_testkit::temp::scratch("forms-peek-divider"));
    let mut driven = driven(hidden_with_two_agents(), &home);
    driven.frame();
    let control = hit_of(&driven, WorkspaceHit::PeekSidebar);
    driven.press(control.x, control.y);
    driven.frame();
    let handle = hit_of(&driven, WorkspaceHit::ResizeSidebar);
    driven.press(handle.x, handle.y);
    assert!(driven.attach.model.peeking);
    assert!(driven.attach.model.dragging_sidebar);
}

#[test]
fn a_press_in_the_pane_ends_a_peek_and_still_reaches_the_pane() {
    let home = UzeHome::at(uze_testkit::temp::scratch("forms-away"));
    let mut driven = driven(hidden_with_two_agents(), &home);
    driven.frame();
    let control = hit_of(&driven, WorkspaceHit::PeekSidebar);
    driven.press(control.x, control.y);
    driven.frame();

    let pane = compute_layout(driven.area, None, driven.attach.model.reserved()).pane;
    driven.press(pane.x + pane.width - 2, pane.y + 2);

    assert!(!driven.attach.model.peeking);
}

#[test]
fn pressing_the_control_again_ends_the_peek() {
    let home = UzeHome::at(uze_testkit::temp::scratch("forms-again"));
    let mut driven = driven(hidden_with_two_agents(), &home);
    driven.frame();
    let control = hit_of(&driven, WorkspaceHit::PeekSidebar);
    driven.press(control.x, control.y);
    driven.frame();
    let control = hit_of(&driven, WorkspaceHit::PeekSidebar);
    driven.press(control.x, control.y);
    assert!(!driven.attach.model.peeking);
}

#[test]
fn what_a_popup_answers_does_not_end_the_peek() {
    let home = UzeHome::at(uze_testkit::temp::scratch("forms-popup"));
    let mut model = hidden_with_two_agents();
    model.peeking = true;
    model.renaming = Some((
        super::RenameTarget::Tab(super::TabId(1)),
        super::RenameBuffer::new("x".into()),
    ));
    let mut driven = driven(model, &home);
    driven.frame();
    let pane = compute_layout(driven.area, None, driven.attach.model.reserved()).pane;
    driven.press(pane.x + 3, pane.y + 3);

    assert!(driven.attach.model.peeking, "the rename answered the press");
}

#[test]
fn escape_during_a_peek_is_the_agents_and_the_peek_stays() {
    let home = UzeHome::at(uze_testkit::temp::scratch("forms-escape"));
    let mut model = hidden_with_two_agents();
    model.peeking = true;
    let mut driven = driven(model, &home);
    driven.press_key(key_event(uze_keys::Chord::parse("esc").unwrap()));
    assert!(driven.attach.model.peeking);
}

#[test]
fn pinning_keeps_the_sidebar_open_full_even_from_a_hidden_rail() {
    let home = UzeHome::at(uze_testkit::temp::scratch("forms-pin"));
    let mut model = hidden_with_two_agents();
    model.sidebar_rail = true;
    model.peeking = true;
    let mut driven = driven(model, &home);
    driven.frame();
    let pin = hit_of(&driven, WorkspaceHit::PinSidebar);
    driven.press(pin.x, pin.y);

    let model = &driven.attach.model;
    assert!(!model.peeking && !model.sidebar_hidden && !model.sidebar_rail);
    assert_eq!(model.sidebar_form(), SidebarForm::Full);
}

#[test]
fn a_peek_is_not_remembered() {
    let mut model = hidden_with_two_agents();
    model.peeking = true;
    let shape = model.shape();
    assert!(shape.workspace.sidebar_hidden, "a restart starts hidden");
}

#[test]
fn toggling_hides_and_shows_in_the_form_it_was_hidden_from() {
    let mut model = two_agent_session("/repo", "/repo");
    model.sidebar_rail = true;
    model.toggle_sidebar();
    assert_eq!(model.sidebar_form(), SidebarForm::Hidden);
    assert!(!model.peeking);
    model.toggle_sidebar();
    assert_eq!(model.sidebar_form(), SidebarForm::Rail);
}

#[test]
fn another_agent_finishing_marks_the_control_and_a_shell_never_does() {
    let mut model = hidden_with_two_agents();
    let identities = identities_fixture();
    assert_eq!(
        model.hidden_sidebar_control(&identities).map(|c| c.1),
        Some(false)
    );

    model
        .remembered
        .completed_panes
        .insert(uze_terminal::PaneId(2));
    assert_eq!(
        model.hidden_sidebar_control(&identities).map(|c| c.1),
        Some(true)
    );

    let (mut with_shells, first, _second) = two_agents_with_shells();
    with_shells.sidebar_hidden = true;
    let shell_pane = with_shells.session.as_ref().unwrap().workspace.spaces[0]
        .tabs
        .iter()
        .find(|tab| tab.label.ends_with("shell"))
        .map(|tab| tab.pane.id)
        .expect("a shell");
    select_tab(&mut with_shells, first);
    with_shells.remembered.completed_panes.insert(shell_pane);
    assert_eq!(
        with_shells.hidden_sidebar_control(&identities).map(|c| c.1),
        Some(false),
        "a shell returning to its prompt is not an agent waiting"
    );
}

#[test]
fn an_error_is_a_toast_while_the_sidebar_is_not_full() {
    let mut hidden = hidden_with_two_agents();
    hidden.apply(
        uze_terminal::ClientEvent::Error {
            message: "no room".into(),
        },
        &identities_fixture(),
    );
    assert!(!hidden.remembered.toasts.is_empty(), "said as a toast");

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
fn hiding_closes_recent_and_leaving_a_recent_peek_ends_it() {
    let home = UzeHome::at(uze_testkit::temp::scratch("forms-recent"));
    let mut model = two_agent_session("/repo", "/repo");
    model.sidebar_rail = true;
    let mut driven = driven(model, &home);

    driven.attach.open_recent();
    assert!(driven.attach.model.peeking && driven.attach.model.recent.open);
    driven.attach.close_recent();
    assert!(
        !driven.attach.model.peeking,
        "Recent opened it, so leaving ends it"
    );
    assert!(!driven.attach.model.recent.open);

    driven.attach.model.peek_sidebar();
    driven.attach.open_recent();
    driven.attach.close_recent();
    assert!(
        driven.attach.model.peeking,
        "a peek the operator opened stays"
    );

    driven.attach.open_recent();
    driven.attach.model.hide_sidebar();
    assert!(
        !driven.attach.model.recent.open,
        "never open in a column not drawn"
    );
}

#[test]
fn the_new_agent_popup_never_anchors_at_the_screens_corner() {
    let home = UzeHome::at(uze_testkit::temp::scratch("forms-anchor"));
    let mut driven = driven(hidden_with_two_agents(), &home);
    driven.frame();
    let anchor = driven.attach.new_agent_anchor();
    assert_eq!(anchor, hit_of(&driven, WorkspaceHit::PeekSidebar));
}

#[test]
fn the_bar_offers_the_index_while_the_sidebar_is_not_full_and_a_click_opens_it() {
    let home = UzeHome::at(uze_testkit::temp::scratch("forms-index"));
    let mut driven = driven(hidden_with_two_agents(), &home);
    driven.frame();
    let hint = hit_of(
        &driven,
        WorkspaceHit::HintAction(uze_keys::Action::OpenActionIndex),
    );
    driven.press(hint.x, hint.y);
    assert!(driven.attach.model.action_index.is_some());

    let mut full = driven_full(&home);
    full.frame();
    assert!(
        !full
            .attach
            .model
            .hits
            .iter()
            .any(|(_, hit)| *hit == WorkspaceHit::HintAction(uze_keys::Action::OpenActionIndex)),
        "the first-steps header is its door in full"
    );
}

fn driven_full(home: &UzeHome) -> Driven<'_> {
    driven(two_agent_session("/repo", "/repo"), home)
}

// --- The rail -------------------------------------------------------------

fn railed(mut model: WorkspaceModel) -> WorkspaceModel {
    model.sidebar_rail = true;
    model
}

/// The rail's columns of each row, the divider excluded.
fn rail_rows(model: &mut WorkspaceModel) -> Vec<String> {
    frame_rows(model)
        .into_iter()
        .map(|row| row.chars().take(RAIL_WIDTH as usize - 1).collect())
        .collect()
}

fn with_second_space(model: &mut WorkspaceModel, label: &str, agent: bool) {
    let session = model.session.as_mut().unwrap();
    session.create_space(Some(label.into()), "/tmp/second".into(), 80, 24);
    let tab = session
        .workspace
        .spaces
        .last_mut()
        .unwrap()
        .tabs
        .last_mut()
        .unwrap();
    tab.label = label.into();
    if agent {
        tab.pane.process = "agent".into();
    }
}

#[test]
fn the_rail_draws_one_row_per_agent_with_its_initial() {
    let mut model = railed(two_agent_session("/repo", "/repo"));
    let rows = rail_rows(&mut model);

    assert!(
        rows[0].contains(&theme::glyph(Symbol::SidebarHide)),
        "{rows:?}"
    );
    assert!(rows[2].contains('A'), "the first agent: {rows:?}");
    assert!(rows[3].contains('S'), "the second agent: {rows:?}");
    assert!(rows[4].trim().is_empty(), "nothing else: {rows:?}");
}

#[test]
fn a_blank_row_stands_between_one_spaces_agents_and_the_next() {
    let mut model = railed(two_agent_session("/repo", "/repo"));
    with_second_space(&mut model, "Zed", true);
    let rows = rail_rows(&mut model);

    assert!(
        rows[4].trim().is_empty() && !rows[4].contains(&theme::glyph(Symbol::TreeDivider)),
        "negative space, no rule, between the spaces: {rows:?}"
    );
    assert!(rows[5].contains('Z'), "the next space's agent: {rows:?}");
}

#[test]
fn a_space_with_no_agent_is_not_listed_and_a_fold_does_not_apply() {
    let mut model = railed(two_agent_session("/repo", "/repo"));
    with_second_space(&mut model, "Shell", false);
    let first = model.session.as_ref().unwrap().workspace.spaces[0].id;
    model.collapsed_spaces.insert(first.0);
    let rows = rail_rows(&mut model);

    assert!(
        rows[2].contains('A') && rows[3].contains('S'),
        "a folded space is listed: {rows:?}"
    );
    assert!(
        !rows
            .iter()
            .any(|row| row.contains(&theme::glyph(Symbol::TreeDivider))
                && !row.trim_start().starts_with(' ')
                && row
                    .trim()
                    .chars()
                    .all(|c| c.to_string() == theme::glyph(Symbol::TreeDivider))
                && rows.iter().position(|r| r == row) != Some(1)),
        "an empty space adds no rule: {rows:?}"
    );
}

#[test]
fn a_wide_initial_is_drawn_whole() {
    let mut model = railed(two_agent_session("/repo", "/repo"));
    model.session.as_mut().unwrap().workspace.spaces[0].tabs[0].label = "界面".into();
    let rows = rail_rows(&mut model);
    assert!(
        rows[2].contains('界') && !rows[2].contains('面'),
        "{rows:?}"
    );
}

#[test]
fn the_rail_scrolls_to_keep_the_agent_in_front_in_view() {
    let mut model = railed(two_agent_session("/repo", "/repo"));
    let space = &mut model.session.as_mut().unwrap().workspace.spaces[0];
    for n in 3..=40u32 {
        let mut tab = space.tabs[1].clone();
        tab.id = super::TabId(n.into());
        tab.label = format!("Agent {n}");
        tab.pane.id = uze_terminal::PaneId(n.into());
        space.tabs.push(tab);
    }
    space.selected_tab = super::TabId(40);

    full_frame(&mut model);
    let on_the_rail = |model: &WorkspaceModel, tab: u32| {
        model.hits.iter().any(|(rect, hit)| {
            *hit == WorkspaceHit::SelectTab(super::TabId(tab.into())) && rect.x < RAIL_WIDTH
        })
    };
    assert!(
        on_the_rail(&model, 40),
        "the agent in front is on a row of the rail"
    );
    assert!(!on_the_rail(&model, 3), "the rows above it scrolled away");
}

fn past_rail(row: &str) -> String {
    row.chars().skip(RAIL_WIDTH.into()).collect()
}

#[test]
fn the_tip_names_the_agent_its_space_and_stands_beside_its_row() {
    let mut model = railed(two_agent_session("/repo", "/repo"));
    model.hovered = Some(WorkspaceHit::SelectTab(super::TabId(2)));
    let rows = frame_rows(&mut model);
    let space = model
        .session
        .as_ref()
        .unwrap()
        .selected_space()
        .label
        .clone();

    let at = rows
        .iter()
        .position(|row| past_rail(row).contains("Second"))
        .expect("a tip");
    assert_eq!(at, 3, "the name on the hovered row");
    let beyond = past_rail(&rows[at]);
    let tip = RAIL_WIDTH as usize + beyond.chars().take_while(|c| *c != 'S').count();
    assert_eq!(
        tip as u16,
        RAIL_WIDTH + 2,
        "beside the rail, past its divider, the card's border and its air"
    );
    assert!(
        rows[at + 1].contains(&space),
        "the space under the name: {:?}",
        rows[at + 1]
    );

    full_frame(&mut model);
    let with_tip = model.hits.len();
    model.hovered = None;
    full_frame(&mut model);
    assert_eq!(
        model.hits.len(),
        with_tip,
        "a tip registers no hit of its own"
    );
    assert!(
        !frame_rows(&mut model)
            .iter()
            .any(|row| past_rail(row).contains("Second")),
        "gone with the pointer"
    );
}

#[test]
fn dragging_the_divider_snaps_to_the_rail_and_back_to_the_width_it_had() {
    let home = UzeHome::at(uze_testkit::temp::scratch("forms-snap"));
    let mut model = two_agent_session("/repo", "/repo");
    model.sidebar_width = Some(36);
    let mut driven = driven(model, &home);
    driven.frame();
    let handle = driven.hit(|hit| matches!(hit, WorkspaceHit::ResizeSidebar));
    driven.press(handle.x, handle.y);

    driven.mouse(
        8,
        5,
        crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Left),
    );
    assert!(
        driven.attach.model.sidebar_rail,
        "left of the snap column it is the rail"
    );
    assert_eq!(
        driven.attach.model.sidebar_width,
        Some(36),
        "the full width is left alone"
    );

    driven.mouse(
        30,
        5,
        crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Left),
    );
    assert!(!driven.attach.model.sidebar_rail);
    assert_eq!(driven.attach.model.sidebar_width, Some(30));
}

#[test]
fn pressing_the_rails_divider_and_letting_go_leaves_the_rail_as_it_was() {
    let home = UzeHome::at(uze_testkit::temp::scratch("forms-rail-click"));
    let mut driven = driven(railed(two_agent_session("/repo", "/repo")), &home);
    driven.frame();
    let handle = driven.hit(|hit| matches!(hit, WorkspaceHit::ResizeSidebar));
    driven.press(handle.x, handle.y);
    for column in [handle.x, handle.x + 1, handle.x] {
        driven.mouse(
            column,
            handle.y,
            crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Left),
        );
        driven.frame();
        assert!(driven.attach.model.sidebar_rail, "column {column}");
    }
    driven.mouse(
        handle.x,
        handle.y,
        crossterm::event::MouseEventKind::Up(crossterm::event::MouseButton::Left),
    );
    driven.frame();
    assert!(driven.attach.model.sidebar_rail);
    assert!(!driven.attach.model.sidebar_hidden);
}
