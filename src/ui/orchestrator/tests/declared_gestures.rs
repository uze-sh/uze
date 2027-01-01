//! A plugin's drawer under the keyboard and the pointer, through the real
//! client: an installed extension compiled from its files, scrolled by
//! rows the frame drew, paged, chosen from by either hand, and hovered a
//! whole row at a time.

use super::support::*;
use super::{WorkspaceHit, WorkspaceModel};
use crossterm::event::{MouseButton, MouseEventKind};
use ratatui::layout::Rect;
use uze_extensions::ExtensionHit;
use uze_extensions::view::{NodeAct, ViewHit};
use uze_theme::Token;

pub(super) const MANIFEST: &str = r#"protocol 1
id "inbox"
name "Inbox"
description "What waits for the operator"

wants "clipboard"

surface "inbox" slot="drawer" view="inbox.uze" source="mail" title="Inbox"

source "mail" { fixture "fixtures/mail.json"; }

action "read" label="Read" on="inbox" { clipboard "{id}"; }
action "archive" label="Archive" on="inbox" { clipboard "archived {id}"; }
action "say" label="Say" on="inbox" { clipboard "said {form.body}"; with "form.body"; }
"#;

/// Three paragraphs that wrap to far more rows than the tree has nodes.
const LETTERS: &str = r#"<view>
Text each="letters" "{body}"
Text "the end of the letters"
</view>
"#;

/// Rows of several nodes each, two rows tall, one of them a button.
const MAIL: &str = r#"<view>
List id="mail" each="mail" action="read" {
    Stack {
        Row gap=1 {
            Text "{subject}" strong=#true grow=#true
            Button "Archive" action="archive" item="{.}"
        }
        Text "{from}" role="muted"
    }
}
</view>
"#;

fn letters() -> serde_json::Value {
    let letter = |nth: usize| {
        let words: Vec<String> = (0..160).map(|word| format!("w{nth}-{word}")).collect();
        serde_json::json!({ "body": words.join(" ") })
    };
    serde_json::json!({ "letters": [letter(0), letter(1), letter(2)] })
}

pub(super) fn mail(count: usize) -> serde_json::Value {
    let mail: Vec<serde_json::Value> = (0..count)
        .map(|nth| {
            serde_json::json!({
                "id": format!("m{nth}"),
                "subject": format!("Subject {nth}"),
                "from": format!("sender-{nth}@example.test"),
            })
        })
        .collect();
    serde_json::json!({ "mail": mail })
}

/// The extension drawing `view` over `data`, installed from a marketplace
/// in `root` and discovered as the workspace does.
fn hosting(
    root: &std::path::Path,
    home: &uze_application::UzeHome,
    view: &str,
    data: &serde_json::Value,
) -> WorkspaceModel {
    hosting_in("drawer", root, home, view, data)
}

/// [`hosting`], its surface in `slot`.
pub(super) fn hosting_in(
    slot: &str,
    root: &std::path::Path,
    home: &uze_application::UzeHome,
    view: &str,
    data: &serde_json::Value,
) -> WorkspaceModel {
    let declared = MANIFEST.replace("slot=\"drawer\"", &format!("slot=\"{slot}\""));
    hosting_declared(root, home, &declared, &[("inbox.uze", view)], data)
}

/// The extension `declared` says, drawing `views` over `data`.
pub(super) fn hosting_declared(
    root: &std::path::Path,
    home: &uze_application::UzeHome,
    declared: &str,
    views: &[(&str, &str)],
    data: &serde_json::Value,
) -> WorkspaceModel {
    // The keymap is the process's, and an extension's keys are kept in it by
    // its name: each test's is its own.
    static NTH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nth = NTH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let plugin = format!("post-{nth}");
    let written = root.join("written");
    let extension = written.join("extensions/inbox");
    std::fs::create_dir_all(extension.join("fixtures")).unwrap();
    std::fs::write(
        written.join("plugin.json"),
        format!(r#"{{ "name": "{plugin}", "version": "1.0.0", "description": "Mail." }}"#),
    )
    .unwrap();
    std::fs::write(extension.join("extension.kdl"), declared).unwrap();
    for (name, view) in views {
        std::fs::write(extension.join(name), view).unwrap();
    }
    std::fs::write(extension.join("fixtures/mail.json"), data.to_string()).unwrap();
    installed_from_a_market(root, home, &plugin, written);

    let (mut model, first, _second) = two_agents_with_shells();
    select_tab(&mut model, first);
    model.remembered.declared.discovered_at = Some(std::time::Instant::now());
    answered(
        &mut model,
        home,
        super::ExtensionJob::Discover(Default::default()),
    );
    for extension in model.remembered.declared.extensions.values() {
        assert!(extension.errors.is_empty(), "{:#?}", extension.errors);
    }
    model
}

/// The slot `surface` stands in.
pub(super) fn slot_of(model: &WorkspaceModel, surface: &str) -> u32 {
    model
        .remembered
        .declared
        .slots
        .iter()
        .find(|slot| slot.surface.id == surface)
        .expect("the surface is offered")
        .id
}

/// The drawer open 80 columns wide on a terminal `rows` tall.
struct Drawer<'a> {
    driven: Driven<'a>,
    slot: u32,
}

impl Drawer<'_> {
    fn open<'a>(
        model: WorkspaceModel,
        home: &'a uze_application::UzeHome,
        rows: u16,
    ) -> Drawer<'a> {
        let slot = model
            .declared_drawers()
            .next()
            .expect("the drawer is offered")
            .id;
        Drawer::open_at(slot, model, home, rows)
    }

    fn open_at<'a>(
        slot: u32,
        mut model: WorkspaceModel,
        home: &'a uze_application::UzeHome,
        rows: u16,
    ) -> Drawer<'a> {
        model.dock_width = Some(80);
        model.toggle_drawer(slot, Rect::new(0, 0, 200, 60));
        let mut driven = driven(model, home);
        driven.area = Rect::new(0, 0, 200, rows);
        driven.frame();
        Drawer { driven, slot }
    }

    /// What stands inside the drawer's frame.
    fn room(&self) -> Rect {
        let card = self
            .driven
            .attach
            .model
            .dock_drawn
            .get()
            .expect("the drawer is drawn");
        let gap = crate::ui::widget::drawer::DOCKED_GAP;
        Rect::new(
            card.x + gap + 1,
            card.y + 1,
            card.width - gap - 2,
            card.height - 2,
        )
    }

    fn buffer(&mut self) -> ratatui::buffer::Buffer {
        frame_buffer_at(&mut self.driven.attach.model, self.driven.area)
    }

    /// The drawer's rows as drawn, its frame left out.
    fn rows(&mut self) -> Vec<String> {
        let room = self.room();
        let buffer = self.buffer();
        (room.top()..room.bottom())
            .map(|y| {
                (room.left()..room.right())
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }

    fn wheel(&mut self, kind: MouseEventKind, notches: usize) {
        let room = self.room();
        for _ in 0..notches {
            self.driven.mouse(room.x + 4, room.y + 4, kind);
            self.driven.frame();
        }
    }

    fn key(&mut self, name: &str) {
        self.driven
            .press_key(key_event(uze_keys::Chord::parse(name).unwrap()));
        self.driven.frame();
    }

    /// Where `text` is drawn in the drawer.
    fn at(&mut self, text: &str) -> (u16, u16) {
        let room = self.room();
        let rows = self.rows();
        let (y, x) = rows
            .iter()
            .enumerate()
            .find_map(|(y, row)| Some((y, row[..row.find(text)?].chars().count())))
            .unwrap_or_else(|| panic!("{text} is not drawn: {rows:#?}"));
        (room.x + x as u16, room.y + y as u16)
    }

    fn hit(&self, wanted: ViewHit) -> bool {
        self.driven.attach.model.hits.iter().any(|(_, hit)| {
            *hit == WorkspaceHit::Extension(ExtensionHit {
                slot: self.slot,
                hit: wanted,
            })
        })
    }

    /// The actions it recorded, each with the item it was handed.
    fn recorded(&self) -> Vec<(String, String)> {
        let model = &self.driven.attach.model;
        let owner = &model.remembered.declared.slot(self.slot).unwrap().owner;
        model
            .remembered
            .declared
            .engine(owner)
            .and_then(|engine| engine.declared())
            .expect("a declared engine")
            .recorded()
            .iter()
            .map(|recorded| {
                (
                    recorded.action.clone(),
                    recorded.item["id"].as_str().unwrap_or_default().to_owned(),
                )
            })
            .collect()
    }
}

#[test]
fn a_long_wrapped_drawer_scrolls_to_its_last_row_and_stops_there() {
    let root = uze_testkit::temp::scratch("gestures-wrapped");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let model = hosting(&root, &home, LETTERS, &letters());
    let mut drawer = Drawer::open(model, &home, 20);
    assert!(drawer.hit(ViewHit::DragContentScrollbar), "it overflows");

    drawer.wheel(MouseEventKind::ScrollDown, 200);
    let end = drawer.rows();
    assert!(
        end.iter().any(|row| row.contains("the end of the letters")),
        "{end:#?}"
    );

    // Nothing was scrolled past the end, so the first notch back moves.
    drawer.wheel(MouseEventKind::ScrollUp, 1);
    assert_ne!(drawer.rows(), end, "one notch up moves a row at once");
    drawer.wheel(MouseEventKind::ScrollDown, 1);
    assert_eq!(drawer.rows(), end, "and one down is the end again");
    let _ = std::fs::remove_dir_all(root);
}

/// The other way the count of nodes was wrong: a list of rows made of many
/// nodes each has fewer rows than nodes, and was scrolled past its end.
#[test]
fn a_list_of_many_nodes_a_row_is_not_scrolled_past_its_last_row() {
    let root = uze_testkit::temp::scratch("gestures-nodes");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let model = hosting(&root, &home, MAIL, &mail(20));
    let mut drawer = Drawer::open(model, &home, 20);
    drawer.wheel(MouseEventKind::ScrollDown, 200);
    let end = drawer.rows();
    assert!(
        end.iter().any(|row| row.contains("sender-19@example.test")),
        "{end:#?}"
    );
    drawer.wheel(MouseEventKind::ScrollUp, 1);
    assert_ne!(drawer.rows(), end, "one notch up moves a row at once");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_page_keys_move_a_drawer_by_what_it_shows_less_one_row() {
    let root = uze_testkit::temp::scratch("gestures-page");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let model = hosting(&root, &home, MAIL, &mail(30));
    let mut drawer = Drawer::open(model, &home, 20);
    // The keys are the drawer's once it is clicked in.
    let (x, y) = drawer.at("Inbox");
    drawer.driven.press(x, y);
    drawer.driven.frame();

    let content = |rows: Vec<String>| -> Vec<String> {
        rows.into_iter()
            .skip(1)
            .filter(|row| !row.is_empty())
            .collect()
    };
    let top = content(drawer.rows());
    drawer.key("pagedown");
    let second = content(drawer.rows());
    assert_eq!(
        second.first(),
        top.last(),
        "the last row shown is the first of the next page"
    );
    drawer.key("pageup");
    assert_eq!(content(drawer.rows()), top, "and a page back is the top");

    for _ in 0..20 {
        drawer.key("pagedown");
    }
    let end = content(drawer.rows());
    assert!(
        end.last()
            .is_some_and(|row| row.contains("sender-29@example.test")),
        "{end:#?}"
    );
    drawer.key("pageup");
    assert_eq!(
        content(drawer.rows()).last(),
        end.first(),
        "a page up from the end moves a whole page"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn enter_on_the_chosen_row_does_what_a_click_on_it_does_once() {
    let root = uze_testkit::temp::scratch("gestures-enter");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let model = hosting(&root, &home, MAIL, &mail(3));
    let mut drawer = Drawer::open(model, &home, 20);
    let (x, y) = drawer.at("Inbox");
    drawer.driven.press(x, y);
    drawer.driven.frame();

    drawer.key("enter");
    assert!(drawer.recorded().is_empty(), "no row is chosen yet");
    drawer.key("down");
    drawer.key("down");
    drawer.key("enter");
    let read = ("read".to_owned(), "m1".to_owned());
    assert_eq!(drawer.recorded(), std::slice::from_ref(&read));
    assert_eq!(drawer.driven.attach.model.clipboard.as_deref(), Some("m1"));

    let (x, y) = drawer.at("Subject 1");
    drawer.driven.press(x, y);
    drawer.driven.frame();
    assert_eq!(drawer.recorded(), [read.clone(), read], "as the click does");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_row_reads_as_hovered_whole_while_the_pointer_is_on_a_button_in_it() {
    let root = uze_testkit::temp::scratch("gestures-hover");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let model = hosting(&root, &home, MAIL, &mail(3));
    let mut drawer = Drawer::open(model, &home, 20);
    let (_, y) = drawer.at("Subject 1");
    let (button, _) = drawer.at("archive");
    drawer.driven.mouse(button, y, MouseEventKind::Moved);
    drawer.driven.frame();
    assert!(
        matches!(
            drawer.driven.attach.model.hovered,
            Some(WorkspaceHit::Extension(ExtensionHit {
                hit: ViewHit::Node {
                    act: NodeAct::Press,
                    ..
                },
                ..
            }))
        ),
        "the pointer is on the button"
    );
    let buffer = drawer.buffer();
    let hover = crate::ui::theme::color(Token::SurfaceHover);
    let (subject, _) = drawer.at("Subject 1");
    let (sender, below) = drawer.at("sender-1@");
    assert_eq!(below, y + 1, "a row two rows tall");
    assert_eq!(buffer[(subject, y)].bg, hover, "beside the button");
    assert_eq!(buffer[(sender, below)].bg, hover, "and on its second row");
    let (other, above) = drawer.at("Subject 0");
    assert_ne!(buffer[(other, above)].bg, hover, "and no other row");
    let _ = std::fs::remove_dir_all(root);
}

/// A picker opens on its first row, so Enter chooses it at once while it is
/// drawn; its page keys read it through as a drawer's do.
#[test]
fn an_overlay_answers_the_page_keys_and_enter() {
    let root = uze_testkit::temp::scratch("gestures-overlay");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut model = hosting_in("overlay", &root, &home, MAIL, &mail(30));
    let slot = slot_of(&model, "inbox");
    model.open_overlay(slot);
    let mut driven = driven(model, &home).on_a_roomy_terminal();
    driven.frame();
    let shows = |driven: &mut Driven<'_>, wanted: &str| {
        let area = driven.area;
        frame_rows_at(&mut driven.attach.model, area)
            .iter()
            .any(|row| row.contains(wanted))
    };
    let key = |driven: &mut Driven<'_>, name: &str| {
        driven.press_key(key_event(uze_keys::Chord::parse(name).unwrap()));
        driven.frame();
    };
    assert!(shows(&mut driven, "Subject 0 "));
    key(&mut driven, "pagedown");
    assert!(!shows(&mut driven, "Subject 0 "));
    for _ in 0..20 {
        key(&mut driven, "pagedown");
    }
    assert!(shows(&mut driven, "sender-29@example.test"));
    key(&mut driven, "enter");
    assert_eq!(
        driven.attach.model.clipboard, None,
        "never on a row nobody sees"
    );
    assert!(shows(&mut driven, "Subject 0 "), "but it is brought back");
    key(&mut driven, "enter");
    assert_eq!(driven.attach.model.clipboard.as_deref(), Some("m0"));
    let _ = std::fs::remove_dir_all(root);
}

/// What the client wrote to the agent's pane since it was last asked.
pub(super) fn typed(driven: &mut Driven<'_>) -> String {
    let bytes = driven
        .sent()
        .into_iter()
        .filter_map(|request| match request {
            crate::ui::orchestrator::ClientRequest::Input { bytes, .. } => Some(bytes),
            _ => None,
        })
        .flatten()
        .collect();
    String::from_utf8(bytes).unwrap()
}

/// A click in a docked drawer lends it the keys; typing to the agent takes
/// them back, so the Enter that sends the prompt is the agent's too.
#[test]
fn typing_to_the_agent_takes_back_the_keys_a_drawer_was_lent() {
    let root = uze_testkit::temp::scratch("gestures-lent");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut model = hosting(&root, &home, MAIL, &mail(3));
    let pane = model.focused_pane();
    let agent = super::render::blank_pane(pane, 80, 24);
    model.panes.insert(pane, agent);
    let mut drawer = Drawer::open(model, &home, 20);
    let (x, y) = drawer.at("Subject 1");
    drawer.driven.press(x, y);
    drawer.driven.frame();
    let read = ("read".to_owned(), "m1".to_owned());
    assert_eq!(drawer.recorded(), std::slice::from_ref(&read));
    let _ = drawer.driven.sent();

    drawer.key("enter");
    assert_eq!(typed(&mut drawer.driven), "", "nothing was typed yet");
    assert_eq!(drawer.recorded(), [read.clone(), read.clone()]);

    for key in ["h", "i", "space", "u", "enter"] {
        drawer.key(key);
    }
    assert_eq!(typed(&mut drawer.driven), "hi u\r", "the prompt was sent");
    assert_eq!(drawer.recorded().len(), 2, "and the row did not fire");
    assert!(
        drawer.rows().iter().any(|row| row.contains("Subject 1")),
        "the drawer stays open beside it"
    );

    // A click lends them again, and a paste is typing too.
    drawer.driven.press(x, y);
    drawer.driven.frame();
    let fired = drawer.recorded().len();
    let _ = drawer.driven.sent();
    drawer.driven.paste("pasted");
    drawer.key("enter");
    assert_eq!(typed(&mut drawer.driven), "pasted\r");
    assert_eq!(drawer.recorded().len(), fired);
    let _ = std::fs::remove_dir_all(root);
}

/// The same beside a view typed into rather than the agent: the keys go
/// back to it, and its field takes them once it is opened again.
#[test]
fn typing_in_the_view_beside_a_drawer_takes_back_the_keys_it_was_lent() {
    let root = uze_testkit::temp::scratch("gestures-lent-view");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let declared = MANIFEST.replace(
        "source \"mail\" {",
        "surface \"note\" slot=\"view\" view=\"note.uze\" source=\"mail\" title=\"Note\"\n\nsource \"mail\" {",
    );
    let note = "<view>\nField \"Say\" id=\"said\"\n</view>\n";
    let views = [("inbox.uze", MAIL), ("note.uze", note)];
    let mut model = hosting_declared(&root, &home, &declared, &views, &mail(3));
    let beside = slot_of(&model, "note");
    super::open_surface(&mut model, beside);
    let mut drawer = Drawer::open(model, &home, 20);
    let field = drawer.driven.hit(|hit| {
        matches!(
            hit,
            WorkspaceHit::Extension(ExtensionHit {
                hit: ViewHit::Node {
                    act: NodeAct::Edit,
                    ..
                },
                ..
            })
        )
    });
    drawer.driven.press(field.x, field.y);
    drawer.driven.frame();
    let mut fired = 0;
    for typed in ["a", "paste"] {
        drawer.key("y");
        let (x, y) = drawer.at("Subject 1");
        drawer.driven.press(x, y);
        drawer.driven.frame();
        fired += 1;
        assert_eq!(drawer.recorded().len(), fired);
        match typed {
            "paste" => drawer.driven.paste("z"),
            letter => drawer.key(letter),
        }
        drawer.key("enter");
        assert_eq!(drawer.recorded().len(), fired, "Enter is the view's");
        drawer.driven.press(field.x, field.y);
        drawer.driven.frame();
        let area = drawer.driven.area;
        let rows = frame_rows_at(&mut drawer.driven.attach.model, area);
        let held = " y".to_owned() + &"y".repeat(fired - 1);
        let shown = |row: &String| row.contains(&held) && !row.contains(&(held.clone() + "y"));
        assert!(rows.iter().any(shown), "{rows:#?}");
    }
    let _ = std::fs::remove_dir_all(root);
}

/// The arrows walk the thirty rows with the chosen one drawn whole at every
/// step, down to the last and back to the first.
fn walks_in_sight(driven: &mut Driven<'_>) {
    const LAST: usize = 29;
    let mut walk = |name: &str, row: usize| {
        driven.press_key(key_event(uze_keys::Chord::parse(name).unwrap()));
        let area = driven.area;
        let drawn = frame_rows_at(&mut driven.attach.model, area);
        for wanted in [format!("Subject {row} "), format!("sender-{row}@")] {
            assert!(
                drawn.iter().any(|line| line.contains(&wanted)),
                "{wanted:?} is out of sight after {name}: {drawn:#?}"
            );
        }
        drawn
    };
    // With no row chosen, and with the first one, up is the first.
    let first = walk("up", 0);
    assert!(
        !first
            .iter()
            .any(|line| line.contains(&format!("Subject {LAST} "))),
        "the list is longer than its room"
    );
    for row in 1..=LAST {
        walk("down", row);
    }
    let end = walk("down", LAST);
    let above = walk("up", LAST - 1);
    assert_eq!(above, end, "a row in sight already moves nothing");
    for row in (0..LAST - 1).rev() {
        walk("up", row);
    }
}

#[test]
fn the_arrows_keep_the_chosen_row_of_a_drawer_in_sight() {
    let root = uze_testkit::temp::scratch("gestures-sight-drawer");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let model = hosting(&root, &home, MAIL, &mail(30));
    let mut drawer = Drawer::open(model, &home, 20);
    let (x, y) = drawer.at("Inbox");
    drawer.driven.press(x, y);
    walks_in_sight(&mut drawer.driven);

    // The wheel leaves the choice behind, and only the next arrow goes
    // back to it.
    drawer.wheel(MouseEventKind::ScrollDown, 40);
    let away = drawer.rows();
    assert!(!away.iter().any(|row| row.contains("Subject 1 ")));
    assert_eq!(drawer.rows(), away, "a frame alone brings nothing back");
    drawer.key("down");
    let back = drawer.rows();
    assert!(
        back.iter().any(|row| row.contains("Subject 1 ")),
        "{back:#?}"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_arrows_keep_the_chosen_row_of_a_view_in_sight() {
    let root = uze_testkit::temp::scratch("gestures-sight-view");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut model = hosting_in("view", &root, &home, MAIL, &mail(30));
    let slot = slot_of(&model, "inbox");
    super::open_surface(&mut model, slot);
    let mut driven = driven(model, &home).on_a_roomy_terminal();
    driven.frame();
    walks_in_sight(&mut driven);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_arrows_keep_the_chosen_row_of_an_overlay_in_sight() {
    let root = uze_testkit::temp::scratch("gestures-sight-overlay");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut model = hosting_in("overlay", &root, &home, MAIL, &mail(30));
    let slot = slot_of(&model, "inbox");
    model.open_overlay(slot);
    let mut driven = driven(model, &home).on_a_roomy_terminal();
    driven.frame();
    walks_in_sight(&mut driven);
    let _ = std::fs::remove_dir_all(root);
}

/// The letters in the pane, taller than it, and the mail over them.
fn mail_over_letters<'a>(
    root: &std::path::Path,
    home: &'a uze_application::UzeHome,
    count: usize,
) -> Driven<'a> {
    let declared = MANIFEST
        .replace("slot=\"drawer\"", "slot=\"overlay\"")
        .replace(
            "source \"mail\" {",
            "surface \"letters\" slot=\"view\" view=\"letters.uze\" source=\"mail\" title=\"Letters\"\n\nsource \"mail\" {",
        );
    let mut data = mail(count);
    data["letters"] = letters()["letters"].take();
    let views = [("inbox.uze", MAIL), ("letters.uze", LETTERS)];
    let mut model = hosting_declared(root, home, &declared, &views, &data);
    let (behind, over) = (slot_of(&model, "letters"), slot_of(&model, "inbox"));
    super::open_surface(&mut model, behind);
    model.open_overlay(over);
    let mut driven = driven(model, home).on_a_roomy_terminal();
    driven.frame();
    driven
}

/// Every row of the frame, apart: what the overlay's card covers, and what
/// shows around it.
fn over_and_behind(driven: &mut Driven<'_>) -> (Vec<String>, Vec<String>) {
    let area = driven.area;
    let card = super::render::overlay_card(area);
    let buffer = frame_buffer_at(&mut driven.attach.model, area);
    let rows = |inside: bool| {
        (area.top()..area.bottom())
            .map(|y| {
                (area.left()..area.right())
                    .filter(|x| card.contains((*x, y).into()) == inside)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect()
            })
            .collect()
    };
    (rows(true), rows(false))
}

#[test]
fn the_wheel_over_an_overlay_scrolls_it_and_nothing_behind_it() {
    let root = uze_testkit::temp::scratch("gestures-wheel-overlay");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut driven = mail_over_letters(&root, &home, 30);
    let card = super::render::overlay_card(driven.area);
    let (x, y) = (card.x + card.width / 2, card.y + card.height / 2);
    let (_, behind) = over_and_behind(&mut driven);
    assert!(behind.iter().any(|row| row.contains("w0-0")), "{behind:#?}");

    for _ in 0..80 {
        driven.mouse(x, y, MouseEventKind::ScrollDown);
        driven.frame();
    }
    let (over, still) = over_and_behind(&mut driven);
    assert_eq!(still, behind, "what is behind did not move");
    assert!(
        over.iter().any(|row| row.contains("sender-29@")),
        "{over:#?}"
    );

    // Beside the card the wheel is neither's.
    driven.mouse(card.x - 2, y, MouseEventKind::ScrollUp);
    driven.frame();
    assert_eq!(over_and_behind(&mut driven), (over, behind));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn an_overlay_with_nowhere_to_scroll_swallows_the_wheel() {
    let root = uze_testkit::temp::scratch("gestures-wheel-short");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut driven = mail_over_letters(&root, &home, 2);
    let card = super::render::overlay_card(driven.area);
    let (x, y) = (card.x + card.width / 2, card.y + card.height / 2);
    let before = over_and_behind(&mut driven);
    for _ in 0..5 {
        driven.mouse(x, y, MouseEventKind::ScrollDown);
        driven.frame();
    }
    assert_eq!(over_and_behind(&mut driven), before);
    let _ = std::fs::remove_dir_all(root);
}

/// The drawer over three rows, its second pressed and the keys lent, beside
/// the first of two agents, whose pane is drawn.
fn lent<'a>(root: &std::path::Path, home: &'a uze_application::UzeHome) -> Drawer<'a> {
    let mut model = hosting(root, home, MAIL, &mail(3));
    let pane = model.focused_pane();
    let agent = super::render::blank_pane(pane, 80, 24);
    model.panes.insert(pane, agent);
    let mut drawer = Drawer::open(model, home, 30);
    press_the_second_row(&mut drawer);
    assert_eq!(drawer.recorded().len(), 1);
    assert!(drawer.driven.attach.model.drawer_focused(), "lent");
    drawer
}

fn press_the_second_row(drawer: &mut Drawer<'_>) {
    let (x, y) = drawer.at("Subject 1");
    drawer.driven.press(x, y);
    drawer.driven.frame();
    let _ = drawer.driven.sent();
}

/// Another agent stepped to, before the server says it is in front and
/// after: neither way does Enter act on the row left behind.
#[test]
fn stepping_to_another_agent_takes_back_the_keys_a_drawer_was_lent() {
    let root = uze_testkit::temp::scratch("gestures-lent-step");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut drawer = lent(&root, &home);
    drawer.key("alt+down");
    assert!(
        drawer.driven.sent().iter().any(|request| matches!(
            request,
            crate::ui::orchestrator::ClientRequest::SelectTab { .. }
        )),
        "the agent was asked for"
    );
    drawer.key("enter");
    assert_eq!(typed(&mut drawer.driven), "\r", "the pane's");
    assert_eq!(drawer.recorded().len(), 1, "the row did not fire");

    press_the_second_row(&mut drawer);
    let fired = drawer.recorded().len();
    let second = drawer
        .driven
        .attach
        .model
        .tabs()
        .find(|tab| tab.label == "Agent two")
        .expect("the second agent")
        .id;
    select_tab(&mut drawer.driven.attach.model, second);
    drawer.key("enter");
    assert_eq!(typed(&mut drawer.driven), "\r", "whoever brought it there");
    assert_eq!(drawer.recorded().len(), fired);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_surface_opened_by_its_key_takes_back_the_keys_a_drawer_was_lent() {
    let root = uze_testkit::temp::scratch("gestures-lent-surface");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut drawer = lent(&root, &home);
    drawer.key("alt+o");
    assert!(drawer.driven.attach.model.space_overview.is_some());
    for key in ["enter", "down", "tab", "pagedown"] {
        drawer.key(key);
    }
    assert_eq!(drawer.recorded().len(), 1, "the overview's keys");
    drawer.key("esc");
    assert!(
        drawer.driven.attach.model.open_drawer().is_some(),
        "and its Esc: the drawer stays"
    );

    let door = uze_keys::active()
        .chord_for(uze_keys::Action::ToggleFiles, &[uze_keys::Scope::Surfaces])
        .expect("the files have a key");
    drawer.driven.attach.model.space_overview = None;
    drawer.driven.frame();
    press_the_second_row(&mut drawer);
    let fired = drawer.recorded().len();
    drawer.driven.press_key(key_event(door));
    drawer.driven.frame();
    assert!(drawer.driven.attach.model.open_slot.is_some(), "the files");
    drawer.key("enter");
    assert_eq!(drawer.recorded().len(), fired);
    assert_eq!(typed(&mut drawer.driven), "", "nor the pane behind them");
    let _ = std::fs::remove_dir_all(root);
}

/// A click in the drawer moves the focus there whatever the pane was typed
/// before it: a prompt left unsent, or one key its program took at once,
/// after which Enter would answer the question that program asks next.
#[test]
fn enter_after_a_click_in_the_drawer_never_reaches_the_pane() {
    for (typed_first, pressed) in [("hi", "Inbox"), ("1", "Subject 1"), ("q", "Subject 1")] {
        let root = uze_testkit::temp::scratch("gestures-lent-typed");
        let home = uze_application::UzeHome::at(root.join("uze"));
        let mut drawer = lent(&root, &home);
        for letter in typed_first.chars() {
            drawer.key(&letter.to_string());
        }
        assert_eq!(typed(&mut drawer.driven), typed_first);
        let (x, y) = drawer.at(pressed);
        drawer.driven.press(x, y);
        drawer.driven.frame();
        drawer.key("down");
        drawer.key("enter");
        assert_eq!(typed(&mut drawer.driven), "", "after {typed_first}");
        assert_eq!(
            drawer.recorded().last(),
            Some(&("read".to_owned(), "m2".to_owned())),
            "after {typed_first}"
        );
        let _ = std::fs::remove_dir_all(root);
    }
}

/// The colour of the hairline around the drawer's card, the same all along
/// its top.
fn hairline(drawer: &mut Drawer<'_>) -> ratatui::style::Color {
    let room = drawer.room();
    let buffer = drawer.buffer();
    let color = buffer[(room.x - 1, room.y - 1)].fg;
    assert_eq!(buffer[(room.x - 1, room.bottom())].fg, color, "its foot");
    color
}

#[test]
fn a_drawer_holding_the_keys_is_lit_and_one_beside_the_pane_is_not() {
    let root = uze_testkit::temp::scratch("gestures-lent-lit");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut drawer = lent(&root, &home);
    let lit = crate::ui::theme::color(Token::Accent);
    assert_eq!(hairline(&mut drawer), lit, "it holds them");

    drawer.driven.attach.model.dirty = false;
    drawer
        .driven
        .press_key(key_event(uze_keys::Chord::parse("h").unwrap()));
    assert!(drawer.driven.attach.model.dirty, "drawn again");
    assert_ne!(hairline(&mut drawer), lit, "typed: the pane's");

    drawer.driven.attach.model.dirty = false;
    let (x, y) = drawer.at("Inbox");
    drawer.driven.press(x, y);
    assert!(drawer.driven.attach.model.dirty, "drawn again");
    assert_eq!(hairline(&mut drawer), lit, "clicked: its own again");
    let _ = std::fs::remove_dir_all(root);
}

/// A terminal made too small for the open drawer: no longer drawn, it takes
/// neither the keys it was lent nor the Esc a floating one always takes.
#[test]
fn a_drawer_the_terminal_has_no_room_for_holds_no_key() {
    for place in ["", " side=\"bottom\" float=#true"] {
        let root = uze_testkit::temp::scratch("gestures-no-room");
        let home = uze_application::UzeHome::at(root.join("uze"));
        let declared = MANIFEST.replace("slot=\"drawer\"", &format!("slot=\"drawer\"{place}"));
        let mut model = hosting_declared(&root, &home, &declared, &[("inbox.uze", MAIL)], &mail(3));
        let pane = model.focused_pane();
        model
            .panes
            .insert(pane, super::render::blank_pane(pane, 80, 24));
        let mut drawer = Drawer::open(model, &home, 40);
        let (x, y) = drawer.at("Subject 1");
        drawer.driven.press(x, y);
        drawer.driven.frame();
        assert!(drawer.driven.attach.model.drawer_focused(), "lent{place}");
        let fired = drawer.recorded().len();
        let _ = drawer.driven.sent();

        drawer.driven.area = match place {
            "" => Rect::new(0, 0, 90, 40),
            _ => Rect::new(0, 0, 200, 10),
        };
        drawer.driven.frame();
        assert!(drawer.driven.attach.model.dock_drawn.get().is_none());
        for key in ["down", "enter", "esc"] {
            drawer.key(key);
        }
        assert!(typed(&mut drawer.driven).ends_with("\r\u{1b}"), "{place}");
        assert_eq!(drawer.recorded().len(), fired, "{place}");
        assert!(drawer.driven.attach.model.open_drawer().is_some());
        let _ = std::fs::remove_dir_all(root);
    }
}

/// The drawer beside the extension's own view: the view's `Clear` and a
/// press on the drawer's rows ask first.
/// `place` is what the drawer declares beside its slot.
fn beside_a_view_that_asks<'a>(
    place: &str,
    root: &std::path::Path,
    home: &'a uze_application::UzeHome,
) -> Drawer<'a> {
    let declared = MANIFEST
        .replace(
            "source \"mail\" {",
            "surface \"note\" slot=\"view\" view=\"note.uze\" source=\"mail\" title=\"Note\"\n\nsource \"mail\" {",
        )
        .replace("slot=\"drawer\"", &format!("slot=\"drawer\"{place}"))
        .replace(
            "label=\"Read\" on=\"inbox\"",
            "label=\"Read\" on=\"inbox\" confirm=\"Read {subject}?\"",
        )
        + "action \"clear\" label=\"Clear\" on=\"note\" confirm=\"Clear it all?\" { clipboard \"cleared\"; }\n";
    let note = "<view>\nButton \"Clear\" action=\"clear\"\n</view>\n";
    let views = [("inbox.uze", MAIL), ("note.uze", note)];
    let mut model = hosting_declared(root, home, &declared, &views, &mail(30));
    let beside = slot_of(&model, "note");
    super::open_surface(&mut model, beside);
    let mut drawer = Drawer::open(model, home, 30);
    drawer.driven.frame();
    drawer
}

/// Where `text` is drawn on the whole screen, first from the top.
pub(super) fn on_screen(driven: &mut Driven<'_>, text: &str) -> Option<(u16, u16)> {
    let area = driven.area;
    let rows = frame_rows_at(&mut driven.attach.model, area);
    rows.iter().enumerate().find_map(|(y, row)| {
        let x = row[..row.find(text)?].chars().count();
        Some((x as u16, y as u16))
    })
}

/// The space's "to check" card stands over the whole client: no key under
/// it, and no press on what it dims, reaches a drawer, which neither closes
/// nor takes the keys.
#[test]
fn a_drawer_under_the_spaces_card_answers_neither_a_key_nor_a_press() {
    for place in [" float=#true", ""] {
        let root = uze_testkit::temp::scratch("gestures-under-the-card");
        let home = uze_application::UzeHome::at(root.join("uze"));
        let declared = MANIFEST.replace("slot=\"drawer\"", &format!("slot=\"drawer\"{place}"));
        let model = hosting_declared(&root, &home, &declared, &[("inbox.uze", MAIL)], &mail(30));
        let mut drawer = Drawer::open(model, &home, 30);
        let row = drawer.at("Subject 0");
        drawer.driven.attach.toggle_space_overview();
        drawer.driven.attach.model.set_space_issues(true);
        drawer.driven.frame();
        assert!(
            on_screen(&mut drawer.driven, "To check").is_some(),
            "{place}"
        );

        drawer.key("esc");
        let model = &drawer.driven.attach.model;
        assert!(!model.shows_space_issues(), "{place}: esc is the card's");
        assert!(model.open_drawer().is_some(), "{place}: and only its");

        drawer.driven.attach.model.set_space_issues(true);
        drawer.driven.frame();
        drawer.driven.press(row.0, row.1);
        let model = &drawer.driven.attach.model;
        assert!(!model.drawer_focused(), "{place}: the keys are not lent");
        assert!(model.dock_lent.is_none(), "{place}");
        assert!(drawer.recorded().is_empty(), "{place}");
        let _ = std::fs::remove_dir_all(root);
    }
}

/// The wheel over a floating drawer is the drawer's, whatever it floats
/// over: the space's overview and a view of the pane stay where they were.
#[test]
fn the_wheel_over_a_floating_drawer_scrolls_it_and_nothing_under() {
    for over_the_overview in [true, false] {
        let root = uze_testkit::temp::scratch("gestures-wheel-floating");
        let home = uze_application::UzeHome::at(root.join("uze"));
        let mut drawer = beside_a_view_that_asks(" float=#true", &root, &home);
        if over_the_overview {
            drawer.driven.attach.toggle_space_overview();
            drawer.driven.frame();
            assert!(drawer.driven.attach.model.space_overview.is_some());
        }
        let first = drawer.at("Subject 0");
        let scrolls = |drawer: &Drawer<'_>| {
            let model = &drawer.driven.attach.model;
            let overview = model
                .space_overview
                .as_ref()
                .map(|overview| overview.scroll);
            (overview, model.navigator_scroll)
        };
        let before = scrolls(&drawer);
        for _ in 0..6 {
            let down = MouseEventKind::ScrollDown;
            drawer.driven.mouse(first.0, first.1, down);
        }
        assert_eq!(scrolls(&drawer), before, "{over_the_overview}");
        drawer.driven.frame();
        let gone = on_screen(&mut drawer.driven, "Subject 0 ").is_none();
        assert!(gone, "{over_the_overview}: the drawer scrolled");
        let _ = std::fs::remove_dir_all(root);
    }
}

/// A question the view in the pane asks is drawn over a scrim, and nothing
/// under it answers the pointer or keeps the keys: only its own answers do.
#[test]
fn nothing_under_a_question_the_view_asks_answers() {
    let root = uze_testkit::temp::scratch("gestures-view-asks");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut drawer = beside_a_view_that_asks("", &root, &home);
    let row = drawer.at("Subject 0");
    let sidebar = on_screen(&mut drawer.driven, "Agent two").expect("the other agent");
    let clear = on_screen(&mut drawer.driven, "clear").expect("the view's button");
    for drawn_between in [true, false] {
        let _ = drawer.driven.sent();
        drawer.driven.press(clear.0, clear.1);
        if drawn_between {
            drawer.driven.frame();
            assert!(on_screen(&mut drawer.driven, "Clear it all?").is_some());
        }
        drawer.driven.press(row.0, row.1);
        assert!(!drawer.driven.attach.model.drawer_focused());
        drawer.driven.press(sidebar.0, sidebar.1);
        drawer.driven.mouse(
            sidebar.0,
            sidebar.1,
            MouseEventKind::Down(crossterm::event::MouseButton::Right),
        );
        assert!(drawer.driven.attach.model.context_menu.is_none());
        drawer.driven.mouse(row.0, row.1, MouseEventKind::Moved);
        assert_eq!(drawer.driven.attach.model.hovered, None);
        drawer
            .driven
            .mouse(row.0, row.1, MouseEventKind::ScrollDown);
        drawer.driven.frame();
        assert!(
            drawer
                .recorded()
                .iter()
                .all(|(action, _)| action == "clear"),
            "nothing fired behind it"
        );
        assert!(
            drawer.rows().iter().any(|row| row.contains("Subject 0")),
            "nor scrolled"
        );
        assert!(
            !drawer.driven.sent().iter().any(|request| matches!(
                request,
                crate::ui::orchestrator::ClientRequest::SelectTab { .. }
            )),
            "nor another agent chosen"
        );
        assert!(on_screen(&mut drawer.driven, "Clear it all?").is_some());

        let cancel = drawer.driven.hit(|hit| {
            matches!(
                hit,
                WorkspaceHit::Extension(ExtensionHit {
                    hit: ViewHit::Answer(false),
                    ..
                })
            )
        });
        drawer.driven.press(cancel.x, cancel.y);
        drawer.driven.frame();
        assert!(on_screen(&mut drawer.driven, "Clear it all?").is_none());
    }
    let _ = std::fs::remove_dir_all(root);
}

/// What a drawer asks about is asked in the extension's view, the one
/// standing in the pane included: it is not opened anew over its question.
#[test]
fn a_drawers_question_is_asked_in_the_view_already_open_beside_it() {
    let root = uze_testkit::temp::scratch("gestures-asks-open");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut drawer = beside_a_view_that_asks("", &root, &home);
    let question = "Read Subject 0?";
    let row = drawer.at("Subject 0");
    for accepted in [false, true] {
        drawer.driven.press(row.0, row.1);
        drawer.driven.frame();
        assert!(on_screen(&mut drawer.driven, question).is_some());
        assert_eq!(drawer.driven.attach.model.clipboard, None, "not yet");
        if accepted {
            drawer.key("right");
        }
        drawer.key("enter");
        assert!(on_screen(&mut drawer.driven, question).is_none());
        assert!(
            on_screen(&mut drawer.driven, "clear").is_some(),
            "the view stays as it stood"
        );
    }
    assert_eq!(
        drawer.driven.attach.model.clipboard.as_deref(),
        Some("m0"),
        "the row that asked"
    );
    let _ = std::fs::remove_dir_all(root);
}

/// A question's keys are its own, a floating drawer's Esc included.
#[test]
fn a_question_the_view_asks_has_the_esc_of_a_drawer_floating_beside_it() {
    let root = uze_testkit::temp::scratch("gestures-asks-floating");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut drawer = beside_a_view_that_asks(" float=#true", &root, &home);
    let clear = on_screen(&mut drawer.driven, "clear").expect("the view's button");
    drawer.driven.press(clear.0, clear.1);
    drawer.key("esc");
    assert!(on_screen(&mut drawer.driven, "Clear it all?").is_none());
    assert!(
        on_screen(&mut drawer.driven, "Subject 1").is_some(),
        "the drawer stays"
    );
    drawer.key("esc");
    assert!(on_screen(&mut drawer.driven, "Subject 1").is_none());
    let _ = std::fs::remove_dir_all(root);
}

/// A press on a toast is a click outside the drawer, over it or not.
#[test]
fn a_press_on_a_toast_takes_back_the_keys_a_drawer_was_lent() {
    let root = uze_testkit::temp::scratch("gestures-toast");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut drawer = lent(&root, &home);
    drawer.driven.attach.model.raise_toast(
        crate::ui::widget::ToastKind::Done,
        "synced",
        "to main",
        None,
    );
    drawer.driven.frame();
    let (toast, _) = *drawer
        .driven
        .attach
        .model
        .hits
        .iter()
        .find(|(_, hit)| matches!(hit, WorkspaceHit::DismissToast(_)))
        .expect("the toast is drawn");
    drawer.driven.press(toast.x, toast.y);
    drawer.driven.frame();
    drawer.key("enter");
    assert_eq!(typed(&mut drawer.driven), "\r", "the pane's again");
    assert_eq!(drawer.recorded().len(), 1, "the row did not fire");
    let _ = std::fs::remove_dir_all(root);
}

/// Two events handled with no frame between: Enter acts on the row just
/// chosen, by an arrow or a click, whatever the last frame hid; and never
/// on a row it hid that nothing has chosen since.
#[test]
fn enter_in_one_burst_with_the_gesture_before_it_acts_on_the_row_that_chose() {
    let root = uze_testkit::temp::scratch("gestures-burst");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let model = hosting(&root, &home, MAIL, &mail(30));
    let mut drawer = Drawer::open(model, &home, 20);
    let press = |drawer: &mut Drawer<'_>, name: &str| {
        let chord = uze_keys::Chord::parse(name).unwrap();
        drawer.driven.press_key(key_event(chord));
    };
    let read = |item: &str| ("read".to_owned(), item.to_owned());
    let (x, y) = drawer.at("Inbox");
    drawer.driven.press(x, y);
    drawer.key("down");
    press(&mut drawer, "down");
    press(&mut drawer, "enter");
    assert_eq!(drawer.recorded(), [read("m1")], "the arrow's row");

    drawer.driven.frame();
    drawer.wheel(MouseEventKind::ScrollDown, 12);
    press(&mut drawer, "enter");
    press(&mut drawer, "enter");
    assert_eq!(drawer.recorded().len(), 1, "no frame showed it yet");
    drawer.driven.frame();

    drawer.wheel(MouseEventKind::ScrollDown, 12);
    let (x, y) = drawer.at("Subject 8");
    drawer.driven.press(x, y);
    press(&mut drawer, "enter");
    assert_eq!(
        drawer.recorded()[1..],
        [read("m8"), read("m8")],
        "the click, then Enter on the row it chose"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn enter_on_a_row_scrolled_out_of_a_drawer_only_brings_it_back() {
    let root = uze_testkit::temp::scratch("gestures-hidden-row");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let model = hosting(&root, &home, MAIL, &mail(30));
    let mut drawer = Drawer::open(model, &home, 20);
    let (x, y) = drawer.at("Inbox");
    drawer.driven.press(x, y);
    drawer.key("down");
    // One notch leaves its second line alone on screen.
    for notches in [1, 40] {
        drawer.wheel(MouseEventKind::ScrollDown, notches);
        drawer.key("enter");
        assert!(drawer.recorded().is_empty(), "after {notches} notches");
        let back = drawer.rows();
        assert!(
            back.iter().any(|row| row.contains("Subject 0 ")),
            "{back:#?}"
        );
    }
    drawer.key("enter");
    assert_eq!(drawer.recorded(), [("read".to_owned(), "m0".to_owned())]);
    let _ = std::fs::remove_dir_all(root);
}

/// Two lists on one surface: the keys walk, show and press the one a row
/// was last chosen from.
#[test]
fn the_keys_act_on_the_list_a_row_was_last_chosen_from() {
    let root = uze_testkit::temp::scratch("gestures-two-lists");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let view = r#"<view>
List id="first" each="mail" action="read" { Text "first {id}"; }
List id="second" each="mail" action="archive" { Text "second {id}"; }
</view>
"#;
    let model = hosting(&root, &home, view, &mail(8));
    let mut drawer = Drawer::open(model, &home, 20);
    let (x, y) = drawer.at("Inbox");
    drawer.driven.press(x, y);
    drawer.key("down");
    drawer.key("enter");
    let said = |action: &str, item: &str| (action.to_owned(), item.to_owned());
    assert_eq!(
        drawer.recorded(),
        [said("read", "m0")],
        "the first, at rest"
    );

    let (x, y) = drawer.at("second m1");
    drawer.driven.press(x, y);
    drawer.driven.frame();
    drawer.key("enter");
    assert_eq!(
        drawer.recorded()[1..],
        [said("archive", "m1"), said("archive", "m1")]
    );
    for _ in 2..8 {
        drawer.key("down");
    }
    let end = drawer.rows();
    assert!(end.iter().any(|row| row.contains("second m7")), "{end:#?}");
    drawer.key("enter");
    assert_eq!(drawer.recorded().last(), Some(&said("archive", "m7")));
    let _ = std::fs::remove_dir_all(root);
}

/// Everything the host puts over the workspace keeps the wheel, whether it
/// has somewhere to scroll or not.
#[test]
fn the_wheel_under_a_question_moves_nothing_behind_it() {
    let root = uze_testkit::temp::scratch("gestures-wheel-question");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut driven = mail_over_letters(&root, &home, 30);
    let slot = driven.attach.model.open_overlay;
    let model = &mut driven.attach.model;
    let tab = model
        .session
        .as_ref()
        .unwrap()
        .selected_space()
        .selected_tab;
    let space = &mut model.session.as_mut().unwrap().workspace.spaces[0];
    let first = space.tabs.iter().position(|candidate| candidate.id == tab);
    space.tabs.swap(0, first.expect("the agent in front"));
    launch_agent_a1(model);
    let anchor = Rect::new(4, 4, 10, 1);
    let (_, _, awaiting) = super::approval::project_awaiting_approval("gestures-approval");
    let raise = |driven: &mut Driven<'_>, what: &str| match what {
        "agent write" => {
            driven.attach.model.ask_of_agent(
                super::Owner::Builtin("probe"),
                super::agent_writes::prompt("Review PLAN.md"),
            );
            assert!(driven.attach.model.agent_write.is_some());
        }
        "interrupt" => {
            driven.attach.model.interrupt = Some(super::InterruptDialog {
                target: super::MenuTarget::Tab(tab),
                label: "agent 1".into(),
                choice: super::HarnessChoice {
                    integration: "other".into(),
                    display_name: "Other".into(),
                    continuity_gap: None,
                },
                restart: false,
                overrides: Vec::new(),
                on_confirm: false,
            });
        }
        "context menu" => {
            driven.attach.model.context_menu = Some(super::ContextMenu::new(
                super::MenuTarget::Tab(tab),
                vec![uze_keys::Action::RenameSelection],
                anchor,
            ));
        }
        "status catalog" => driven.attach.model.status_catalog = Some(anchor),
        _ => {
            driven.attach.model.approval = Some(super::ApprovalDialog {
                project: "repo".to_owned(),
                awaiting: awaiting.clone(),
                on_approve: false,
            });
        }
    };
    let raised = [
        "agent write",
        "interrupt",
        "context menu",
        "status catalog",
        "approval",
    ];
    for over_an_overlay in [true, false] {
        for what in raised {
            driven.attach.model.open_overlay = slot.filter(|_| over_an_overlay);
            driven.frame();
            let before = over_and_behind(&mut driven);
            raise(&mut driven, what);
            driven.frame();
            let area = driven.area;
            for at in [(area.width / 2, area.height / 2), (area.width - 4, 6)] {
                for _ in 0..4 {
                    driven.mouse(at.0, at.1, MouseEventKind::ScrollDown);
                    driven.frame();
                }
            }
            let model = &mut driven.attach.model;
            model.agent_write = None;
            model.interrupt = None;
            model.context_menu = None;
            model.status_catalog = None;
            model.approval = None;
            assert_eq!(
                over_and_behind(&mut driven),
                before,
                "{what}, over an overlay: {over_an_overlay}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_arrows_pass_over_a_gap_and_bring_only_the_item_into_sight() {
    for gap in [1, 3] {
        let root = uze_testkit::temp::scratch("gestures-gap");
        let home = uze_application::UzeHome::at(root.join("uze"));
        let parted = MAIL.replace("each=\"mail\"", &format!("each=\"mail\" gap={gap}"));
        let model = hosting(&root, &home, &parted, &mail(20));
        let mut drawer = Drawer::open(model, &home, 20);
        let (x, y) = drawer.at("Subject 1");
        drawer.driven.press(x, y - 1);
        drawer.driven.frame();
        assert!(drawer.recorded().is_empty(), "the gap is no row");
        for _ in 0..12 {
            drawer.key("down");
        }
        let shown = drawer.rows();
        let last = shown.iter().rev().find(|row| !row.is_empty());
        assert!(last.unwrap().contains("sender-11@"), "{shown:#?}");
        let under = shown.iter().rev().take_while(|row| row.is_empty()).count();
        assert_eq!(under, 1, "the view's own air, and none of the gap");
        drawer.key("enter");
        assert_eq!(drawer.recorded(), [("read".to_owned(), "m11".to_owned())]);
        let _ = std::fs::remove_dir_all(root);
    }
}

/// A table of two columns over a list, in one drawer.
const RUNS: &str = r#"<view>
Table "Subject" "From" id="runs" each="mail" action="read" {
    Row { Text "{subject}"; Text "{from}"; }
}
List id="under" each="mail" action="archive" { Text "under {id}"; }
</view>
"#;

#[test]
fn enter_on_a_tables_chosen_row_does_what_a_click_on_it_does_once() {
    let root = uze_testkit::temp::scratch("gestures-table");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let model = hosting(&root, &home, RUNS, &mail(30));
    let mut drawer = Drawer::open(model, &home, 20);
    let read = |item: &str| ("read".to_owned(), item.to_owned());
    let (x, y) = drawer.at("Subject ");
    drawer.driven.press(x, y);
    drawer.driven.frame();
    assert!(drawer.recorded().is_empty(), "a heading is no row");

    drawer.key("down");
    drawer.key("down");
    drawer.key("enter");
    assert_eq!(drawer.recorded(), [read("m1")]);
    let (from, y) = drawer.at("sender-4@");
    drawer.driven.press(from - 1, y);
    drawer.driven.frame();
    assert_eq!(
        drawer.recorded()[1..],
        [read("m4")],
        "between two columns is the row too"
    );

    let shown = |drawer: &mut Drawer<'_>, wanted: &str| {
        drawer.rows().iter().any(|row| row.contains(wanted))
    };
    drawer.key("pagedown");
    assert!(!shown(&mut drawer, "Subject 4 "), "a page of a long table");
    drawer.key("down");
    assert!(shown(&mut drawer, "Subject 5 "), "the arrow brings it back");

    for _ in 0..40 {
        drawer.key("down");
    }
    drawer.key("enter");
    assert_eq!(
        drawer.recorded().last(),
        Some(&read("m29")),
        "its last row, and never on into the list under it"
    );
    drawer.wheel(MouseEventKind::ScrollDown, 4);
    let (x, y) = drawer.at("under m0");
    drawer.driven.press(x, y);
    drawer.key("down");
    drawer.key("enter");
    assert_eq!(
        drawer.recorded().last(),
        Some(&("archive".to_owned(), "m1".to_owned())),
        "a click moves the keys there"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_tables_row_asks_first_with_its_own_fields() {
    let declared = MANIFEST.replace(
        "on=\"inbox\" { clipboard \"{id}\"; }",
        "on=\"inbox\" confirm=\"Read {subject}?\" { clipboard \"{id}\"; }",
    );
    assert_ne!(declared, MANIFEST);
    let root = uze_testkit::temp::scratch("gestures-table-asks-view");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let in_a_view = declared.replace("slot=\"drawer\"", "slot=\"view\"");
    let mut model = hosting_declared(&root, &home, &in_a_view, &[("inbox.uze", RUNS)], &mail(5));
    let slot = slot_of(&model, "inbox");
    super::open_surface(&mut model, slot);
    let mut in_view = driven(model, &home).on_a_roomy_terminal();
    in_view.frame();
    asks_about_the_second_row(&mut in_view);
    let _ = std::fs::remove_dir_all(root);

    let root = uze_testkit::temp::scratch("gestures-table-asks-drawer");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let beside_a_closed_view = declared.replace(
        "source \"mail\" {",
        "surface \"note\" slot=\"view\" view=\"note.uze\" source=\"mail\" title=\"Note\"\n\nsource \"mail\" {",
    );
    let views = [
        ("inbox.uze", RUNS),
        ("note.uze", "<view>\nText \"a note\"\n</view>\n"),
    ];
    let model = hosting_declared(&root, &home, &beside_a_closed_view, &views, &mail(5));
    let mut drawer = Drawer::open(model, &home, 40);
    let (x, y) = drawer.at("Inbox");
    drawer.driven.press(x, y);
    asks_about_the_second_row(&mut drawer.driven);
    let _ = std::fs::remove_dir_all(root);
}

fn asks_about_the_second_row(driven: &mut Driven<'_>) {
    let mut key = |name: &str| {
        driven.press_key(key_event(uze_keys::Chord::parse(name).unwrap()));
        driven.frame();
    };
    key("down");
    key("down");
    key("enter");
    assert!(on_screen(driven, "Read Subject 1?").is_some());
    assert_eq!(driven.attach.model.clipboard, None, "nothing ran yet");
    let yes = driven.hit(|hit| {
        matches!(
            hit,
            WorkspaceHit::Extension(ExtensionHit {
                hit: ViewHit::Answer(true),
                ..
            })
        )
    });
    driven.press(yes.x, yes.y);
    driven.frame();
    assert_eq!(driven.attach.model.clipboard.as_deref(), Some("m1"));
}

/// Tabs kept over the mail, the second of them over more of a head than a
/// short drawer keeps.
const HEADED: &str = r#"<view>
Stack {
    Tabs id="tab" sticky=#true {
        Tab "open"
        Tab "filtered"
    }
    Stack sticky=#true show="ui.tab=filtered" {
        Text "filter 1"; Text "filter 2"; Text "filter 3"; Text "filter 4"
        Text "filter 5"; Text "filter 6"; Text "filter 7"; Text "filter 8"
    }
    List id="mail" each="mail" action="read" { Text "{subject} {from}"; }
}
</view>
"#;

/// One of [`HEADED`]'s surfaces, wherever it is drawn: the rows of its
/// content, and what a gesture on them does.
struct Headed<'a> {
    driven: Driven<'a>,
}

impl Headed<'_> {
    /// Where the tabs are drawn, and the first and the last row of the mail
    /// under them.
    fn shown(&mut self) -> (u16, usize, usize) {
        let (_, tabs) = on_screen(&mut self.driven, "filtered").expect("the tabs stay");
        let area = self.driven.area;
        let rows = frame_rows_at(&mut self.driven.attach.model, area);
        let mail: Vec<(usize, usize)> = rows
            .iter()
            .enumerate()
            .filter_map(|(y, row)| {
                let said = &row[row.find("Subject ")? + "Subject ".len()..];
                Some((y, said.split(' ').next()?.parse().ok()?))
            })
            .collect();
        assert_eq!(mail[0].0, usize::from(tabs) + 1, "right under the tabs");
        (tabs, mail[0].1, mail[mail.len() - 1].1)
    }

    fn key(&mut self, name: &str) {
        self.driven
            .press_key(key_event(uze_keys::Chord::parse(name).unwrap()));
        self.driven.frame();
    }

    fn walk(&mut self, place: &str) {
        let (tabs, first, last) = self.shown();
        assert_eq!(first, 0, "{place}");
        let shown = last - first + 1;
        let (x, _) = on_screen(&mut self.driven, "Subject 0 ").unwrap();
        for y in [tabs, tabs + 2] {
            self.driven.mouse(x, y, MouseEventKind::ScrollDown);
            self.driven.frame();
        }
        assert_eq!(self.shown(), (tabs, 2, last + 2), "{place}: the wheel");
        self.driven.mouse(x, tabs, MouseEventKind::ScrollUp);
        self.driven.frame();
        assert_eq!(self.shown().1, 1, "{place}: over the head too");

        self.key("pagedown");
        assert_eq!(self.shown().1, shown, "{place}: a page less a row");
        self.key("pageup");
        assert_eq!(self.shown().1, 1, "{place}");

        // An overlay's bar is drawn and takes no drag.
        if place != "overlay" {
            self.drag_the_bar(place, tabs);
        }

        for _ in 0..120 {
            self.driven.mouse(x, tabs + 2, MouseEventKind::ScrollDown);
            self.driven.frame();
        }
        assert_eq!(self.shown().2, 99, "{place}: its end");
        self.driven.mouse(x, tabs + 2, MouseEventKind::ScrollUp);
        self.driven.frame();
        assert_eq!(self.shown().2, 98, "{place}: nothing past it to take back");
    }

    fn drag_the_bar(&mut self, place: &str, tabs: u16) {
        let bar = self.driven.hit(|hit| {
            matches!(
                hit,
                WorkspaceHit::Extension(ExtensionHit {
                    hit: ViewHit::DragContentScrollbar,
                    ..
                })
            )
        });
        assert_eq!(bar.y, tabs + 1, "{place}: the bar is the body's");
        let left = MouseButton::Left;
        self.driven.press(bar.x, bar.y);
        self.driven
            .mouse(bar.x, bar.bottom() - 1, MouseEventKind::Drag(left));
        self.driven.frame();
        assert_eq!(self.shown().2, 99, "{place}: dragged to its end");
        self.driven.mouse(bar.x, bar.y, MouseEventKind::Drag(left));
        self.driven.frame();
        assert_eq!(self.shown().1, 0, "{place}: and to its start");
        self.driven.mouse(bar.x, bar.y, MouseEventKind::Up(left));
    }

    /// A tab of the head pressed while the mail is scrolled.
    fn press_the_second_tab(&mut self) {
        let (x, y) = on_screen(&mut self.driven, "filtered").expect("the tabs stay");
        self.driven.press(x, y);
        self.driven.frame();
    }
}

#[test]
fn a_drawers_head_stays_while_its_list_is_scrolled_paged_and_dragged() {
    for (place, slot, rows) in [
        ("side drawer", "drawer\"", 40),
        ("bottom drawer", "drawer\" side=\"bottom\"", 40),
        ("view", "view\"", 40),
        ("overlay", "overlay\"", 40),
    ] {
        let root = uze_testkit::temp::scratch("gestures-head");
        let home = uze_application::UzeHome::at(root.join("uze"));
        let declared = MANIFEST.replace("slot=\"drawer\"", &format!("slot=\"{slot}"));
        let views = [("inbox.uze", HEADED)];
        let mut model = hosting_declared(&root, &home, &declared, &views, &mail(100));
        let id = slot_of(&model, "inbox");
        let driven = match place {
            "view" => {
                super::open_surface(&mut model, id);
                driven(model, &home)
            }
            "overlay" => {
                model.open_overlay(id);
                driven(model, &home)
            }
            _ => {
                // Its head, its title and eight rows of content.
                model.dock_rows = (place == "bottom drawer").then_some(12);
                Drawer::open(model, &home, rows).driven
            }
        };
        let mut headed = Headed { driven };
        headed.driven.area = Rect::new(0, 0, 200, rows);
        headed.driven.frame();
        // A drawer has the keys once it is clicked in.
        let (x, y) = on_screen(&mut headed.driven, "open").expect("the first tab");
        headed.driven.press(x, y);
        headed.driven.frame();
        headed.walk(place);
        headed.press_the_second_tab();
        assert!(
            on_screen(&mut headed.driven, "filter 1").is_some(),
            "{place}: a tab answers while scrolled"
        );
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn a_head_that_outgrows_half_while_scrolled() {
    let root = uze_testkit::temp::scratch("gestures-head-outgrows");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let model = hosting(&root, &home, HEADED, &mail(60));
    let mut drawer = Drawer::open(model, &home, 20);
    let (x, y) = drawer.at("filtered");
    drawer.wheel(MouseEventKind::ScrollDown, 30);
    assert_eq!(drawer.at("filtered"), (x, y), "kept");
    drawer.driven.press(x, y);
    drawer.driven.frame();
    let top = drawer.rows();
    assert_eq!(drawer.at("filtered"), (x, y), "the pressed tab is in sight");
    assert!(top.iter().any(|row| row.contains("filter 1")), "{top:#?}");
    assert!(top.iter().any(|row| row.contains("Subject 0 ")), "{top:#?}");
    drawer.wheel(MouseEventKind::ScrollDown, 1);
    let scrolled = drawer.rows();
    assert_eq!(scrolled[1..5], top[2..6], "and it scrolls as one block");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn enter_acts_on_an_item_taller_than_the_room_under_a_head() {
    let root = uze_testkit::temp::scratch("gestures-head-tall");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let lines: String = (0..30)
        .map(|nth| format!("Text \"{{id}} line {nth}\"\n"))
        .collect();
    let view = format!(
        "<view>\nText \"the head\" sticky=#true\nList each=\"mail\" action=\"read\" {{ Stack {{\n{lines}}} }}\n</view>\n"
    );
    let model = hosting(&root, &home, &view, &mail(3));
    let mut drawer = Drawer::open(model, &home, 20);
    let (x, head) = drawer.at("the head");
    drawer.driven.press(x, head);
    drawer.key("down");
    drawer.key("down");
    assert_eq!(
        drawer.at("m1 line 0").1,
        head + 1,
        "its top, under the head"
    );
    drawer.key("enter");
    assert_eq!(drawer.recorded(), [("read".to_owned(), "m1".to_owned())]);
    let _ = std::fs::remove_dir_all(root);
}

/// A drawer cut to what it holds: as tall with a head as without one, and
/// the head stays once the frame cuts the card short.
#[test]
fn a_fitted_drawer_cut_short_by_the_frame_keeps_its_head() {
    let opened = |view: &str, count: usize| {
        let root = uze_testkit::temp::scratch("gestures-head-fit");
        let home = uze_application::UzeHome::at(root.join("uze"));
        let fitted = "slot=\"drawer\" float=#true size=\"fit\"";
        let declared = MANIFEST.replace("slot=\"drawer\"", fitted);
        let views = [("inbox.uze", view)];
        let model = hosting_declared(&root, &home, &declared, &views, &mail(count));
        let mut drawer = Drawer::open(model, &home, 30);
        let card = drawer.driven.attach.model.dock_drawn.get().unwrap();
        let area = drawer.driven.area;
        let (x, y) = (card.x + 6, card.y + 6);
        for _ in 0..200 {
            drawer.driven.mouse(x, y, MouseEventKind::ScrollDown);
            drawer.driven.frame();
        }
        let rows = frame_rows_at(&mut drawer.driven.attach.model, area);
        let _ = std::fs::remove_dir_all(root);
        (card.height, rows)
    };
    let shows = |rows: &[String], wanted: &str| rows.iter().any(|row| row.contains(wanted));
    let loose = HEADED.replace(" sticky=#true", "");
    assert_eq!(opened(HEADED, 6).0, opened(&loose, 6).0);
    let (tall, rows) = opened(HEADED, 60);
    assert_eq!(tall, opened(&loose, 60).0, "the frame's own bound");
    assert!(
        shows(&rows, "filtered") && shows(&rows, "Subject 59 "),
        "{rows:#?}"
    );
}

/// Mail headed by a title of its author's, two tabs and a button, over a
/// list, a head kept over it.
const TITLED: &str = r#"<view>
header {
    title "Post"
    trailing {
        Tabs id="tab" { Tab "open"; Tab "merged" }
        Button "Sync" action="sync"
    }
}
Text "kept over the list" sticky=#true
List id="mail" each="mail" action="read" show="ui.tab=open" { Text "{subject} {from}"; }
Text "nothing merged" show="ui.tab=merged"
</view>
"#;

const SYNC: &str =
    "action \"sync\" label=\"Sync\" on=\"inbox\" key=\"ctrl-s\" { clipboard \"{id}\"; }\n";

/// The drawer of `view`, declared with `place` beside its slot and the key
/// of its header's button, in front of an agent.
fn headed<'a>(
    root: &std::path::Path,
    home: &'a uze_application::UzeHome,
    (place, view): (&str, &str),
    count: usize,
) -> Drawer<'a> {
    headed_beside(root, home, (place, view), SYNC, count, false)
}

fn headed_beside<'a>(
    root: &std::path::Path,
    home: &'a uze_application::UzeHome,
    (place, view): (&str, &str),
    sync: &str,
    count: usize,
    beside_a_view: bool,
) -> Drawer<'a> {
    let note = "surface \"note\" slot=\"view\" view=\"note.uze\" source=\"mail\" title=\"Note\"\n\nsource \"mail\" {";
    let declared = MANIFEST
        .replace("slot=\"drawer\"", &format!("slot=\"drawer\"{place}"))
        .replace("source \"mail\" {", note)
        + sync
        + "action \"note\" label=\"Note it\" on=\"note\" key=\"ctrl-s\" { clipboard \"noted\"; }\n";
    let views = [
        ("inbox.uze", view),
        ("note.uze", "<view>\nText \"a note\"\n</view>\n"),
    ];
    let mut model = hosting_declared(root, home, &declared, &views, &mail(count));
    let pane = model.focused_pane();
    let agent = super::render::blank_pane(pane, 80, 24);
    model.panes.insert(pane, agent);
    if beside_a_view {
        let beside = slot_of(&model, "note");
        super::open_surface(&mut model, beside);
    }
    Drawer::open(model, home, 40)
}

/// Where the card of the open drawer stands, its docked gap left out.
fn card_of(drawer: &Drawer<'_>) -> Rect {
    drawer.driven.attach.model.dock_drawn.get().expect("drawn")
}

fn recorded_of(drawer: &Drawer<'_>, action: &str) -> Vec<String> {
    let recorded = drawer.recorded().into_iter();
    recorded
        .filter(|(own, _)| own == action)
        .map(|(_, item)| item)
        .collect()
}

/// The drawer `surface` of the repository's own `workspace` plugin, open
/// beside an agent and holding the keys. Its source has not answered yet.
fn workspaces<'a>(
    root: &std::path::Path,
    home: &'a uze_application::UzeHome,
    surface: &str,
) -> Drawer<'a> {
    let plugin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins/workspace");
    let written = root.join("written");
    uze_testkit::fixtures::copy_tree(&plugin, &written);
    installed_from_a_market(root, home, "workspace", written);
    let (mut model, first, _second) = two_agents_with_shells();
    select_tab(&mut model, first);
    model.remembered.declared.discovered_at = Some(std::time::Instant::now());
    answered(
        &mut model,
        home,
        super::ExtensionJob::Discover(Default::default()),
    );
    let pane = model.focused_pane();
    let agent = super::render::blank_pane(pane, 80, 24);
    model.panes.insert(pane, agent);
    let slot = slot_of(&model, surface);
    let (_, engine) = model.remembered.declared.slot_engine_mut(slot).unwrap();
    engine.declared_mut().unwrap().assume_every_path_there();
    let mut drawer = Drawer::open_at(slot, model, home, 40);
    give_it_the_keys(&mut drawer);
    drawer
}

/// Presses the drawer where nothing in it answers, its title.
fn give_it_the_keys(drawer: &mut Drawer<'_>) {
    let slot = drawer.slot;
    let declared = &drawer.driven.attach.model.remembered.declared;
    let title = declared.slot(slot).unwrap().surface.title.clone();
    let card = card_of(drawer);
    let buffer = drawer.buffer();
    let at = |y: u16| -> Option<u16> {
        let row: String = (card.left()..card.right())
            .map(|x| buffer[(x, y)].symbol())
            .collect();
        let before = &row[..row.find(&title)?];
        Some(card.x + before.chars().count() as u16)
    };
    let (x, y) = (card.top()..card.bottom())
        .find_map(|y| Some((at(y)?, y)))
        .unwrap_or_else(|| panic!("{title} heads the drawer"));
    drawer.driven.press(x, y);
    drawer.driven.frame();
    let _ = drawer.driven.sent();
    assert!(drawer.driven.attach.model.drawer_focused(), "{title}");
}

/// What a fixture of the repository's `extension` says its source answers.
fn fixture_of(extension: &str, name: &str) -> serde_json::Value {
    let at = format!("plugins/workspace/extensions/{extension}/fixtures/{name}.json");
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(at);
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

fn answer_from(drawer: &mut Drawer<'_>, source: &str, data: uze_application::SourceData) {
    let declared = &mut drawer.driven.attach.model.remembered.declared;
    let (_, engine) = declared.slot_engine_mut(drawer.slot).expect("hosted");
    engine.set_data(source, data);
    drawer.driven.frame();
}

/// The actions the index lists for the surface in front.
fn listed(drawer: &Drawer<'_>) -> Vec<String> {
    let listed = drawer.driven.attach.model.declared_actions().into_iter();
    listed
        .filter_map(|(action, _)| match action {
            uze_keys::Action::Extension(id) => Some(uze_keys::extension::local(id)),
            _ => None,
        })
        .collect()
}

/// A drawer's key runs what the drawer shows a control for and nothing
/// else: the rest is the pane's, and no entry of the index.
#[test]
fn a_drawers_key_does_nothing_its_controls_do_not_show() {
    let root = uze_testkit::temp::scratch("gestures-focus-keys");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut drawer = workspaces(&root, &home, "session");
    for (answer, shown, keys) in [
        (None, None, ""),
        (Some(Err("no clock".to_owned())), None, ""),
        (
            Some(Ok(fixture_of("focus", "running"))),
            Some(("stop", "ctrl+x")),
            "ctrl+s",
        ),
        (
            Some(Ok(fixture_of("focus", "idle"))),
            Some(("start", "ctrl+s")),
            "ctrl+x",
        ),
    ] {
        let at = format!("{answer:?}");
        if let Some(answer) = answer {
            answer_from(&mut drawer, "clock", answer);
        }
        let silent: &[&str] = match keys {
            "" => &["ctrl+s", "ctrl+x"],
            key => &[key],
        };
        for key in silent {
            give_it_the_keys(&mut drawer);
            let before = drawer.recorded();
            drawer.key(key);
            assert_eq!(drawer.recorded(), before, "{key}, {at}");
            let byte = if *key == "ctrl+s" { "\u{13}" } else { "\u{18}" };
            assert_eq!(typed(&mut drawer.driven), byte, "{key} is the pane's, {at}");
        }
        give_it_the_keys(&mut drawer);
        let expected: Vec<&str> = shown.iter().map(|(action, _)| *action).collect();
        assert_eq!(listed(&drawer), expected, "{at}");
        if let Some((action, key)) = shown {
            drawer.key(key);
            let (ran, _) = drawer.recorded().pop().expect("it ran");
            assert_eq!(ran, action, "{at}");
            assert_eq!(typed(&mut drawer.driven), "", "{at}");
        }
    }

    let _ = std::fs::remove_dir_all(root);
}

/// An action on the row chosen needs no control written for it: the row is
/// it, so its key is the pane's until one is chosen.
#[test]
fn a_row_chosen_is_the_control_of_what_acts_on_it() {
    let root = uze_testkit::temp::scratch("gestures-row-keys");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let plain = TITLED
        .replace("        Button \"Sync\" action=\"sync\"\n", "")
        .replace(" action=\"read\"", "");
    let mut drawer = headed(&root, &home, ("", &plain), 3);
    let (x, y) = on_screen(&mut drawer.driven, "Post").expect("the title");
    drawer.driven.press(x, y);
    drawer.driven.frame();
    let _ = drawer.driven.sent();
    assert_eq!(listed(&drawer), [""; 0]);
    drawer.key("ctrl+s");
    assert_eq!(typed(&mut drawer.driven), "\u{13}", "the pane's");
    assert_eq!(drawer.recorded(), []);

    press_the_second_row(&mut drawer);
    assert!(listed(&drawer).contains(&"sync".to_owned()));
    drawer.key("ctrl+s");
    assert_eq!(typed(&mut drawer.driven), "");
    let (ran, item) = drawer.recorded().pop().expect("it ran");
    assert_eq!((ran.as_str(), item.as_str()), ("sync", "m1"));
    let _ = std::fs::remove_dir_all(root);
}

/// A key has none of what a form holds, so a form is sent through itself.
#[test]
fn a_forms_action_is_never_run_by_its_key() {
    let root = uze_testkit::temp::scratch("gestures-form-keys");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let form = TITLED
        .replace("        Button \"Sync\" action=\"sync\"\n", "")
        .replace(
            "Text \"kept over the list\" sticky=#true",
            "Form action=\"sync\" submit=\"send it\" { Field id=\"to\" }",
        );
    let sends = "action \"sync\" label=\"Sync\" on=\"inbox\" key=\"ctrl-s\" \
                 { clipboard \"to {form.to}\"; with \"form.to\"; }\n";
    let mut drawer = headed_beside(&root, &home, ("", &form), sends, 3, false);
    press_the_second_row(&mut drawer);
    assert!(!listed(&drawer).contains(&"sync".to_owned()));
    drawer.key("ctrl+s");
    assert_eq!(typed(&mut drawer.driven), "\u{13}", "the pane's");
    assert_eq!(recorded_of(&drawer, "sync"), [""; 0]);

    let (x, y) = drawer.at("send it");
    drawer.driven.press(x, y);
    assert_eq!(recorded_of(&drawer, "sync").len(), 1, "sent by its button");
    let _ = std::fs::remove_dir_all(root);
}

/// Their controls each hand over an item of their own, which neither a key
/// nor the index has.
#[test]
fn a_drawer_whose_controls_carry_their_own_item_lists_no_action() {
    for (surface, extension, source, fixture) in [
        ("heatmap", "contributions", "git", "git"),
        ("phases", "gsd", "planning", "planning"),
    ] {
        let root = uze_testkit::temp::scratch(&format!("gestures-listed-{surface}"));
        let home = uze_application::UzeHome::at(root.join("uze"));
        let mut drawer = workspaces(&root, &home, surface);
        answer_from(&mut drawer, source, Ok(fixture_of(extension, fixture)));
        give_it_the_keys(&mut drawer);
        assert_eq!(listed(&drawer), [""; 0], "{surface}");
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn a_focused_drawers_action_answers_its_key_and_the_index() {
    for (place, beside_a_view) in [
        ("", false),
        ("", true),
        (" float=#true", false),
        (" float=#true", true),
    ] {
        let at = format!("{place:?}, beside a view: {beside_a_view}");
        let root = uze_testkit::temp::scratch("gestures-drawer-key");
        let home = uze_application::UzeHome::at(root.join("uze"));
        let mut drawer = headed_beside(&root, &home, (place, TITLED), SYNC, 3, beside_a_view);

        // Nobody clicked in it: the chord is the pane's, or the view's.
        drawer.key("ctrl+s");
        assert!(recorded_of(&drawer, "sync").is_empty(), "{at}");
        let beside = usize::from(beside_a_view);
        assert_eq!(recorded_of(&drawer, "note").len(), beside, "{at}");
        let _ = drawer.driven.sent();

        press_the_second_row(&mut drawer);
        for presses in 1..=2 {
            drawer.key("ctrl+s");
            assert_eq!(recorded_of(&drawer, "sync").len(), presses, "{at}");
            assert!(drawer.driven.attach.model.drawer_focused(), "{at}: kept");
        }
        assert_eq!(typed(&mut drawer.driven), "", "{at}");
        assert_eq!(recorded_of(&drawer, "note").len(), beside, "{at}");
        if beside_a_view {
            let foot = on_screen(&mut drawer.driven, "note it");
            assert!(foot.is_some(), "{at}: the view's foot is its own");
        }

        // The index opened from it lists and runs what it offers.
        drawer.key("f1");
        assert!(drawer.driven.attach.model.action_index.is_some(), "{at}");
        for letter in ["s", "y", "n", "c"] {
            drawer.key(letter);
        }
        assert!(
            on_screen(&mut drawer.driven, "Sync").is_some(),
            "{at} {:#?}",
            drawer.rows()
        );
        drawer.key("enter");
        assert!(drawer.driven.attach.model.action_index.is_none(), "{at}");
        assert_eq!(
            recorded_of(&drawer, "sync").len(),
            3,
            "{at}: from the index"
        );

        // Put away, the keys are the drawer's again.
        drawer.key("f1");
        drawer.key("esc");
        assert!(drawer.driven.attach.model.open_drawer().is_some(), "{at}");
        assert!(drawer.driven.attach.model.drawer_focused(), "{at}");
        drawer.key("ctrl+s");
        assert_eq!(recorded_of(&drawer, "sync").len(), 4, "{at}");

        // A letter is typed where the pane is, and the chord goes with it.
        drawer.key("h");
        assert!(!drawer.driven.attach.model.drawer_focused(), "{at}");
        drawer.key("ctrl+s");
        assert_eq!(recorded_of(&drawer, "sync").len(), 4, "{at}: given back");
        if !beside_a_view {
            assert_eq!(typed(&mut drawer.driven), "h\u{13}", "{at}");
            drawer.key("f1");
            assert!(
                !drawer.driven.attach.model.declared_actions().iter().any(
                    |(action, _)| matches!(action, uze_keys::Action::Extension(id)
                        if uze_keys::extension::local(*id) == "sync")
                ),
                "{at}: nor in the index"
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn a_drawers_action_by_its_key_asks_first_when_it_says_so() {
    let root = uze_testkit::temp::scratch("gestures-drawer-key-asks");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let asks = SYNC.replace("key=", "confirm=\"Sync it all?\" key=");
    let mut drawer = headed_beside(&root, &home, ("", TITLED), &asks, 3, false);
    press_the_second_row(&mut drawer);
    drawer.driven.attach.model.clipboard = None;
    drawer.key("ctrl+s");
    assert!(
        on_screen(&mut drawer.driven, "Sync it all?").is_some(),
        "{:#?}",
        drawer.rows()
    );
    assert_eq!(
        drawer.driven.attach.model.clipboard, None,
        "nothing ran yet"
    );
    let yes = drawer.driven.hit(|hit| {
        matches!(
            hit,
            WorkspaceHit::Extension(ExtensionHit {
                hit: ViewHit::Answer(true),
                ..
            })
        )
    });
    drawer.driven.press(yes.x, yes.y);
    drawer.driven.frame();
    assert!(drawer.driven.attach.model.clipboard.is_some());
    let _ = std::fs::remove_dir_all(root);
}

/// A key the action was given that types or edits is still the pane's.
#[test]
fn a_key_that_types_is_never_a_drawers_action() {
    let root = uze_testkit::temp::scratch("gestures-drawer-letter");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut drawer = headed(&root, &home, ("", TITLED), 3);
    press_the_second_row(&mut drawer);
    let model = &drawer.driven.attach.model;
    let chord = |name: &str| uze_keys::Chord::parse(name).unwrap();
    assert!(model.drawer_action(chord("ctrl+s")).is_some());
    assert!(model.drawer_action(chord("s")).is_none());
    assert!(model.drawer_action(chord("f1")).is_none(), "the host's");

    let (owner, surface) = model.declared_front().expect("the drawer's");
    let front = uze_keys::Front {
        owner: &owner,
        surface: &surface,
    };
    for key in [
        "s",
        "shift+s",
        "backspace",
        "delete",
        "home",
        "ctrl+alt+/",
        "ctrl+alt+@",
        "ctrl+alt+{",
        "f7",
    ] {
        let mut table = model.registered_keys[&owner].clone();
        for offered in &mut table.offered {
            offered.suggested = Some(Ok(chord(key)));
        }
        uze_keys::register_extension(table);
        let bound = uze_keys::active().extension_actions(front);
        assert!(bound.iter().any(|(_, at)| *at == Some(chord(key))), "{key}");
        let reached = model.drawer_action(chord(key)).is_some();
        assert_eq!(reached, key == "f7", "{key}");
    }
    // Space presses a focused control in a view, and here it is typed.
    assert!(model.drawer_action(chord("space")).is_none());
    assert!(!model.drawer_takes(uze_keys::Action::ToggleChoice));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_drawers_header_stays_while_its_body_scrolls() {
    for place in [
        "",
        " side=\"bottom\"",
        " float=#true",
        " side=\"bottom\" float=#true",
    ] {
        let root = uze_testkit::temp::scratch("gestures-header-scroll");
        let home = uze_application::UzeHome::at(root.join("uze"));
        let mut drawer = headed(&root, &home, (place, TITLED), 100);
        let first = |drawer: &mut Drawer<'_>| {
            let area = drawer.driven.area;
            let rows = frame_rows_at(&mut drawer.driven.attach.model, area);
            let said = rows.iter().find_map(|row| row.split("Subject ").nth(1));
            let nth = said.and_then(|said| said.split(' ').next()?.parse::<usize>().ok());
            nth.expect("the list is drawn")
        };
        let title = on_screen(&mut drawer.driven, "Post").expect("the title");
        let head = on_screen(&mut drawer.driven, "kept over").expect("the head");
        assert_eq!(head.1, title.1 + 1, "{place}: right under it");
        // A cell of the header with nothing on it is the drawer's.
        for (notch, y) in [title.1, head.1, head.1 + 2].into_iter().enumerate() {
            drawer
                .driven
                .mouse(title.0 + 8, y, MouseEventKind::ScrollDown);
            drawer.driven.frame();
            assert_eq!(first(&mut drawer), notch + 1, "{place}");
        }
        let bar = drawer.driven.hit(|hit| {
            matches!(
                hit,
                WorkspaceHit::Extension(ExtensionHit {
                    hit: ViewHit::DragContentScrollbar,
                    ..
                })
            )
        });
        assert_eq!(bar.y, head.1 + 1, "{place}: the bar is the body's");
        let left = MouseButton::Left;
        drawer.driven.press(bar.x, bar.y);
        drawer
            .driven
            .mouse(bar.x, bar.bottom() - 1, MouseEventKind::Drag(left));
        drawer
            .driven
            .mouse(bar.x, bar.bottom() - 1, MouseEventKind::Up(left));
        drawer.driven.frame();
        assert!(
            on_screen(&mut drawer.driven, "Subject 99 ").is_some(),
            "{place}"
        );
        assert_eq!(
            on_screen(&mut drawer.driven, "Post"),
            Some(title),
            "{place}"
        );
        assert_eq!(
            on_screen(&mut drawer.driven, "kept over"),
            Some(head),
            "{place}"
        );

        // Pressed there, it gives the drawer the keys and nothing else.
        drawer.key("h");
        let fired = drawer.recorded().len();
        drawer.driven.press(title.0 + 8, title.1);
        assert!(drawer.driven.attach.model.drawer_focused(), "{place}");
        assert_eq!(drawer.recorded().len(), fired, "{place}");
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn a_header_answers_a_click_and_a_key_alike() {
    let root = uze_testkit::temp::scratch("gestures-header-answers");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut drawer = headed(&root, &home, ("", TITLED), 3);
    let shows =
        |drawer: &mut Drawer<'_>, wanted: &str| on_screen(&mut drawer.driven, wanted).is_some();
    press_the_second_row(&mut drawer);

    let (x, y) = drawer.at("sync");
    drawer.driven.press(x, y);
    drawer.driven.frame();
    assert_eq!(recorded_of(&drawer, "sync"), ["m1"], "the row chosen, once");
    drawer.key("ctrl+s");
    assert_eq!(recorded_of(&drawer, "sync"), ["m1", "m1"]);

    let (x, y) = drawer.at("merged");
    drawer.driven.press(x, y);
    drawer.driven.frame();
    assert!(shows(&mut drawer, "nothing merged") && !shows(&mut drawer, "Subject 0"));
    drawer.key("tab");
    assert!(shows(&mut drawer, "Subject 0") && !shows(&mut drawer, "nothing merged"));
    drawer.key("tab");
    assert!(shows(&mut drawer, "nothing merged"));
    let _ = std::fs::remove_dir_all(root);

    // Too narrow for its button and a tab: each still has its key.
    let long = TITLED
        .replace("Button \"Sync\"", "Button \"Synchronise every single mailbox\"")
        .replace("Tab \"open\"; Tab \"merged\"", "Tab \"open and waiting for an answer\" value=\"open\"; Tab \"merged into the archive\" value=\"merged\"");
    let root = uze_testkit::temp::scratch("gestures-header-narrow");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut drawer = headed(&root, &home, ("", &long), 3);
    drawer.driven.attach.model.dock_width = Some(46);
    drawer.driven.frame();
    press_the_second_row(&mut drawer);
    assert!(!shows(&mut drawer, "synchronise"), "{:#?}", drawer.rows());
    drawer.key("ctrl+s");
    assert_eq!(recorded_of(&drawer, "sync"), ["m1"]);
    assert!(!shows(&mut drawer, "merged into"), "{:#?}", drawer.rows());
    drawer.key("tab");
    assert!(shows(&mut drawer, "nothing merged"), "{:#?}", drawer.rows());
    assert!(shows(&mut drawer, "merged into"), "the chosen one stands");
    let _ = std::fs::remove_dir_all(root);
}

/// What the only source of the drawer's extension answered.
fn answer_of(drawer: &mut Drawer<'_>, data: uze_application::SourceData) {
    let model = &mut drawer.driven.attach.model;
    let (_, engine) = model
        .remembered
        .declared
        .slot_engine_mut(drawer.slot)
        .expect("hosted");
    engine.set_data("mail", data);
    drawer.driven.frame();
}

/// The source of the drawer's extension withheld, as a consent not given
/// yet leaves one: only a source on the workspace's agents is withheld by
/// the host itself, so `mail` is one, drawn from what the test hands it.
fn withhold_it(drawer: &mut Drawer<'_>) {
    let declared = &mut drawer.driven.attach.model.remembered.declared;
    let (_, engine) = declared.slot_engine_mut(drawer.slot).expect("hosted");
    engine.workspace_sources_withheld(Some("needs your review"));
    drawer.driven.frame();
}

/// [`headed`], its source one the operator has to allow.
fn headed_by_consent<'a>(
    root: &std::path::Path,
    home: &'a uze_application::UzeHome,
    (place, view): (&str, &str),
    count: usize,
) -> Drawer<'a> {
    let declared = MANIFEST
        .replace("slot=\"drawer\"", &format!("slot=\"drawer\"{place}"))
        .replace("fixture \"fixtures/mail.json\";", "agents;")
        .replace(
            "wants \"clipboard\"",
            "wants \"clipboard\" \"agent:observe\"",
        )
        + SYNC;
    let data = mail(count);
    let model = hosting_declared(root, home, &declared, &[("inbox.uze", view)], &data);
    let mut drawer = Drawer::open(model, home, 40);
    answer_of(&mut drawer, Ok(data));
    drawer
}

#[test]
fn a_fitted_drawer_measures_its_header() {
    let root = uze_testkit::temp::scratch("gestures-header-fit");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let fit = " float=#true size=\"fit\"";
    let body = "List each=\"mail\" { Text \"{subject}\"; }";
    let hidden = format!("<view>\nheader {{ title #false }}\n{body}\n</view>\n");
    let builds = |drawer: &Drawer<'_>| {
        let model = &drawer.driven.attach.model;
        let owner = &model.remembered.declared.slot(drawer.slot).unwrap().owner;
        let engine = model.remembered.declared.engine(owner).unwrap();
        engine.declared().expect("declared").builds()
    };

    let mut drawer = headed(&root, &home, (fit, &hidden), 1);
    let bare = card_of(&drawer);
    assert!(on_screen(&mut drawer.driven, "Inbox").is_none());
    let before = builds(&drawer);
    drawer.driven.frame();
    assert!(builds(&drawer) <= before + 1, "asked once");

    // With a reason where the body was, the host heads it; one row, too.
    answer_of(&mut drawer, Err("no answer".to_owned()));
    let failed = card_of(&drawer);
    assert!(on_screen(&mut drawer.driven, "Inbox").is_some());
    assert!(failed.height > 3, "the reason under the title");
    let before = builds(&drawer);
    drawer.driven.frame();
    assert!(builds(&drawer) <= before + 1, "asked once");

    answer_of(&mut drawer, Ok(mail(1)));
    assert_eq!(card_of(&drawer), bare, "and hidden again");
    let _ = std::fs::remove_dir_all(root);

    // Withheld until the operator allows it: one row of the host's more,
    // over the one that says why in the place of the one row of mail.
    let root = uze_testkit::temp::scratch("gestures-header-fit-withheld");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut drawer = headed_by_consent(&root, &home, (fit, &hidden), 1);
    assert_eq!(card_of(&drawer), bare);
    withhold_it(&mut drawer);
    let withheld = card_of(&drawer);
    assert_eq!(withheld.height, bare.height + 1, "exactly the title's row");
    assert!(on_screen(&mut drawer.driven, "Inbox").is_some());
    assert!(on_screen(&mut drawer.driven, "needs your review").is_some());
    let before = builds(&drawer);
    drawer.driven.frame();
    assert!(builds(&drawer) <= before + 1, "asked once");
    answer_of(&mut drawer, Ok(mail(1)));
    assert_eq!(card_of(&drawer), bare, "allowed, and hidden again");
    assert!(on_screen(&mut drawer.driven, "Inbox").is_none());
    let _ = std::fs::remove_dir_all(root);

    let root = uze_testkit::temp::scratch("gestures-header-fit-titled");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let titled = hidden.replace("title #false", "title \"Post\"");
    let drawer = headed(&root, &home, (fit, &titled), 1);
    assert_eq!(card_of(&drawer).height, bare.height + 1, "exactly one row");
    let _ = std::fs::remove_dir_all(root);
}

/// What the drawer's door on the bar says, its extension enabled here.
fn door_of(drawer: &mut Drawer<'_>) -> String {
    let declared = &mut drawer.driven.attach.model.remembered.declared;
    for hosted in declared.extensions.values_mut() {
        hosted.per_project = false;
    }
    drawer.driven.frame();
    let buffer = drawer.buffer();
    let slot = drawer.slot;
    let door = drawer
        .driven
        .hit(|hit| *hit == WorkspaceHit::ToggleDrawer(slot));
    (door.left()..door.right())
        .map(|x| buffer[(x, door.y)].symbol())
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Whatever a view writes for a title, what the host names the surface by
/// is the manifest's: its door, and what heads it while it is withheld.
#[test]
fn a_written_title_is_never_what_the_host_calls_the_surface() {
    for written in ["title \"Post\"", "title #false"] {
        let root = uze_testkit::temp::scratch("gestures-header-named");
        let home = uze_application::UzeHome::at(root.join("uze"));
        let view = TITLED.replace("title \"Post\"", written);
        let mut drawer = headed_by_consent(&root, &home, ("", &view), 3);
        assert!(!drawer.rows()[0].contains("Inbox"), "{written}");
        assert_eq!(door_of(&mut drawer), "inbox", "{written}");

        withhold_it(&mut drawer);
        let rows = drawer.rows();
        assert_eq!(rows[0].trim(), "Inbox", "{written}: {rows:#?}");
        let says = rows.iter().any(|row| row.contains("needs your review"));
        assert!(says, "{written}: {rows:#?}");
        assert!(!rows.iter().any(|row| row.contains("Post")), "{rows:#?}");
        assert_eq!(listed(&drawer), [""; 0], "{written}: nothing to run");
        let _ = std::fs::remove_dir_all(root);
    }
}

/// What the row had no room for is told to the engine, whose account of the
/// view the inspector draws.
#[test]
fn the_inspector_is_told_what_a_header_had_no_room_for() {
    let root = uze_testkit::temp::scratch("gestures-header-told");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let long = TITLED.replace(
        "Button \"Sync\"",
        "Button \"Synchronise every single mailbox again\"",
    );
    let mut drawer = headed(&root, &home, ("", &long), 3);
    let absent = |drawer: &Drawer<'_>| -> bool {
        let declared = &drawer.driven.attach.model.remembered.declared;
        let slot = declared.slot(drawer.slot).unwrap();
        let inspected = declared.engine(&slot.owner).unwrap().inspect("inbox");
        let without_room = format!("absent: {}", uze_extensions::declared::NO_ROOM);
        inspected
            .nodes
            .iter()
            .any(|node| node.contains(&without_room))
    };
    assert!(!absent(&drawer), "it fits");
    drawer.driven.attach.model.dock_width = Some(46);
    drawer.driven.frame();
    assert!(on_screen(&mut drawer.driven, "synchronise").is_none());
    assert!(absent(&drawer), "and is said to have left");
    drawer.driven.attach.model.dock_width = Some(80);
    drawer.driven.frame();
    assert!(!absent(&drawer), "until it fits again");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_hidden_title_leaves_the_hosts_parts() {
    let root = uze_testkit::temp::scratch("gestures-header-host");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let view = TITLED
        .replace("title \"Post\"", "title #false")
        .replace("Tabs id=\"tab\" { Tab \"open\"; Tab \"merged\" }\n", "")
        .replace(" show=\"ui.tab=open\"", "")
        .replace("Text \"nothing merged\" show=\"ui.tab=merged\"\n", "");
    let mut drawer = headed(&root, &home, ("", &view), 3);
    assert!(!drawer.rows().iter().any(|row| row.contains("Inbox")));

    // The button ends the row right under the mark that closes the drawer.
    let close = drawer.driven.hit(|hit| *hit == WorkspaceHit::CloseDrawer);
    let sync = drawer.driven.hit(|hit| {
        matches!(
            hit,
            WorkspaceHit::Extension(ExtensionHit {
                hit: ViewHit::Node {
                    act: NodeAct::Press,
                    ..
                },
                ..
            })
        )
    });
    assert_eq!(sync.y, close.y + 1);
    assert!(!sync.intersects(close));
    let first = |x, y, model: &WorkspaceModel| model.hit_at(x, y);
    let model = &drawer.driven.attach.model;
    assert_eq!(
        first(close.x, close.y, model),
        Some(WorkspaceHit::CloseDrawer)
    );
    let card = card_of(&drawer);
    assert_eq!(
        first(card.x, card.y + 1, model),
        Some(WorkspaceHit::ResizeDock),
        "its edge, beside the header too"
    );

    // Lit while it holds the keys, and called by the manifest's name where
    // the host names it.
    press_the_second_row(&mut drawer);
    assert_eq!(
        hairline(&mut drawer),
        crate::ui::theme::color(Token::Accent)
    );
    assert_eq!(door_of(&mut drawer), "inbox", "its door");

    // The index names its action by the manifest's label.
    drawer.key("f1");
    for letter in ["s", "y", "n", "c"] {
        drawer.key(letter);
    }
    assert!(
        on_screen(&mut drawer.driven, "Sync").is_some(),
        "the index lists it"
    );
    drawer.key("esc");

    // Nothing good to draw: the host's title and its reason, no control.
    answer_of(&mut drawer, Err("no answer".to_owned()));
    let rows = drawer.rows();
    assert_eq!(rows[0].trim(), "Inbox", "{rows:#?}");
    assert!(!rows.iter().any(|row| row.contains("sync")), "{rows:#?}");
    answer_of(&mut drawer, Ok(mail(3)));

    drawer.driven.press(close.x, close.y);
    drawer.driven.frame();
    assert!(drawer.driven.attach.model.open_drawer().is_none(), "closed");
    let room = Rect::new(0, 0, 200, 60);
    drawer.driven.attach.model.toggle_drawer(drawer.slot, room);
    drawer.driven.frame();
    press_the_second_row(&mut drawer);
    drawer.key("esc");
    assert!(drawer.driven.attach.model.open_drawer().is_none(), "by Esc");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_broken_save_keeps_the_last_header() {
    let root = uze_testkit::temp::scratch("gestures-header-broken");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut drawer = headed(&root, &home, ("", TITLED), 30);
    let before = drawer.rows()[0].clone();
    let model = &mut drawer.driven.attach.model;
    let (identity, hosted) = model.remembered.declared.extensions.iter().next().unwrap();
    let answer = super::ExtensionAnswer {
        preferences: Default::default(),
        discovery: false,
        discovered: None,
        recompiled: vec![identity.clone()],
        records: Default::default(),
        loaded: vec![super::LoadedExtension {
            installed: hosted.installed.clone(),
            stamp: 0,
            compiled: Err((1..=6)
                .map(|line| uze_application::ExtensionDiagnostic {
                    file: "inbox.uze".to_owned(),
                    line,
                    column: 5,
                    message: "unknown node `Tabz`".to_owned(),
                    suggestion: None,
                })
                .collect()),
            data: Default::default(),
        }],
    };
    model.absorb_extension_answer(answer);
    drawer.driven.frame();
    let rows = drawer.rows();
    assert_eq!(rows[0], before, "the header as it was");
    let banner = rows.iter().position(|row| row.contains("unknown node"));
    assert!(banner.is_some_and(|row| row > 1), "{rows:#?}");
    let (x, y) = drawer.at("merged");
    drawer.driven.press(x, y);
    drawer.driven.frame();
    assert!(on_screen(&mut drawer.driven, "nothing merged").is_some());

    // However short the card, the banner stays under the header.
    let mut short = 0;
    for height in 4..14 {
        drawer.driven.area.height = height;
        drawer.driven.frame();
        let card = drawer.driven.attach.model.dock_drawn.get();
        if card.is_some_and(|card| card.height > 2) {
            let rows = drawer.rows();
            assert!(rows[0].starts_with(" Post"), "{height}: {rows:#?}");
            short += usize::from(rows.len() < 5);
        }
    }
    assert!(
        short > 0,
        "one short enough for the banner to reach the top"
    );
    let _ = std::fs::remove_dir_all(root);
}

/// The clock of a header turns over a body where nothing moves, and the
/// drawer asks for the next frame.
#[test]
fn a_clock_in_a_header_keeps_a_still_drawer_moving() {
    let moves = |view: &str| {
        let root = uze_testkit::temp::scratch("gestures-header-clock");
        let home = uze_application::UzeHome::at(root.join("uze"));
        let mut drawer = headed(&root, &home, ("", view), 1);
        let area = drawer.driven.area;
        let animates = frame_and_hits_at(&mut drawer.driven.attach.model, area).2;
        let _ = std::fs::remove_dir_all(root);
        animates
    };
    let still = "<view>\nText \"a note\"\n</view>\n";
    let clock = "<view>\nheader { trailing { Elapsed since=\"2026-01-01T00:00:00Z\" } }\nText \"a note\"\n</view>\n";
    assert!(!moves(still));
    assert!(moves(clock));
}

/// A toggle over a list whose rows each hold a button.
const CONTROLS: &str = r#"<view>
Stack {
    Toggle "Regions" id="regions"
    Text "in eu-west" show="ui.regions=true"
    List id="mail" each="mail" {
        Row gap=1 {
            Text "{subject}" grow=#true
            Button "Archive" action="archive" item="{.}"
        }
    }
}
</view>
"#;

/// The view standing in the pane, or the overlay over it, its controls
/// walked and pressed with the keys: the arrows and Tab both ways, Enter
/// and Space. One out of sight is brought there before it is pressed.
#[test]
fn a_views_controls_are_walked_and_pressed_from_the_keyboard() {
    for slot in ["view", "overlay"] {
        let root = uze_testkit::temp::scratch(&format!("gestures-controls-{slot}"));
        let home = uze_application::UzeHome::at(root.join("uze"));
        let mut model = hosting_in(slot, &root, &home, CONTROLS, &mail(60));
        let id = slot_of(&model, "inbox");
        match slot {
            "view" => super::open_surface(&mut model, id),
            _ => model.open_overlay(id),
        }
        let mut driven = driven(model, &home).on_a_roomy_terminal();
        driven.frame();
        let key = |driven: &mut Driven<'_>, name: &str| {
            driven.press_key(key_event(uze_keys::Chord::parse(name).unwrap()));
            driven.frame();
        };
        let shows = |driven: &mut Driven<'_>, text: &str| on_screen(driven, text).is_some();
        assert!(shows(&mut driven, "←→ controls"), "{slot}");
        assert!(!shows(&mut driven, "enter press"), "{slot}");

        // An overlay opens with its first row chosen, and the toggle is
        // the control before it.
        key(&mut driven, if slot == "view" { "right" } else { "left" });
        assert!(shows(&mut driven, "enter press"), "{slot}");
        key(&mut driven, "space");
        assert!(shows(&mut driven, "in eu-west"), "{slot}: switched on");
        key(&mut driven, "right");
        key(&mut driven, "left");
        key(&mut driven, "enter");
        assert!(!shows(&mut driven, "in eu-west"), "{slot}: back, and off");

        key(&mut driven, "shift+tab");
        assert!(
            shows(&mut driven, "Subject 59"),
            "{slot}: back around to the last, brought into sight"
        );
        key(&mut driven, "enter");
        let copied = driven.attach.model.clipboard.take();
        assert_eq!(copied.as_deref(), Some("archived m59"), "{slot}");

        // Scrolled away from, the last is not pressed unseen.
        for _ in 0..10 {
            key(&mut driven, "pageup");
        }
        assert!(!shows(&mut driven, "Subject 59"), "{slot}");
        key(&mut driven, "enter");
        assert_eq!(driven.attach.model.clipboard, None, "{slot}");
        assert!(shows(&mut driven, "Subject 59"), "{slot}");
        key(&mut driven, "tab");
        key(&mut driven, "enter");
        assert!(shows(&mut driven, "in eu-west"), "{slot}: around again");
        let _ = std::fs::remove_dir_all(root);
    }
}

/// A drawer holding the keys is walked with the Tab it already has; Space
/// and the arrows that move a caret stay the agent's.
#[test]
fn a_drawers_controls_take_no_key_that_types_in_the_pane() {
    let root = uze_testkit::temp::scratch("gestures-controls-drawer");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let model = hosting(&root, &home, CONTROLS, &mail(3));
    let mut drawer = Drawer::open(model, &home, 20);
    let shown = |drawer: &mut Drawer<'_>| drawer.rows().iter().any(|row| row.contains("eu-west"));
    let title = drawer.at("Inbox");
    drawer.driven.press(title.0, title.1);
    drawer.driven.frame();
    drawer.key("tab");
    drawer.key("enter");
    assert!(shown(&mut drawer));
    assert_eq!(typed(&mut drawer.driven), "");
    drawer.key("space");
    assert!(shown(&mut drawer), "not pressed");
    assert_eq!(typed(&mut drawer.driven), " ");
    drawer.driven.press(title.0, title.1);
    drawer.key("left");
    assert_eq!(typed(&mut drawer.driven), "\u{1b}[D");
    let _ = std::fs::remove_dir_all(root);
}

const FIELDS: &str = r#"<view>
Stack {
    Field id="who" placeholder="Filter"
    List id="mail" each="mail" {
        Text "{subject}"
    }
}
</view>
"#;

/// A field of a view and of the overlay over one takes what is typed and
/// what is pasted, its bar says Esc ends the typing rather than closing
/// what is open, and the surface is still there once it did.
#[test]
fn a_field_takes_what_is_typed_in_a_view_and_in_an_overlay() {
    for slot in ["view", "overlay"] {
        let root = uze_testkit::temp::scratch(&format!("gestures-field-{slot}"));
        let home = uze_application::UzeHome::at(root.join("uze"));
        let mut model = hosting_in(slot, &root, &home, FIELDS, &mail(3));
        let id = slot_of(&model, "inbox");
        match slot {
            "view" => super::open_surface(&mut model, id),
            _ => model.open_overlay(id),
        }
        let mut driven = driven(model, &home).on_a_roomy_terminal();
        driven.frame();
        let (x, y) = on_screen(&mut driven, "Filter").unwrap();
        driven.press(x, y);
        driven.frame();
        let key = |driven: &mut Driven<'_>, name: &str| {
            driven.press_key(key_event(uze_keys::Chord::parse(name).unwrap()));
            driven.frame();
        };
        let shows = |driven: &mut Driven<'_>, text: &str| on_screen(driven, text).is_some();
        for name in ["h", "i", "space", "q"] {
            key(&mut driven, name);
        }
        assert!(shows(&mut driven, "hi q"), "{slot}: typed");
        driven.paste("uiet");
        driven.frame();
        assert!(shows(&mut driven, "hi quiet"), "{slot}: pasted");
        assert!(shows(&mut driven, "esc stop typing"), "{slot}");
        assert!(!shows(&mut driven, "esc close"), "{slot}");

        key(&mut driven, "esc");
        assert!(!shows(&mut driven, "stop typing"), "{slot}");
        key(&mut driven, "z");
        assert!(shows(&mut driven, "hi quiet"), "{slot}: kept");
        assert!(!shows(&mut driven, "quietz"), "{slot}: typing ended");
        assert_eq!(typed(&mut driven), "", "{slot}: nothing reached the pane");
        key(&mut driven, "esc");
        assert!(
            !shows(&mut driven, "Subject 1"),
            "{slot}: and then it closed"
        );
        let _ = std::fs::remove_dir_all(root);
    }
}

/// A field of a drawer takes what is typed only once it was opened for
/// typing in a drawer holding the keys, and a key it does not answer, a
/// press outside it or Esc ends that, its caret with it: nothing typed
/// after is the drawer's.
#[test]
fn a_drawers_field_takes_what_is_typed_only_while_it_is_typed_into() {
    let root = uze_testkit::temp::scratch("gestures-field-drawer");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut model = hosting(&root, &home, FIELDS, &mail(3));
    let pane = model.focused_pane();
    let agent = super::render::blank_pane(pane, 80, 24);
    model.panes.insert(pane, agent);
    let mut drawer = Drawer::open(model, &home, 20);
    let shown = |drawer: &mut Drawer<'_>, text: &str| {
        let rows = drawer.rows();
        // The whole value: nothing of a word follows it.
        rows.iter().any(|row| {
            row.split_once(text)
                .is_some_and(|(_, after)| !after.starts_with(char::is_alphanumeric))
        })
    };
    let title = drawer.at("Inbox");
    drawer.driven.press(title.0, title.1);
    drawer.driven.frame();
    drawer.key("tab");
    drawer.key("x");
    assert_eq!(
        typed(&mut drawer.driven),
        "x",
        "a focused field is not typed into"
    );
    assert!(shown(&mut drawer, "Filter"), "still empty");

    // By the keys alone: Tab to the field, Enter to type in it.
    drawer.driven.press(title.0, title.1);
    drawer.key("tab");
    drawer.key("enter");
    for name in ["h", "i", "space", "q"] {
        drawer.key(name);
    }
    drawer.driven.paste("uiet");
    drawer.driven.frame();
    assert!(shown(&mut drawer, "hi quiet"), "{:#?}", drawer.rows());
    assert_eq!(
        typed(&mut drawer.driven),
        "",
        "none of it reached the agent"
    );
    drawer.key("backspace");
    assert!(shown(&mut drawer, "hi quie"));

    // Esc ends the typing and leaves the drawer open.
    drawer.key("esc");
    assert!(shown(&mut drawer, "hi quie"), "still open");
    drawer.key("y");
    assert!(shown(&mut drawer, "hi quie"));
    assert_eq!(typed(&mut drawer.driven), "y");

    // A chord of the agent's is the agent's, and so is what follows it.
    let field = drawer.at("hi quie");
    drawer.driven.press(field.0, field.1);
    drawer.driven.frame();
    drawer.key("s");
    assert!(shown(&mut drawer, "hi quies"), "a click opens it too");
    drawer.key("ctrl+c");
    drawer.key("n");
    assert_eq!(typed(&mut drawer.driven), "\u{3}n");
    assert!(shown(&mut drawer, "hi quies"));

    // Given the keys back, it is not typed into where it was left.
    drawer.driven.press(title.0, title.1);
    drawer.driven.frame();
    drawer.key("o");
    assert_eq!(typed(&mut drawer.driven), "o");
    assert!(shown(&mut drawer, "hi quies"));
    let _ = std::fs::remove_dir_all(root);
}

const UNDER_A_ROW: &str = r#"<view>
header {
    title {
        Tabs id="tab" {
            Tab "New" value="new"
            Tab "Old" value="old"
        }
    }
    trailing {
        Button "Refresh" action="sync"
    }
}
Stack {
    Toggle "Regions" id="regions"
    Text "in eu-west" show="ui.regions=true"
    Text "old mail" show="ui.tab=old"
}
</view>
"#;

/// Tabs on a drawer's header row have its Tab, as tabs in its body do; and
/// with none, Tab goes to the controls under the row and never to its
/// button, which has a key of its own. The row draws the same whatever is
/// focused.
#[test]
fn a_drawers_header_keeps_tab_for_its_tabs_and_its_button_out_of_the_ring() {
    let tabs = UNDER_A_ROW.find("    title {").unwrap()..UNDER_A_ROW.find("    trailing").unwrap();
    let without_tabs = UNDER_A_ROW
        .replace(&UNDER_A_ROW[tabs], "")
        .replace("    Text \"old mail\" show=\"ui.tab=old\"\n", "");
    for (source, switches) in [(UNDER_A_ROW, true), (without_tabs.as_str(), false)] {
        let root = uze_testkit::temp::scratch(&format!("gestures-headed-{switches}"));
        let home = uze_application::UzeHome::at(root.join("uze"));
        let mut drawer = headed(&root, &home, ("", source), 3);
        let shows = |drawer: &mut Drawer<'_>, text: &str| {
            drawer.rows().iter().any(|row| row.contains(text))
        };
        let (x, y) = drawer.at("regions");
        drawer.driven.press(x, y);
        drawer.driven.frame();
        drawer.key("enter");
        assert!(!shows(&mut drawer, "in eu-west"), "pressed on and off");
        let head = drawer.at("refresh");
        drawer.key("tab");
        assert_eq!(drawer.at("refresh"), head);
        assert_eq!(shows(&mut drawer, "old mail"), switches);
        drawer.key("enter");
        assert!(
            shows(&mut drawer, "in eu-west"),
            "the toggle is still the one focused"
        );
        assert_eq!(
            drawer.recorded(),
            [],
            "and the header's button was not pressed"
        );
        let _ = std::fs::remove_dir_all(root);
    }
}

/// A view an action shows is opened where the agent in front stands,
/// unless it is the one in the pane and holds the question just put to it.
#[test]
fn a_shown_view_is_opened_unless_it_stands_asking() {
    let root = uze_testkit::temp::scratch("gestures-shown");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let declared = MANIFEST
        .replace(
            "slot=\"drawer\"",
            "slot=\"view\"",
        )
        .replace(
            "source \"mail\" {",
            "surface \"note\" slot=\"view\" view=\"note.uze\" source=\"mail\" title=\"Note\"\n\nsource \"mail\" {",
        )
        + "action \"clear\" label=\"Clear\" on=\"note\" confirm=\"Clear it all?\" { clipboard \"cleared\"; }\n";
    let note = "<view>\nButton \"Clear\" action=\"clear\"\n</view>\n";
    let views = [("inbox.uze", MAIL), ("note.uze", note)];
    let mut model = hosting_declared(&root, &home, &declared, &views, &mail(3));
    let (inbox, note) = (slot_of(&model, "inbox"), slot_of(&model, "note"));
    let here = model.focused_cwd();
    super::open_surface_on(&mut model, note, root.clone());
    assert_ne!(model.open_root, here);
    model.show_surface(inbox, "note");
    assert_eq!(model.open_root, here, "brought to the agent in front");

    let mut driven = driven(model, &home);
    driven.area = Rect::new(0, 0, 200, 24);
    driven.frame();
    let clear = on_screen(&mut driven, "clear").expect("the button");
    driven.press(clear.0, clear.1);
    assert!(driven.attach.model.view_asks());
    driven.attach.model.show_surface(inbox, "note");
    assert!(driven.attach.model.view_asks(), "still asking");
    driven.attach.model.show_surface(note, "inbox");
    assert_eq!(driven.attach.model.open_slot, Some(inbox), "another one");
    let _ = std::fs::remove_dir_all(root);
}
