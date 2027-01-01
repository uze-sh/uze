//! An extension in the Marketplace: its card, and its drawer, where it is
//! installed, allowed, switched and set up.

use std::path::Path;

use ratatui::text::Span;
use uze_application::{
    ExtensionCondition as Condition, ExtensionReport, ExtensionSlot, ListedSurface,
};

use super::drawer::{Body, Detail, Status};
use super::{available, places, preferences, seal};
use crate::ui::hit::Hit;
use crate::ui::model::{ExtensionEntry, PreferenceOwner, PreferencesEditor, TuiModel};
use crate::ui::theme::{self, Symbol, Token};
use crate::ui::view::catalog::{Badge, Card};

pub(super) fn card<'a>(model: &TuiModel, extension: ExtensionEntry<'a>) -> Card<'a> {
    Card {
        name: extension.name(),
        badge: badge(model, extension),
        description: extension.description(),
        caption: Span::styled(
            places::named(&extension.slots()),
            theme::fg(Token::TextMuted),
        ),
        state: Some(state(model, extension)),
    }
}

/// What the project in front recommends is news over who publishes it.
fn badge(model: &TuiModel, extension: ExtensionEntry<'_>) -> Option<Badge> {
    match extension {
        ExtensionEntry::Builtin(_) => Some(seal("Bundled")),
        ExtensionEntry::Declared(summary) if model.recommended(&summary.identity) => Some(Badge {
            mark: theme::glyph(Symbol::StatusSelected),
            label: "Recommended",
            color: theme::color(Token::Accent),
        }),
        ExtensionEntry::Declared(summary) => summary.is_official().then(|| seal("Official")),
    }
}

/// The word the card ends with: where it stands, coloured by whether the
/// operator has something to answer.
fn state(model: &TuiModel, extension: ExtensionEntry<'_>) -> Span<'static> {
    let said = |word: &str, token| Span::styled(word.to_owned(), theme::fg(token));
    let enabled = model.extension_enabled(&extension.id());
    let switch = || {
        if enabled {
            said("Enabled", Token::StateSuccess)
        } else {
            said("Disabled", Token::TextDim)
        }
    };
    let ExtensionEntry::Declared(summary) = extension else {
        return switch();
    };
    if !summary.installed {
        return available();
    }
    if summary.freshness.behind() {
        return said(
            &format!("{} Update", theme::glyph(Symbol::ArrowUp)),
            Token::StateWarning,
        );
    }
    // What a disabled one got wrong does not reach the workspace, so it is
    // said only while the extension is on.
    if !enabled {
        return switch();
    }
    match summary.errors.len() {
        0 => {}
        1 => return said("1 error", Token::StateDanger),
        count => return said(&format!("{count} errors"), Token::StateDanger),
    }
    if model.standings_unread {
        return said("Reading…", Token::TextDim);
    }
    model
        .extension_standing(&summary.identity)
        .and_then(standing_word)
        .unwrap_or_else(switch)
}

/// The word a card ends with for an extension whose switch is on: where it
/// stands, coloured by whether the operator has something to answer.
fn standing_word(standing: &ExtensionReport) -> Option<Span<'static>> {
    let (word, token) = match standing.condition {
        Condition::NotInstalled => return Some(available()),
        Condition::NeedsConsent => ("Needs consent", Token::StateWarning),
        Condition::Held => ("Held", Token::StateWarning),
        Condition::NeedsEnabling => ("Not enabled here", Token::TextDim),
        Condition::Enabled | Condition::Consented | Condition::FixturesOnly | Condition::Broken => {
            return None;
        }
    };
    Some(Span::styled(word, theme::fg(token)))
}

pub(super) fn detail<'a>(
    model: &TuiModel,
    extension: ExtensionEntry<'a>,
    width: usize,
) -> Detail<'a> {
    let mut body = Body::headed(
        &format!("extension · {}", market(extension)),
        extension.name(),
        width,
    );
    body.paragraph(extension.description(), Token::TextSecondary);
    body.air(1);
    places::draw(&mut body, &extension.slots());
    body.air(1);
    let editing = model
        .preferences
        .as_ref()
        .filter(|editor| editor.owner == PreferenceOwner::of(extension));
    let hovered = model.hovered.as_ref();
    let mut errors: &[String] = &[];
    match extension {
        ExtensionEntry::Builtin(builtin) => {
            body.field("opens", builtin.usage, Token::TextSecondary);
            preferences::lines(
                &mut body,
                model.preference_rows(extension),
                editing,
                hovered,
            );
        }
        ExtensionEntry::Declared(summary) => {
            errors = &summary.errors;
            if let Some(category) = &summary.category {
                body.field("category", category, Token::TextSecondary);
            }
            for (index, surface) in summary.listing.surfaces.iter().enumerate() {
                body.field(
                    if index == 0 { "opens" } else { "" },
                    &said_of(surface),
                    Token::TextSecondary,
                );
            }
            if summary.linked {
                body.field("linked", "redrawn on every save", Token::TextMuted);
            }
            for plugin in &summary.unmet {
                let command = format!("uze add {plugin}");
                body.field_answering(
                    "needs",
                    &format!("{plugin}, not installed · `{command}`, click to type in a shell"),
                    Token::StateWarning,
                    &Hit::TypeInShell(command),
                );
            }
            match model.extension_standing(&summary.identity) {
                Some(standing) => standing_lines(
                    &mut body,
                    standing,
                    model.extension_project.as_deref(),
                    editing,
                    hovered,
                ),
                // Before it is installed, what it would ask for.
                None => grants(&mut body, &summary.listing.wants),
            }
        }
    }
    Detail {
        subject: extension.id(),
        body,
        status: status(model, extension),
        errors,
    }
}

fn market(extension: ExtensionEntry<'_>) -> String {
    match extension {
        ExtensionEntry::Builtin(_) => "bundled with uze".to_owned(),
        ExtensionEntry::Declared(summary) => summary.identity.marketplace.clone(),
    }
}

fn status(model: &TuiModel, extension: ExtensionEntry<'_>) -> Status {
    let declared = match extension {
        ExtensionEntry::Builtin(_) => None,
        ExtensionEntry::Declared(summary) => Some(summary),
    };
    if let Some(summary) = declared.filter(|summary| !summary.installed) {
        let note = if model.recommended(&summary.identity) {
            "This project recommends it; installing it runs nothing"
        } else {
            "Installing it runs nothing; you allow it after"
        };
        return Status::new(Token::TextDim, "Available", note);
    }
    if !model.extension_enabled(&extension.id()) {
        return Status::new(Token::TextDim, "Disabled", "Withdrawn from the workspace");
    }
    if let Some(summary) = declared {
        if model.standings_unread {
            return unread_status(model.maintenance_in_flight);
        }
        let over_an_agent = model.agent_at.is_some() || model.extension_project.is_some();
        if let Some(status) = model
            .extension_standing(&summary.identity)
            .and_then(|standing| standing_status(standing, over_an_agent))
        {
            return status;
        }
    }
    let note = match declared {
        None => "Ships inside uze: switched off, never removed",
        Some(_) => "",
    };
    Status::new(Token::StateSuccess, "Enabled", note)
}

/// A surface and where it is reached.
fn said_of(surface: &ListedSurface) -> String {
    let place = match surface.slot {
        ExtensionSlot::View => "view, from the bar".to_owned(),
        ExtensionSlot::Drawer => "drawer, from the bar".to_owned(),
        ExtensionSlot::Section => "sidebar section".to_owned(),
        ExtensionSlot::Status => "sidebar header row".to_owned(),
        ExtensionSlot::Overlay => "overlay, from the action index".to_owned(),
        ExtensionSlot::Bar => "item of the bar".to_owned(),
        ExtensionSlot::Band => match surface.rows {
            Some(rows) if rows != 1 => format!("band over each pane, {rows} rows"),
            _ => "band over each pane, 1 row".to_owned(),
        },
    };
    format!("{} · {place}", surface.title)
}

/// What it asks to reach, each with what that lets it do.
fn grants(body: &mut Body, grants: &[String]) {
    let rows: Vec<_> = grants
        .iter()
        .map(|grant| {
            (
                grant.clone(),
                uze_application::grant_meaning(grant).to_owned(),
                Token::TextSecondary,
            )
        })
        .collect();
    body.table("grants", &rows);
}

/// The drawer's account of where a declared extension stands: the grants
/// it wants with what each lets it do, its programs, what of it needs a
/// checkout and why there is none here, its preferences and where else it
/// is enabled.
fn standing_lines(
    body: &mut Body,
    standing: &ExtensionReport,
    project: Option<&Path>,
    editing: Option<&PreferencesEditor>,
    hovered: Option<&Hit>,
) {
    grants(body, &standing.grants);

    let mut programs = Vec::new();
    for program in &standing.programs {
        let (found, token) = match &program.path {
            Some(path) => (path.display().to_string(), Token::TextMuted),
            None if program.packaged => ("packaged with it".to_owned(), Token::TextMuted),
            None => (
                program
                    .unresolved
                    .clone()
                    .unwrap_or_else(|| "not found".to_owned()),
                Token::StateWarning,
            ),
        };
        programs.push((program.name.clone(), found, token));
        if !program.reads.is_empty() {
            programs.push((
                String::new(),
                format!("reads {}", program.reads.join(", ")),
                Token::TextMuted,
            ));
        }
    }
    body.table("programs", &programs);
    if !standing.programs.is_empty() {
        if standing.confined == Some(true) {
            body.prose(
                "confined: reads the checkout, writes only scratch, no network",
                Token::TextMuted,
            );
        } else {
            body.prose(
                "runs as you: this machine cannot confine programs",
                Token::StateWarning,
            );
        }
    }

    if !standing.needs_checkout.is_empty() {
        body.section(uze_application::NEEDS_A_CHECKOUT);
        body.prose(&standing.needs_checkout.join(", "), Token::TextCode);
        // Nothing to answer for: the rest of it runs, and this part is
        // back wherever there is a checkout.
        if let Some(reason) = &standing.checkout_refused {
            body.prose(&format!("absent here: {reason}"), Token::TextMuted);
        }
    }

    preferences::lines(body, &standing.preferences, editing, hovered);

    let mut notes = Vec::new();
    if standing.condition == Condition::Held {
        notes.push((
            "wants",
            format!("{}, not allowed yet", standing.new_grants.join(", ")),
            Token::StateWarning,
        ));
    }
    // Everywhere is the foot's to say; only other places are news.
    let elsewhere = standing
        .enabled_in
        .iter()
        .filter(|enabled| project.is_none_or(|project| enabled.as_path() != project))
        .count();
    if !standing.enabled_everywhere && elsewhere > 0 {
        notes.push((
            "elsewhere",
            match elsewhere {
                1 => "enabled in 1 other place".to_owned(),
                n => format!("enabled in {n} other places"),
            },
            Token::TextMuted,
        ));
    }
    if let Some(day) = standing.updated_on() {
        notes.push(("updated", format!("{day}, same grants"), Token::TextMuted));
    }
    if !notes.is_empty() {
        body.air(1);
        for (key, said, token) in notes {
            body.field(key, &said, token);
        }
    }
}

/// The drawer's foot while where the extension stands is not known:
/// being read, or left unread by a reading that failed.
fn unread_status(reading: bool) -> Status {
    let (headline, subtitle) = if reading {
        ("Reading where it stands", "")
    } else {
        ("Not read here", "Open this screen again to read it")
    };
    Status::new(Token::TextDim, headline, subtitle)
}

/// The drawer's foot for a declared extension that runs code and waits
/// for the operator, or is enabled where the agent stands; `None` when the
/// switch's own foot says it.
fn standing_status(standing: &ExtensionReport, over_an_agent: bool) -> Option<Status> {
    let warning = Token::StateWarning;
    Some(match standing.condition {
        Condition::NotInstalled => return None,
        Condition::NeedsConsent | Condition::NeedsEnabling | Condition::Held if !over_an_agent => {
            Status::new(
                warning,
                "Needs an agent",
                "Open an agent, then enable it from there",
            )
        }
        Condition::NeedsConsent => Status::new(
            warning,
            "Needs consent",
            "It runs a script; nothing of it runs until you allow its grants",
        ),
        Condition::Held => Status::new(
            warning,
            "Held",
            "Its update wants more than you allowed; nothing of it runs",
        ),
        Condition::NeedsEnabling => Status::new(
            Token::TextDim,
            "Not enabled here",
            "Allowed on this machine, and off where this agent stands",
        ),
        Condition::Enabled if standing.enabled_everywhere => {
            Status::new(Token::StateSuccess, "Enabled everywhere", "")
        }
        Condition::Enabled => Status::new(Token::StateSuccess, "Enabled here", ""),
        Condition::Consented | Condition::FixturesOnly | Condition::Broken => return None,
    })
}
