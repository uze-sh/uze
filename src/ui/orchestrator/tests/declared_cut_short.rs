//! Typing into an extension's field that ends without the person ending it:
//! what they type next was for the field, and is for nothing else until
//! they show they saw it go. What they end themselves ends as they ended it.

use super::WorkspaceHit;
use super::declared_gestures::*;
use super::declared_keys::*;
use super::support::*;
use crossterm::event::{Event, MouseEventKind};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// A field there only while the data says so, above a list whose rows Enter
/// presses. Letters are keys of its actions too.
const CUT: &str = r#"<view>
Stack {
    Text "the top"
    Row gap=1 {
        Text "only those of" min-width=14
        Field id="who" placeholder="Filter" when="asks"
    }
    List id="mail" each="mail" action="read" { Text "{subject}"; }
}
</view>
"#;

pub(super) fn letters_run_actions(slot: &str) -> String {
    MANIFEST
        .replace("slot=\"drawer\"", &format!("slot=\"{slot}\""))
        .replace("label=\"Archive\"", "label=\"Archive\" key=\"z\"")
        + "action \"shout\" label=\"Shout\" on=\"inbox\" { clipboard \"{form.who}\"; with \"form.who\"; }\n"
}

fn data(asks: bool) -> Value {
    let mut data = mail(3);
    data["asks"] = json!(asks);
    data
}

const SLOTS: [&str; 3] = ["drawer", "view", "overlay"];

/// A desk with a row chosen and then a letter typed into the field.
fn typing<'a>(slot: &str, scratch: &'a Scratch) -> Desk<'a> {
    let (root, home) = scratch.at();
    let manifest = letters_run_actions(slot);
    let views = [("inbox.uze", CUT)];
    let model = hosting_declared(root, home, &manifest, &views, &data(true));
    let mut desk = desk_of(slot, model, home);
    desk.click("the top");
    desk.key("down");
    desk.click("Filter");
    desk.key("a");
    assert_eq!(desk.held("who"), "a", "{slot}");
    desk
}

/// Every key that types, edits or sends, and a paste: none of them is heard.
fn types_for_nothing(desk: &mut Desk<'_>, why: &str) {
    for key in ["z", "space", "enter", "backspace", "delete", "shift+z"] {
        desk.key_before_the_frame(key);
    }
    desk.driven.paste("pasted");
    desk.driven.frame();
    assert_eq!(desk.typed(), "", "{why}: the agent's pane");
    assert_eq!(desk.ran(), Vec::<String>::new(), "{why}: an action");
    assert_eq!(desk.held("who"), "a", "{why}: the field");
}

/// A terminal, or a drawer, with no column left for the field's box.
fn narrow(desk: &mut Desk<'_>) {
    let model = &mut desk.driven.attach.model;
    model.dock_width = Some(24);
    model.dirty = true;
    desk.driven.area.width = if model.open_overlay.is_some() { 20 } else { 33 };
}

type Cut = fn(&mut Desk<'_>);

/// What ends the typing with no gesture of the person's.
const CUTS: [(&str, Cut); 4] = [
    ("its field went", |desk| desk.answer(data(false))),
    ("another compile", |desk| {
        let compiled = desk.engine().compiled().clone();
        desk.engine().replace(compiled);
        desk.driven.attach.model.dirty = true;
        desk.driven.frame();
    }),
    ("no column for its box", |desk| {
        narrow(desk);
        desk.driven.frame();
    }),
    ("its field went, no frame drawn", |desk| {
        desk.told(data(false))
    }),
];

#[test]
fn what_is_typed_for_a_field_that_went_is_for_nothing_else() {
    for slot in SLOTS {
        for (why, cut) in CUTS {
            let scratch = Scratch::new("cut");
            let mut desk = typing(slot, &scratch);
            cut(&mut desk);
            types_for_nothing(&mut desk, &format!("{slot}, {why}"));
            assert!(!desk.typing(), "{slot}, {why}");
        }
    }
}

/// A source that answers its view may answer another form in the place of
/// one: what was typed was to be sent by the first.
#[test]
fn a_form_that_sends_to_something_else_leaves_what_is_typed_for_nothing() {
    for slot in SLOTS {
        let scratch = Scratch::new("cut-form");
        let (root, home) = scratch.at();
        let form = |action: &str| {
            let field =
                json!({ "type": "Field", "props": { "id": "who", "placeholder": "Filter" } });
            json!({ "type": "Stack", "children": [
                { "type": "Text", "args": ["the top"] },
                { "type": "Form", "props": { "action": action }, "children": [field] },
            ] })
        };
        let manifest = letters_run_actions(slot).replace(
            "fixture \"fixtures/mail.json\";",
            "fixture \"fixtures/mail.json\"; output \"view\";",
        );
        let views = [("inbox.uze", "<view>\nText \"composed\"\n</view>\n")];
        let model = hosting_declared(root, home, &manifest, &views, &form("archive"));
        let mut desk = desk_of(slot, model, home);
        desk.click("Filter");
        desk.key("a");
        desk.answer(form("archive"));
        assert!(desk.typing(), "{slot}: the same form");
        desk.answer(form("shout"));
        types_for_nothing(&mut desk, slot);
        desk.answer(form("archive"));
        types_for_nothing(&mut desk, slot);
    }
}

/// A form about an item, in whose place another comes while it is typed
/// into: what was typed was for the first, and Enter sends it for neither.
#[test]
fn a_form_about_another_item_leaves_what_is_typed_for_nothing() {
    const ABOUT: &str = r#"<view>
Stack {
    Text "the top"
    Text "about {open.subject}"
    Form action="read" item="{open}" submit="Comment" { Field "Filter" id="who"; }
}
</view>
"#;
    let about = |id: &str, subject: &str| {
        let mut data = data(true);
        data["open"] = json!({ "id": id, "subject": subject });
        data
    };
    for slot in SLOTS {
        for drawn in [true, false] {
            let scratch = Scratch::new("another-item");
            let (root, home) = scratch.at();
            let manifest = letters_run_actions(slot);
            let views = [("inbox.uze", ABOUT)];
            let first = about("one", "first");
            let model = hosting_declared(root, home, &manifest, &views, &first);
            let mut desk = desk_of(slot, model, home);
            desk.click("Filter");
            desk.key("a");
            desk.answer(about("one", "first, edited"));
            assert!(desk.typing(), "{slot}: the same one, said otherwise");
            match drawn {
                true => desk.answer(about("two", "second")),
                false => desk.told(about("two", "second")),
            }
            desk.key_before_the_frame("enter");
            types_for_nothing(&mut desk, &format!("{slot}, drawn {drawn}"));
            assert!(!desk.typing(), "{slot}");
        }
    }
}

/// Rows an answer puts above a drawer's field push it out of sight, which
/// the person did not ask for; a short terminal leaves no row for it.
#[test]
fn a_drawers_field_pushed_out_of_sight_leaves_what_is_typed_for_nothing() {
    for why in ["rows", "height"] {
        let scratch = Scratch::new("cut-pushed");
        let mut desk = desk("drawer", scratch.at(), UNDER_A_LIST, &mail(2));
        desk.click("Filter");
        desk.key("a");
        match why {
            "rows" => desk.answer(mail(60)),
            _ => {
                desk.driven.area.height = 6;
                desk.driven.attach.model.dirty = true;
                desk.driven.frame();
            }
        }
        types_for_nothing(&mut desk, why);
    }
}

const UNDER_A_LIST: &str = r#"<view>
Stack {
    Text "the top"
    List id="mail" each="mail" { Text "{subject}"; }
    Field id="who" placeholder="Filter"
}
</view>
"#;

/// Each gesture that is not text says the person saw it end, and what they
/// type next is read as anything typed there is.
#[test]
fn a_gesture_that_is_not_text_ends_the_wait() {
    for slot in SLOTS {
        for gesture in ["esc", "tab", "up", "wheel", "press", "quiet"] {
            let scratch = Scratch::new("cut-over");
            let mut desk = typing(slot, &scratch);
            desk.answer(data(false));
            desk.key("z");
            match gesture {
                "wheel" => desk.wheel(MouseEventKind::ScrollDown, 1),
                "press" => desk.click("the top"),
                "quiet" => quiet_for(&mut desk, Instant::now(), Duration::from_secs(1)),
                key => desk.key(key),
            }
            assert_eq!(desk.typed(), "", "{slot}: {gesture} reached the agent");
            assert!(desk.shows("the top"), "{slot}: {gesture} closed it");
            desk.key("z");
            let heard = match slot {
                // No letter is a key of a drawer's.
                "drawer" => desk.typed() == "z",
                _ => desk.ran().len() == 1,
            };
            assert!(heard, "{slot}: after {gesture}");
        }
    }
}

/// No key for `long` since `now`.
fn quiet_for(desk: &mut Desk<'_>, now: Instant, long: Duration) {
    desk.driven.attach.model.pass_engines(now);
    desk.driven.attach.model.pass_engines(now + long);
    desk.driven.frame();
}

/// The wait is for the last key, not the first: somebody who types on
/// without looking up is still typing into what went.
#[test]
fn typing_on_keeps_the_wait_going() {
    for slot in SLOTS {
        let scratch = Scratch::new("cut-quiet");
        let mut desk = typing(slot, &scratch);
        desk.answer(data(false));
        let (start, pause) = (Instant::now(), Duration::from_millis(900));
        for paused in 0..3 {
            quiet_for(&mut desk, start + pause * paused, pause);
            types_for_nothing(&mut desk, slot);
        }
    }
}

/// Esc, a press elsewhere and the key of another place end the typing as
/// the person meant: nothing typed after is held back.
#[test]
fn typing_the_person_ended_holds_nothing_back() {
    for slot in SLOTS {
        for ended in ["esc", "press"] {
            let scratch = Scratch::new("ended");
            let mut desk = typing(slot, &scratch);
            match ended {
                "esc" => desk.key("esc"),
                _ => desk.click("the top"),
            }
            desk.answer(data(false));
            desk.key("z");
            let heard = match slot {
                "drawer" => desk.typed() == "z",
                _ => desk.ran().len() == 1,
            };
            assert!(heard, "{slot}: {ended}");
        }
    }
}

/// A gesture that leaves the field typed into changes nothing of what is
/// owed to it, whatever key or press it was: a chord nothing is bound to, a
/// function key, a message put away.
#[test]
fn a_gesture_that_leaves_the_field_typed_into_ends_nothing() {
    type Gesture = fn(&mut Desk<'_>);
    let gestures: [(&str, Gesture); 4] = [
        ("a chord", |desk| {
            let mut chord = uze_keys::Chord::parse("y").unwrap();
            chord.mods.ctrl = true;
            desk.driven.press_key(key_event(chord));
            desk.driven.frame();
        }),
        ("a function key", |desk| desk.key("f9")),
        ("a shifted one", |desk| desk.key("shift+f9")),
        ("a message put away", |desk| {
            let model = &mut desk.driven.attach.model;
            let told = crate::ui::widget::ToastKind::Done;
            model.raise_toast(told, "synced", "to main", None);
            desk.driven.frame();
            let shown = |hit: &WorkspaceHit| matches!(hit, WorkspaceHit::DismissToast(_));
            let hits = &desk.driven.attach.model.hits;
            let (at, _) = *hits.iter().find(|(_, hit)| shown(hit)).expect("the toast");
            desk.driven.press(at.x, at.y);
            desk.driven.frame();
        }),
    ];
    for slot in ["view", "overlay"] {
        for (said, gesture) in gestures {
            for (why, cut) in CUTS {
                let scratch = Scratch::new("still-typing");
                let mut desk = typing(slot, &scratch);
                gesture(&mut desk);
                assert!(desk.typing(), "{slot}: {said} leaves it typed into");
                cut(&mut desk);
                types_for_nothing(&mut desk, &format!("{slot}, {said}, {why}"));
            }
        }
    }
}

/// Another agent chosen by its row is the person's own way out of the field:
/// what they type next is for that agent. One that came to the front unasked
/// is not.
#[test]
fn a_tab_the_person_asked_for_holds_nothing_back() {
    for asked in [true, false] {
        let scratch = Scratch::new("asked-for");
        let mut desk = typing("view", &scratch);
        let other = tab_called(&desk, "Agent two");
        if asked {
            desk.click("Agent two");
            assert!(desk.typing(), "until the server says so");
        }
        let model = &mut desk.driven.attach.model;
        let before = model.session.clone().expect("a session");
        select_tab(model, other);
        let session = model.session.replace(before).expect("a session");
        let event = super::ClientEvent::SessionUpdated { session };
        model.apply(event, &identities_fixture());
        desk.driven.frame();
        desk.key("z");
        assert_eq!(desk.typed(), if asked { "z" } else { "" }, "{asked}");
    }
}

/// What came in front of the field takes its own keys: a question is
/// answered by the first Enter meant for it, or nothing at all.
#[test]
fn what_comes_in_front_of_the_field_takes_its_own_keys() {
    for slot in SLOTS {
        let scratch = Scratch::new("cut-in-front");
        let mut desk = typing(slot, &scratch);
        let notes = crate::ui::release_notes::ReleaseNotesModal::opening("1.0.0");
        desk.driven.attach.model.release_notes = Some(notes);
        desk.driven.attach.model.dirty = true;
        desk.driven.frame();
        desk.key("esc");
        assert!(desk.driven.attach.model.release_notes.is_none(), "{slot}");
    }
}

fn key_of(name: &str) -> Event {
    Event::Key(key_event(uze_keys::Chord::parse(name).unwrap()))
}

fn press_at((x, y): (u16, u16)) -> Event {
    Event::Mouse(mouse_at(
        x,
        y,
        MouseEventKind::Down(crossterm::event::MouseButton::Left),
    ))
}

/// Keys and presses waiting together are one burst, and the loop draws the
/// frame each was meant for: what moves the keys and what is typed after it
/// do what they do a frame apart.
#[test]
fn a_burst_does_what_its_events_do_a_frame_apart() {
    const TWO: &str = r#"<view>
Stack {
    Text "the top"
    Field id="who" placeholder="Filter"
    Button "Wipe" action="archive" item="{wipe}"
    Button "Other" action="archive" item="{other}"
}
</view>
"#;
    for slot in SLOTS {
        let scratch = Scratch::new("burst");
        let data = json!({ "wipe": { "id": "wipe" }, "other": { "id": "other" } });
        let mut desk = desk(slot, scratch.at(), TWO, &data);
        let field = on_screen(&mut desk.driven, "Filter").unwrap();
        let top = on_screen(&mut desk.driven, "the top").unwrap();

        // Tab, then the Enter for what it lit.
        desk.driven.press(top.0, top.1);
        desk.driven.frame();
        let _ = desk
            .driven
            .burst(vec![key_of("tab"), key_of("tab"), key_of("enter")]);
        assert_eq!(desk.ran(), ["wipe"], "{slot}");
        let _ = desk.driven.burst(vec![key_of("tab"), key_of("enter")]);
        assert_eq!(desk.ran(), ["wipe", "other"], "{slot}");

        // A press on the field, then what is typed into it.
        let _ = desk.driven.burst(vec![press_at(field), key_of("a")]);
        assert_eq!(desk.held("who"), "a", "{slot}");
        assert_eq!(desk.typed(), "", "{slot}");
    }
}

/// The frame that first finds where focus may stop says so, and is drawn
/// again: what it names of the keys is as it drew them.
#[test]
fn a_frame_that_changed_what_the_keys_reach_is_drawn_again() {
    for slot in SLOTS {
        let scratch = Scratch::new("drawn-again");
        let mut desk = typing(slot, &scratch);
        full_frame_at(&mut desk.driven.attach.model, desk.driven.area);
        desk.driven.attach.model.frame_drawn();
        assert!(!desk.driven.attach.model.dirty, "{slot}: at rest");
        narrow(&mut desk);
        full_frame_at(&mut desk.driven.attach.model, desk.driven.area);
        desk.driven.attach.model.frame_drawn();
        assert!(desk.driven.attach.model.dirty, "{slot}: no room for it now");
    }
}
