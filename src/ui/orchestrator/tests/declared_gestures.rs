//! A plugin's drawer under the keyboard and the pointer, through the real
//! client: an installed extension compiled from its files, scrolled by
//! rows the frame drew, paged, chosen from by either hand, and hovered a
//! whole row at a time.

use super::support::*;
use super::{WorkspaceHit, WorkspaceModel};
use crossterm::event::MouseEventKind;
use ratatui::layout::Rect;
use uze_extensions::ExtensionHit;
use uze_extensions::view::{NodeAct, ViewHit};
use uze_theme::Token;

const MANIFEST: &str = r#"protocol 1
id "inbox"
name "Inbox"
description "What waits for the operator"

wants "clipboard"

surface "inbox" slot="drawer" view="inbox.uze" source="mail" title="Inbox"

source "mail" { fixture "fixtures/mail.json"; }

action "read" label="Read" on="inbox" { clipboard "{id}"; }
action "archive" label="Archive" on="inbox" { clipboard "archived {id}"; }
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

fn mail(count: usize) -> serde_json::Value {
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
fn hosting_in(
    slot: &str,
    root: &std::path::Path,
    home: &uze_application::UzeHome,
    view: &str,
    data: &serde_json::Value,
) -> WorkspaceModel {
    let written = root.join("written");
    let extension = written.join("extensions/inbox");
    std::fs::create_dir_all(extension.join("fixtures")).unwrap();
    std::fs::write(
        written.join("plugin.json"),
        r#"{ "name": "post", "version": "1.0.0", "description": "Mail." }"#,
    )
    .unwrap();
    let declared = MANIFEST.replace("slot=\"drawer\"", &format!("slot=\"{slot}\""));
    std::fs::write(extension.join("extension.kdl"), declared).unwrap();
    std::fs::write(extension.join("inbox.uze"), view).unwrap();
    std::fs::write(extension.join("fixtures/mail.json"), data.to_string()).unwrap();
    let market = root.join("market");
    let manifest = serde_json::json!({
        "name": "studio",
        "plugins": [{ "name": "post", "source": "./plugins/post", "description": "Mail." }],
    });
    uze_testkit::marketplace::stage(
        &market,
        &manifest.to_string(),
        &[("post".to_owned(), written)],
    );
    let app = uze_application::UzeApplication::new(home.clone(), Vec::new());
    app.marketplace()
        .add(&market.display().to_string())
        .unwrap();
    app.marketplace().link("studio", &market).unwrap();
    app.marketplace()
        .install_plugin("post@studio", &uze_application::AlwaysTrust)
        .unwrap();

    let (mut model, first, _second) = two_agents_with_shells();
    select_tab(&mut model, first);
    model.remembered.declared.discovered_at = Some(std::time::Instant::now());
    let (sender, receiver) = std::sync::mpsc::channel();
    super::spawn_extension_job(
        home,
        super::ExtensionJob::Discover(Default::default()),
        sender,
    );
    let answer = receiver
        .recv_timeout(std::time::Duration::from_secs(60))
        .expect("the discovery answers");
    assert!(model.absorb_extension_answer(answer));
    model
}

/// The drawer open 80 columns wide on a terminal `rows` tall.
struct Drawer<'a> {
    driven: Driven<'a>,
    slot: u32,
}

impl Drawer<'_> {
    fn open<'a>(
        mut model: WorkspaceModel,
        home: &'a uze_application::UzeHome,
        rows: u16,
    ) -> Drawer<'a> {
        let slot = model
            .declared_drawers()
            .next()
            .expect("the drawer is offered")
            .id;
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

/// A picker opens on its first row, so Enter chooses it at once; its page
/// keys read it through as a drawer's do.
#[test]
fn an_overlay_answers_the_page_keys_and_enter() {
    let root = uze_testkit::temp::scratch("gestures-overlay");
    let home = uze_application::UzeHome::at(root.join("uze"));
    let mut model = hosting_in("overlay", &root, &home, MAIL, &mail(30));
    let slot = model
        .remembered
        .declared
        .slots
        .iter()
        .find(|slot| slot.is_overlay())
        .expect("the overlay is offered")
        .id;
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
    assert_eq!(driven.attach.model.clipboard.as_deref(), Some("m0"));
    let _ = std::fs::remove_dir_all(root);
}
