//! TUI — overlay state transitions and their rendering.

use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
};

use uze_keys::Action;

use super::hit::Hit;
use super::model::{Confirmation, Focus, Overlay, TrustedRetry, TuiModel};
use super::worker::{ExtensionVerb, Intent, TrustGrant};
use crate::ui::theme::{self, Symbol, Token};
use crate::ui::widget::dialog::{self, CANCEL, Dialog, Tone};
use crate::ui::widget::{Field, action_index, text};

impl TuiModel {
    /// One action, answered by whichever overlay is open.
    ///
    /// Only the actions an overlay's own surface offers reach it — a
    /// question on screen is answered, dismissed, or left alone, and a
    /// keystroke that means nothing here no longer closes it by accident.
    pub(crate) fn overlay_action(&mut self, action: Action) -> Intent {
        if let Overlay::ReleaseNotes(modal) = &mut self.overlay {
            use crate::ui::release_notes::Outcome;
            return match modal.act(action) {
                Outcome::None => Intent::None,
                Outcome::OpenLink(url) => Intent::OpenLink(url),
                Outcome::Close => {
                    self.close_overlay();
                    Intent::None
                }
            };
        }
        let overlay = self.overlay.clone();
        match overlay {
            // Read and then gone: their header's `esc close` is the one
            // action they answer.
            Overlay::HarnessHelp | Overlay::Health => {
                if action == Action::Dismiss {
                    self.close_overlay();
                }
                Intent::None
            }
            Overlay::None | Overlay::ReleaseNotes(_) => Intent::None,
            Overlay::ActionIndex {
                scopes,
                filter,
                selected,
            } => {
                let rows = self.action_index_rows(&scopes, &filter);
                match action {
                    Action::SelectNext => {
                        if let Overlay::ActionIndex { selected, .. } = &mut self.overlay {
                            *selected = (*selected + 1).min(rows.len().saturating_sub(1));
                        }
                        Intent::None
                    }
                    Action::SelectPrevious => {
                        if let Overlay::ActionIndex { selected, .. } = &mut self.overlay {
                            *selected = selected.saturating_sub(1);
                        }
                        Intent::None
                    }
                    Action::Activate => {
                        let chosen = rows.get(selected).map(|(action, _)| *action);
                        self.close_overlay();
                        match chosen {
                            // Performing from the index is performing: the
                            // row that did it is also the row that showed
                            // the key, which is how anyone learns one.
                            Some(action) => self.act(action),
                            None => Intent::None,
                        }
                    }
                    Action::Dismiss => {
                        self.close_overlay();
                        Intent::None
                    }
                    Action::EraseBack => self.erase_character(),
                    _ => Intent::None,
                }
            }
            // The arrows move between the two answers — a question with no
            // focus yet stands on its affirmative, which is how it is drawn
            // — and enter takes the one the keyboard is on.
            Overlay::Confirm { kind, focus } => match action {
                Action::FocusNext | Action::FocusPrevious => {
                    self.overlay = Overlay::Confirm {
                        kind,
                        focus: Some(1 - focus.unwrap_or(1)),
                    };
                    Intent::None
                }
                Action::Activate if focus == Some(CANCEL) => {
                    self.close_overlay();
                    Intent::None
                }
                Action::Activate => {
                    self.close_overlay();
                    kind.intent(self)
                }
                Action::Dismiss => {
                    self.close_overlay();
                    Intent::None
                }
                _ => Intent::None,
            },
            Overlay::AddMarketplace(input) => match action {
                Action::Activate => {
                    let source = input.trim().to_owned();
                    self.close_overlay();
                    if source.is_empty() {
                        Intent::None
                    } else {
                        Intent::AddMarketplace(source)
                    }
                }
                Action::Dismiss => {
                    self.close_overlay();
                    Intent::None
                }
                Action::EraseBack => {
                    let mut input = input;
                    input.pop();
                    self.overlay = Overlay::AddMarketplace(input);
                    Intent::None
                }
                _ => Intent::None,
            },
        }
    }

    /// A key on an extension's preferences in its drawer: up and down move
    /// between the rows, left and right step the value, Enter answers the
    /// row (flips, moves on, or starts typing), and Esc puts the typing
    /// away, then gives the keys back to the cards. Any other key does
    /// that too, and is then what it is on the screen. A value set is
    /// saved at once.
    pub(crate) fn preferences_action(
        &mut self,
        mut editor: crate::ui::model::PreferencesEditor,
        action: Action,
    ) -> Intent {
        let Some(row) = editor.rows.get(editor.selected).cloned() else {
            self.preferences = None;
            return Intent::None;
        };
        let set = |editor: &mut crate::ui::model::PreferencesEditor, value| {
            set_preference(editor, &row, value)
        };
        let intent = match (&mut editor.typing, action) {
            (Some(_), Action::Dismiss) => {
                editor.typing = None;
                Intent::None
            }
            (Some(typed), Action::EraseBack) => {
                typed.pop();
                Intent::None
            }
            (Some(typed), Action::Activate) => match row.typed(typed) {
                Some(value) => {
                    editor.typing = None;
                    set(&mut editor, value)
                }
                None => Intent::None,
            },
            (None, Action::SelectNext) => {
                editor.selected = (editor.selected + 1).min(editor.rows.len().saturating_sub(1));
                Intent::None
            }
            (None, Action::SelectPrevious) => {
                editor.selected = editor.selected.saturating_sub(1);
                Intent::None
            }
            (None, Action::NextValue | Action::PreviousValue) => {
                match row.stepped(action == Action::NextValue) {
                    Some(value) => set(&mut editor, value),
                    None => Intent::None,
                }
            }
            (None, Action::Activate) => match row.pressed() {
                Some(value) => set(&mut editor, value),
                None => {
                    editor.typing = Some(if row.is_secret() {
                        String::new()
                    } else {
                        row.said()
                    });
                    Intent::None
                }
            },
            (None, Action::Dismiss) => {
                self.preferences = None;
                return Intent::None;
            }
            (Some(_), _) => Intent::None,
            (None, _) => {
                self.preferences = None;
                return self.act(action);
            }
        };
        self.preferences = Some(editor);
        intent
    }

    /// Choosing one of the selected preference's options outright, as a
    /// click on it does: `off` or `on` for a toggle, a choice's value by
    /// its place. The option already chosen sets nothing.
    pub(crate) fn pick_preference(&mut self, option: usize) -> Intent {
        let Some(mut editor) = self.preferences.clone() else {
            return Intent::None;
        };
        let Some(row) = editor.rows.get(editor.selected).cloned() else {
            return Intent::None;
        };
        let value = match row.kind {
            "toggle" => serde_json::Value::Bool(option == 1),
            "choice" => match row.values.get(option) {
                Some(value) => serde_json::Value::String(value.clone()),
                None => return Intent::None,
            },
            _ => return Intent::None,
        };
        if value == row.value {
            return Intent::None;
        }
        let intent = set_preference(&mut editor, &row, value);
        self.preferences = Some(editor);
        intent
    }

    pub(crate) fn close_overlay(&mut self) {
        self.overlay = Overlay::None;
        self.focus = Focus::Content;
    }
}

/// `value` set on `row`, the selected row of `editor`: drawn at once, and
/// saved by the intent this answers.
fn set_preference(
    editor: &mut crate::ui::model::PreferencesEditor,
    row: &uze_application::PreferenceRow,
    value: serde_json::Value,
) -> Intent {
    // A secret's row keeps only whether it is set: what was typed goes to
    // the keychain and is never shown again.
    editor.rows[editor.selected].value = if row.is_secret() {
        serde_json::Value::Bool(value.as_str().is_some_and(|typed| !typed.is_empty()))
    } else {
        value.clone()
    };
    Intent::SetPreference {
        owner: editor.owner.clone(),
        name: row.name.clone(),
        label: row.label.clone(),
        value,
    }
}

/// Everything that can be done here, each with the key that reaches it.
///
/// This is the help and the command palette at once, because they answer
/// the same question and two lists would eventually disagree. Nothing here
/// is written down: every row's words come from the action and every key
/// from the keymap, so a rebound key is right here without anyone editing
/// this function — which is exactly what the hand-typed list it replaced
/// could not promise, and had already broken for nine of its bindings.
pub(crate) fn render_action_index(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    model: &TuiModel,
    scopes: &[uze_keys::Scope],
    filter: &str,
    selected: usize,
    hits: &mut Vec<(Rect, Hit)>,
) {
    let rows = model.action_index_rows(scopes, filter);
    let reachable = model.action_index_rows(scopes, "").len();
    let mut answering = scopes.to_vec();
    answering.push(uze_keys::Scope::ActionIndex);
    let keys = crate::ui::widget::hint::Hints::new(&answering).named(Action::Activate, "run");
    let entries = action_index::render(
        frame,
        area,
        &rows,
        reachable,
        filter,
        selected,
        &answering,
        keys,
        model.hovered_offer,
        Hit::ActionIndexEntry,
        Hit::OfferedAction,
        Hit::ActionIndexScroll,
    );
    // Prepended, so the list underneath cannot answer a click meant here.
    hits.splice(0..0, entries);
}

/// The Harnesses screen's glossary — everything that screen's compact
/// glyphs/labels stand for, written out in plain language. Kept separate
/// from the generic `Help` keybinding overlay: this is reference material
/// about what the data *means*, not what a key *does*.
pub(crate) fn render_harness_help(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    hovered: Option<Action>,
    hits: &mut Vec<(Rect, Hit)>,
) {
    // Width covers the longest label ("Not implemented", 16 chars) plus at
    // least one separating space — `{:<N}` never truncates or forces a gap
    // once content already reaches N, so anything shorter than the longest
    // label here would glue straight into the detail text that follows.
    let scopes = [
        uze_keys::Scope::Global,
        uze_keys::Scope::Management,
        uze_keys::Scope::Harnesses,
    ];
    let keymap = uze_keys::active();
    let key = |action| keymap.chord_for(action, &scopes);
    let setup_note = match key(Action::SetupHarness) {
        Some(chord) => format!(
            "Not on this machine, or on it and never handed to UZE — press {chord} to run setup."
        ),
        None => {
            "Not on this machine, or on it and never handed to UZE — set it up from its drawer."
                .to_owned()
        }
    };
    let reconcile_keys: Vec<String> = [
        (Action::AnalyzeContext, "analyze"),
        (Action::ApplyContextPlan, "apply"),
    ]
    .into_iter()
    .filter_map(|(action, verb)| key(action).map(|chord| format!("{chord} to {verb}")))
    .collect();
    let reconcile_note = if reconcile_keys.is_empty() {
        "AGENTS.md bridge needs reconciliation.".to_owned()
    } else {
        format!(
            "AGENTS.md bridge needs reconciliation — {}.",
            reconcile_keys.join(", ")
        )
    };
    const WIDTH: u16 = 84;
    const LABEL: usize = 20;
    let measure = usize::from(WIDTH.saturating_sub(crate::ui::widget::modal::CHROME_COLUMNS));
    // A label, then its meaning hung beside it: folded under itself rather
    // than back under the label, so the column of labels stays a column.
    let entry = |label: Span<'static>, detail: &str| -> Vec<Line<'static>> {
        text::fold(detail, measure.saturating_sub(LABEL).max(1))
            .into_iter()
            .enumerate()
            .map(|(index, row)| {
                let lead = if index == 0 {
                    Span::styled(format!("{:<LABEL$}", label.content), label.style)
                } else {
                    Span::raw(" ".repeat(LABEL))
                };
                Line::from(vec![lead, Span::styled(row, theme::fg(Token::TextMuted))])
            })
            .collect()
    };
    let mark = |symbol: Symbol, label: &str, hue: Token| {
        Span::styled(
            format!("{} {label}", theme::glyph(symbol)),
            theme::fg_bold(hue),
        )
    };
    let mut sections = vec![crate::ui::view::section_label("status")];
    sections.extend(entry(
        Span::styled("Enabled", theme::fg_bold(Token::StateSuccess)),
        "UZE has set it up — ready to receive plugins.",
    ));
    sections.extend(entry(
        Span::styled("Not configured", theme::fg_bold(Token::TextSecondary)),
        &setup_note,
    ));
    sections.push(Line::from(""));
    sections.push(crate::ui::view::section_label(
        "compatibility, per capability, in the detail panel",
    ));
    for (symbol, label, hue, detail) in [
        (
            Symbol::MarkNative,
            "Native",
            Token::StateSuccess,
            "Works directly, no adaptation needed.",
        ),
        (
            Symbol::MarkNative,
            "Bridged",
            Token::StateSuccess,
            "Routed through UZE's managed AGENTS.md bridge file.",
        ),
        (
            Symbol::MarkAttention,
            "Missing/Drifted",
            Token::StateWarning,
            reconcile_note.as_str(),
        ),
        (
            Symbol::MarkClose,
            "Conflict/Blocked",
            Token::StateDanger,
            "AGENTS.md bridge has unresolved content UZE won't overwrite.",
        ),
        (
            Symbol::MarkAdapted,
            "Adapted",
            Token::StateWarning,
            "Works, converted from a different format.",
        ),
        (
            Symbol::MarkAdapted,
            "Degraded",
            Token::StateWarning,
            "Works, but with reduced fidelity.",
        ),
        (
            Symbol::MarkUnsupported,
            "Not supported",
            Token::StateDanger,
            "This harness has no route for it.",
        ),
        (
            Symbol::MarkUnsupported,
            "Not implemented",
            Token::TextMuted,
            "UZE doesn't route this capability anywhere yet.",
        ),
    ] {
        sections.extend(entry(mark(symbol, label, hue), detail));
    }
    let drawn = crate::ui::widget::modal::Modal::new(
        Span::styled("Harness status", theme::fg_bold(Token::TextBright)),
        &scopes,
    )
    .hovered(hovered)
    .render_centred(frame, area, WIDTH, sections.len() as u16);
    frame.render_widget(Paragraph::new(sections), drawn.body);
    register_modal(drawn, hits);
}

/// What the footer's health status stands for: every problem an operator
/// can act on, worst first, or a line saying there is none.
pub(crate) fn render_health(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    alerts: &[crate::ui::view::health::Alert],
    hovered: Option<Action>,
    hits: &mut Vec<(Rect, Hit)>,
) {
    let drawn = crate::ui::widget::alerts::render(
        frame,
        area,
        "Health",
        alerts,
        &[uze_keys::Scope::Global, uze_keys::Scope::Management],
        hovered,
    );
    register_modal(drawn, hits);
}

/// A modal's hits in the management client: its keys first, answered as
/// the keys they name, then its area, which a click inside only reads.
fn register_modal(drawn: crate::ui::widget::modal::Drawn, hits: &mut Vec<(Rect, Hit)>) {
    hits.insert(0, (drawn.popup, Hit::OverlayBody));
    hits.splice(
        0..0,
        drawn
            .keys
            .into_iter()
            .map(|(rect, action)| (rect, Hit::OfferedAction(action))),
    );
}

/// What a dialog asking for one line of text says: its heading, what
/// answering does, what the field is waiting for, and the affirmative's own
/// word.
pub(crate) struct TextPrompt<'a> {
    pub(crate) title: &'a str,
    pub(crate) body: &'a str,
    pub(crate) placeholder: &'a str,
    pub(crate) confirm: &'a str,
}

/// A dialog that asks for one line of text — the same dialog every
/// question is, with a field between what it means and the answers.
pub(crate) fn render_text_prompt(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    prompt: &TextPrompt<'_>,
    input: &str,
    hits: &mut Vec<(Rect, Hit)>,
) {
    let answers = dialog::render(
        frame,
        area,
        &Dialog {
            tone: Tone::Neutral,
            title: prompt.title.into(),
            subject: None,
            body: vec![prompt.body.to_owned()],
            confirm: Some(prompt.confirm),
            focus: None,
            field: Some(Field::new(input, prompt.placeholder)),
            ..Default::default()
        },
        &[uze_keys::Scope::Global, uze_keys::Scope::TextPrompt],
        Hit::OfferedAction(Action::Dismiss),
        Hit::OfferedAction(Action::Activate),
    );
    // The body after the buttons it holds, so a click on the field keeps
    // what was typed rather than closing over it.
    hits.splice(
        0..0,
        answers
            .buttons
            .into_iter()
            .chain([(answers.popup, Hit::OverlayBody)]),
    );
}

/// Where allowing an extension lets it run, in one line, and each grant
/// it wants with what it lets it do, as a table: what the operator reads
/// before anything of it runs.
fn extension_grants_body(
    here: &crate::ui::model::ExtensionHere,
    grants: &[String],
    new_grants: &[String],
    band_rows: Option<u8>,
) -> (Vec<String>, Vec<(String, String)>) {
    let project = here.project.file_name().map_or_else(
        || here.project.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let shown = if new_grants.is_empty() {
        grants
    } else {
        new_grants
    };
    let runs = match here.runs_scripts {
        true => "Runs a script",
        false => "Works",
    };
    let may = match (shown.is_empty(), here.runs_scripts) {
        (true, true) => "It only draws what its script answers.",
        (true, false) => "It asks for nothing more.",
        (false, _) => "It may:",
    };
    let lead = if !new_grants.is_empty() {
        "Its update wants more than you allowed; nothing of it runs until you do.".to_owned()
    } else if here.reaches_agents {
        format!("{runs} in {project} only, since it reaches its agents. {may}")
    } else {
        format!("{runs} everywhere. {may}")
    };
    let mut body = vec![lead];
    body.extend(band_rows.map(band_rows_said));
    let table = shown
        .iter()
        .map(|grant| {
            (
                grant.clone(),
                uze_application::grant_meaning(grant).to_owned(),
            )
        })
        .collect();
    (body, table)
}

/// What a band costs every agent of the project, as a consent step says
/// it beside the grants.
pub(crate) fn band_rows_said(rows: u8) -> String {
    match rows {
        1 => "draws 1 row over each agent's pane".to_owned(),
        rows => format!("draws {rows} rows over each agent's pane"),
    }
}

/// Each program an extension runs, where it was found, and what running
/// it means on this machine: the second step of allowing an extension.
fn programs_body(step: &crate::ui::model::ProgramsStep) -> Vec<String> {
    programs_lines(&step.programs, step.confined)
}

/// [`programs_body`] for the programs `programs`, confined or not: what
/// every consent step for programs says, in the Marketplace and in the
/// workspace's offer alike.
pub(crate) fn programs_lines(
    programs: &[uze_application::ProgramPin],
    confined: bool,
) -> Vec<String> {
    let step = crate::ui::model::ProgramsStep {
        programs: programs.to_vec(),
        confined,
    };
    let mut body = vec![if step.confined {
        "Each runs confined: it reads this checkout and its own files, writes only a scratch \
         folder UZE removes, and reaches no network."
            .to_owned()
    } else {
        "This machine cannot confine programs.".to_owned()
    }];
    for program in &step.programs {
        let name = &program.name;
        body.push(match &program.path {
            Some(path) => format!("{name} · {}", path.display()),
            None if program.packaged => format!("{name} · packaged with it"),
            None => format!(
                "{name} · {}",
                program.unresolved.as_deref().unwrap_or("not found")
            ),
        });
        if !step.confined {
            body.push(format!(
                "`{name}` runs as you, with everything you can reach: your files, your keys, the \
                 network."
            ));
        } else if program.runs_anything {
            body.push(format!(
                "`{name}` can run anything, the same as running any code as you, inside what it \
                 is confined to."
            ));
        }
        if !program.reads.is_empty() {
            body.push(format!("it also reads {}", program.reads.join(", ")));
        }
    }
    body
}

impl Confirmation {
    /// What agreeing asks for. Allowing an extension's grants asks about
    /// its programs next, on a step of their own, before anything is
    /// recorded: one answer for the two would be agreeing to what was not
    /// shown.
    fn intent(self, model: &mut TuiModel) -> Intent {
        match self {
            Self::EnableExtension {
                here,
                attribution,
                programs: Some(step),
                ..
            } => {
                model.overlay = Overlay::Confirm {
                    kind: Self::AllowPrograms {
                        here,
                        attribution,
                        step,
                    },
                    focus: Some(1),
                };
                Intent::None
            }
            Self::EnableExtension { here, .. } | Self::AllowPrograms { here, .. } => {
                Intent::ExtensionHere(here)
            }
            Self::RemovePlugin(id) => Intent::Remove(id),
            Self::RemoveExtension(identity) => Intent::Extension(ExtensionVerb::Remove, identity),
            Self::RemoveMarketplace(name) => Intent::RemoveMarketplace(name),
            Self::UpdatePlugin(id) => Intent::Update(id, TrustGrant::Ask),
            Self::InstallPlugin { name, marketplace } => Intent::Install {
                name,
                marketplace,
                grant: TrustGrant::Ask,
            },
            Self::ApplyContext => Intent::ContextApply(model.workspace_root()),
            Self::Trust { retry, .. } => match retry {
                TrustedRetry::Install { name, marketplace } => Intent::Install {
                    name,
                    marketplace,
                    grant: TrustGrant::Granted,
                },
                TrustedRetry::Update(id) => Intent::Update(id, TrustGrant::Granted),
            },
        }
    }

    /// The question as it is drawn.
    fn dialog(&self, focus: Option<usize>) -> Dialog<'_> {
        let dialog =
            |tone, title: &'static str, subject: Option<Line<'static>>, body: &str, confirm| {
                Dialog {
                    tone,
                    title: title.into(),
                    subject,
                    body: vec![body.to_owned()],
                    confirm,
                    focus,
                    field: None,
                    ..Default::default()
                }
            };
        let named = |id: &str| Some(Line::from(id.to_owned()));
        match self {
            Self::AllowPrograms {
                attribution, step, ..
            } => Dialog {
                body: programs_body(step),
                ..dialog(
                    if step.confined {
                        Tone::Caution
                    } else {
                        Tone::Danger
                    },
                    if step.confined {
                        "Allow these programs to run, confined?"
                    } else {
                        "Allow these programs to run as you?"
                    },
                    named(attribution),
                    "",
                    Some("Allow and enable"),
                )
            },
            Self::EnableExtension {
                here,
                attribution,
                grants,
                new_grants,
                band_rows,
                ..
            } => {
                let (body, table) = extension_grants_body(here, grants, new_grants, *band_rows);
                Dialog {
                    title: if new_grants.is_empty() {
                        format!("Allow {} to run?", here.name)
                    } else {
                        format!("Allow what {}'s update wants?", here.name)
                    }
                    .into(),
                    body,
                    table,
                    ..dialog(
                        Tone::Caution,
                        "",
                        Some(Line::from(Span::styled(
                            attribution.clone(),
                            theme::fg(Token::TextMuted),
                        ))),
                        "",
                        Some("Allow and enable"),
                    )
                }
            }
            Self::RemovePlugin(id) => dialog(
                Tone::Danger,
                "Remove plugin",
                named(id),
                "Takes back everything it delivered to each harness. If any of it was changed \
                 by hand, nothing is removed.",
                Some("Remove"),
            ),
            Self::RemoveExtension(identity) => dialog(
                Tone::Danger,
                "Remove extension",
                named(&identity.to_string()),
                "Takes it out of the workspace, with what you allowed it, its secrets and what \
                 it remembered. Its preferences stay.",
                Some("Remove"),
            ),
            Self::RemoveMarketplace(name) => dialog(
                Tone::Danger,
                "Remove marketplace",
                named(name),
                "Removes every plugin it delivered, then the marketplace itself. If any of it \
                 was changed by hand, that plugin and the marketplace stay.",
                Some("Remove"),
            ),
            Self::UpdatePlugin(id) => dialog(
                Tone::Neutral,
                "Update plugin",
                named(id),
                "Moves it to the latest revision its marketplace publishes.",
                Some("Update"),
            ),
            Self::InstallPlugin { name, marketplace } => dialog(
                Tone::Neutral,
                "Install plugin",
                Some(Line::from(vec![
                    Span::raw(name.to_owned()),
                    Span::styled(format!("  from {marketplace}"), theme::fg(Token::TextMuted)),
                ])),
                "Delivered to every harness on this machine, from one copy.",
                Some("Install"),
            ),
            Self::ApplyContext => dialog(
                Tone::Caution,
                "Apply context changes",
                None,
                "Reconciles AGENTS.md and the bridge each harness reads.",
                Some("Apply"),
            ),
            Self::Trust { plugin, detail, .. } => Dialog {
                body: vec![
                    "It declares an executable capability that was not trusted before:".to_owned(),
                    detail.clone(),
                ],
                ..dialog(
                    Tone::Caution,
                    "Trust required",
                    named(plugin),
                    "",
                    Some("Trust and continue"),
                )
            },
        }
    }
}

/// A question on screen, drawn with the answer the keyboard is on.
pub(crate) fn render_confirmation(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    kind: &Confirmation,
    focus: Option<usize>,
    hits: &mut Vec<(Rect, Hit)>,
) {
    let targets = dialog::render(
        frame,
        area,
        &kind.dialog(focus),
        &[uze_keys::Scope::Global, uze_keys::Scope::Confirm],
        Hit::Answer(false),
        Hit::Answer(true),
    );
    // Prepended, because the dialog is drawn over whatever was behind it
    // and that is still in the hit list underneath.
    hits.splice(0..0, targets.buttons);
}
