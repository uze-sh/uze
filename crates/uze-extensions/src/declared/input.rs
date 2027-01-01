//! What a view takes from the operator beside a press: focus moved over its
//! controls and the one it is on pressed, a `Select` stepped through its
//! choices, a `Field` typed into, and a `Form` sending its fields to an
//! action (D24).
//!
//! Every value is the host's, kept with the view's other UI state under
//! the input's key, so `show`, a list's `filter` and an action's `with`
//! read it with no program run. Focus and the field being typed into are
//! kept there too, under keys no view can read back ([`FOCUS`],
//! [`EDITING`]), so they survive a view put away and opened again.

use serde_json::{Map, Value};
use uze_contract::Clean;

use super::DeclaredExtension;
use super::bind::{Act, EDITING, FOCUS};
use crate::contract::Outcome;
use crate::view::{Command, NodeAct, Role, Size, Span};

/// The most characters a field holds: a line typed by hand, never a file.
pub const FIELD_MAX: usize = 1_024;

impl DeclaredExtension {
    /// The control focus is on, by node id, with what a gesture on it means.
    pub(super) fn focused(&self, surface: &str, space: Size) -> Option<(usize, Act)> {
        let name = self.ui.get(surface)?.get(FOCUS)?;
        self.with_built(surface, space, |built| {
            let control = built.controls.iter().find(|held| held.name == *name)?;
            Some((control.node, built.acts.get(&control.node)?.clone()))
        })
        .flatten()
    }

    /// The field being typed into on `surface`, when one is.
    pub(super) fn editing(&self, surface: &str, space: Size) -> Option<Act> {
        let key = self.ui.get(surface)?.get(EDITING)?;
        self.with_built(surface, space, |built| {
            built
                .acts
                .values()
                .find(|act| matches!(act, Act::Field { key: field, .. } if field == key))
                .cloned()
        })
        .flatten()
    }

    /// Focus on node `node`, when focus stops there.
    pub(super) fn focus_on(&mut self, surface: &str, node: usize, space: Size) {
        let name = self
            .with_built(surface, space, |built| {
                let control = built.controls.iter().find(|held| held.node == node)?;
                Some(control.name.clone())
            })
            .flatten();
        if let Some(name) = name {
            self.set_ui(surface, FOCUS.to_owned(), name);
        }
    }

    /// Takes the field kept under `key` to type into.
    fn edit(&mut self, surface: &str, key: String) {
        self.set_ui(surface, EDITING.to_owned(), key);
    }

    pub(super) fn stop_editing(&mut self, surface: &str) {
        if let Some(ui) = self.ui.get_mut(surface) {
            ui.remove(EDITING);
        }
    }

    /// Focus on no control.
    pub(super) fn leave_controls(&mut self, surface: &str) {
        if let Some(ui) = self.ui.get_mut(surface) {
            ui.remove(FOCUS);
        }
    }

    /// Focus on the control after the focused one, or before it, around at
    /// either end, and brought into sight. With none focused it starts at
    /// the chosen row of the list the keys act on, so a row's own buttons
    /// are the next ones, or at the view's first control (its last, going
    /// back). A field reached while typing is typed into in turn.
    pub(super) fn step_focus(&mut self, surface: &str, space: Size, forward: bool) {
        let focused = self.focused(surface, space).map(|(node, _)| node);
        let last = self.last_list(surface).cloned();
        let next = self
            .with_built(surface, space, |built| {
                let count = built.controls.len();
                let at = built
                    .controls
                    .iter()
                    .position(|control| Some(control.node) == focused);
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
                            )) => built.controls_ahead(list, *row),
                            _ => 0,
                        };
                        (ahead, ahead)
                    }
                };
                let next = match forward {
                    _ if count == 0 => return None,
                    true => after % count,
                    false => (before + count - 1) % count,
                };
                let node = built.controls[next].node;
                Some((node, built.acts.get(&node)?.clone()))
            })
            .flatten();
        let Some((node, act)) = next else {
            return;
        };
        let typing = self.editing(surface, space).is_some();
        self.focus_on(surface, node, space);
        match act {
            Act::Field { key, .. } if typing => self.edit(surface, key),
            _ => self.stop_editing(surface),
        }
        // What the last frame hid is what had the keys before this.
        self.forget_hidden(surface);
        self.bring_into_sight(surface);
    }

    /// Enter on the focused control does what a click on it does: a button
    /// is pressed, a toggle flipped, a select steps on, a field is typed
    /// into, a form is sent. With none focused, Enter on the row chosen in
    /// the list the keys act on is a press on it. Either acts only once it
    /// is in sight.
    pub(super) fn activate(&mut self, surface: &str, space: Size) -> Outcome {
        let focused = self.focused(surface, space);
        let (act, gesture) = match focused {
            Some((_, act)) => {
                let gesture = match act {
                    Act::Toggle { .. } => NodeAct::Toggle,
                    Act::Select { .. } => NodeAct::Step { forward: true },
                    Act::Field { .. } => NodeAct::Edit,
                    _ => NodeAct::Press,
                };
                (act, gesture)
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
        self.perform(surface, act, gesture)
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

    /// A press on a field: it is typed into.
    pub(super) fn press_field(&mut self, surface: &str, field: Act) {
        if let Act::Field { key, .. } = field {
            self.edit(surface, key);
        }
    }

    /// A command while a field is typed into: text goes into it, Enter
    /// sends its form (or stops typing outside one), Esc stops typing, and
    /// Tab moves to the next control, shift+Tab to the one before. `None` when no field is typed into.
    pub(super) fn command_while_editing(
        &mut self,
        surface: &str,
        command: &Command,
        space: Size,
    ) -> Option<Outcome> {
        let Act::Field { key, form } = self.editing(surface, space)? else {
            return None;
        };
        Some(match command {
            Command::Type(character) => {
                self.type_into(surface, &key, &character.to_string());
                Outcome::Stay
            }
            Command::EraseBack => {
                let mut value = self.held(surface, &key);
                value.pop();
                self.set_ui(surface, key, value);
                Outcome::Stay
            }
            Command::Newline | Command::Activate => {
                self.stop_editing(surface);
                let Some(node) = form else {
                    return Some(Outcome::Stay);
                };
                self.focus_on(surface, node, space);
                match self.act(surface, space, node) {
                    Some(form) => self.submit(surface, form),
                    None => Outcome::Stay,
                }
            }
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
        })
    }

    /// Text pasted into the field typed into: its first line.
    pub(super) fn paste_into(&mut self, surface: &str, text: &str, space: Size) {
        if let Some(Act::Field { key, .. }) = self.editing(surface, space) {
            let line = text.lines().next().unwrap_or_default();
            self.type_into(surface, &key, line);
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
        self.set_ui(surface, key.to_owned(), value);
    }

    /// Sends a form: its action runs on its item with the values of the
    /// fields its `with` reads, each cleaned as an item's text is. An
    /// action reading none of them is refused, saying how to read them.
    pub(super) fn submit(&mut self, surface: &str, form: Act) -> Outcome {
        let Act::Form {
            action,
            item,
            fields,
        } = form
        else {
            return Outcome::Stay;
        };
        let Some(declared) = self.compiled.manifest.action(&action).cloned() else {
            return self.act_on(surface, &action, item);
        };
        let read: Map<String, Value> = fields
            .iter()
            .filter(|(id, _)| declared.reads_form(id))
            .map(|(id, key)| {
                let value = self.held_or_default(surface, key);
                (id.clone(), Value::String(Clean::text(&value).into_string()))
            })
            .collect();
        if read.is_empty() && !fields.is_empty() {
            let said = format!(
                "{} reads none of the form: its `with` names no `form.<id>`",
                Clean::label(&declared.label)
            );
            return Outcome::Notice(Span::clean(Clean::label(&said), Role::Warning));
        }
        self.act_with(surface, &action, item, Value::Object(read))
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
