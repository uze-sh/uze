//! An extension's preferences in its drawer: each as a settings form draws
//! a key, set where it stands.

use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
};

use super::drawer::Body;
use crate::ui::hit::Hit;
use crate::ui::model::PreferencesEditor;
use crate::ui::theme::{self, Symbol, Token};
use crate::ui::widget::{RowState, form, text};

/// Each preference as a settings form draws a key, its label in a column
/// and then the control that changes it, under its heading: the rows
/// `listed`, or the editor's while the keys are on them.
pub(super) fn lines(
    body: &mut Body,
    listed: &[uze_application::PreferenceRow],
    editing: Option<&PreferencesEditor>,
    hovered: Option<&Hit>,
) {
    let preferences = editing.map_or(listed, |editor| &editor.rows);
    if !preferences.is_empty() {
        // A group of the form, as the settings form spaces one.
        body.air(form::GROUP_AIR);
        body.lines.push(form::heading("preferences", body.width));
        body.air(form::KEY_AIR);
        let layout =
            form::Layout::fit(preferences.iter().map(|row| row.label.as_str()), body.width);
        for (index, row) in preferences.iter().enumerate() {
            if index > 0 {
                body.air(form::KEY_AIR);
            }
            let marked = editing.filter(|editor| editor.selected == index);
            let state = RowState::of(
                marked.is_some(),
                hovered == Some(&Hit::ExtensionPreferenceRow(index)),
            );
            let lit = match hovered {
                Some(Hit::ExtensionPreferenceStep { index: at, forward }) if *at == index => {
                    Some(if *forward {
                        form::Part::Increase
                    } else {
                        form::Part::Decrease
                    })
                }
                Some(Hit::ExtensionPreferenceChoice { index: at, option }) if *at == index => {
                    Some(form::Part::Option(*option))
                }
                Some(Hit::ExtensionPreferenceValue(at)) if *at == index => Some(form::Part::Value),
                _ => None,
            };
            let typing = marked.and_then(|editor| editor.typing.as_deref());
            let key = preference_key(row, state, typing, layout, lit);
            let line = body.lines.len();
            // Each part of the control before its row, so a click on one is
            // not taken for choosing the row.
            for (x, width, part) in key.parts {
                body.target(line, x, width, preference_hit(index, part));
            }
            body.target(
                line,
                0,
                body.width as u16,
                Hit::ExtensionPreferenceRow(index),
            );
            if marked.is_some() {
                body.in_sight = Some(line);
            }
            body.lines.push(key.line);
        }
    }
}

/// The rows a preference's detail keeps under the rows while the keys are
/// on them.
const PREFERENCE_DETAIL: usize = 2;

/// The rows the detail takes at the body's foot: its rule, then the
/// detail.
const PREFERENCE_DETAIL_ROWS: u16 = 1 + PREFERENCE_DETAIL as u16;

/// `row` as a key of the form: a number between its steps, a toggle or a
/// short choice side by side, anything else in its box, typed into while
/// `typing` holds what is typed.
fn preference_key(
    row: &uze_application::PreferenceRow,
    state: RowState,
    typing: Option<&str>,
    layout: form::Layout,
    lit: Option<form::Part>,
) -> form::Key {
    let said = row.said();
    let control = |control| form::key(&row.label, state, control, layout, lit);
    if let Some(typed) = typing {
        // A secret is drawn as one dot per character typed.
        let shown = if row.is_secret() {
            theme::glyph(Symbol::CursorMasked).repeat(typed.chars().count())
        } else {
            typed.to_owned()
        };
        // Cut at the head, so the end being typed and the caret stay in
        // the box.
        let shown = text::elide_head(&shown, layout.field.saturating_sub(3));
        return control(form::Control::Typing {
            before: &shown,
            after: "",
        });
    }
    match row.kind {
        "number" => control(form::Control::Stepper {
            value: &said,
            tone: Token::TextBright,
            editable: true,
        }),
        "toggle" => control(form::Control::Choice {
            options: &["off", "on"],
            chosen: &said,
        }),
        "choice" => {
            let options: Vec<&str> = row.values.iter().map(String::as_str).collect();
            control(form::Control::Choice {
                options: &options,
                chosen: &said,
            })
        }
        _ => {
            let quiet = if row.is_secret() {
                row.value != serde_json::Value::Bool(true)
            } else {
                row.value.as_str().is_none_or(str::is_empty)
            };
            control(form::Control::Boxed {
                value: if quiet && !row.is_secret() {
                    "empty"
                } else {
                    &said
                },
                tone: if quiet {
                    Token::TextDim
                } else {
                    Token::TextPrimary
                },
            })
        }
    }
}

/// What a click on `part` of preference `index`'s control is.
fn preference_hit(index: usize, part: form::Part) -> Hit {
    match part {
        form::Part::Decrease => Hit::ExtensionPreferenceStep {
            index,
            forward: false,
        },
        form::Part::Increase => Hit::ExtensionPreferenceStep {
            index,
            forward: true,
        },
        form::Part::Value => Hit::ExtensionPreferenceValue(index),
        form::Part::Option(option) => Hit::ExtensionPreferenceChoice { index, option },
    }
}

/// What the row the keys are on holds, under a rule at the foot of `over`:
/// its kind, range and default, in rows kept whatever it says. Answers how
/// many rows that took.
pub(super) fn render_detail(
    frame: &mut ratatui::Frame<'_>,
    over: Rect,
    editor: &PreferencesEditor,
) -> u16 {
    let height = PREFERENCE_DETAIL_ROWS.min(over.height);
    let area = Rect {
        y: over.bottom() - height,
        height,
        ..over
    };
    let Some(row) = editor.rows.get(editor.selected) else {
        return 0;
    };
    let content = crate::ui::widget::Rule::new(crate::ui::widget::Edge::Top).render(frame, area);
    let mut said = preference_meaning(row);
    if row.is_secret() {
        said.push_str(" · empty forgets it");
    }
    let lines: Vec<Line<'static>> = text::fold(&said, usize::from(content.width).max(1))
        .into_iter()
        .take(PREFERENCE_DETAIL)
        .map(|folded| Line::from(Span::styled(folded, theme::fg(Token::TextSecondary))))
        .collect();
    frame.render_widget(Paragraph::new(lines), content);
    height
}

/// What the keys do on the preference they are on, in the footer: what
/// the arrows and Enter do to a row of its kind, and Esc back to the
/// cards.
pub(crate) fn hints<'a>(
    hints: crate::ui::widget::hint::Hints<'a>,
    editor: &PreferencesEditor,
) -> crate::ui::widget::hint::Hints<'a> {
    use uze_keys::Action;
    let Some(selected) = editor.rows.get(editor.selected) else {
        return hints;
    };
    if editor.typing.is_some() {
        return hints
            .named(Action::Activate, "set")
            .named(Action::Dismiss, "cancel");
    }
    let mut hints = hints;
    if editor.rows.len() > 1 {
        hints = hints.run(Action::SelectPrevious, Action::SelectNext, "move");
    }
    let (step, enter) = match selected.kind {
        "number" => (Some("step"), "type"),
        "choice" => (Some("choose"), "next"),
        "toggle" => (None, "switch"),
        _ => (None, "type"),
    };
    if let Some(step) = step {
        hints = hints.run(Action::PreviousValue, Action::NextValue, step);
    }
    hints
        .named(Action::Activate, enter)
        .named(Action::Dismiss, "back")
}

/// What `row` holds, as the detail and the typing step say it: its kind
/// with its range, then its default (`A number from 1 to 90 · default
/// 25`), or for a secret where it is kept.
fn preference_meaning(row: &uze_application::PreferenceRow) -> String {
    let kind = match row.kind {
        "number" => match (row.min, row.max) {
            (Some(min), Some(max)) => format!("A number from {min} to {max}"),
            (Some(min), None) => format!("A number, {min} or more"),
            (None, Some(max)) => format!("A number up to {max}"),
            (None, None) => "A number".to_owned(),
        },
        "toggle" => "On or off".to_owned(),
        "choice" => format!("One of {}", row.values.join(", ")),
        "secret" => {
            return format!(
                "A secret, kept in {} and never shown again",
                uze_application::secrets_kept_in()
            );
        }
        _ => "Text".to_owned(),
    };
    let default = match &row.default {
        serde_json::Value::Null => None,
        serde_json::Value::Bool(on) => Some(if *on { "on" } else { "off" }.to_owned()),
        serde_json::Value::String(text) if text.is_empty() => None,
        serde_json::Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    };
    match default {
        Some(default) => format!("{kind} · default {default}"),
        None => kind,
    }
}
