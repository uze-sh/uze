//! What a view takes from the operator beside a press: focus moved over its
//! controls and the one it is on pressed, a `Select` stepped through its
//! choices, a `Field` typed into, and a `Form` sending its fields to an
//! action (D24).
//!
//! Every value is the host's, kept with the view's other UI state under
//! the input's key, so `show`, a list's `filter` and an action's `with`
//! read it with no program run.
//!
//! Where the keys are ([`Hands`]) is kept apart from that state, because it
//! is no part of where the viewer was: it is true only of what is on screen
//! now. Each build and each frame say what still stands, and whatever no
//! longer does ends it there and then: the control gone from the build, no
//! target drawn for it, the surface put away or left by the keys. So nothing
//! that comes back later, a row, a surface or the keys, takes it up again.

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use uze_contract::{ActionDecl, Clean};

use super::DeclaredExtension;
use super::bind::{Act, Built, Control};
use crate::contract::{Gesture, Outcome};
use crate::view::{Command, ControlDrawn, Node, NodeAct, NodeKind, Role, Size, Span};

/// The most characters a field holds: a line typed by hand, never a file.
pub const FIELD_MAX: usize = 1_024;

/// The control the keys are on, by its name ([`Control::name`]).
#[derive(Clone, Debug)]
struct Hands {
    control: String,
    /// Whether it is a field and takes what is typed.
    typing: bool,
}

/// What the keys have to do with the controls of one surface.
#[derive(Debug, Default)]
pub(super) struct Keys {
    hands: Option<Hands>,
    /// The controls the last frame drew a target for, scrolled out of sight
    /// or not: where focus stops. `None` until one was drawn.
    /// Each with whether it was in sight.
    placed: Option<BTreeMap<String, bool>>,
    /// The control the last frame drew the keys on, and whether with a
    /// caret: what the person is looking at.
    shown: Option<(String, bool)>,
    /// The control that had focus went, and no key was pressed since. The
    /// Enter on its way was for it, so it is for nothing else. Typing cut
    /// short is the host's to answer for: what follows it is text, which
    /// may be for nothing of this surface's.
    went: bool,
    /// The person scrolled the surface since its last frame.
    scrolled: bool,
    /// The person scrolled the field typed into out of their sight, and the
    /// surface has no more use for the keys.
    done: bool,
}

impl Keys {
    /// Ends focus, and the typing with it, because what it was on is no
    /// longer there.
    fn lose(&mut self) {
        if let Some(hands) = self.hands.take() {
            self.went = !hands.typing;
        }
    }
}

impl DeclaredExtension {
    /// What the keys have to do with `surface`, once what its data now is
    /// has been bound.
    fn hands(&self, surface: &str, space: Size) -> Option<Hands> {
        self.with_built(surface, space, |_| ())?;
        self.keys.borrow().get(surface)?.hands.clone()
    }

    fn keys_of(&mut self, surface: &str) -> &mut Keys {
        self.keys.get_mut().entry(surface.to_owned()).or_default()
    }

    /// A build of `surface` holds `controls` and no other: focus on one that
    /// is not among them ends.
    pub(super) fn bound(&self, surface: &str, controls: &[Control]) {
        let mut keys = self.keys.borrow_mut();
        let Some(keys) = keys.get_mut(surface) else {
            return;
        };
        let stands = |hands: &Hands| controls.iter().any(|held| held.name == hands.control);
        if !keys.hands.as_ref().is_none_or(stands) {
            keys.lose();
        }
    }

    /// The last frame of `surface` drew `drawn`, each with a target. Focus
    /// on any other ends; and so does typing into a field whose caret is out
    /// of sight on a drawer, beside which the agent's prompt is in sight.
    /// Answers whether that frame is no longer how the keys are.
    pub(super) fn drew(&self, surface: &str, drawn: &[ControlDrawn]) -> bool {
        let space = self.last_space(surface);
        let named = |built: &Built| {
            let drawn: BTreeMap<usize, bool> = drawn
                .iter()
                .map(|drawn| (drawn.node, drawn.in_sight))
                .collect();
            let controls = built.controls.iter().filter_map(|control| {
                let in_sight = drawn.get(&control.node)?;
                Some((control.name.clone(), *in_sight))
            });
            controls.collect::<BTreeMap<_, _>>()
        };
        let placed = self.with_built(surface, space, named).unwrap_or_default();
        let mut keys = self.keys.borrow_mut();
        let keys = keys.entry(surface.to_owned()).or_default();
        let scrolled = std::mem::take(&mut keys.scrolled);
        let in_sight = keys
            .hands
            .as_ref()
            .and_then(|hands| placed.get(&hands.control).copied());
        keys.shown = keys
            .hands
            .as_ref()
            .filter(|_| in_sight == Some(true))
            .map(|hands| (hands.control.clone(), hands.typing));
        let out_of_sight = in_sight == Some(false)
            && keys.hands.as_ref().is_some_and(|hands| hands.typing)
            && self.stands_beside_a_prompt(surface);
        let went = keys.hands.is_some() && (in_sight.is_none() || out_of_sight);
        if went {
            keys.lose();
            keys.done = out_of_sight && scrolled;
        }
        let before = keys.placed.replace(placed);
        went || before.is_some_and(|before| before.is_empty() != drawn.is_empty())
    }

    /// The person moved what `surface` shows.
    pub(super) fn scrolled_by_hand(&mut self, surface: &str) {
        self.keys_of(surface).scrolled = true;
    }

    /// A key other than Enter was pressed while `surface` had the keys.
    pub(super) fn another_key(&mut self, surface: &str) {
        self.keys_of(surface).went = false;
    }

    /// Whether what the last frame drew the keys on is no longer where they
    /// are, so what is pressed next is meant for what is not yet on screen.
    pub(super) fn keys_moved(&self, surface: &str) -> bool {
        let keys = self.keys.borrow();
        keys.get(surface).is_none_or(|keys| {
            let now = keys.hands.as_ref();
            now.map(|hands| (&hands.control, hands.typing))
                != keys.shown.as_ref().map(|(name, typing)| (name, *typing))
        })
    }

    pub(super) fn done_with_the_keys(&self, surface: &str) -> bool {
        let keys = self.keys.borrow();
        keys.get(surface).is_some_and(|keys| keys.done)
    }

    /// The keys are not on `surface`, whatever becomes of it: what they were
    /// on there is not where they will be if they come back.
    pub(super) fn leave_the_keys(&mut self, surface: &str) -> bool {
        let Some(keys) = self.keys.get_mut().get_mut(surface) else {
            return false;
        };
        let held = keys.hands.take().is_some() || keys.shown.is_some();
        keys.shown = None;
        keys.went = false;
        keys.done = false;
        held
    }

    /// Draws the keys on `root`, the tree of `surface` as it was bound.
    pub(super) fn draw_the_keys(&self, surface: &str, built: &Built, root: &mut Node) {
        fn on(node: &mut Node, id: usize, typing: bool) -> bool {
            if node.id != id {
                return node.children.iter_mut().any(|child| on(child, id, typing));
            }
            if let NodeKind::Field { editing, .. } = &mut node.kind {
                *editing = typing;
            }
            if let NodeKind::Text {
                link: Some(link), ..
            } = &mut node.kind
            {
                link.focused = true;
            }
            if let NodeKind::Button { focused, .. }
            | NodeKind::Toggle { focused, .. }
            | NodeKind::Select { focused, .. }
            | NodeKind::Field { focused, .. }
            | NodeKind::Form { focused, .. } = &mut node.kind
            {
                *focused = true;
            }
            true
        }
        let keys = self.keys.borrow();
        if let Some(hands) = keys.get(surface).and_then(|keys| keys.hands.as_ref())
            && let Some(held) = built
                .controls
                .iter()
                .find(|held| held.name == hands.control)
        {
            on(root, held.node, hands.typing);
        }
    }

    /// The node of the control focus is on, in `built`.
    pub(super) fn focused_node(&self, surface: &str, built: &Built) -> Option<usize> {
        let keys = self.keys.borrow();
        let name = &keys.get(surface)?.hands.as_ref()?.control;
        let control = built.controls.iter().find(|held| held.name == *name)?;
        Some(control.node)
    }

    /// The control focus is on, by node id, with what a gesture on it means.
    pub(super) fn focused(&self, surface: &str, space: Size) -> Option<(usize, Act)> {
        self.with_built(surface, space, |built| {
            let node = self.focused_node(surface, built)?;
            Some((node, built.acts.get(&node)?.clone()))
        })
        .flatten()
    }

    /// The field being typed into on `surface`, when one is.
    pub(super) fn editing(&self, surface: &str, space: Size) -> Option<Act> {
        self.hands(surface, space).filter(|hands| hands.typing)?;
        self.focused(surface, space).map(|(_, act)| act)
    }

    /// Focus on node `node`, when the last frame drew it as one focus stops
    /// at; on none otherwise.
    pub(super) fn focus_on(&mut self, surface: &str, node: usize, space: Size) {
        let name = self.with_built(surface, space, |built| {
            let control = built.controls.iter().find(|held| held.node == node)?;
            Some(control.name.clone())
        });
        let keys = self.keys_of(surface);
        keys.went = false;
        keys.done = false;
        keys.hands = name
            .flatten()
            .filter(|name| {
                keys.placed
                    .as_ref()
                    .is_some_and(|placed| placed.contains_key(name))
            })
            .map(|control| Hands {
                control,
                typing: false,
            });
    }

    /// Types into the field that has focus.
    pub(super) fn type_here(&mut self, surface: &str) {
        if let Some(hands) = &mut self.keys_of(surface).hands {
            hands.typing = true;
        }
    }

    pub(super) fn stop_editing(&mut self, surface: &str) {
        if let Some(hands) = &mut self.keys_of(surface).hands {
            hands.typing = false;
        }
    }

    /// Focus on no control, and no field typed into.
    pub(super) fn leave_controls(&mut self, surface: &str) {
        let keys = self.keys_of(surface);
        keys.hands = None;
        keys.went = false;
    }

    /// Where focus stops, by node id, in the order drawn.
    fn ring(&self, surface: &str, built: &Built) -> Vec<usize> {
        let keys = self.keys.borrow();
        let Some(placed) = keys.get(surface).and_then(|keys| keys.placed.as_ref()) else {
            return Vec::new();
        };
        let controls = built.controls.iter();
        controls
            .filter(|control| placed.contains_key(&control.name))
            .map(|control| control.node)
            .collect()
    }

    /// Whether focus has anywhere to stop; before any frame said so, whether
    /// it may.
    pub(super) fn has_a_ring(&self, surface: &str, space: Size) -> bool {
        self.with_built(surface, space, |built| {
            let keys = self.keys.borrow();
            match keys.get(surface).is_some_and(|keys| keys.placed.is_some()) {
                true => !self.ring(surface, built).is_empty(),
                false => !built.controls.is_empty(),
            }
        })
        .unwrap_or_default()
    }

    /// Focus on the control after the focused one, or before it, around at
    /// either end, and brought into sight. With none focused it starts at
    /// the chosen row of the list the keys act on, so a row's own buttons
    /// are the next ones, or at the view's first control (its last, going
    /// back). A field reached while typing is typed into in turn.
    pub(super) fn step_focus(&mut self, surface: &str, space: Size, forward: bool) {
        let typing = self.editing(surface, space).is_some();
        let last = self.last_list(surface).cloned();
        let next = self
            .with_built(surface, space, |built| {
                let ring = self.ring(surface, built);
                let focused = self.focused_node(surface, built);
                let at = ring.iter().position(|node| Some(*node) == focused);
                let (before, after) = match at {
                    Some(at) => (at, at + 1),
                    None => {
                        let ahead = match built.list_of_the_keys(last.as_ref()) {
                            Some((
                                list,
                                Act::Rows {
                                    selected: Some(row),
                                    ..
                                },
                            )) => built.controls_ahead(&ring, list, *row),
                            _ => 0,
                        };
                        (ahead, ahead)
                    }
                };
                let count = ring.len();
                let next = match forward {
                    _ if count == 0 => return None,
                    true => after % count,
                    false => (before + count - 1) % count,
                };
                let field = matches!(built.acts.get(&ring[next]), Some(Act::Field { .. }));
                Some((ring[next], field))
            })
            .flatten();
        let Some((node, field)) = next else {
            self.leave_controls(surface);
            return;
        };
        self.focus_on(surface, node, space);
        if typing && field {
            self.type_here(surface);
        }
        self.bring_into_sight(surface);
    }

    /// Enter on the focused control does what a click on it does: a button
    /// is pressed, a toggle flipped, a select steps on, a field is typed
    /// into, a form is sent. Only the control the last frame drew with
    /// focus: one it did not show is brought into sight instead.
    ///
    /// With none focused, Enter on the row chosen in the list the keys act
    /// on is a press on it, in sight as well. An Enter with no other key
    /// pressed since the focused control went is neither: it was for what is no
    /// longer there.
    pub(super) fn activate(
        &mut self,
        surface: &str,
        space: Size,
        gesture: Option<Gesture>,
    ) -> Outcome {
        let focused = self.focused(surface, space);
        if std::mem::take(&mut self.keys_of(surface).went) {
            return Outcome::Stay;
        }
        let on_a_control = focused.is_some();
        let (act, how) = match focused {
            Some((_, act)) => {
                let how = match act {
                    Act::Toggle { .. } => NodeAct::Toggle,
                    Act::Select { .. } => NodeAct::Step { forward: true },
                    Act::Field { .. } => NodeAct::Edit,
                    _ => NodeAct::Press,
                };
                (act, how)
            }
            None => match self.list_of_the_keys(surface, space) {
                Some(
                    list @ Act::Rows {
                        selected: Some(row),
                        ..
                    },
                ) => (list, NodeAct::Row(row)),
                _ => return Outcome::Stay,
            },
        };
        if self.just_laid_out(surface) {
            return Outcome::Stay;
        }
        if self.rows_drawn(surface).chosen_hidden {
            self.bring_into_sight(surface);
            return Outcome::Stay;
        }
        if on_a_control && self.keys_moved(surface) {
            return Outcome::Stay;
        }
        self.perform(surface, act, how, gesture)
    }

    /// A select's next choice, or its previous, around at either end.
    pub(super) fn step(&mut self, surface: &str, select: Act, forward: bool) {
        let Act::Select {
            key,
            values,
            chosen,
        } = select
        else {
            return;
        };
        if values.is_empty() {
            return;
        }
        let next = match forward {
            true => (chosen + 1) % values.len(),
            false => (chosen + values.len() - 1) % values.len(),
        };
        self.set_ui(surface, key, values[next].clone());
    }

    /// A select's option `index`, chosen outright; nothing for one it does
    /// not have.
    pub(super) fn choose(&mut self, surface: &str, select: Act, index: usize) {
        let Act::Select { key, values, .. } = select else {
            return;
        };
        let Some(value) = values.get(index) else {
            return;
        };
        self.set_ui(surface, key, value.clone());
    }

    /// A command while a field is typed into: text goes into it, Enter
    /// sends its form (or stops typing outside one), Esc stops typing, and
    /// Tab moves to the next control, shift+Tab to the one before.
    pub(super) fn command_while_editing(
        &mut self,
        surface: &str,
        field: Act,
        command: &Command,
        space: Size,
        gesture: Option<Gesture>,
    ) -> Outcome {
        let Act::Field { key, form } = field else {
            return Outcome::Stay;
        };
        match command {
            Command::Type(character) => {
                self.type_into(surface, &key, &character.to_string());
                Outcome::Stay
            }
            Command::EraseBack => {
                let mut value = self.held(surface, &key);
                value.pop();
                self.write(surface, key, value);
                Outcome::Stay
            }
            Command::Newline | Command::Activate => match form {
                Some(form) => self.send_from_its_field(surface, form, space, gesture),
                None => {
                    self.stop_editing(surface);
                    Outcome::Stay
                }
            },
            Command::Close => {
                self.stop_editing(surface);
                Outcome::Stay
            }
            Command::Indent | Command::FocusNext => {
                self.step_focus(surface, space, true);
                Outcome::Stay
            }
            Command::FocusPrevious => {
                self.step_focus(surface, space, false);
                Outcome::Stay
            }
            _ => Outcome::Stay,
        }
    }

    /// Enter in a field of form `node`: sent as [`Self::activate`] presses
    /// what has focus, so never a form the last frame did not show with what
    /// it holds. One out of sight has focus and is brought into it, for the
    /// next Enter to send.
    fn send_from_its_field(
        &mut self,
        surface: &str,
        node: usize,
        space: Size,
        gesture: Option<Gesture>,
    ) -> Outcome {
        let name = self.with_built(surface, space, |built| {
            let control = built.controls.iter().find(|held| held.node == node)?;
            Some(control.name.clone())
        });
        let placed = self.keys_of(surface).placed.as_ref();
        let in_sight = name.flatten().and_then(|name| placed?.get(&name).copied());
        let Some(in_sight) = in_sight.filter(|_| !self.just_laid_out(surface)) else {
            return Outcome::Stay;
        };
        if !in_sight {
            self.focus_on(surface, node, space);
            self.bring_into_sight(surface);
            return Outcome::Stay;
        }
        if self.rows_drawn(surface).chosen_hidden {
            self.bring_into_sight(surface);
            return Outcome::Stay;
        }
        if self.keys_moved(surface) {
            return Outcome::Stay;
        }
        self.focus_on(surface, node, space);
        match self.act(surface, space, node) {
            Some(form) => self.submit(surface, form, gesture),
            None => Outcome::Stay,
        }
    }

    /// Text pasted into the field typed into: its first line.
    pub(super) fn paste_into(&mut self, surface: &str, text: &str, space: Size) {
        if let Some(Act::Field { key, .. }) = self.editing(surface, space) {
            // Every line break is `\n` once cleaned, a lone `\r` too.
            let text = Clean::text(text).into_string();
            let line = text.split('\n').next().unwrap_or_default();
            self.type_into(surface, &key, line);
        }
    }

    /// What the field under `key` holds now, brought into sight for it to
    /// be read as it is typed.
    fn write(&mut self, surface: &str, key: String, value: String) {
        self.set_ui(surface, key, value);
        if self.rows_drawn(surface).chosen_hidden {
            self.bring_into_sight(surface);
        }
    }

    fn held(&self, surface: &str, key: &str) -> String {
        self.ui
            .get(surface)
            .and_then(|ui| ui.get(key))
            .cloned()
            .unwrap_or_default()
    }

    /// `text` added to the field under `key`, without control characters
    /// and never past [`FIELD_MAX`].
    fn type_into(&mut self, surface: &str, key: &str, text: &str) {
        let mut value = self.held(surface, key);
        let room = FIELD_MAX.saturating_sub(value.chars().count());
        value.extend(text.chars().filter(|ch| !ch.is_control()).take(room));
        self.write(surface, key.to_owned(), value);
    }

    /// Sends a form: its action runs on its item with the values of the
    /// fields its `with` reads, each cleaned as an item's text is. An
    /// action reading none of them is refused, saying how to read them.
    pub(super) fn submit(&mut self, surface: &str, form: Act, gesture: Option<Gesture>) -> Outcome {
        let Act::Form {
            action,
            item,
            fields,
        } = form
        else {
            return Outcome::Stay;
        };
        let Some(declared) = self.compiled.manifest.action(&action).cloned() else {
            return self.act_on(surface, &action, item, gesture);
        };
        let read = self.form_read(surface, &declared, &fields);
        if read.is_empty() && !fields.is_empty() {
            let said = format!(
                "{} reads none of the form: its `with` names no `form.<id>`",
                Clean::label(&declared.label)
            );
            return Outcome::Notice(Span::clean(Clean::label(&said), Role::Warning));
        }
        self.act_with(surface, &action, item, Value::Object(read), gesture)
    }

    /// The values of `fields`, by id and key, that `declared` reads.
    pub(super) fn form_read(
        &self,
        surface: &str,
        declared: &ActionDecl,
        fields: &[(String, String)],
    ) -> Map<String, Value> {
        fields
            .iter()
            .filter(|(id, _)| declared.reads_form(id))
            .map(|(id, key)| {
                let value = self.held_or_default(surface, key);
                (id.clone(), Value::String(Clean::text(&value).into_string()))
            })
            .collect()
    }

    /// What the view reads under `key`: what the host holds, else the
    /// default a `Select` starts on.
    fn held_or_default(&self, surface: &str, key: &str) -> String {
        let Some((_, view)) = self.declaration(surface) else {
            return self.held(surface, key);
        };
        super::bind::effective_ui(view, self.ui.get(surface))
            .remove(key)
            .unwrap_or_default()
    }
}
