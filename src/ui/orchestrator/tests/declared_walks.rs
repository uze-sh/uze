//! Whatever is clicked, typed, pasted, answered, scrolled, opened, covered
//! or resized over an extension's surface, in any order: what is typed goes
//! where the person sees it going, and a page opens only from a press on a
//! link that was drawn or the key on the one drawn focused, by the address
//! it was drawn with, or from the key on a row they had the time to read.
//! What they see is read off the frames and what they did is known by the
//! walk; where the engine believes the keys are is never asked. While
//! something of uze's stands over the surface, one thing or several, a key or
//! a press is for the one on top alone.

use super::declared_gestures::*;
use super::declared_keys::*;
use super::declared_links::accepted;
use super::front::Layer;
use super::layers::DECIDED;
use super::support::*;
use super::{
    ActionIndexOverlay, ContextMenu, HarnessChoice, InterruptDialog, MenuTarget, RenameBuffer,
    RenameTarget, WorkspaceHit, WorkspaceModel,
};
use crossterm::event::MouseEventKind;
use ratatui::layout::Rect;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use uze_extensions::ExtensionHit;
use uze_extensions::view::{NodeAct, ViewHit};

/// Every kind of control, some of them there only while the data says so,
/// some in a row that may have no column for them.
const ANYTHING: &str = r#"<view>
Stack {
    Text "the top"
    Row gap=1 {
        Text "only these" min-width=12
        Field "Filter" id="who" when="filtered"
    }
    Button "Once" action="archive" item="{once}"
    List id="mail" each="mail" action="read" {
        Row gap=1 {
            Text "{subject}" min-width=14
            Button "Keep {subject}" action="archive" item="{.}" when="open"
            Button "Drop {subject}" action="archive" item="{.}"
        }
        Text "Go {page}" href="https://gitlab.com/{page}"
    }
    Stack each="asked" {
        Text "{note}"
        Field "Subject" id="what"
    }
    Form action="say" item="{about}" submit="Comment" { Field "Text" id="body"; }
}
</view>
"#;

/// The fields of [`ANYTHING`], by the label drawn beside each.
const FIELDS: [(&str, &str); 3] = [("Filter", "who"), ("Subject", "what"), ("Text", "body")];

/// The key of an action on the chosen row and of one on nothing. `x` is of
/// none.
const LETTERS: [&str; 2] = ["z", "q"];

/// [`ANYTHING`] over `data`, as a source that answers its view composes it.
fn composed(data: &Value) -> Value {
    let text = |said: &str| json!({ "type": "Text", "args": [said] });
    let field =
        |label: &str, id: &str| json!({ "type": "Field", "args": [label], "props": { "id": id } });
    let button = |label: &str, item: &Value| json!({ "type": "Button", "args": [label], "props": { "action": "archive", "item": item } });
    let mut nodes = vec![text("the top")];
    if data["filtered"] == json!(true) {
        nodes.push(field("Filter", "who"));
    }
    nodes.push(button("Once", &data["once"]));
    for row in data["mail"].as_array().into_iter().flatten() {
        let subject = row["subject"].as_str().unwrap_or_default();
        let children = [
            text(subject),
            button(&format!("Keep {subject}"), row),
            button(&format!("Drop {subject}"), row),
        ];
        nodes.push(json!({ "type": "Row", "props": { "gap": 1 }, "children": children }));
        let page = row["page"].as_str().unwrap_or_default();
        nodes.push(json!({
            "type": "Text",
            "args": [format!("Go {page}")],
            "props": { "href": format!("https://gitlab.com/{page}") },
        }));
    }
    for asked in data["asked"].as_array().into_iter().flatten() {
        nodes.push(text(asked["note"].as_str().unwrap_or_default()));
        nodes.push(field("Subject", "what"));
    }
    nodes.push(json!({
        "type": "Form",
        "props": { "action": data["sends"], "item": data["about"], "submit": "Comment" },
        "children": [field("Text", "body")],
    }));
    json!({ "type": "Stack", "children": nodes })
}

/// Puts another item in the place of the one the form is about.
fn another_about(data: &mut Value) {
    let other = if data["about"]["subject"] == "one" {
        "two"
    } else {
        "one"
    };
    data["about"]["subject"] = json!(other);
}

/// Numbers of a seed, the same on every machine.
struct Chance(u64);

impl Chance {
    fn below(&mut self, most: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) % most as u64) as usize
    }

    fn one_in(&mut self, of: usize) -> bool {
        self.below(of) == 0
    }

    fn of<T: Copy>(&mut self, these: &[T]) -> T {
        these[self.below(these.len())]
    }

    /// Some of the rows, in any order, with an `id` or none, and now and
    /// then the same one twice.
    fn rows(&mut self) -> Vec<Value> {
        let most = self.of(&[1, 3, 20]);
        let named = self.one_in(2);
        let mut rows = Vec::new();
        for _ in 0..self.below(most + 1) {
            let nth = self.below(20);
            // Another page for the same row, now and then.
            let page = format!("p{nth}-{}", self.below(3));
            let mut row =
                json!({ "subject": format!("Row {nth}"), "open": self.one_in(2), "page": page });
            if named {
                row["id"] = json!(format!("m{nth}"));
            }
            rows.push(row);
        }
        rows
    }

    /// What a source might answer after `data`: another answer, or the same
    /// with one thing about it changed.
    fn after(&mut self, data: &Value) -> Value {
        let mut data = data.clone();
        match self.below(7) {
            0 => data["filtered"] = json!(data["filtered"] != json!(true)),
            1 => {
                data["sends"] = json!(if data["sends"] == "say" {
                    "shout"
                } else {
                    "say"
                })
            }
            2 => {
                let note = format!("note {}", self.below(9));
                data["asked"] = json!(vec![json!({ "note": note }); self.below(2)]);
            }
            3 => {
                let note = json!(format!("note {}", self.below(9)));
                for asked in data["asked"].as_array_mut().into_iter().flatten() {
                    asked["note"] = note.clone();
                }
            }
            4 => another_about(&mut data),
            _ => data["mail"] = json!(self.rows()),
        }
        data
    }
}

/// Where a surface is walked over.
#[derive(Clone, Copy, Debug)]
struct Place {
    slot: &'static str,
    floats: bool,
    composed: bool,
}

const PLACES: [Place; 5] = [
    Place {
        slot: "drawer",
        floats: false,
        composed: false,
    },
    Place {
        slot: "drawer",
        floats: true,
        composed: false,
    },
    Place {
        slot: "view",
        floats: false,
        composed: false,
    },
    Place {
        slot: "overlay",
        floats: false,
        composed: false,
    },
    Place {
        slot: "view",
        floats: false,
        composed: true,
    },
];

impl Place {
    fn is_a_drawer(self) -> bool {
        self.slot == "drawer"
    }

    fn manifest(self) -> String {
        let mut slot = format!("slot=\"{}\"", self.slot);
        if self.floats {
            slot.push_str(" float=#true");
        }
        let mut manifest = MANIFEST
            .replace(
                "\"clipboard\"\n\n",
                "\"clipboard\" \"open-url:gitlab.com\"\n\n",
            )
            .replace("slot=\"drawer\"", &slot)
            .replace("label=\"Archive\"", "label=\"Archive\" key=\"z\"")
            + "action \"shout\" label=\"Shout\" on=\"inbox\" { clipboard \"{form.body}\"; with \"form.body\"; }\n"
            + "action \"sweep\" label=\"Sweep\" on=\"inbox\" key=\"q\" { clipboard \"swept\"; }\n";
        if self.composed {
            let fixture = "fixture \"fixtures/mail.json\";";
            manifest = manifest.replace(fixture, &format!("{fixture} output \"view\";"));
        }
        manifest
    }

    fn answer(self, data: &Value) -> Value {
        match self.composed {
            true => composed(data),
            false => data.clone(),
        }
    }
}

/// What the person has reason to believe of what they type next.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hand {
    /// They type into nothing of the surface's.
    Free,
    /// They type into this field, and see its caret.
    Into(&'static str),
    /// They scrolled a view's field away, and type into it still.
    Hidden(&'static str),
    /// They typed into it and no longer see it, for no gesture of theirs:
    /// it may have gone or be out of sight.
    Lost(&'static str),
    /// It went, for no gesture of theirs.
    Cut,
    /// A gesture after [`Self::Lost`]: they know as little as the walk.
    Unsure,
}

/// What a step was to the typing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Did {
    /// What may open a field, or end the typing in one.
    Gestured,
    Scrolled,
    /// An arrow, which ends no typing.
    Moved,
    Typed,
    /// Nothing of the person's.
    Nothing,
    /// An answer, which moves no typing in a view: nothing is out of reach
    /// there while the data has it.
    Answered,
    Waited,
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Key(&'static str),
    Letter,
    Paste(&'static str),
    Click {
        a_field: bool,
    },
    /// The pointer on a link, and a press there.
    Link,
    Wheel,
    Data {
        drawn: bool,
    },
    /// An answer without the field typed into.
    Gone {
        drawn: bool,
    },
    Width,
    Height,
    Cover,
    Opens,
    OtherTab,
    Wait,
}

/// What a person sees in the last frame: the field its caret is in, and the
/// button drawn as the one Enter presses.
#[derive(Clone, Debug, Default, PartialEq)]
struct Seen {
    caret: Option<&'static str>,
    lit: Option<String>,
}

#[derive(Debug, Default)]
struct Met {
    carets: usize,
    lit: usize,
    ran: usize,
    cut: usize,
    covered: usize,
    too_soon: usize,
    opened: usize,
}

struct Walk<'a> {
    desk: Desk<'a>,
    place: Place,
    chance: Chance,
    data: Value,
    clock: Instant,
    hand: Hand,
    /// What the form sent, and where, when the field of it was opened.
    sends: Value,
    next: VecDeque<Step>,
    /// The control last seen with focus, and whether it has gone since with
    /// no key pressed: the next Enter was for it.
    lit: Option<String>,
    owed: bool,
    /// What was last on top, whether it was still too new to answer once the
    /// last step was done, and whether a frame has shown it so.
    top: Option<Layer>,
    new: bool,
    shown: bool,
    met: Met,
    told: Vec<String>,
    /// Where the last click was.
    pressed: Option<(u16, u16)>,
}

impl Walk<'_> {
    fn model(&mut self) -> &mut WorkspaceModel {
        &mut self.desk.driven.attach.model
    }

    fn says(&self) -> String {
        let from = self.told.len().saturating_sub(24);
        let last = self.told[from..].join("\n");
        format!("{:?} of {}:\n{last}", self.place, self.told[0])
    }

    /// The last frame as the person saw it: what anything done since was
    /// done to.
    fn seen(&self) -> Seen {
        let slot = self.desk.slot;
        let (buffer, hits) = (&self.desk.driven.drawn, &self.desk.driven.attach.model.hits);
        let answering: Vec<_> = (self.desk.driven.attach.model)
            .answering_hits()
            .copied()
            .collect();
        let caret = crate::ui::theme::glyph(uze_theme::Symbol::CursorText);
        let row_of = |rect: &Rect| -> String {
            (rect.left().saturating_sub(12)..rect.right())
                .map(|x| buffer[(x, rect.y)].symbol())
                .collect()
        };
        let caret = hits
            .iter()
            .filter(|(_, hit)| {
                matches!(hit, WorkspaceHit::Extension(ExtensionHit {
                    slot: of,
                    hit: ViewHit::Node { act: NodeAct::Edit, .. },
                }) if *of == slot)
            })
            .map(|(rect, _)| row_of(rect))
            .find(|row| row.contains(&caret))
            .and_then(|row| FIELDS.iter().find(|(label, _)| row.contains(label)))
            .map(|(_, id)| *id);
        Seen {
            caret,
            // What is drawn over a control is no light of its own.
            lit: lit_in(buffer, &answering, slot),
        }
    }

    /// Whether the data has `id`'s field, in the form it was opened in.
    fn stands(&self, id: &str) -> bool {
        match id {
            "who" => self.data["filtered"] == json!(true),
            "what" => self.data["asked"]
                .as_array()
                .is_some_and(|asked| !asked.is_empty()),
            _ => self.sent_by_the_form() == self.sends,
        }
    }

    fn sent_by_the_form(&self) -> Value {
        let to = match self.place.composed {
            true => &self.data["sends"],
            false => &Value::Null,
        };
        json!([to, self.data["about"]])
    }

    /// What the person believes once `did` is done and, when `drawn`, seen.
    fn believes(&mut self, did: Did, drawn: bool) {
        let caret = self.seen().caret.filter(|_| drawn);
        let opened = matches!(did, Did::Gestured) || self.hand == Hand::Unsure;
        self.hand = match (self.hand, caret) {
            (hand, Some(id)) => {
                let on = [Hand::Into(id), Hand::Hidden(id), Hand::Lost(id)].contains(&hand);
                assert!(on || opened, "nobody opened {id}: {}", self.says());
                if !on || did == Did::Gestured {
                    self.sends = self.sent_by_the_form();
                }
                assert!(self.stands(id), "{id} is not that field: {}", self.says());
                Hand::Into(id)
            }
            (Hand::Into(id) | Hand::Hidden(id) | Hand::Lost(id), None) => {
                let (hidden, lost) = (self.hand == Hand::Hidden(id), self.hand == Hand::Lost(id));
                match did {
                    Did::Gestured => Hand::Free,
                    Did::Scrolled | Did::Moved | Did::Waited if lost => Hand::Unsure,
                    Did::Scrolled if self.place.is_a_drawer() => Hand::Free,
                    Did::Scrolled => Hand::Hidden(id),
                    Did::Moved | Did::Waited | Did::Typed if hidden => self.hand,
                    _ if !self.stands(id) => Hand::Cut,
                    Did::Answered if !lost && !self.place.is_a_drawer() => Hand::Hidden(id),
                    Did::Nothing | Did::Answered if drawn && self.place.is_a_drawer() => Hand::Cut,
                    _ => Hand::Lost(id),
                }
            }
            (Hand::Cut, None) => match did {
                Did::Typed | Did::Nothing | Did::Answered => Hand::Cut,
                _ => Hand::Free,
            },
            (hand, None) => hand,
        };
        self.told
            .push(format!("        {:?}, {:?}", self.hand, self.seen()));
    }

    fn fields(&mut self) -> Vec<(&'static str, String)> {
        FIELDS.map(|(_, id)| (id, self.desk.held(id))).to_vec()
    }

    /// What ran since `before`, by action and subject.
    fn ran_since(&mut self, before: usize) -> Vec<(String, Option<String>)> {
        let ran = self.desk.engine().recorded()[before..].iter();
        ran.map(|ran| {
            (
                ran.action.clone(),
                ran.item["subject"].as_str().map(str::to_owned),
            )
        })
        .collect()
    }

    /// Whether the program in the pane is what hears a key of nobody's.
    fn pane_in_front(&mut self) -> bool {
        let model = self.model();
        model.pane_answers()
    }

    /// A character or a paste: one place at most has it, and which is what
    /// the person believes.
    fn types(&mut self, pasted: Option<&'static str>) {
        // An action's key where one must not run, and seldom where it does:
        // the engine keeps no more than so many of those.
        let letter = match self.hand == Hand::Free && !self.chance.one_in(6) {
            true => "x",
            false => self.chance.of(&LETTERS),
        };
        let text = pasted.unwrap_or(letter);
        let line = text.split('\r').next().unwrap();
        self.told.push(format!("    {text:?}"));
        let (before, ran) = (self.fields(), self.desk.engine().recorded().len());
        let pane_in_front = self.pane_in_front();
        match pasted {
            Some(text) => self.desk.driven.paste(text),
            None => self.desk.key_before_the_frame(letter),
        }
        let (pane, after, ran) = (self.desk.typed(), self.fields(), self.ran_since(ran));
        let into: Vec<_> = before
            .iter()
            .zip(&after)
            .filter(|(was, is)| was != is)
            .collect();
        let places = into.len() + usize::from(!pane.is_empty()) + ran.len();
        assert!(places <= 1, "{pane:?} {into:?} {ran:?} {}", self.says());
        if let [((id, was), (_, is))] = into[..] {
            assert_eq!(is, &format!("{was}{line}"), "{}", self.says());
            let theirs = match self.hand {
                Hand::Into(of) | Hand::Hidden(of) | Hand::Lost(of) => of == *id,
                Hand::Unsure => true,
                Hand::Free | Hand::Cut => false,
            };
            assert!(theirs, "{id} took it: {}", self.says());
            return;
        }
        match self.hand {
            Hand::Into(_) | Hand::Hidden(_) => panic!("it went nowhere: {}", self.says()),
            Hand::Lost(_) | Hand::Cut => {
                assert_eq!(places, 0, "{pane:?} {ran:?} {}", self.says());
                self.hand = Hand::Cut;
                self.met.cut += 1;
            }
            Hand::Free if pane_in_front => assert_eq!(pane, text, "{}", self.says()),
            Hand::Free | Hand::Unsure => {
                assert!(pane.is_empty() || pane_in_front, "{}", self.says());
                assert!(pasted.is_none() || ran.is_empty(), "{}", self.says());
            }
        }
    }

    /// A key that is no character: what it runs is what the last frame drew
    /// focused, or the chosen row when it drew nothing so.
    fn presses(&mut self, key: &'static str) {
        self.told.push(format!("    {key}"));
        let (before, ran) = (self.fields(), self.desk.engine().recorded().len());
        let pane_in_front = self.pane_in_front();
        let open = self.is_open();
        self.desk.key_before_the_frame(key);
        let (pane, ran, seen) = (self.desk.typed(), self.ran_since(ran), self.seen());
        assert!(ran.len() < 2, "{}", self.says());
        assert!(
            pane.is_empty() || (pane_in_front && ran.is_empty()),
            "{pane:?} {}",
            self.says()
        );
        let text = ["enter", "space", "backspace", "esc"].contains(&key);
        let held = match self.hand {
            Hand::Into(_) | Hand::Hidden(_) => true,
            Hand::Lost(_) | Hand::Cut => text,
            Hand::Free | Hand::Unsure => false,
        };
        assert!(!held || pane.is_empty(), "{pane:?} {}", self.says());
        assert!(!self.owed || ran.is_empty(), "{ran:?} {}", self.says());
        if self.hand == Hand::Cut {
            assert!(ran.is_empty(), "{ran:?} {}", self.says());
            assert_eq!(self.fields(), before, "{}", self.says());
            assert!(
                key != "esc" || !open || self.is_open(),
                "it closed: {}",
                self.says()
            );
        }
        for (action, subject) in &ran {
            assert!(["enter", "space"].contains(&key), "{}", self.says());
            let subject = subject.as_deref().unwrap_or_default().to_lowercase();
            let drawn = match action.as_str() {
                "archive" if subject == "once" => vec!["once".to_owned()],
                "archive" => vec![format!("keep {subject}"), format!("drop {subject}")],
                "say" | "shout" => {
                    assert!(
                        !self.place.composed || self.data["sends"] == json!(action),
                        "{}",
                        self.says()
                    );
                    vec!["comment".to_owned()]
                }
                _ => {
                    assert_eq!(seen.lit, None, "{}", self.says());
                    continue;
                }
            };
            let sent = seen.caret == Some("body") && key == "enter" && drawn[0] == "comment";
            // A narrow row cuts what its last button says.
            let lit = (seen.lit.as_ref())
                .is_some_and(|lit| drawn.iter().any(|label| label.starts_with(lit)));
            assert!(lit || sent, "{ran:?} {}", self.says());
        }
    }

    fn is_open(&mut self) -> bool {
        let (place, slot) = (self.place, self.desk.slot);
        let model = self.model();
        match place.slot {
            "view" => model.open_slot == Some(slot),
            "overlay" => model.open_overlay == Some(slot),
            _ => model.open_drawer() == Some(slot),
        }
    }

    /// Presses a target of the surface's, when it has one.
    fn clicks(&mut self, a_field: bool) -> Did {
        let (slot, place) = (self.desk.slot, self.place);
        let targets: Vec<(Rect, Did)> = self
            .model()
            .hits
            .iter()
            .filter_map(|(rect, hit)| match hit {
                WorkspaceHit::Extension(ExtensionHit { slot: of, hit }) if *of == slot => {
                    let field = matches!(hit, ViewHit::Node { act, .. } if *act == NodeAct::Edit);
                    let did = match hit {
                        // An overlay's bar only shows where it is.
                        ViewHit::DragContentScrollbar if place.slot != "overlay" => Did::Scrolled,
                        _ => Did::Gestured,
                    };
                    (field || !a_field).then_some((*rect, did))
                }
                _ => None,
            })
            .collect();
        if targets.is_empty() {
            return Did::Nothing;
        }
        let (at, did) = self.chance.of(&targets);
        self.told.push(format!("    at {} {}", at.x, at.y));
        self.pressed = Some((at.x, at.y));
        self.desk.driven.press(at.x, at.y);
        did
    }

    /// The links `frame` shows, by what each says, and whether it is lit.
    fn links_of(frame: &ratatui::buffer::Buffer) -> Vec<(Rect, String, bool)> {
        let mut links = Vec::new();
        for y in 0..frame.area.height {
            let row: Vec<&str> = (0..frame.area.width)
                .map(|x| frame[(x, y)].symbol())
                .collect();
            for x in 0..row.len().saturating_sub(4) {
                if row[x..x + 4] != ["G", "o", " ", "p"] {
                    continue;
                }
                let page: String = row[x + 3..]
                    .iter()
                    .take_while(|cell| cell.trim() == **cell && cell.is_ascii())
                    .copied()
                    .collect();
                let lit = frame[(x as u16, y)]
                    .modifier
                    .contains(ratatui::style::Modifier::UNDERLINED);
                let at = Rect::new(x as u16, y, 3 + page.len() as u16, 1);
                links.push((at, page, lit));
            }
        }
        links
    }

    /// Presses a link the last frame shows, when it shows one.
    fn clicks_a_link(&mut self) -> Did {
        let links = Self::links_of(&self.desk.driven.drawn);
        if links.is_empty() {
            return Did::Nothing;
        }
        let (at, _, _) = &links[self.chance.below(links.len())];
        self.told.push(format!("    link at {} {}", at.x, at.y));
        self.pressed = Some((at.x, at.y));
        self.desk.driven.press(at.x, at.y);
        Did::Gestured
    }

    /// A page is asked for by a press alone: the one the link under it
    /// named in `frame`, the last one drawn, or the link `frame` shows with
    /// the keys on it. Any other step asks for none.
    fn opens_what_was_drawn(&mut self, step: Step, frame: &ratatui::buffer::Buffer) {
        let asked = std::mem::take(&mut self.model().pages.asked);
        let links = Self::links_of(frame).into_iter();
        let could: Vec<String> = match (step, self.pressed) {
            (Step::Click { .. } | Step::Link, Some((x, y))) => links
                .filter(|(at, ..)| at.contains(ratatui::layout::Position { x, y }))
                .map(|(_, page, _)| page)
                .collect(),
            (Step::Key("enter"), _) => links
                .filter(|(.., lit)| *lit)
                .map(|(_, page, _)| page)
                .collect(),
            _ => Vec::new(),
        };
        assert!(asked.len() < 2, "{asked:?} {}", self.says());
        for address in &asked {
            let page = address.strip_prefix("https://gitlab.com/");
            assert!(
                page.is_some_and(|page| could.iter().any(|drawn| drawn == page)),
                "{address} of {could:?}: {}",
                self.says()
            );
        }
        self.met.opened += asked.len();
    }

    fn opens(&mut self) {
        let slot = self.desk.slot;
        let (place, open) = (self.place, self.is_open());
        let model = self.model();
        match (place.slot, open) {
            ("view", true) => model.close_surface(),
            ("view", false) => super::open_surface(model, slot),
            ("overlay", true) => model.close_overlay(),
            ("overlay", false) => model.open_overlay(slot),
            _ => model.toggle_drawer(slot, Rect::new(0, 0, 200, 60)),
        }
        model.dirty = true;
    }

    /// Sees whether something else is on top, which a question is not
    /// answered as soon as, nor what one leaves there.
    fn meets(&mut self) {
        let overlay = (self.place.slot == "overlay").then_some(Layer::Overlay);
        let top = self.on_top().or(overlay.filter(|_| self.is_open()));
        if top == self.top {
            return;
        }
        let asks = |layer| matches!(layer, Some(Layer::Interrupt | Layer::SpaceIssues));
        self.new = asks(top) || (asks(self.top) && top.is_some());
        self.shown = false;
        self.top = top;
    }

    /// The person looks at the frame for as long as `at` is from it.
    fn looks(&mut self, at: Duration) {
        let clock = self.clock;
        let arrival = &mut self.model().arrival;
        arrival.pass(clock);
        arrival.pass(clock + at);
    }

    /// The thing of uze's drawn on top, with nothing of the workspace over
    /// it.
    fn on_top(&mut self) -> Option<Layer> {
        standing(self.model()).pop()
    }

    /// Does `gesture`, which is for what is on top alone while something is:
    /// whatever that covers is there after it as it was, and the surface and
    /// the pane under them all have heard nothing.
    fn only_the_top(&mut self, gesture: impl FnOnce(&mut Self) -> Did) -> Did {
        let Some(top) = self.on_top() else {
            return gesture(self);
        };
        let _ = self.desk.typed();
        let mut under = standing(self.model());
        // What has just come there is as much as not there yet: it is left
        // as it is, like what is under it.
        if self.new {
            self.met.too_soon += 1;
        } else {
            under.pop();
        }
        let before = (self.fields(), self.desk.engine().recorded().len());
        let open = self.is_open();
        let did = gesture(self);
        self.met.covered += 1;
        let left = standing(self.model());
        assert!(
            under.iter().all(|layer| left.contains(layer)),
            "{top:?} on top of {under:?}, and {left:?} are left: {}",
            self.says()
        );
        let after = (self.fields(), self.desk.engine().recorded().len());
        assert_eq!(after, before, "under {top:?}: {}", self.says());
        assert_eq!(self.is_open(), open, "under {top:?}: {}", self.says());
        let pane = self.desk.typed();
        assert!(pane.is_empty(), "{pane:?} under {top:?}: {}", self.says());
        did
    }

    /// Something of uze's comes over the surface, or over what is over it
    /// already, or all of it goes. What it covers is typed into no more, and
    /// nothing is owed to it.
    fn covers(&mut self) {
        let which = match self.chance.below(8) {
            // The overview's, which only a drawer stands beside.
            6 | 7 if !self.place.is_a_drawer() => 4,
            which => which,
        };
        let another = self.chance.one_in(3);
        let cut = self.hand == Hand::Cut;
        let attach = &mut self.desk.driven.attach;
        let model = &mut attach.model;
        let up = is_covered(model);
        let tab = model.selected_tab().unwrap();
        let anchor = Rect::new(4, 4, 30, 8);
        model.dirty = true;
        if up && !another {
            model.action_index = None;
            model.release_notes = None;
            model.status_catalog = None;
            model.context_menu = None;
            model.interrupt = None;
            model.renaming = None;
            model.space_overview = None;
            return;
        }
        match which {
            0 => {
                model.action_index = Some(ActionIndexOverlay {
                    scopes: vec![uze_keys::Scope::Global],
                    offered: Vec::new(),
                    // Of no action: a press runs none.
                    filter: "nothing so called".to_owned(),
                    selected: 0,
                    grabbed: false,
                });
            }
            1 => {
                let notes = crate::ui::release_notes::ReleaseNotesModal::opening("1.0.0");
                model.release_notes = Some(notes);
            }
            2 => model.status_catalog = Some(anchor),
            3 => {
                let items = vec![uze_keys::Action::RenameSelection];
                model.context_menu = Some(ContextMenu::new(MenuTarget::Tab(tab), items, anchor));
            }
            4 => {
                model.interrupt = Some(InterruptDialog {
                    target: MenuTarget::Tab(tab),
                    label: "agent 1".into(),
                    choice: HarnessChoice {
                        integration: "other".into(),
                        display_name: "Other".into(),
                        continuity_gap: None,
                    },
                    restart: false,
                    overrides: Vec::new(),
                    on_confirm: false,
                });
            }
            5 if self.place.slot != "overlay" && !up => {
                model.renaming = Some((RenameTarget::Tab(tab), RenameBuffer::default()));
            }
            _ if self.place.is_a_drawer() => {
                if model.space_overview.is_none() {
                    attach.toggle_space_overview();
                }
                attach.model.set_space_issues(true);
            }
            _ => return,
        }
        if !cut {
            self.hand = Hand::Free;
        }
    }

    fn step(&mut self) {
        const KEYS: [&str; 12] = [
            "tab",
            "tab",
            "tab",
            "shift+tab",
            "enter",
            "enter",
            "enter",
            "space",
            "down",
            "up",
            "backspace",
            "esc",
        ];
        // Most of a walk is over a surface in sight.
        if self.next.is_empty() && self.chance.one_in(2) {
            if is_covered(self.model()) {
                self.next.push_back(Step::Cover);
            } else if !self.is_open() {
                self.next.push_back(Step::Opens);
            }
        }
        let step = self
            .next
            .pop_front()
            .unwrap_or_else(|| match self.chance.below(42) {
                0..=10 => Step::Key(self.chance.of(&KEYS)),
                11..=15 => Step::Letter,
                16 => Step::Paste("pq"),
                17 => Step::Paste("pq\rr\u{1b}[31ms"),
                18..=23 => Step::Click { a_field: true },
                24..=26 => Step::Click { a_field: false },
                27 | 28 => Step::Data { drawn: true },
                29 => Step::Wheel,
                30 => Step::Width,
                31 => Step::Height,
                32 => Step::Opens,
                33 => Step::OtherTab,
                34 => Step::Wait,
                35..=38 => Step::Link,
                _ => Step::Cover,
            });
        self.told.push(format!("{step:?}"));
        let frame = self.desk.driven.drawn.clone();
        self.pressed = None;
        let mut drawn = true;
        let did = match step {
            Step::Key(key) => {
                // It would run whatever the index, or the overview, lists.
                let model = self.model();
                let listed = model.action_index.is_some() || model.space_overview.is_some();
                let key = if listed && key == "enter" { "esc" } else { key };
                self.only_the_top(|walk| {
                    walk.presses(key);
                    Did::Gestured
                });
                match key {
                    "down" | "up" => Did::Moved,
                    "enter" if matches!(self.hand, Hand::Lost(_)) => Did::Moved,
                    "space" if self.hand == Hand::Free => Did::Gestured,
                    "space" | "backspace" => Did::Typed,
                    "enter" if self.hand == Hand::Cut => Did::Typed,
                    _ => Did::Gestured,
                }
            }
            Step::Letter => self.only_the_top(|walk| {
                walk.types(None);
                Did::Typed
            }),
            Step::Paste(text) => self.only_the_top(|walk| {
                walk.types(Some(text));
                Did::Typed
            }),
            Step::Click { a_field } => self.only_the_top(|walk| walk.clicks(a_field)),
            Step::Link => self.only_the_top(Self::clicks_a_link),
            Step::Wheel => {
                let way = self
                    .chance
                    .of(&[MouseEventKind::ScrollDown, MouseEventKind::ScrollUp]);
                let notches = self.chance.of(&[1, 3, 12]);
                self.only_the_top(|walk| {
                    walk.desk.wheel(way, notches);
                    Did::Scrolled
                })
            }
            Step::Data { drawn: shown } | Step::Gone { drawn: shown } => {
                match (step, self.hand) {
                    (Step::Gone { .. }, Hand::Into("who")) => self.data["filtered"] = json!(false),
                    (Step::Gone { .. }, Hand::Into("what")) => self.data["asked"] = json!([]),
                    (Step::Gone { .. }, Hand::Into(_))
                        if self.place.composed && self.chance.one_in(2) =>
                    {
                        let say = self.data["sends"] == "say";
                        self.data["sends"] = json!(if say { "shout" } else { "say" });
                    }
                    (Step::Gone { .. }, Hand::Into(_)) => another_about(&mut self.data),
                    // The rest of the row typed into, and nothing else.
                    (Step::Data { .. }, Hand::Into("what")) => {
                        let note = format!("note {}", self.chance.below(9));
                        self.data["asked"][0]["note"] = json!(note);
                    }
                    (Step::Gone { .. }, _) => self.data["mail"] = json!(self.chance.rows()),
                    _ => self.data = self.chance.after(&self.data),
                }
                self.told.push(format!("    {}", self.data));
                self.desk.told(self.place.answer(&self.data));
                drawn = shown;
                Did::Answered
            }
            Step::Width => {
                let dock = self.chance.of(&[24, 30, 40, 80]);
                self.desk.driven.area.width = match self.place.is_a_drawer() {
                    true => 120,
                    false => self.chance.of(&[20, 33, 80, 120, 120]),
                };
                self.model().dock_width = Some(dock);
                self.model().dirty = true;
                Did::Nothing
            }
            Step::Height => {
                self.desk.driven.area.height = self.chance.of(&[10, 14, 24, 40, 40]);
                self.model().dirty = true;
                Did::Nothing
            }
            Step::Cover => {
                self.covers();
                Did::Nothing
            }
            Step::Opens => {
                self.opens();
                Did::Nothing
            }
            Step::OtherTab => {
                let (first, other) = (
                    tab_called(&self.desk, "Agent one"),
                    tab_called(&self.desk, "Agent two"),
                );
                let model = self.model();
                let tab = if model.selected_tab() == Some(first) {
                    other
                } else {
                    first
                };
                select_tab(model, tab);
                model.dirty = true;
                Did::Nothing
            }
            Step::Wait => {
                self.desk.driven.attach.absorb_pages();
                for _ in 0..2 {
                    self.clock += Duration::from_secs(1);
                    let clock = self.clock;
                    self.model().pass_engines(clock);
                }
                self.model().dirty = true;
                Did::Waited
            }
        };
        self.opens_what_was_drawn(step, &frame);
        // What an action said would be drawn over the caret.
        self.model().remembered.toasts.clear();
        if did == Did::Waited && self.shown {
            self.new = false;
        }
        self.meets();
        if drawn {
            self.desk.driven.frame();
            self.shown = true;
            let guard = uze_extensions::declared::RELAYOUT_GUARD;
            if self.new && !self.chance.one_in(3) {
                self.looks(guard);
                self.new = false;
            } else if self.new {
                self.looks(guard - Duration::from_millis(1));
            }
        }
        self.believes(did, drawn);
        // What the person types into is taken from them, and they type on.
        if matches!(self.hand, Hand::Into(_)) && self.next.is_empty() && !self.chance.one_in(3) {
            let upset = self.chance.of(&[
                Step::Data { drawn: true },
                Step::Data { drawn: false },
                Step::Gone { drawn: true },
                Step::Gone { drawn: false },
                Step::Gone { drawn: true },
                Step::Gone { drawn: false },
                Step::Wheel,
                Step::Width,
                Step::Height,
                Step::Cover,
            ]);
            let typed = self.chance.of(&[
                Step::Letter,
                Step::Letter,
                Step::Key("enter"),
                Step::Key("esc"),
                Step::Paste("pq"),
            ]);
            self.next.extend([Step::Letter, upset, typed, Step::Letter]);
        }
        // Something stands on top, new there or not, and is answered.
        if self.on_top().is_some() && self.next.is_empty() && !self.chance.one_in(3) {
            let answer = self.chance.of(&[
                Step::Key("esc"),
                Step::Key("enter"),
                Step::Letter,
                Step::Click { a_field: true },
                Step::Click { a_field: false },
            ]);
            self.next.push_back(answer);
        }
        // A control has focus and its row goes, with the Enter for it on
        // its way.
        let lit = self.seen().lit.filter(|_| drawn);
        self.owed = match did {
            Did::Answered => lit.is_none() && (self.owed || self.lit.is_some()),
            _ => false,
        };
        if lit.is_some() && self.next.is_empty() && self.chance.one_in(2) {
            self.next
                .extend([Step::Gone { drawn: true }, Step::Key("enter")]);
        }
        self.lit = lit;
        // A link is read for a while and pressed, by either hand, and now
        // and then its page changes just before.
        let links = Self::links_of(&self.desk.driven.drawn);
        if self.next.is_empty() && !links.is_empty() && self.chance.one_in(4) {
            self.next.push_back(Step::Wait);
            if self.chance.one_in(3) {
                let drawn = self.chance.one_in(2);
                self.next.push_back(Step::Gone { drawn });
            }
            self.next
                .push_back(match links.iter().any(|(.., lit)| *lit) {
                    true => Step::Key("enter"),
                    false => Step::Link,
                });
        }
    }
}

fn is_covered(model: &WorkspaceModel) -> bool {
    !standing(model).is_empty() || model.renaming.is_some() || model.space_overview.is_some()
}

/// What of uze's stands over the surfaces walked over, the one on top last:
/// in the order decided, which is the one drawn.
fn standing(model: &WorkspaceModel) -> Vec<Layer> {
    let over_them = |layer: &&Layer| !matches!(layer, Layer::Workspace | Layer::Overlay);
    let all = DECIDED.iter().filter(over_them).copied();
    all.filter(|layer| model.standing(*layer).is_some())
        .collect()
}

fn walk(place: Place, seed: u64, steps: usize) -> Met {
    let scratch = Scratch::new(&format!(
        "walk-{}-{}-{}-{seed}",
        place.slot, place.floats, place.composed
    ));
    let (root, home) = scratch.at();
    let mut chance = Chance(seed);
    let data = json!({
        "mail": chance.rows(),
        "asked": [{ "note": "note" }],
        "filtered": true,
        "sends": "say",
        "once": { "subject": "once" },
        "about": { "subject": "one" },
    });
    let views = [("inbox.uze", ANYTHING)];
    let mut model = hosting_declared(root, home, &place.manifest(), &views, &place.answer(&data));
    accepted(&mut model, home);
    let mut desk = desk_of(place.slot, model, home);
    desk.driven.area = Rect::new(0, 0, 120, 24);
    desk.driven.hurried = true;
    desk.driven.frame();
    let mut walk = Walk {
        desk,
        place,
        chance,
        sends: Value::Null,
        data,
        clock: Instant::now(),
        hand: Hand::Free,
        next: VecDeque::new(),
        lit: None,
        owed: false,
        top: None,
        new: false,
        shown: false,
        met: Met::default(),
        told: vec![format!("seed {seed}")],
        pressed: None,
    };
    for _ in 0..steps {
        // The engine keeps the last of them, and a walk counts them.
        if walk.desk.engine().recorded().len() + 1 == uze_extensions::declared::RECORDED_MAX {
            break;
        }
        walk.step();
        let seen = walk.seen();
        walk.met.carets += usize::from(seen.caret.is_some());
        walk.met.lit += usize::from(seen.lit.is_some());
    }
    walk.met.ran = walk.desk.engine().recorded().len();
    walk.met
}

#[test]
fn what_is_typed_goes_where_the_frame_says_in_any_order() {
    walks(3, 130);
}

#[test]
#[ignore = "the same over far more walks, run by hand"]
fn what_is_typed_goes_where_the_frame_says_in_far_more_orders() {
    walks(100, 150);
}

fn walks(seeds: u64, steps: usize) {
    std::thread::scope(|threads| {
        for place in PLACES {
            threads.spawn(move || {
                let mut met = Met::default();
                for seed in 0..seeds {
                    let walked = walk(place, seed, steps);
                    met.carets += walked.carets;
                    met.lit += walked.lit;
                    met.ran += walked.ran;
                    met.cut += walked.cut;
                    met.covered += walked.covered;
                    met.too_soon += walked.too_soon;
                    met.opened += walked.opened;
                }
                let least = met
                    .carets
                    .min(met.lit)
                    .min(met.ran)
                    .min(met.cut)
                    .min(met.covered)
                    .min(met.too_soon)
                    .min(met.opened);
                assert!(least > 0, "{place:?} met {met:?}");
            });
        }
    });
}

/// Two lists: the keys of both are Enter, and an action's own key acts on the
/// first.
const PAGES: &str = r#"<view>
Stack {
    Text "the top"
    List id="first" each="first" action="go" { Text "{subject}"; }
    List id="other" each="other" action="OTHER" { Text "{subject}"; }
}
</view>
"#;

const LISTS: [&str; 2] = ["first", "other"];

/// A row by its list, of [`LISTS`], and its place there.
type At = (usize, usize);

/// A turn of a walk over [`PAGES`].
#[derive(Clone, Copy)]
enum Turn {
    Wait(u64),
    /// An answer with other rows.
    Data,
    /// An answer without the last row of the list the keys are on.
    Shorter,
    /// The management modal comes, or what came goes.
    Cover,
    Move {
        forward: bool,
    },
    Click,
    Press(usize),
}

impl Turn {
    fn any(chance: &mut Chance) -> Self {
        match chance.below(17) {
            0..=4 => Self::Wait(chance.of(&[0, 50, 150, 299, 301, 301])),
            5 | 6 => Self::Data,
            7 | 8 => Self::Shorter,
            9 => Self::Cover,
            10..=12 => Self::Move {
                forward: !chance.one_in(4),
            },
            13 => Self::Click,
            _ => Self::Press(chance.below(OPENS.len())),
        }
    }
}

/// A key that opens the page of a row, as an index of what the reader keeps
/// of each.
const OPENS: [&str; 2] = ["o", "enter"];

/// What the person has seen of [`PAGES`], and since when: by the steps taken
/// and the frames drawn alone.
struct Reader {
    /// The page of each row of each list, in the data.
    pages: [Vec<u8>; 2],
    /// The row last chosen in each list, which the data may no longer have.
    held: [Option<usize>; 2],
    /// The list the person last chose in.
    last: Option<usize>,
    /// A picker has its first row chosen where none is.
    picker: bool,
    now: u64,
    /// The rows in sight in the last frame, from the top, with the page each
    /// had and since when.
    rows: Vec<(At, u8, u64)>,
    /// The page each key has been on, and since when.
    on: [Option<(u8, u64)>; 2],
    /// The row each key was on in the last frame, and the one the person
    /// took it to.
    drawn_on: [Option<At>; 2],
    by_hand: [Option<At>; 2],
}

impl Reader {
    fn chosen(&self, list: usize) -> Option<At> {
        let rows = self.pages[list].len();
        let held = self.held[list].filter(|row| *row < rows);
        held.or((self.picker && rows > 0).then_some(0))
            .map(|row| (list, row))
    }

    /// The list the arrows and Enter are on.
    fn list(&self) -> Option<usize> {
        let has_rows = |list: &usize| !self.pages[*list].is_empty();
        self.last
            .filter(has_rows)
            .or_else(|| (0..LISTS.len()).find(has_rows))
    }

    /// The row each of [`OPENS`] acts on.
    fn targets(&self) -> [Option<At>; 2] {
        [
            self.chosen(0),
            self.list().and_then(|list| self.chosen(list)),
        ]
    }

    fn page(&self, (list, row): At) -> u8 {
        self.pages[list][row]
    }

    /// A frame, which shows nothing of the lists when they are `covered`.
    fn sees(&mut self, covered: bool) {
        let now = self.now;
        let targets = self.targets();
        for (key, target) in targets.into_iter().enumerate() {
            self.on[key] = target.filter(|_| !covered).map(|at| {
                let page = self.page(at);
                let was = self.on[key].filter(|(was, _)| *was == page);
                was.unwrap_or((page, now))
            });
            self.by_hand[key] = self.by_hand[key].filter(|at| Some(*at) == target);
        }
        self.drawn_on = targets;
        let mut rows = Vec::new();
        for (list, pages) in self.pages.iter().enumerate().filter(|_| !covered) {
            for (row, page) in pages.iter().enumerate() {
                // The same page at the same place of the screen was there to
                // be read, whichever row of the lists it is now.
                let line = rows.len();
                let before = self.rows.iter().enumerate();
                let was = before.filter(|(place, (at, was, _))| {
                    was == page && (*at == (list, row) || *place == line)
                });
                let since = was.map(|(_, row)| row.2).min().unwrap_or(now);
                rows.push(((list, row), *page, since));
            }
        }
        self.rows = rows;
    }

    /// The person chooses `row` of `list`.
    fn chooses(&mut self, (list, row): At) {
        let before = self.targets();
        self.held[list] = Some(row);
        self.last = Some(list);
        let after = self.targets();
        for key in 0..OPENS.len() {
            let theirs = before[key] == self.drawn_on[key] || before[key] == self.by_hand[key];
            self.by_hand[key] = match before[key] == after[key] {
                true => self.by_hand[key].filter(|_| self.by_hand[key] == after[key]),
                false => after[key].filter(|_| theirs),
            };
        }
    }

    fn moves(&mut self, forward: bool) {
        let Some(list) = self.list() else { return };
        let last = self.pages[list].len() - 1;
        let row = match (self.chosen(list), forward) {
            (None, _) => 0,
            (Some((_, row)), true) => (row + 1).min(last),
            (Some((_, row)), false) => row.saturating_sub(1),
        };
        self.chooses((list, row));
    }

    fn has_read(&self, since: u64) -> bool {
        self.now - since >= uze_extensions::declared::RELAYOUT_GUARD.as_millis() as u64
    }

    fn has_read_the_row(&self, at: At) -> Option<u8> {
        let page = self.page(at);
        let read =
            |(of, was, since): &(At, u8, u64)| (*of, *was) == (at, page) && self.has_read(*since);
        self.rows.iter().any(read).then_some(page)
    }

    /// The page `key` may open now, and whether only as the person moved
    /// there.
    fn may_open(&self, key: usize) -> Option<(u8, bool)> {
        let at = self.targets()[key]?;
        let page = self.page(at);
        let stood = self.on[key].is_some_and(|(was, since)| was == page && self.has_read(since));
        match stood {
            true => Some((page, false)),
            false => (self.by_hand[key] == Some(at))
                .then(|| self.has_read_the_row(at))
                .flatten()
                .map(|page| (page, true)),
        }
    }
}

/// A page opens by a key only on a row the keys had been on for long enough
/// to be read, or that the person took them to and had been drawn so: over
/// one list and two, whatever the data does to them and whatever covers them.
fn pages_walk(slot: &str, two: bool, other: &str, seed: u64, steps: usize) -> [usize; 3] {
    let scratch = Scratch::new(&format!("pages-{slot}-{two}-{other}-{seed}"));
    let (root, home) = scratch.at();
    let mut chance = Chance(seed);
    let rows = |chance: &mut Chance, most: usize| -> Vec<u8> {
        (0..chance.below(most + 1))
            .map(|_| chance.below(6) as u8)
            .collect()
    };
    let address = |page: u8| format!("https://gitlab.com/p{page}");
    let data = |pages: &[Vec<u8>; 2]| {
        let of = |list: usize| -> Vec<Value> {
            let rows = pages[list].iter().enumerate();
            rows.map(|(row, page)| json!({ "subject": format!("{} {row}", LISTS[list]), "url": address(*page) }))
                .collect()
        };
        json!({ "first": of(0), "other": of(1) })
    };
    let mut reader = Reader {
        pages: [vec![0, 1, 2], if two { vec![3, 4] } else { Vec::new() }],
        held: [None; 2],
        last: None,
        picker: slot == "overlay",
        now: 0,
        rows: Vec::new(),
        on: [None; 2],
        drawn_on: [None; 2],
        by_hand: [None; 2],
    };
    let place = Place {
        slot: if slot == "overlay" { "overlay" } else { "view" },
        floats: false,
        composed: false,
    };
    let manifest = place.manifest()
        + "action \"go\" label=\"Go\" on=\"inbox\" key=\"o\" { open-url \"{url}\"; }\n";
    let view = PAGES.replace("OTHER", other);
    let views = [("inbox.uze", view.as_str())];
    let mut model = hosting_declared(root, home, &manifest, &views, &data(&reader.pages));
    accepted(&mut model, home);
    let mut desk = desk_of(slot, model, home);
    desk.driven.hurried = true;
    let start = Instant::now();
    let mut covered = false;
    let mut next: VecDeque<Turn> = VecDeque::new();
    let mut told = Vec::new();
    // By a key that stood, by one the person moved, and pressed in vain.
    let mut met = [0; 3];
    for _ in 0..steps {
        let hurried = next.pop_front();
        let mut drawn = hurried.is_none() && chance.one_in(2);
        // What is under the modal is the data's, for most of that time.
        let turn = hurried.unwrap_or_else(|| match covered && chance.one_in(4) {
            true => Turn::Cover,
            false => Turn::any(&mut chance),
        });
        let mut may: Option<(u8, bool)> = None;
        let mut pressed = false;
        match turn {
            Turn::Wait(after) => {
                told.push(format!("wait {after}"));
                reader.now += after;
                desk.driven.attach.absorb_pages();
                desk.driven.attach.model.remembered.toasts.clear();
                drawn = true;
            }
            Turn::Shorter => {
                if let Some(list) = reader.list() {
                    reader.pages[list].pop();
                }
                told.push(format!("shorter {:?}", reader.pages));
                desk.told(data(&reader.pages));
                // A move and a key are on their way, with no frame between.
                if !drawn {
                    let key = chance.below(OPENS.len());
                    next.extend([Turn::Move { forward: true }, Turn::Press(key)]);
                }
            }
            Turn::Data => {
                let list = if two { chance.below(2) } else { 0 };
                let pages = &mut reader.pages[list];
                match chance.below(4) {
                    0 if !pages.is_empty() => drop(pages.remove(0)),
                    1 => pages.clear(),
                    // No more than are all in sight.
                    _ => *pages = rows(&mut chance, 4),
                }
                told.push(format!("data {:?}", reader.pages));
                desk.told(data(&reader.pages));
            }
            Turn::Cover if !covered => {
                told.push("covered".to_owned());
                desk.driven.attach.open_manage();
                covered = true;
            }
            Turn::Cover => {
                told.push("uncovered".to_owned());
                desk.key_before_the_frame("esc");
                covered = desk.driven.attach.model.front() == super::front::Front::Manage;
            }
            _ if covered => {}
            Turn::Move { forward } => {
                told.push(format!("moves forward={forward}"));
                desk.key_before_the_frame(if forward { "down" } else { "up" });
                reader.moves(forward);
            }
            Turn::Click if !reader.rows.is_empty() => {
                let at = reader.rows[chance.below(reader.rows.len())].0;
                // What is pressed is on the screen: the frame has the data.
                desk.driven.frame();
                reader.sees(false);
                if at.1 < reader.pages[at.0].len() {
                    told.push(format!("clicks {at:?}"));
                    may = reader.has_read_the_row(at).map(|page| (page, false));
                    let (x, y) = on_screen(&mut desk.driven, &format!("{} {}", LISTS[at.0], at.1))
                        .expect("it is drawn");
                    desk.driven.press(x, y);
                    reader.chooses(at);
                }
            }
            Turn::Click => {}
            Turn::Press(key) => {
                told.push(format!("presses {}", OPENS[key]));
                may = reader.may_open(key);
                pressed = true;
                desk.key_before_the_frame(OPENS[key]);
                // Enter chooses the row it presses.
                if let Some(at) = reader.targets()[key].filter(|_| OPENS[key] == "enter") {
                    reader.chooses(at);
                }
            }
        }
        let asked = std::mem::take(&mut desk.driven.attach.model.pages.asked);
        let theirs = may.map(|(page, _)| address(page));
        assert!(
            asked.iter().all(|asked| Some(asked) == theirs.as_ref()),
            "{slot} {two} {other} seed {seed}: {asked:?}, not {theirs:?}:\n{}",
            told[told.len().saturating_sub(40)..].join("\n")
        );
        if pressed {
            let moved = may.is_some_and(|(_, moved)| moved);
            met[if asked.is_empty() {
                2
            } else {
                usize::from(moved)
            }] += 1;
        }
        let clock = start + Duration::from_millis(reader.now);
        if drawn {
            desk.driven.attach.model.pass_engines(clock);
            desk.driven.frame();
            desk.driven.attach.model.pass_engines(clock);
            reader.sees(covered);
            told.push(format!("    frame at {}", reader.now));
        }
    }
    met
}

fn pages_walks(seeds: u64, steps: usize) {
    std::thread::scope(|threads| {
        for slot in ["view", "overlay"] {
            for (two, other) in [(false, "read"), (true, "read"), (true, "go")] {
                threads.spawn(move || {
                    let mut met = [0; 3];
                    for seed in 0..seeds {
                        let walked = pages_walk(slot, two, other, seed, steps);
                        met = std::array::from_fn(|of| met[of] + walked[of]);
                    }
                    assert!(
                        met.iter().all(|times| *times > 0),
                        "{slot} {two} {other} met {met:?}"
                    );
                });
            }
        }
    });
}

#[test]
fn a_key_opens_only_the_page_of_a_row_that_was_read_in_any_order() {
    pages_walks(20, 120);
}

#[test]
#[ignore = "the same over far more walks, run by hand"]
fn a_key_opens_only_the_page_of_a_row_that_was_read_in_far_more_orders() {
    pages_walks(100, 150);
}
