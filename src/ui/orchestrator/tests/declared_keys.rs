//! Whose what is typed is, while an extension's surface stands: a field or a
//! control has the keys only while it is drawn in front of the person who
//! gave it them, and what ends that ends it for good. Every key and paste
//! goes through the client's own dispatch, and what it wrote to the
//! agent's pane is read back.

use super::declared_gestures::*;
use super::support::*;
use super::{WorkspaceHit, WorkspaceModel};
use crossterm::event::MouseEventKind;
use ratatui::layout::Rect;
use serde_json::json;
use uze_extensions::view::{NodeAct, ViewHit};
use uze_extensions::{ExtensionHit, contract::Extension as _};

/// An extension's surface in front of an agent whose pane is drawn.
pub(super) struct Desk<'a> {
    pub(super) driven: Driven<'a>,
    pub(super) slot: u32,
}

/// Opens the surface of `view` over `data`, in `slot`, the drawer 80
/// columns wide, in front of the first of two agents.
pub(super) fn desk<'a>(
    slot: &str,
    (root, home): (&std::path::Path, &'a uze_application::UzeHome),
    view: &str,
    data: &serde_json::Value,
) -> Desk<'a> {
    desk_of(slot, hosting_in(slot, root, home, view, data), home)
}

/// [`desk`], over the surface `model` hosts.
pub(super) fn desk_of<'a>(
    slot: &str,
    mut model: WorkspaceModel,
    home: &'a uze_application::UzeHome,
) -> Desk<'a> {
    for pane in panes_of(&model) {
        let agent = super::render::blank_pane(pane, 80, 24);
        model.panes.insert(pane, agent);
    }
    let id = slot_of(&model, "inbox");
    match slot {
        "view" => super::open_surface(&mut model, id),
        "overlay" => model.open_overlay(id),
        _ => {
            model.dock_width = Some(80);
            model.toggle_drawer(id, Rect::new(0, 0, 200, 60));
        }
    }
    let mut driven = driven(model, home);
    driven.area = Rect::new(0, 0, 200, 24);
    driven.frame();
    Desk { driven, slot: id }
}

pub(super) fn panes_of(model: &WorkspaceModel) -> Vec<super::PaneId> {
    let tabs: Vec<_> = model.tabs().map(|tab| tab.id).collect();
    tabs.into_iter()
        .filter_map(|tab| model.pane_for_tab(tab))
        .collect()
}

impl Desk<'_> {
    pub(super) fn key(&mut self, name: &str) {
        self.key_before_the_frame(name);
        self.driven.frame();
    }

    pub(super) fn key_before_the_frame(&mut self, name: &str) {
        self.driven
            .press_key(key_event(uze_keys::Chord::parse(name).unwrap()));
    }

    pub(super) fn paste(&mut self, text: &str) {
        self.driven.paste(text);
        self.driven.frame();
    }

    pub(super) fn click(&mut self, text: &str) {
        let (x, y) = on_screen(&mut self.driven, text).unwrap_or_else(|| panic!("{text}"));
        self.driven.press(x, y);
        self.driven.frame();
    }

    pub(super) fn wheel(&mut self, kind: MouseEventKind, notches: usize) {
        let model = &self.driven.attach.model;
        let card = model.dock_drawn.get().unwrap_or(self.driven.area);
        for _ in 0..notches {
            self.driven
                .mouse(card.x + card.width / 2, card.y + card.height / 2, kind);
            self.driven.frame();
        }
    }

    pub(super) fn shows(&mut self, text: &str) -> bool {
        on_screen(&mut self.driven, text).is_some()
    }

    pub(super) fn engine(&mut self) -> &mut uze_extensions::declared::DeclaredExtension {
        let declared = &mut self.driven.attach.model.remembered.declared;
        let (_, engine) = declared.slot_engine_mut(self.slot).expect("hosted");
        engine.declared_mut().expect("a declared engine")
    }

    /// Its source answers `data`, with no frame drawn since.
    pub(super) fn told(&mut self, data: serde_json::Value) {
        self.engine().set_data("mail", Ok(data));
        self.driven.attach.model.dirty = true;
    }

    pub(super) fn answer(&mut self, data: serde_json::Value) {
        self.told(data);
        self.driven.frame();
    }

    /// What the field under `id` holds.
    pub(super) fn held(&mut self, id: &str) -> String {
        let held = self.engine().ui("inbox").and_then(|ui| ui.get(id));
        held.cloned().unwrap_or_default()
    }

    /// What the actions pressed so far were handed, by `id`.
    pub(super) fn ran(&mut self) -> Vec<String> {
        let recorded = self.engine().recorded().iter();
        recorded
            .map(|recorded| recorded.item["id"].as_str().unwrap_or("none").to_owned())
            .collect()
    }

    pub(super) fn typed(&mut self) -> String {
        typed(&mut self.driven)
    }

    pub(super) fn typing(&mut self) -> bool {
        self.engine().typing("inbox")
    }

    /// The label of the button drawn as the one Enter presses.
    pub(super) fn lit(&mut self) -> Option<String> {
        let (buffer, hits, _) = frame_and_hits_at(&mut self.driven.attach.model, self.driven.area);
        lit_in(&buffer, &hits, self.slot)
    }
}

pub(super) fn lit_in(
    buffer: &ratatui::buffer::Buffer,
    hits: &[(Rect, WorkspaceHit)],
    slot: u32,
) -> Option<String> {
    let accent = crate::ui::theme::color(uze_theme::Token::Accent);
    hits.iter().find_map(|(rect, hit)| {
        let press = matches!(
            hit,
            WorkspaceHit::Extension(ExtensionHit {
                slot: of,
                hit: ViewHit::Node { act: NodeAct::Press, .. },
            }) if *of == slot
        );
        (press && buffer[(rect.x, rect.y)].bg == accent).then(|| {
            (rect.left()..rect.right())
                .map(|x| buffer[(x, rect.y)].symbol())
                .collect::<String>()
                .trim()
                .to_owned()
        })
    })
}

/// A scratch home, gone when the test is.
pub(super) struct Scratch(std::path::PathBuf, uze_application::UzeHome);

impl Scratch {
    pub(super) fn new(name: &str) -> Self {
        let root = uze_testkit::temp::scratch(&format!("declared-keys-{name}"));
        let home = uze_application::UzeHome::at(root.join("uze"));
        Self(root, home)
    }

    pub(super) fn at(&self) -> (&std::path::Path, &uze_application::UzeHome) {
        (&self.0, &self.1)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A field that stands only while a letter does.
const FIELD_OF_A_LETTER: &str = r#"<view>
Stack {
    Text "the top"
    Stack each="mail" {
        Field id="who" placeholder="Filter"
    }
}
</view>
"#;

const FIELD_UNDER_A_LIST: &str = r#"<view>
Stack {
    Text "the top"
    List id="mail" each="mail" { Text "{subject}"; }
    Field id="who" placeholder="Filter"
}
</view>
"#;

const BUTTONS: &str = r#"<view>
Stack {
    Text "the top"
    Button "Wipe" action="archive" item="{wipe}"
    Button "Other" action="archive" item="{other}"
    Button "Third" action="archive" item="{third}"
}
</view>
"#;

fn buttons() -> serde_json::Value {
    json!({ "wipe": { "id": "wipe" }, "other": { "id": "other" }, "third": { "id": "third" } })
}

/// A list whose rows each offer a button while `open`.
const ROWS_TO_DISCARD: &str = r#"<view>
Stack {
    Text "the top"
    List id="mail" each="mail" action="read" {
        Row gap=1 {
            Text "{subject}" grow=#true
            Button "Discard {id}" action="archive" item="{.}" when="open"
        }
    }
}
</view>
"#;

fn open_rows(ids: &[(&str, bool)]) -> serde_json::Value {
    let row = |(id, open): &(&str, bool)| json!({ "id": id, "subject": format!("Subject {id}"), "open": open });
    json!({ "mail": ids.iter().map(row).collect::<Vec<_>>() })
}

#[test]
fn a_field_that_went_is_not_typed_into_when_it_is_back() {
    for slot in ["drawer", "view", "overlay"] {
        let scratch = Scratch::new("field-back");
        let mut desk = desk(slot, scratch.at(), FIELD_OF_A_LETTER, &mail(1));
        desk.click("Filter");
        desk.key("a");
        assert_eq!(desk.held("who"), "a", "{slot}");
        desk.answer(json!({ "mail": [] }));
        assert!(!desk.typing(), "{slot}");
        desk.key("b");
        desk.key("tab");
        desk.answer(mail(1));
        desk.key("c");
        desk.paste("more");
        assert_eq!(desk.held("who"), "a", "{slot}: nobody opened it again");
        let pane = desk.typed();
        match slot {
            "drawer" => assert_eq!(pane, "cmore", "what came after it ended"),
            _ => assert_eq!(pane, "", "{slot}"),
        }
    }
}

/// Gone and back before a frame is drawn or a key pressed, as two answers
/// in a row are: what is typed was for the one that went.
#[test]
fn a_field_that_went_between_two_frames_was_still_gone() {
    let scratch = Scratch::new("field-blink");
    let mut desk = desk("drawer", scratch.at(), FIELD_OF_A_LETTER, &mail(1));
    desk.click("Filter");
    desk.told(json!({ "mail": [] }));
    desk.driven.attach.model.drawer_typing();
    desk.told(mail(1));
    desk.driven.frame();
    desk.key("b");
    assert_eq!(
        (desk.held("who"), desk.typed()),
        (String::new(), String::new())
    );
}

/// Scrolled away by the person, a drawer's field is one they left.
#[test]
fn a_drawers_field_out_of_sight_gives_the_keys_back() {
    let scratch = Scratch::new("field-hidden");
    let mut desk = desk("drawer", scratch.at(), FIELD_UNDER_A_LIST, &mail(30));
    desk.wheel(MouseEventKind::ScrollDown, 40);
    desk.click("Filter");
    desk.key("a");
    assert!(desk.driven.attach.model.drawer_typing());
    // No further than it takes: another notch would be a gesture after it.
    while desk.typing() {
        desk.wheel(MouseEventKind::ScrollUp, 1);
    }
    assert!(!desk.driven.attach.model.drawer_focused());
    desk.key("b");
    desk.paste("c");
    desk.key("enter");
    assert_eq!(desk.held("who"), "a");
    assert_eq!(desk.typed(), "bc\r", "the agent's, each once");
    // Back in sight, it is a field nobody opened.
    desk.wheel(MouseEventKind::ScrollDown, 80);
    assert!(desk.shows(" a"));
    desk.key("d");
    assert_eq!((desk.held("who"), desk.typed()), ("a".into(), "d".into()));
}

#[test]
fn a_letter_brings_the_field_of_a_view_into_sight() {
    for slot in ["view", "overlay"] {
        let scratch = Scratch::new("field-brought");
        let mut desk = desk(slot, scratch.at(), FIELD_UNDER_A_LIST, &mail(2));
        desk.click("Filter");
        desk.key("a");
        for typing in ["letter", "paste", "erase"] {
            desk.wheel(MouseEventKind::ScrollDown, 1);
            desk.answer(mail(60));
            for _ in 0..80 {
                desk.wheel(MouseEventKind::ScrollUp, 1);
            }
            assert!(desk.shows("the top"), "{slot}");
            match typing {
                "letter" => desk.key("b"),
                "paste" => desk.paste("cd"),
                _ => desk.key("backspace"),
            }
            let held = desk.held("who");
            assert!(desk.shows(&format!(" {held}")), "{slot}: {typing}");
            assert!(!desk.shows("the top"), "{slot}: {typing}");
            desk.answer(mail(2));
        }
        assert_eq!(desk.held("who"), "abc", "{slot}");
    }
}

#[test]
fn a_click_on_a_button_leaves_none_for_enter_to_press() {
    for slot in ["drawer", "view", "overlay"] {
        let scratch = Scratch::new("button-click");
        let mut desk = desk(slot, scratch.at(), BUTTONS, &buttons());
        desk.click("the top");
        desk.key("tab");
        assert_eq!(desk.lit().as_deref(), Some("wipe"), "{slot}");
        desk.click("other");
        assert_eq!(desk.lit(), None, "{slot}");
        desk.key("enter");
        assert_eq!(desk.ran(), ["other"], "{slot}");
    }
}

const COMMENT: &str = r#"<view>
Stack {
    Text "the top"
    Form action="say" submit="Comment" {
        Field "Text" id="body" placeholder="Say"
    }
}
</view>
"#;

#[test]
fn a_click_on_a_forms_button_sends_it_once() {
    for slot in ["drawer", "view", "overlay"] {
        let scratch = Scratch::new("form-click");
        let mut desk = desk(slot, scratch.at(), COMMENT, &json!({}));
        desk.click("comment");
        assert_eq!(desk.ran().len(), 1, "{slot}");
        desk.key("enter");
        assert_eq!(desk.ran().len(), 1, "{slot}: the click alone");
    }
}

#[test]
fn a_drawer_the_keys_left_has_no_control_lit_nor_pressed() {
    let scratch = Scratch::new("keys-left");
    let mut desk = desk("drawer", scratch.at(), BUTTONS, &buttons());
    for left_by in ["letter", "press"] {
        desk.click("the top");
        desk.key("tab");
        assert!(desk.lit().is_some());
        match left_by {
            "letter" => desk.key("x"),
            _ => {
                desk.driven.press(60, 12);
                desk.driven.frame();
            }
        }
        assert_eq!(desk.lit(), None, "{left_by}");
        desk.click("the top");
        assert_eq!(desk.lit(), None, "{left_by}: lent again, on no control");
        desk.key("enter");
        assert!(desk.ran().is_empty(), "{left_by}");
    }
}

#[test]
fn a_surface_closed_while_typed_into_opens_at_rest() {
    for slot in ["overlay", "drawer", "view"] {
        let scratch = Scratch::new("reopened");
        let mut desk = desk(slot, scratch.at(), FIELD_OF_A_LETTER, &mail(1));
        desk.click("Filter");
        desk.key("a");
        let (id, room) = (desk.slot, Rect::new(0, 0, 200, 60));
        let model = &mut desk.driven.attach.model;
        match slot {
            "overlay" => {
                model.close_overlay();
                model.open_overlay(id);
            }
            "drawer" => {
                model.close_drawer();
                model.toggle_drawer(id, room);
            }
            _ => {
                model.close_surface();
                super::open_surface(model, id);
            }
        }
        desk.driven.frame();
        assert!(!desk.typing(), "{slot}");
        desk.key("b");
        desk.paste("c");
        assert_eq!(desk.held("who"), "a", "{slot}");
    }
}

#[test]
fn a_press_on_a_blank_part_of_a_drawer_ends_the_typing() {
    let scratch = Scratch::new("blank");
    let mut desk = desk("drawer", scratch.at(), FIELD_OF_A_LETTER, &mail(1));
    desk.click("Filter");
    assert!(desk.typing());
    let card = desk.driven.attach.model.dock_drawn.get().unwrap();
    desk.driven.press(card.x + 20, card.bottom() - 3);
    desk.driven.frame();
    assert!(!desk.typing());
    assert!(
        desk.driven.attach.model.drawer_focused(),
        "the press was still in the drawer"
    );
    desk.key("b");
    assert_eq!(
        (desk.held("who"), desk.typed()),
        (String::new(), "b".into())
    );
}

/// Enter is for the button it was pressed over, whatever an answer puts
/// where that button was.
#[test]
fn enter_after_a_rows_button_went_presses_no_other_rows() {
    for slot in ["drawer", "view", "overlay"] {
        let scratch = Scratch::new("row-went");
        let all = [("a", true), ("b", true), ("c", true)];
        let mut desk = desk(slot, scratch.at(), ROWS_TO_DISCARD, &open_rows(&all));
        desk.click("the top");
        desk.key("tab");
        assert_eq!(desk.lit().as_deref(), Some("discard a"), "{slot}");
        desk.key("enter");
        desk.answer(open_rows(&[("a", false), ("b", true), ("c", true)]));
        assert_eq!(desk.lit(), None, "{slot}");
        desk.key("enter");
        assert_eq!(desk.ran(), ["a"], "{slot}");
    }
}

#[test]
fn a_focused_rows_button_is_followed_when_its_row_moves() {
    let scratch = Scratch::new("row-moved");
    let mut desk = desk(
        "drawer",
        scratch.at(),
        ROWS_TO_DISCARD,
        &open_rows(&[("a", true), ("b", true)]),
    );
    desk.click("the top");
    desk.key("tab");
    desk.answer(open_rows(&[("new", true), ("b", true), ("a", true)]));
    assert_eq!(desk.lit().as_deref(), Some("discard a"));
    desk.key("enter");
    assert_eq!(desk.ran(), ["a"]);
}

/// The row chosen keeps its own action, which Enter runs: but never the
/// Enter meant for the control that just went.
#[test]
fn enter_for_a_control_that_went_is_not_the_chosen_rows() {
    let all = [("a", true), ("b", true)];
    let gone = open_rows(&[("a", false), ("b", true)]);
    let scratch = Scratch::new("row-action");
    let mut desk = desk("drawer", scratch.at(), ROWS_TO_DISCARD, &open_rows(&all));
    desk.click("the top");
    desk.key("down");
    desk.key("tab");
    assert_eq!(desk.lit().as_deref(), Some("discard a"));
    desk.answer(gone.clone());
    desk.key("enter");
    assert!(desk.ran().is_empty(), "{:?}", desk.ran());
    desk.key("enter");
    assert_eq!(desk.ran(), ["a"], "the next one is the row's");

    desk.answer(open_rows(&all));
    desk.key("tab");
    desk.answer(gone);
    desk.key("up");
    desk.key("enter");
    assert_eq!(desk.ran(), ["a", "a"], "as is one after the row was chosen");
}

const NARROW: &str = r#"<view>
Stack {
    Text "the top"
    Row {
        Text "a name" min-width=34
        Button "Keep" action="read" item="{other}"
        Button "Delete forever" action="archive" item="{wipe}"
    }
}
</view>
"#;

#[test]
fn a_button_its_row_has_no_room_for_takes_neither_focus_nor_enter() {
    let scratch = Scratch::new("no-room");
    for width in 18..50 {
        let mut desk = desk("drawer", scratch.at(), NARROW, &buttons());
        desk.driven.attach.model.dock_width = Some(width);
        desk.driven.frame();
        let slot = desk.slot;
        let targets = desk.driven.attach.model.hits.iter().filter(|(_, hit)| {
            matches!(hit, WorkspaceHit::Extension(ExtensionHit {
                slot: of,
                hit: ViewHit::Node { act: NodeAct::Press, .. },
            }) if *of == slot)
        });
        let targets = targets.count();
        desk.click("the top");
        for _ in 0..3 {
            desk.key("tab");
            assert_eq!(desk.lit().is_some(), targets > 0, "{width}");
            let before = desk.ran().len();
            desk.key("enter");
            assert_eq!(
                desk.ran().len() - before,
                usize::from(targets > 0),
                "{width}"
            );
        }
        let ran = desk.ran();
        assert_eq!(ran.contains(&"wipe".to_owned()), targets > 1, "{width}");
        let _ = std::fs::remove_dir_all(&scratch.0);
    }
}

#[test]
fn a_paste_goes_where_a_letter_does() {
    for slot in ["overlay", "view", "drawer"] {
        let scratch = Scratch::new("paste");
        let mut desk = desk(slot, scratch.at(), FIELD_OF_A_LETTER, &mail(1));
        desk.click("Filter");
        desk.key("q");
        desk.driven.attach.model.action_index = Some(super::ActionIndexOverlay {
            scopes: vec![uze_keys::Scope::Global],
            offered: Vec::new(),
            filter: String::new(),
            selected: 0,
            grabbed: false,
        });
        desk.driven.frame();
        desk.key("b");
        desk.paste("cd\nef");
        let index = desk.driven.attach.model.action_index.take().unwrap();
        assert_eq!(index.filter, "bcd", "{slot}: the index is over it");
        desk.driven.frame();
        desk.key("g");
        desk.paste("h");
        assert_eq!(desk.held("who"), "q", "{slot}: the index took the keys");
        desk.typed();

        desk.click("the top");
        desk.key("tab");
        desk.key("enter");
        desk.key("i");
        desk.paste("j");
        assert_eq!(desk.held("who"), "qij", "{slot}");
        assert_eq!(desk.typed(), "", "{slot}");
    }
}

/// The pane is behind the space's overview, and hears neither.
#[test]
fn a_paste_over_the_overview_goes_to_no_pane() {
    let scratch = Scratch::new("paste-overview");
    let mut desk = desk("drawer", scratch.at(), FIELD_OF_A_LETTER, &mail(1));
    desk.driven.attach.toggle_space_overview();
    desk.driven.frame();
    desk.key("x");
    desk.paste("pq");
    assert_eq!(desk.typed(), "");
    desk.driven.attach.toggle_space_overview();
    desk.driven.frame();
    desk.paste("pq");
    assert_eq!(desk.typed(), "pq");
}

/// The inspector beside a view has the keys once it is opened: the view
/// stands on nothing and is typed into no more.
#[test]
fn the_inspector_takes_the_keys_from_the_view_beside_it() {
    let scratch = Scratch::new("inspector");
    let data = json!({ "once": { "subject": "once" } });
    let mut desk = desk("view", scratch.at(), CONTROLS_AND_A_FIELD, &data);
    desk.key("tab");
    assert!(desk.lit().is_some());
    desk.key("i");
    assert!(desk.driven.attach.model.inspector_holds_keys());
    assert_eq!(desk.lit(), None);
    desk.key("esc");
    desk.click("Filter");
    desk.key("a");
    let model = &mut desk.driven.attach.model;
    model.inspecting = true;
    model.inspector.keys = true;
    model.dirty = true;
    desk.driven.frame();
    desk.key("b");
    assert_eq!(desk.held("who"), "a");
    assert!(!desk.typing());
}

const CONTROLS_AND_A_FIELD: &str = r#"<view>
Stack {
    Button "Once" action="archive" item="{once}"
    Field id="who" placeholder="Filter"
}
</view>
"#;

const TWO_FIELDS: &str = r#"<view>
Stack {
    Text "the top"
    Field id="who" placeholder="Filter"
    Field id="what" placeholder="Subject"
}
</view>
"#;

/// Another tab is in front the moment the session says so, before any key
/// is pressed or frame drawn: a paste then is its pane's.
#[test]
fn a_drawer_behind_another_tab_takes_nothing_typed() {
    let scratch = Scratch::new("other-tab");
    let mut desk = desk("drawer", scratch.at(), TWO_FIELDS, &json!({}));
    desk.click("Filter");
    assert!(desk.driven.attach.model.drawer_typing());
    let other = tab_called(&desk, "Agent two");
    // The person asked for it, and the session answers.
    desk.key_before_the_frame("alt+down");
    select_tab(&mut desk.driven.attach.model, other);
    assert!(!desk.driven.attach.model.drawer_typing());
    desk.driven.paste("for the other");
    assert_eq!(desk.held("who"), "");
    assert_eq!(desk.typed(), "for the other");
}

pub(super) fn tab_called(desk: &Desk<'_>, label: &str) -> super::TabId {
    let mut tabs = desk.driven.attach.model.tabs();
    tabs.find(|tab| tab.label == label).expect("the tab").id
}

/// A session that says another tab is in front, and then the first again,
/// ends the typing for good, whichever of the two ways it says it.
#[test]
fn a_tab_that_came_to_the_front_and_went_ends_the_typing() {
    for whole in [true, false] {
        let scratch = Scratch::new("there-and-back");
        let mut desk = desk("drawer", scratch.at(), TWO_FIELDS, &json!({}));
        desk.click("Filter");
        desk.key("a");
        let (first, other) = (
            tab_called(&desk, "Agent one"),
            tab_called(&desk, "Agent two"),
        );
        for tab in [other, first] {
            let driven = &mut desk.driven;
            let before = driven.attach.model.session.clone().expect("a session");
            select_tab(&mut driven.attach.model, tab);
            let session = driven.attach.model.session.replace(before);
            let session = session.expect("a session");
            let event = match whole {
                true => super::ClientEvent::Snapshot { session },
                false => super::ClientEvent::SessionUpdated { session },
            };
            driven.attach.model.apply(event, &identities_fixture());
        }
        desk.driven.frame();
        assert!(!desk.driven.attach.model.drawer_focused(), "{whole}");
        desk.key("b");
        assert_eq!(desk.typed(), "", "{whole}: nobody asked for the other");
        desk.key("esc");
        desk.key("c");
        assert_eq!(desk.typed(), "c", "{whole}");
        assert!(!desk.held("who").contains(['b', 'c']), "{whole}");
    }
}

/// Every key that is a field's own is the drawer's while it is typed into,
/// each doing what it does in a field, and none of them reaches the agent.
#[test]
fn what_edits_a_drawers_field_never_reaches_the_agent() {
    let scratch = Scratch::new("edits");
    let mut desk = desk("drawer", scratch.at(), TWO_FIELDS, &json!({}));
    desk.click("Filter");
    for key in [
        "left", "right", "up", "down", "home", "end", "pageup", "pagedown", "delete",
    ] {
        desk.key(key);
        assert_eq!(desk.typed(), "", "{key}");
        assert!(desk.driven.attach.model.drawer_typing(), "{key}");
    }
    desk.key("a");
    desk.key("tab");
    desk.key("b");
    desk.key("shift+tab");
    desk.key("c");
    assert_eq!(
        (desk.held("who"), desk.held("what")),
        ("ac".into(), "b".into())
    );
    desk.key("enter");
    assert!(!desk.typing(), "done with the field");
    assert_eq!(desk.typed(), "", "and no prompt was sent");
}

#[test]
fn the_keys_of_a_field_move_between_a_views_fields_both_ways() {
    for slot in ["view", "overlay"] {
        let scratch = Scratch::new("both-ways");
        let mut desk = desk(slot, scratch.at(), TWO_FIELDS, &json!({}));
        desk.click("Filter");
        for key in ["a", "tab", "b", "shift+tab", "c"] {
            desk.key(key);
        }
        let held = (desk.held("who"), desk.held("what"));
        assert_eq!(held, ("ac".into(), "b".into()), "{slot}");
    }
}

/// A form out of sight is brought there, its button whole, before Enter
/// sends it.
#[test]
fn a_form_past_the_edge_is_brought_into_sight_and_sent() {
    let form = FIELD_UNDER_A_LIST.replace(
        "Field id=\"who\" placeholder=\"Filter\"",
        "Form action=\"say\" submit=\"Comment\" { Field \"Text\" id=\"body\" placeholder=\"Say\"; }",
    );
    for slot in ["drawer", "view", "overlay"] {
        let scratch = Scratch::new("form-brought");
        let mut desk = desk(slot, scratch.at(), &form, &mail(60));
        desk.click("the top");
        assert!(!desk.shows(" comment"), "{slot}");
        // An overlay opens on its first row, and the form is after it all.
        desk.key("shift+tab");
        if slot == "overlay" {
            desk.key("shift+tab");
        }
        for _ in 0..3 {
            if desk.lit().is_none() {
                desk.key("shift+tab");
            }
        }
        assert_eq!(desk.lit().as_deref(), Some("comment"), "{slot}");
        desk.key("enter");
        assert_eq!(desk.ran().len(), 1, "{slot}");
    }
}

/// Under a head kept in sight, what the keys go back up to is shown below
/// it, never behind it.
#[test]
fn a_control_is_brought_out_from_under_a_head() {
    let view = r#"<view>
Text "the top" sticky=#true
Text "and under it" sticky=#true
Stack each="mail" { Button "Open {id}" action="archive" item="{.}"; }
</view>
"#;
    for slot in ["drawer", "view", "overlay"] {
        let scratch = Scratch::new("under-a-head");
        let mut desk = desk(slot, scratch.at(), view, &mail(40));
        desk.click("the top");
        for _ in 0..30 {
            desk.key("tab");
        }
        assert_eq!(desk.lit().as_deref(), Some("open m29"), "{slot}");
        for nth in (4..29).rev() {
            desk.key("shift+tab");
            assert_eq!(desk.lit(), Some(format!("open m{nth}")), "{slot}");
        }
        desk.key("enter");
        assert_eq!(desk.ran(), ["m4"], "{slot}: at once, being in sight");
    }
}

/// An overlay's own mark closes it, so its bar names Esc only for what no
/// mark does.
#[test]
fn an_overlays_bar_names_esc_only_while_it_is_typed_into() {
    let scratch = Scratch::new("overlay-bar");
    let mut desk = desk("overlay", scratch.at(), TWO_FIELDS, &json!({}));
    assert!(!desk.shows("esc"));
    desk.click("Filter");
    assert!(desk.shows("esc stop typing"));
    desk.key("esc");
    assert!(!desk.shows("esc"));
}

/// The edge a drawer has toward the pane says which of the two takes the
/// next letter, by its weight, and no cell moves for it.
#[test]
fn a_drawer_typed_into_is_drawn_by_a_heavy_edge() {
    use ratatui::symbols::line::{THICK_VERTICAL, VERTICAL};
    for (theme, palette) in [
        ("uze", uze_theme::default_theme().clone()),
        ("light", uze_theme::builtin("light").unwrap().clone()),
    ] {
        uze_theme::with_active(palette, || {
            let scratch = Scratch::new("edge");
            let mut desk = desk("drawer", scratch.at(), TWO_FIELDS, &json!({}));
            let edge = |desk: &mut Desk<'_>| {
                let model = &mut desk.driven.attach.model;
                let card = model.dock_drawn.get().unwrap();
                let buffer = frame_buffer_at(model, desk.driven.area);
                let cell = &buffer[(card.right() - 1, card.y + 5)];
                let accent = crate::ui::theme::color(uze_theme::Token::Accent);
                (cell.symbol().to_owned(), cell.fg == accent)
            };
            let field = on_screen(&mut desk.driven, "Filter");
            assert_eq!(edge(&mut desk), (VERTICAL.into(), false), "{theme}");
            desk.click("the top");
            assert_eq!(edge(&mut desk), (VERTICAL.into(), true), "{theme}");
            desk.key("tab");
            assert_eq!(edge(&mut desk), (VERTICAL.into(), true), "{theme}: focused");
            desk.key("enter");
            assert_eq!(
                edge(&mut desk),
                (THICK_VERTICAL.into(), true),
                "{theme}: typed into"
            );
            desk.key("x");
            assert_eq!(
                on_screen(&mut desk.driven, " x").map(|at| at.1),
                field.map(|at| at.1)
            );
            desk.key("esc");
            assert_eq!(edge(&mut desk), (VERTICAL.into(), true), "{theme}");
            desk.key("x");
            assert_eq!(edge(&mut desk), (VERTICAL.into(), false), "{theme}");
        });
    }
}

/// Under something asked or told, neither a letter nor a paste reaches what
/// is behind it, and neither does once it is answered.
#[test]
fn nothing_typed_reaches_a_field_under_something_else() {
    use super::{RenameBuffer, RenameTarget};
    type Raise = fn(&mut WorkspaceModel);
    let over: [(&str, Raise, bool); 3] = [
        (
            "release notes",
            |model| {
                let notes = crate::ui::release_notes::ReleaseNotesModal::opening("1.0.0");
                model.release_notes = Some(notes);
            },
            true,
        ),
        (
            "status",
            |model| model.status_catalog = Some(Rect::new(4, 4, 30, 8)),
            true,
        ),
        (
            "rename",
            |model| {
                let tab = model.selected_tab().unwrap();
                model.renaming = Some((RenameTarget::Tab(tab), RenameBuffer::default()));
            },
            false,
        ),
    ];
    for slot in ["overlay", "view", "drawer"] {
        for (named, raise, above_an_overlay) in &over {
            if slot == "overlay" && !above_an_overlay {
                continue;
            }
            let scratch = Scratch::new("under");
            let mut desk = desk(slot, scratch.at(), TWO_FIELDS, &json!({}));
            desk.click("Filter");
            desk.key("a");
            raise(&mut desk.driven.attach.model);
            desk.driven.attach.model.dirty = true;
            desk.driven.frame();
            desk.paste("b");
            desk.key("c");
            let model = &mut desk.driven.attach.model;
            model.release_notes = None;
            model.status_catalog = None;
            model.renaming = None;
            desk.key("d");
            desk.paste("e");
            assert_eq!(desk.held("who"), "a", "{slot} under {named}");
            let pane = desk.typed();
            assert_eq!(pane, if slot == "drawer" { "de" } else { "" }, "{named}");
        }
    }
}

/// What stands over everything lets no text through to what is under it.
#[test]
fn a_name_edited_under_a_notice_takes_no_paste() {
    use super::{RenameBuffer, RenameTarget};
    let scratch = Scratch::new("under-a-notice");
    let mut desk = desk("drawer", scratch.at(), TWO_FIELDS, &json!({}));
    let model = &mut desk.driven.attach.model;
    let tab = model.selected_tab().unwrap();
    model.renaming = Some((RenameTarget::Tab(tab), RenameBuffer::default()));
    model.status_catalog = Some(Rect::new(4, 4, 30, 8));
    desk.paste("under");
    desk.driven.attach.model.status_catalog = None;
    desk.paste("over");
    let renaming = desk.driven.attach.model.renaming.as_ref();
    assert_eq!(renaming.unwrap().1.text(), "over");
}
