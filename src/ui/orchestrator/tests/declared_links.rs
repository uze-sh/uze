//! Pages opened from an extension's surface, through the real client: an
//! installed extension the operator accepted, its links pressed by either
//! hand, and what the workspace says before, after and instead.

use super::declared_gestures::{MANIFEST, hosting_declared, on_screen};
use super::declared_keys::*;
use super::declared_notify::Answering;
use super::support::*;
use crossterm::event::{Event, KeyEventKind, MouseButton, MouseEventKind};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use uze_application::{Asker, UzeApplication, UzeHome};
use uze_extensions::contract::Extension as _;
use uze_platform::desktop::WebPage;

const PLACES: [&str; 3] = ["drawer", "view", "overlay"];

/// A link in each row of a list whose rows have an action of their own.
const LINKS: &str = r#"<view>
Stack {
    Text "the top"
    List id="mail" each="mail" action="read" {
        Row gap=1 {
            Text "{subject}"
            Text "!{id}" href="{url}"
        }
    }
}
</view>
"#;

fn mail(urls: &[&str]) -> Value {
    let row = |(nth, url): (usize, &&str)| json!({ "id": format!("{nth}"), "subject": format!("row {nth}"), "url": url });
    json!({ "mail": urls.iter().enumerate().map(row).collect::<Vec<_>>() })
}

const ONE: &str = "https://gitlab.com/group/project/-/merge_requests/1887";
const TWO: &str = "https://gitlab.com/group/project/-/issues/2";

fn manifest(slot: &str) -> String {
    MANIFEST
        .replace("slot=\"drawer\"", &format!("slot=\"{slot}\""))
        .replace(
            "wants \"clipboard\"",
            "wants \"clipboard\" \"open-url:gitlab.com\"",
        )
        + "action \"go\" label=\"Go\" on=\"inbox\" key=\"o\" { open-url \"{url}\"; }\n"
        + "action \"sure\" label=\"Sure\" on=\"inbox\" confirm=\"Open it?\" { open-url \"{url}\"; }\n"
        + "action \"find\" label=\"Find\" on=\"inbox\" { open-url \"https://gitlab.com/search?q={form.words}\"; with \"form.words\"; }\n"
        + "action \"within\" label=\"Within\" on=\"inbox\" { open-url \"{url}\"; with \"form.words\"; }\n"
        + "action \"search\" label=\"Search\" on=\"inbox\" { open-url \"https://gitlab.com/{group}?q={form.words}\"; with \"form.words\"; }\n"
}

/// The key that copies the address being named.
fn copies() -> String {
    uze_keys::active()
        .chord_for(uze_keys::Action::CopyAddress, &[uze_keys::Scope::Link])
        .expect("it has one")
        .to_string()
}

/// A surface the operator accepted and enabled where the agent works, seen
/// for as long as it takes, on a clock of the test's own.
struct Linked<'a> {
    desk: Desk<'a>,
    clock: Instant,
}

/// The one extension `model` hosts, accepted in `home` and enabled where its
/// agent stands.
pub(super) fn accepted(model: &mut super::WorkspaceModel, home: &UzeHome) {
    let declared = &model.remembered.declared;
    let identity = declared
        .extensions
        .keys()
        .next()
        .expect("it is hosted")
        .clone();
    let app = UzeApplication::new(home.clone(), Vec::new());
    let extensions = app.extensions();
    let shown = extensions.digest(&identity).unwrap();
    extensions
        .consent(&identity, &shown, Asker::Operator)
        .unwrap();
    extensions
        .enable(&identity, std::path::Path::new("/repo"), Asker::Operator)
        .unwrap();
    for agent in ["/repo/.worktrees/a", "/repo/.worktrees/b"] {
        let root = std::path::Path::new("/repo");
        place_found(model, std::path::Path::new(agent), root, Ok(()));
    }
    let known = model.remembered.declared.known();
    answered(model, home, super::ExtensionJob::Discover(known));
}

fn linked<'a>(slot: &str, scratch: &'a Scratch, view: &str, data: &Value) -> Linked<'a> {
    let (root, home) = scratch.at();
    let model = hosting_declared(root, home, &manifest(slot), &[("inbox.uze", view)], data);
    linked_to(model, slot, home)
}

fn linked_to<'a>(mut model: super::WorkspaceModel, slot: &str, home: &'a UzeHome) -> Linked<'a> {
    accepted(&mut model, home);
    let mut linked = Linked {
        desk: desk_of(slot, model, home),
        clock: Instant::now(),
    };
    linked.desk.driven.hurried = true;
    linked.waits(0);
    linked.waits(0);
    linked.waits(301);
    linked
}

impl Linked<'_> {
    /// A frame, and a turn of the loop `after` milliseconds on.
    fn waits(&mut self, after: u64) {
        self.clock += Duration::from_millis(after);
        let clock = self.clock;
        self.desk.driven.attach.model.pass_engines(clock);
        self.desk.driven.frame();
    }

    /// Answers every script the extension has asked to run with `envelope`.
    fn answers(&mut self, envelope: uze_contract::Envelope) {
        let extension = {
            let declared = &self.desk.driven.attach.model.remembered.declared;
            declared.slot(self.desk.slot).unwrap().owner.clone()
        };
        let host = Answering(envelope);
        for job in self.desk.engine().jobs() {
            let answer = super::EngineAnswer {
                extension: extension.clone(),
                answer: (job.run)(&host),
            };
            self.desk.driven.attach.model.absorb_engine_answer(answer);
        }
        self.desk.driven.frame();
    }

    fn points_at(&mut self, text: &str) {
        let at = on_screen(&mut self.desk.driven, text);
        let (x, y) = at.unwrap_or_else(|| panic!("no {text} in\n{}", self.screen()));
        self.desk.driven.mouse(x, y, MouseEventKind::Moved);
        self.desk.driven.frame();
    }

    /// The addresses handed to be opened since last asked.
    fn asked(&mut self) -> Vec<String> {
        std::mem::take(&mut self.desk.driven.attach.model.pages.asked)
    }

    /// What was opened, once the thread that reads the record has answered.
    fn opened(&mut self) -> Vec<String> {
        let deadline = Instant::now() + Duration::from_secs(60);
        while self.desk.driven.attach.model.pages.is_out() {
            assert!(Instant::now() < deadline, "the opening never answered");
            self.desk.driven.attach.absorb_pages();
            std::thread::sleep(Duration::from_millis(2));
        }
        crate::ui::worker::opened::pages()
    }

    fn screen(&mut self) -> String {
        self.desk.driven.frame();
        let drawn = &self.desk.driven.drawn;
        (0..drawn.area.height)
            .map(|y| {
                (0..drawn.area.width)
                    .map(|x| drawn[(x, y)].symbol())
                    .collect::<String>()
                    + "\n"
            })
            .collect()
    }

    fn clipboard(&mut self) -> Option<String> {
        self.desk.driven.attach.model.clipboard.take()
    }

    /// Gives the keys to the surface and stands them on its first link.
    fn focuses_the_link(&mut self) {
        self.desk.click("the top");
        let first = |linked: &mut Self| {
            let (_, hit) = linked.desk.driven.attach.model.pages.first()?;
            let engine = linked.desk.engine();
            (engine.page_of_enter("inbox")?.hit == hit).then_some(())
        };
        for _ in 0..8 {
            self.desk.key("tab");
            if first(self).is_some() {
                self.waits(0);
                self.waits(301);
                return;
            }
        }
        panic!("the keys never stood on it: {}", self.screen());
    }

    fn toasts(&self) -> Vec<(String, String)> {
        let toasts = &self.desk.driven.attach.model.remembered.toasts;
        toasts
            .iter()
            .map(|toast| (toast.text.clone(), toast.detail.clone()))
            .collect()
    }
}

#[test]
fn a_link_opens_by_click_and_by_key_alike() {
    for slot in PLACES {
        let scratch = Scratch::new("link-opens");
        let mut linked = linked(slot, &scratch, LINKS, &mail(&[ONE, TWO]));
        linked.desk.click("!0");
        assert_eq!(linked.opened(), [ONE], "{slot}: by a click");
        assert_eq!(
            linked.desk.engine().recorded().len(),
            1,
            "{slot}: its row was not pressed with it"
        );
        linked.waits(1001);
        linked.asked();

        linked.focuses_the_link();
        linked.desk.key("enter");
        assert_eq!(linked.opened(), [ONE], "{slot}: by Enter");
        linked.waits(1001);

        linked.desk.click("!1");
        assert_eq!(linked.opened(), [TWO], "{slot}: each its own");
    }
}

/// The terminal is told of each link of the client's own frame.
#[test]
fn the_terminal_is_told_of_the_links_in_sight() {
    for slot in PLACES {
        let scratch = Scratch::new("link-told");
        let mut linked = linked(slot, &scratch, LINKS, &mail(&[ONE, TWO]));
        let area = linked.desk.driven.area;
        let model = &mut linked.desk.driven.attach.model;
        let both = [("!0".to_owned(), ONE), ("!1".to_owned(), TWO)];
        let both = both.map(|(text, address)| (text, address.to_owned()));
        assert_eq!(links_told_at(model, area), both, "{slot}");
    }
}

#[test]
fn an_action_opens_by_its_key_and_by_its_control() {
    let view = r#"<view>
Stack {
    Text "the top"
    List id="mail" each="mail" { Text "{subject}"; }
    Button "Visit" action="go" item="{one}"
}
</view>
"#;
    let scratch = Scratch::new("link-action");
    let mut data = mail(&[ONE, TWO]);
    data["one"] = json!({ "url": ONE });
    let mut linked = linked("view", &scratch, view, &data);
    linked.desk.click("visit");
    assert_eq!(linked.opened(), [ONE]);
    linked.desk.click("row 1");
    linked.desk.key("o");
    assert_eq!(linked.opened(), [TWO], "the chosen row's");
}

/// The page an action's key would open waits to be read even where nothing
/// drawn says which it is.
#[test]
fn an_actions_key_opens_what_it_would_have_for_long_enough() {
    let view = r#"<view>
Stack { Text "the top"; List id="mail" each="mail" { Text "{subject}"; } }
</view>
"#;
    for slot in ["view", "overlay"] {
        let scratch = Scratch::new("link-key-alone");
        let mut linked = linked(slot, &scratch, view, &mail(&[ONE]));
        linked.desk.click("the top");
        linked.desk.key("down");
        linked.waits(0);
        linked.waits(301);
        linked.desk.told(mail(&[TWO]));
        linked.desk.key_before_the_frame("o");
        assert!(linked.asked().is_empty(), "{slot}: no frame had it");
        linked.desk.driven.frame();
        linked.waits(0);
        linked.waits(299);
        linked.desk.key_before_the_frame("o");
        assert!(linked.asked().is_empty(), "{slot}: too new to be read");
        linked.waits(2);
        linked.desk.key_before_the_frame("o");
        assert_eq!(linked.asked(), [TWO], "{slot}");
    }
}

#[test]
fn a_held_key_opens_one_page() {
    let scratch = Scratch::new("link-held");
    let mut linked = linked("view", &scratch, LINKS, &mail(&[ONE, TWO]));
    linked.focuses_the_link();
    // A terminal that reports no repeats sends a run of presses.
    for _ in 0..40 {
        linked.desk.key("enter");
        linked.opened();
        linked.waits(400);
    }
    assert_eq!(linked.asked(), [ONE]);
    linked.desk.click("!1");
    assert_eq!(
        linked.asked(),
        [TWO],
        "another address is another intention"
    );
    linked.opened();
    linked.waits(999);
    linked.desk.click("!1");
    linked.waits(999);
    linked.desk.click("!1");
    assert!(
        linked.asked().is_empty(),
        "each press begins the second again"
    );
    linked.waits(1000);
    linked.desk.click("!1");
    assert_eq!(linked.asked(), [TWO], "a press after it is a new one");

    let mut repeat = key_event(uze_keys::Chord::parse("enter").unwrap());
    repeat.kind = KeyEventKind::Repeat;
    linked.focuses_the_link();
    linked.waits(2000);
    linked.desk.driven.burst(vec![Event::Key(repeat)]);
    assert!(linked.asked().is_empty(), "a repeat is no press");
}

/// A list whose rows say nothing of a page, for the action's key alone.
const ROWS: &str = r#"<view>
Stack { Text "the top"; List id="mail" each="mail" { Text "{subject}"; } }
</view>
"#;

/// The person's own move to a row that was there to be read waits for
/// nothing, the key coming before another frame or after it.
#[test]
fn a_row_the_person_moves_to_opens_at_once() {
    for slot in PLACES {
        for at_once in [true, false] {
            let scratch = Scratch::new("link-row-moved");
            let mut linked = linked(slot, &scratch, ROWS, &mail(&[ONE, TWO]));
            linked.desk.click("row 0");
            linked.waits(301);
            match at_once {
                true => linked.desk.key_before_the_frame("down"),
                false => linked.desk.key("down"),
            }
            linked.desk.key("o");
            // A drawer's plain letters are the pane's.
            let opens = if slot == "drawer" { vec![] } else { vec![TWO] };
            assert_eq!(linked.asked(), opens, "{slot}: {at_once}");
        }
    }
}

/// A row out of sight was not there to be read, so the person's move to it
/// waits.
#[test]
fn a_row_the_person_moves_to_out_of_sight_waits() {
    let scratch = Scratch::new("link-row-hidden");
    let urls: Vec<String> = (0..80)
        .map(|nth| format!("https://gitlab.com/group/project/-/issues/{nth}"))
        .collect();
    let rows: Vec<&str> = urls.iter().map(String::as_str).collect();
    let mut linked = linked("view", &scratch, ROWS, &mail(&rows));
    linked.desk.click("row 0");
    linked.desk.wheel(MouseEventKind::ScrollDown, 10);
    linked.waits(0);
    linked.waits(301);
    assert!(!linked.desk.shows("row 1 "), "scrolled away");
    linked.desk.key("down");
    linked.desk.key("o");
    assert!(linked.asked().is_empty(), "it was not on screen");
    linked.waits(0);
    linked.waits(301);
    linked.desk.key("o");
    assert_eq!(linked.asked(), [rows[1]]);
}

/// A row that data put under the keys waits, as does one whose page changed
/// less than the wait before the person moved there, counted from the change.
#[test]
fn a_row_the_data_moves_to_waits_to_be_read() {
    let waits_then = |linked: &mut Linked<'_>, page: &str, why: &str| {
        linked.desk.key_before_the_frame("o");
        assert!(linked.asked().is_empty(), "{why}: no frame had it");
        linked.desk.driven.frame();
        linked.waits(0);
        linked.waits(299);
        linked.desk.key_before_the_frame("o");
        assert!(linked.asked().is_empty(), "{why}: too new to be read");
        linked.waits(2);
        linked.desk.key_before_the_frame("o");
        assert_eq!(linked.asked(), [page], "{why}");
    };
    let scratches = [(); 4].map(|()| Scratch::new("link-row-data"));
    let mut unused = scratches.iter();
    let mut chosen = |slot: &str, row: &str| {
        let scratch = unused.next().expect("one for each");
        let mut linked = linked(slot, scratch, ROWS, &mail(&[ONE, TWO, THREE]));
        linked.desk.click(row);
        linked.waits(301);
        linked
    };

    // A picker always has a row chosen: its first, when the one chosen went.
    let mut emptied = chosen("overlay", "row 2");
    emptied.desk.told(mail(&[ONE, TWO]));
    waits_then(&mut emptied, ONE, "the chosen row went");

    let mut removed = chosen("view", "row 1");
    removed.desk.told(mail(&[ONE, THREE]));
    waits_then(&mut removed, THREE, "the next one took its place");

    let mut reordered = chosen("view", "row 1");
    reordered.desk.told(mail(&[TWO, ONE, THREE]));
    waits_then(&mut reordered, ONE, "another item is in its place");

    let mut changed = chosen("view", "row 0");
    changed.desk.told(mail(&[ONE, THREE]));
    changed.desk.driven.frame();
    changed.waits(0);
    changed.waits(200);
    changed.desk.key("down");
    changed.waits(99);
    changed.desk.key("o");
    assert!(changed.asked().is_empty(), "its page had just changed");
    changed.waits(2);
    changed.desk.key("o");
    assert_eq!(changed.asked(), [THREE], "counted from the change");
}

/// A list whose rows open their page, by Enter and by the action's key.
const GOES: &str = r#"<view>
Stack { Text "the top"; List id="mail" each="mail" action="go" { Text "{subject}"; } }
</view>
"#;
const THREE: &str = "https://gitlab.com/group/project/-/issues/3";

/// How long a row was drawn is not how long the keys were on it: both keys
/// that open it wait from when the choice came there.
#[test]
fn a_row_that_opens_waits_from_when_the_data_chose_it() {
    for key in ["o", "enter"] {
        for framed in [false, true] {
            let scratch = Scratch::new("link-row-fell");
            let mut linked = linked("overlay", &scratch, GOES, &mail(&[ONE, TWO, THREE]));
            linked.desk.key("down");
            linked.desk.key("down");
            linked.waits(301);
            linked.desk.told(mail(&[ONE, TWO]));
            if framed {
                linked.desk.driven.frame();
                linked.waits(0);
                linked.waits(50);
            }
            linked.desk.key_before_the_frame(key);
            assert!(linked.asked().is_empty(), "{key}, {framed}: too new");
            linked.desk.driven.frame();
            linked.waits(0);
            linked.waits(301);
            linked.desk.key(key);
            assert_eq!(linked.asked(), [ONE], "{key}, {framed}");
        }
    }
}

/// Enter on a row the person just moved to opens the page it has shown.
#[test]
fn enter_opens_at_once_the_row_the_person_moved_to() {
    for slot in PLACES {
        let scratch = Scratch::new("link-row-enter");
        let mut linked = linked(slot, &scratch, GOES, &mail(&[ONE, TWO]));
        linked.desk.click("the top");
        linked.desk.key("down");
        linked.desk.key("down");
        linked.waits(301);
        linked.desk.key("up");
        linked.desk.key("enter");
        assert_eq!(linked.asked(), [ONE], "{slot}");
    }
}

/// Two lists, the first of which opens pages.
const LISTS: &str = r#"<view>
Stack {
    Text "the top"
    List id="mail" each="mail" action="go" { Text "{subject}"; }
    List id="more" each="more" action="read" { Text "{subject}"; }
}
</view>
"#;

/// The keys that fall back to another list, its own one empty, are as new
/// there as on any row the data chose.
#[test]
fn the_keys_an_emptied_list_gives_back_wait_on_the_other() {
    let both = |more: &[&str]| {
        let mut data = mail(&[ONE, TWO]);
        data["more"] = json!(
            more.iter()
                .map(|subject| json!({ "id": subject, "subject": subject }))
                .collect::<Vec<_>>()
        );
        data
    };
    for framed in [false, true] {
        let scratch = Scratch::new("link-two-lists");
        let mut linked = linked("view", &scratch, LISTS, &both(&["another"]));
        linked.desk.click("row 1");
        linked.desk.click("another");
        linked.waits(1001);
        linked.opened();
        linked.asked();
        linked.desk.told(both(&[]));
        if framed {
            linked.desk.driven.frame();
            linked.waits(0);
            linked.waits(50);
        }
        linked.desk.key_before_the_frame("enter");
        assert!(linked.asked().is_empty(), "{framed}");
        linked.desk.driven.frame();
        linked.waits(0);
        linked.waits(301);
        linked.desk.key("enter");
        assert_eq!(linked.asked(), [TWO], "{framed}: once it was there");
    }
}

/// What stands over a surface hides it, so nothing there is read meanwhile.
#[test]
fn a_covered_surface_is_not_read_meanwhile() {
    for keys in [
        ["o"].as_slice(),
        &["down", "o"],
        &["enter"],
        &["down", "enter"],
    ] {
        for view in [ROWS, GOES] {
            if view == ROWS && keys.contains(&"enter") {
                continue;
            }
            let scratch = Scratch::new("link-covered");
            let mut linked = linked("view", &scratch, view, &mail(&[ONE, TWO]));
            linked.desk.key("down");
            linked.waits(0);
            linked.waits(301);
            linked.desk.driven.attach.open_manage();
            linked.desk.driven.frame();
            linked.desk.told(mail(&[THREE, THREE]));
            linked.desk.driven.frame();
            linked.waits(0);
            linked.waits(301);
            linked.desk.key_before_the_frame("esc");
            for key in keys {
                linked.desk.key_before_the_frame(key);
            }
            assert!(linked.asked().is_empty(), "{keys:?}: nobody saw it");
            linked.desk.driven.frame();
            linked.waits(0);
            linked.waits(301);
            linked.desk.key(keys[keys.len() - 1]);
            assert_eq!(linked.asked(), [THREE], "{keys:?}: once seen");
        }
    }
}

/// A question is what the keys are on while it stands.
#[test]
fn the_rows_under_a_question_are_not_read_meanwhile() {
    let scratch = Scratch::new("link-questioned");
    let view = ROWS.replace(
        "Text \"the top\";",
        "Text \"the top\"; Button \"Ask it\" action=\"sure\" item=\"{first}\";",
    );
    let with_first = |urls: &[&str]| {
        let mut data = mail(urls);
        data["first"] = json!({ "url": ONE });
        data
    };
    let mut linked = linked("view", &scratch, &view, &with_first(&[ONE, TWO]));
    linked.desk.click("row 0");
    linked.waits(301);
    linked.desk.click("ask it");
    assert!(linked.desk.shows("Open it?"), "{}", linked.screen());
    linked.desk.told(with_first(&[THREE, TWO]));
    linked.desk.driven.frame();
    linked.waits(0);
    linked.waits(301);
    linked.desk.key_before_the_frame("esc");
    linked.desk.key_before_the_frame("o");
    assert!(linked.asked().is_empty(), "nobody read it");
}

/// A move that starts from a row data has just put under the keys is not one
/// the person could have meant.
#[test]
fn a_move_from_a_row_nobody_saw_chosen_waits() {
    for (view, key) in [(ROWS, "o"), (GOES, "o"), (GOES, "enter")] {
        let scratch = Scratch::new("link-row-astray");
        let mut linked = linked("overlay", &scratch, view, &mail(&[ONE, TWO, THREE]));
        linked.desk.key("down");
        linked.desk.key("down");
        linked.waits(301);
        linked.desk.told(mail(&[ONE, TWO]));
        linked.desk.key_before_the_frame("down");
        linked.desk.key_before_the_frame(key);
        assert!(linked.asked().is_empty(), "{key}: it started elsewhere");
        linked.desk.driven.frame();
        linked.waits(0);
        linked.waits(301);
        linked.desk.key(key);
        assert_eq!(linked.asked(), [TWO], "{key}");
    }
}

/// Several moves with no frame between them are all the person's.
#[test]
fn moves_that_follow_one_another_open_at_once() {
    let scratch = Scratch::new("link-row-moves");
    let mut linked = linked("overlay", &scratch, ROWS, &mail(&[ONE, TWO, THREE]));
    for key in ["down", "down", "o"] {
        linked.desk.key_before_the_frame(key);
    }
    assert_eq!(linked.asked(), [THREE]);
}

/// While a key keeps arriving it is one press, whatever each comes to.
#[test]
fn a_held_key_opens_no_other_page() {
    let view = r#"<view>
Stack { Text "the top"; List id="mail" each="mail" { Text "{subject}"; } }
</view>
"#;
    let scratch = Scratch::new("link-held-other");
    let mut linked = linked("view", &scratch, view, &mail(&[ONE]));
    linked.desk.click("the top");
    linked.desk.key("down");
    linked.waits(0);
    linked.waits(301);
    linked.desk.key("o");
    assert_eq!(linked.opened(), [ONE]);
    linked.asked();
    let held = |linked: &mut Linked<'_>, url| {
        linked.desk.told(mail(&[url]));
        linked.desk.driven.frame();
        linked.waits(0);
        for _ in 0..3 {
            linked.waits(400);
            linked.desk.key("o");
        }
        linked.opened();
        linked.asked()
    };
    assert!(held(&mut linked, TWO).is_empty(), "the key is still down");
    linked.waits(1001);
    linked.desk.key("o");
    assert_eq!(linked.asked(), [TWO], "pressed again");
    linked.opened();
    linked.desk.key("x");
    linked.desk.key("o");
    assert!(linked.asked().is_empty(), "the page just opened");
}

/// A page opened a moment ago is not opened again for another having been
/// since.
#[test]
fn a_page_just_opened_stays_opened_when_another_is() {
    let scratch = Scratch::new("link-back");
    let mut linked = linked("view", &scratch, LINKS, &mail(&[ONE, TWO]));
    for link in ["!0", "!1", "!0", "!1"] {
        linked.desk.click(link);
        linked.opened();
    }
    assert_eq!(linked.asked(), [ONE, TWO]);
    linked.waits(1000);
    linked.desk.click("!0");
    assert_eq!(linked.asked(), [ONE]);
}

#[test]
fn what_is_pressed_is_what_was_named() {
    for by_key in [false, true] {
        let scratch = Scratch::new("link-named");
        let mut linked = linked("view", &scratch, LINKS, &mail(&[ONE]));
        if by_key {
            linked.focuses_the_link();
        }
        let press = |linked: &mut Linked<'_>| {
            match by_key {
                // The focus goes with a link whose address moved: the key
                // stands on it again only by a gesture.
                true => linked.desk.key_before_the_frame("enter"),
                false => {
                    let (x, y) = on_screen(&mut linked.desk.driven, "!0").unwrap();
                    linked.desk.driven.press(x, y);
                }
            }
            linked.asked()
        };
        linked.desk.told(mail(&[TWO]));
        assert!(
            press(&mut linked).is_empty(),
            "{by_key}: no frame showed it"
        );
        linked.desk.driven.frame();
        if by_key {
            continue;
        }
        linked.waits(0);
        linked.waits(299);
        assert!(press(&mut linked).is_empty(), "too new to have been read");
        linked.waits(2);
        assert_eq!(press(&mut linked), [TWO]);
    }
}

#[test]
fn an_actions_key_opens_what_was_drawn_for_long_enough() {
    let view = r#"<view>
Stack { Text "the top"; List id="mail" each="mail" action="go" { Text "{subject}"; } }
</view>
"#;
    let scratch = Scratch::new("link-action-key");
    let mut linked = linked("view", &scratch, view, &mail(&[ONE]));
    linked.desk.click("the top");
    linked.desk.key("down");
    linked.desk.told(mail(&[TWO]));
    linked.desk.key_before_the_frame("o");
    assert!(linked.asked().is_empty(), "the row still shows the other");
    linked.desk.driven.frame();
    linked.waits(0);
    linked.waits(299);
    linked.desk.key_before_the_frame("o");
    assert!(linked.asked().is_empty(), "too new to have been read");
    linked.waits(2);
    linked.desk.key_before_the_frame("o");
    assert_eq!(linked.asked(), [TWO]);
}

/// What the person types is theirs, and waits for no second look.
#[test]
fn a_page_named_by_a_form_opens_as_soon_as_it_is_typed() {
    let view = r#"<view>
Stack {
    Text "the top"
    Form action="find" submit="Search" { Field "Words" id="words"; }
}
</view>
"#;
    let scratch = Scratch::new("link-form");
    let mut linked = linked("view", &scratch, view, &json!({}));
    linked.desk.click("the top");
    linked.desk.key("tab");
    linked.desk.key("enter");
    linked.desk.key("a");
    linked.desk.key("b");
    linked.desk.key("enter");
    assert_eq!(linked.asked(), ["https://gitlab.com/search?q=ab"]);
}

/// The rest of a form's address is the data's, and waits as any does.
#[test]
fn what_a_forms_page_has_from_the_data_is_looked_at_first() {
    for action in ["search", "within"] {
        let view = format!(
            r#"<view>
Stack {{
    Text "the top"
    Form action="{action}" item="{{one}}" submit="Search" {{ Field "Words" id="words"; }}
}}
</view>
"#
        );
        let scratch = Scratch::new("link-form-data");
        let data = |group: &str| json!({ "one": { "group": group, "url": format!("https://gitlab.com/{group}") } });
        let mut linked = linked("view", &scratch, &view, &data("mine"));
        linked.desk.click("the top");
        linked.desk.key("tab");
        linked.desk.key("enter");
        linked.desk.key("a");
        linked.desk.told(data("other"));
        linked.desk.driven.frame();
        linked.waits(0);
        linked.desk.click("search");
        assert!(linked.asked().is_empty(), "{action}: too new to be read");
        linked.waits(301);
        linked.desk.click("search");
        let asked = linked.asked();
        assert_eq!(asked.len(), 1, "{action}: {asked:?}");
        assert!(
            asked[0].starts_with("https://gitlab.com/other"),
            "{asked:?}"
        );
    }
}

#[test]
fn a_question_opens_the_whole_address_it_showed() {
    let view = r#"<view>
Stack { Text "the top"; Button "Visit" action="sure" item="{one}"; }
</view>
"#;
    let scratch = Scratch::new("link-question");
    let mut linked = linked("view", &scratch, view, &json!({ "one": { "url": ONE } }));
    linked.desk.click("visit");
    assert!(linked.asked().is_empty(), "it asks first");
    let screen = linked.screen();
    let said: String = screen.chars().filter(char::is_ascii_graphic).collect();
    assert!(said.contains(ONE), "{}", linked.screen());
    linked.waits(0);
    linked.waits(301);
    linked.desk.key("tab");
    linked.desk.key("enter");
    assert_eq!(linked.asked(), [ONE]);
}

/// The record is asked when the question is answered, not when it was put.
#[test]
fn a_question_answered_after_consent_went_opens_nothing() {
    let view = r#"<view>
Stack { Text "the top"; Button "Visit" action="sure" item="{one}"; }
</view>
"#;
    let scratch = Scratch::new("link-question-withdrawn");
    let mut linked = linked("view", &scratch, view, &json!({ "one": { "url": ONE } }));
    linked.desk.click("visit");
    linked.waits(0);
    linked.waits(301);
    assert!(linked.screen().contains("Open it?"));
    let (_, home) = scratch.at();
    std::fs::remove_file(home.consent_path()).unwrap();
    linked.desk.key("tab");
    linked.desk.key("enter");
    assert_eq!(linked.asked(), [ONE], "it was accepted");
    assert!(linked.opened().is_empty(), "and nothing opened");
    let (title, detail) = linked.toasts().pop().unwrap();
    assert_eq!(title, "the page did not open");
    assert!(detail.ends_with(": waits for your review"), "{detail}");
}

/// An address the question has no room for is never opened by it: what it
/// offers is a copy, by either hand.
#[test]
fn a_question_that_cannot_show_the_address_offers_only_a_copy() {
    let view = r#"<view>
Stack { Text "the top"; Button "Visit" action="sure" item="{one}"; }
</view>
"#;
    let long = format!("https://gitlab.com/{}", "a/".repeat(900));
    for by_key in [true, false] {
        let scratch = Scratch::new("link-question-long");
        let mut linked = linked("view", &scratch, view, &json!({ "one": { "url": long } }));
        linked.desk.click("visit");
        linked.waits(0);
        linked.waits(301);
        let screen = linked.screen();
        assert!(screen.contains("too long to show whole"), "{screen}");
        assert!(screen.contains("gitlab.com"), "{screen}");
        assert!(!screen.contains("Open it?"), "{screen}");
        match by_key {
            true => {
                linked.desk.key("tab");
                linked.desk.key("enter");
            }
            false => linked.desk.click(" Copy  "),
        }
        assert!(linked.asked().is_empty(), "{by_key}: it opens nothing");
        assert_eq!(linked.clipboard(), Some(long.clone()), "{by_key}");
        assert!(!linked.screen().contains("too long to show whole"));
    }

    let scratch = Scratch::new("link-question-left");
    let mut linked = linked("view", &scratch, view, &json!({ "one": { "url": long } }));
    linked.desk.click("visit");
    linked.waits(0);
    linked.waits(301);
    linked.desk.key("esc");
    assert!(linked.asked().is_empty());
    assert_eq!(linked.clipboard(), None);
    assert!(!linked.screen().contains("too long to show whole"));
}

#[test]
fn a_pointer_that_passes_opens_nothing() {
    for slot in PLACES {
        let scratch = Scratch::new("link-passed");
        let mut linked = linked(slot, &scratch, LINKS, &mail(&[ONE]));
        let (x, y) = on_screen(&mut linked.desk.driven, "!0").unwrap();
        for kind in [
            MouseEventKind::Moved,
            MouseEventKind::Drag(MouseButton::Left),
            MouseEventKind::Up(MouseButton::Left),
            MouseEventKind::ScrollDown,
            MouseEventKind::ScrollUp,
            MouseEventKind::Down(MouseButton::Right),
            MouseEventKind::Up(MouseButton::Right),
            MouseEventKind::Down(MouseButton::Middle),
        ] {
            linked.desk.driven.mouse(x, y, kind);
            linked.desk.driven.frame();
            assert!(linked.asked().is_empty(), "{slot}: {kind:?}");
            assert!(
                linked.desk.driven.attach.model.gesture.is_none(),
                "nothing is left of an event once it is handled"
            );
        }
    }
}

/// What is no press has none of the gesture of a press before it, and leaves
/// none behind.
#[test]
fn a_repeat_and_a_release_leave_no_gesture() {
    let scratch = Scratch::new("link-gesture-left");
    let mut linked = linked("view", &scratch, LINKS, &mail(&[ONE]));
    linked.focuses_the_link();
    let (column, row) = on_screen(&mut linked.desk.driven, "!0").unwrap();
    let mut repeat = key_event(uze_keys::Chord::parse("enter").unwrap());
    let press = Event::Key(repeat);
    repeat.kind = KeyEventKind::Repeat;
    let mut release = repeat;
    release.kind = KeyEventKind::Release;
    let up = mouse_at(column, row, MouseEventKind::Up(MouseButton::Left));
    for event in [Event::Key(repeat), Event::Key(release), Event::Mouse(up)] {
        let model = &mut linked.desk.driven.attach.model;
        model.gesture = crate::ui::gesture::of(&press);
        linked.desk.driven.burst(vec![event.clone()]);
        let model = &linked.desk.driven.attach.model;
        assert!(model.gesture.is_none(), "{event:?}");
        assert!(linked.asked().is_empty(), "{event:?}");
    }
}

#[test]
fn the_site_is_named_while_a_link_is_pointed_at_or_focused() {
    const NAMED: &str = "opens gitlab.com/group/";
    for slot in PLACES {
        let scratch = Scratch::new("link-site");
        let mut linked = linked(slot, &scratch, LINKS, &mail(&[ONE]));
        assert!(!linked.screen().contains("opens "), "{slot}: at rest");
        linked.points_at("!0");
        assert!(
            linked.screen().contains(NAMED),
            "{slot}\n{}",
            linked.screen()
        );
        assert!(
            linked.screen().contains(&format!("{} copy", copies())),
            "{slot}"
        );
        linked.points_at("row 0");
        assert!(!linked.screen().contains("opens "), "{slot}: left");
        linked.points_at("the top");
        linked.focuses_the_link();
        assert!(linked.screen().contains(NAMED), "{slot}: focused");
        linked.desk.key("down");
        assert!(!linked.screen().contains("opens "), "{slot}: no longer");
    }
}

/// What the extension has to say, whether its action is running or its
/// answer holds a notice, waits until no page is named.
#[test]
fn nothing_an_extension_says_stands_where_a_site_is_named() {
    const PAGE: &str = "https://gitlab.com/group/project";
    const NAMED: &str = "opens gitlab.com/group/";
    let view = LINKS.replace(
        "    Text \"the top\"\n",
        "    Text \"the top\"\n    Button \"Tell it\" action=\"work\"\n",
    ) + "<script>\nfn tell(input, context) { #{ data: () } }\n</script>\n";
    let working = "action \"work\" label=\"Working\" on=\"inbox\" { call \"tell\"; }\n";
    for slot in PLACES {
        let scratch = Scratch::new("link-notice");
        let (root, home) = scratch.at();
        let mut linked = linked_to(
            hosting_declared(
                root,
                home,
                &(manifest(slot) + working),
                &[("inbox.uze", &view)],
                &mail(&[PAGE]),
            ),
            slot,
            home,
        );
        linked.desk.click("the top");
        let directory = uze_extensions::contract::Checkout {
            root: "/repo".into(),
            display: "/repo".to_owned(),
            target: None,
            agent: None,
        };
        linked.desk.engine().focus(Some(&directory));
        linked.desk.click("tell it");
        assert!(
            linked.screen().contains("Working…"),
            "{slot}: {}",
            linked.screen()
        );
        for said in ["Working…", "1 is read"] {
            linked.points_at("!0");
            let screen = linked.screen();
            assert!(screen.contains(NAMED), "{slot}: {said}\n{screen}");
            assert!(screen.contains(&format!("{} copy", copies())), "{slot}");
            assert!(!screen.contains(said), "{slot}: {said}\n{screen}");
            linked.points_at("the top");
            let screen = linked.screen();
            assert!(screen.contains(said), "{slot}: {said} is back\n{screen}");
            assert!(!screen.contains(NAMED), "{slot}: {said}\n{screen}");
            linked.answers(uze_contract::Envelope {
                notice: Some("1 is read".to_owned()),
                ..uze_contract::Envelope::data(mail(&[PAGE]))
            });
            if slot == "drawer" {
                // What a drawer says stands on its edge, where an answer's
                // own notice is not drawn. The page named there would cover
                // this one but for the spaces that push it out.
                linked.desk.driven.attach.model.dock_notice =
                    Some(uze_extensions::view::Span::new(
                        format!("1 is read{}", " ".repeat(44)),
                        uze_extensions::view::Role::Info,
                    ));
            }
            let screen = linked.screen();
            assert!(screen.contains("1 is read"), "{slot}: at rest\n{screen}");
        }
    }
}

#[test]
fn an_opening_says_the_address_and_a_failure_says_why() {
    let scratch = Scratch::new("link-said");
    let mut linked = linked("view", &scratch, LINKS, &mail(&[ONE]));
    for (answer, said) in [
        (
            WebPage::Opened("a test".to_owned()),
            "opening in your browser",
        ),
        (WebPage::NoBrowser, "no browser here to open it with"),
        (WebPage::Remote, "this session is remote, nothing opened"),
    ] {
        crate::ui::worker::opened::answer_pages(answer.clone());
        linked.desk.click("!0");
        linked.opened();
        let (title, detail) = linked.toasts().pop().unwrap();
        assert_eq!(title, said);
        assert!(detail.starts_with("gitlab.com/"), "{detail}");
        let (_, by) = detail.split_once(" · ").expect("who opened it");
        assert!(by.starts_with("inbox-") && by.ends_with("@studio"), "{by}");
        let stays = linked.desk.driven.attach.model.remembered.toasts[0].stays;
        assert_eq!(stays, !matches!(answer, WebPage::Opened(_)), "{said}");
        linked.desk.driven.frame();
        linked.desk.click("Copy");
        assert_eq!(linked.clipboard().as_deref(), Some(ONE), "{said}");
        linked.desk.driven.attach.model.remembered.toasts.clear();
        linked.waits(2000);
    }

    let (_, home) = scratch.at();
    let app = UzeApplication::new(home.clone(), Vec::new());
    let model = &linked.desk.driven.attach.model;
    let identity = model.remembered.declared.extensions.keys().next().unwrap();
    app.extensions()
        .disable(identity, std::path::Path::new("/repo"))
        .unwrap();
    linked.desk.click("!0");
    assert!(linked.opened().is_empty(), "its record is read as it opens");
    let (title, detail) = linked.toasts().pop().unwrap();
    assert_eq!(title, "the page did not open");
    assert!(detail.ends_with(": not enabled here"), "{detail}");
}

/// What a toast offers to copy is there for as long as the toast is,
/// however many pages were asked for since.
#[test]
fn a_standing_toast_copies_its_address_whatever_was_opened_since() {
    let scratch = Scratch::new("link-offers");
    let mut linked = linked("view", &scratch, LINKS, &mail(&[ONE]));
    let model = &mut linked.desk.driven.attach.model;
    let identity = model.remembered.declared.extensions.keys().next().unwrap();
    let identity = identity.clone();
    let says = |model: &mut super::WorkspaceModel, address: &str| {
        let sites = ["gitlab.com".to_owned()].into();
        model.absorb_page(super::reads::PageResolution {
            identity: identity.clone(),
            address: uze_contract::WebAddress::read(address, &sites).unwrap(),
            answer: crate::ui::worker::PageAnswer::Asked(WebPage::Remote),
        });
    };
    says(model, ONE);
    for nth in 0..30 {
        // Cut in their middle, they all say the same and share one toast.
        let middle = format!("{}{nth:02}{}", "a".repeat(60), "z".repeat(60));
        says(model, &format!("https://gitlab.com/{middle}"));
    }
    let offers: Vec<_> = model
        .remembered
        .toasts
        .iter()
        .filter_map(|toast| toast.offer.clone())
        .collect();
    assert_eq!(offers.len(), 2, "{offers:?}");
    let super::WorkspaceHit::CopyPage(first) = offers[0].1 else {
        panic!("{offers:?}");
    };
    says(model, ONE);
    let again = model.remembered.toasts[0].offer.clone().unwrap().1;
    assert_eq!(
        again,
        super::WorkspaceHit::CopyPage(first),
        "the one it has"
    );
    model.copy_offered_page(first);
    assert_eq!(linked.clipboard().as_deref(), Some(ONE));
}

/// What stands accepted is the record's to say of what is installed now: a
/// link is text, and the terminal is told of none, before the operator
/// answers, elsewhere than where it is enabled, and while an update of the
/// extension is held for a reason that is no site's.
#[test]
fn a_link_is_text_until_its_site_is_accepted_where_the_agent_stands() {
    let scratch = Scratch::new("link-accepted");
    let (root, home) = scratch.at();
    let model = hosting_declared(
        root,
        home,
        &manifest("view"),
        &[("inbox.uze", LINKS)],
        &mail(&[ONE]),
    );
    let mut linked = Linked {
        desk: desk_of("view", model, home),
        clock: Instant::now(),
    };
    linked.desk.driven.hurried = true;
    let links = |linked: &mut Linked<'_>| {
        linked.waits(0);
        linked.waits(301);
        let area = linked.desk.driven.area;
        let told = links_told_at(&mut linked.desk.driven.attach.model, area).len();
        linked.points_at("row 0");
        linked.points_at("!0");
        (linked.screen().contains("opens gitlab.com"), told)
    };
    let found_again = |linked: &mut Linked<'_>| {
        let model = &mut linked.desk.driven.attach.model;
        let known = model.remembered.declared.known();
        answered(model, home, super::ExtensionJob::Discover(known));
    };
    assert_eq!(links(&mut linked), (false, 0), "nothing accepted");

    accepted(&mut linked.desk.driven.attach.model, home);
    assert_eq!(links(&mut linked), (true, 1));

    let (identity, directory) = {
        let declared = &linked.desk.driven.attach.model.remembered.declared;
        let (identity, hosted) = declared.extensions.iter().next().unwrap();
        (identity.clone(), hosted.installed.dir.clone())
    };
    let app = UzeApplication::new(home.clone(), Vec::new());
    let extensions = app.extensions();
    let (here, other) = (
        std::path::Path::new("/repo"),
        std::path::Path::new("/other"),
    );
    extensions
        .enable(&identity, other, Asker::Operator)
        .unwrap();
    extensions.disable(&identity, here).unwrap();
    found_again(&mut linked);
    assert_eq!(links(&mut linked), (false, 0), "enabled elsewhere");
    extensions.enable(&identity, here, Asker::Operator).unwrap();
    found_again(&mut linked);
    assert_eq!(links(&mut linked), (true, 1));

    std::fs::create_dir_all(directory.join("bin")).unwrap();
    std::fs::write(directory.join("bin/count"), b"\x7fELF\x02\x01").unwrap();
    let declared = std::fs::read_to_string(directory.join("extension.kdl")).unwrap();
    std::fs::write(
        directory.join("extension.kdl"),
        declared + "source \"count\" { run \"./bin/count\"; }\n",
    )
    .unwrap();
    found_again(&mut linked);
    assert_eq!(links(&mut linked), (false, 0), "its update is held");
}

/// Until the place an agent stands in is found, and where it is none, no
/// site is its, whatever the project it was opened in was allowed.
#[test]
fn no_page_is_opened_from_a_place_not_found() {
    let scratch = Scratch::new("link-place");
    let mut linked = linked("view", &scratch, LINKS, &mail(&[ONE]));
    let named = |linked: &mut Linked<'_>| {
        linked.waits(0);
        linked.points_at("row 0");
        linked.points_at("!0");
        linked.screen().contains("opens gitlab.com")
    };
    assert!(named(&mut linked));
    linked
        .desk
        .driven
        .attach
        .model
        .remembered
        .declared
        .agent_places = Default::default();
    linked.desk.click("!0");
    assert!(linked.asked().is_empty(), "it was drawn a moment ago");
    assert!(!named(&mut linked), "no place found");
}

#[test]
fn each_hint_of_a_link_does_what_its_key_does() {
    let long = format!("https://gitlab.com/{}", "a/".repeat(990));
    for slot in PLACES {
        let scratch = Scratch::new("link-hints");
        let mut linked = linked(slot, &scratch, LINKS, &mail(&[&long]));
        linked.points_at("!0");
        linked.desk.key(&copies());
        assert_eq!(linked.clipboard(), Some(long.clone()), "{slot}: pointed at");
        linked.points_at("the top");
        linked.desk.key(&copies());
        assert_eq!(linked.clipboard(), None, "{slot}: no page is named");
        linked.desk.typed();
        linked.focuses_the_link();
        linked.desk.key(&copies());
        assert_eq!(linked.clipboard(), Some(long.clone()), "{slot}: focused");
        linked.desk.driven.attach.model.remembered.toasts.clear();
        linked.desk.driven.frame();
        linked.desk.click(&format!("{} copy", copies()));
        assert_eq!(linked.clipboard(), Some(long.clone()), "{slot}: by a click");
        assert!(linked.asked().is_empty(), "{slot}: copying opens nothing");
        if slot != "drawer" {
            linked.desk.driven.attach.model.remembered.toasts.clear();
            linked.desk.driven.frame();
            linked.desk.click("enter press");
            assert_eq!(
                linked.asked(),
                [long.as_str()],
                "{slot}: the key's own hint"
            );
        }
    }
}

/// Whoever writes the extension reads in the inspector where each link goes,
/// why one is only text, and what a press opened.
#[test]
fn the_inspector_says_where_each_link_goes() {
    let scratch = Scratch::new("link-inspected");
    let data = mail(&[ONE, "http://gitlab.com/plain"]);
    let mut linked = linked("drawer", &scratch, LINKS, &data);
    linked.desk.click("!0");
    let declared = &linked.desk.driven.attach.model.remembered.declared;
    let slot = declared.slot(linked.desk.slot).unwrap();
    let inspected = declared.engine(&slot.owner).unwrap().inspect("inbox");
    let goes: Vec<_> = inspected
        .nodes
        .iter()
        .filter(|line| line.starts_with("opens "))
        .collect();
    assert_eq!(goes, [&format!("opens {ONE}")]);
    let why = "absent: a link: ";
    assert!(
        inspected.nodes.iter().any(|line| line.contains(why)),
        "{why}: {:#?}",
        inspected.nodes
    );
    assert_eq!(inspected.recorded, [format!("open-url {ONE}")]);
}

/// The key that copies an address is the extension's own to suggest, and is
/// the link's only while the foot says so.
#[test]
fn a_key_is_the_links_only_while_its_site_is_named() {
    for slot in ["drawer", "view"] {
        let scratch = Scratch::new("link-key");
        let (root, home) = scratch.at();
        let manifest = manifest(slot).replace(
            "label=\"Archive\"",
            &format!("label=\"Archive\" key=\"{}\"", copies().replace('+', "-")),
        );
        let view = [("inbox.uze", LINKS)];
        let mut model = hosting_declared(root, home, &manifest, &view, &mail(&[ONE]));
        accepted(&mut model, home);
        let mut linked = Linked {
            desk: desk_of(slot, model, home),
            clock: Instant::now(),
        };
        linked.waits(0);
        linked.waits(301);
        linked.desk.click("the top");
        linked.desk.key("down");
        linked.desk.key(&copies());
        let ran = |linked: &mut Linked<'_>| linked.desk.engine().recorded().len();
        assert_eq!(ran(&mut linked), 1, "{slot}: the extension's");
        linked.clipboard();

        linked.focuses_the_link();
        linked.desk.key(&copies());
        assert_eq!(linked.clipboard().as_deref(), Some(ONE), "{slot}");
        assert_eq!(ran(&mut linked), 1, "{slot}: and it ran no more");
    }
}

/// Where no row says the page, on a band or under something that stands over
/// the surface, the key goes where it goes without a link.
#[test]
fn a_key_is_not_the_links_where_no_site_is_named() {
    let scratch = Scratch::new("link-key-band");
    let (root, home) = scratch.at();
    let band = manifest("band").replace("slot=\"band\"", "slot=\"band\" rows=1 place=\"top\"");
    let view = r#"<view>
Row gap=1 { Text "the top"; Button "Visit" action="go" item="{one}"; }
</view>
"#;
    let data = json!({ "one": { "url": ONE } });
    let mut model = hosting_declared(root, home, &band, &[("inbox.uze", view)], &data);
    accepted(&mut model, home);
    for pane in panes_of(&model) {
        let agent = super::render::blank_pane(pane, 80, 24);
        model.panes.insert(pane, agent);
    }
    let slot = super::declared_gestures::slot_of(&model, "inbox");
    let mut driven = driven(model, home);
    driven.area = ratatui::layout::Rect::new(0, 0, 200, 24);
    let mut linked = Linked {
        desk: Desk { driven, slot },
        clock: Instant::now(),
    };
    linked.waits(0);
    linked.waits(301);
    linked.desk.typed();
    linked.points_at("visit");
    linked.desk.key(&copies());
    assert_eq!(linked.clipboard(), None, "a band names no page");
    assert!(!linked.desk.typed().is_empty(), "the pane's own key");
    linked.desk.click("visit");
    assert_eq!(linked.opened(), [ONE], "it opens one");

    let scratch = Scratch::new("link-key-under");
    let mut linked = self::linked("view", &scratch, LINKS, &mail(&[ONE]));
    linked.points_at("!0");
    assert!(linked.screen().contains("opens gitlab.com"));
    let index = uze_keys::active()
        .chord_for(
            uze_keys::Action::OpenActionIndex,
            &[uze_keys::Scope::Global, uze_keys::Scope::Workspace],
        )
        .expect("it has one")
        .to_string();
    linked.desk.key_before_the_frame(&index);
    assert!(linked.desk.driven.attach.model.action_index.is_some());
    linked.desk.key(&copies());
    assert_eq!(linked.clipboard(), None, "the index has the keys");
}
