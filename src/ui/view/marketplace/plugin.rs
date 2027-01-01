//! A plugin in the Marketplace: its card, which counts what it brings, and
//! its drawer, where that is read.

use ratatui::text::Span;
use uze_application::CapabilityKind;
use uze_application::application::{
    DoctorReport, FreshnessState, MarketplacePluginSummary, RequirementLine, RequirementStatus,
    Revision,
};

use super::drawer::{Body, Detail, Status};
use super::{available, counted, seal};
use crate::ui::hit::Hit;
use crate::ui::model::TuiModel;
use crate::ui::theme::{self, Symbol, Token};
use crate::ui::view::catalog::Card;

pub(super) fn card<'a>(model: &TuiModel, plugin: &'a MarketplacePluginSummary) -> Card<'a> {
    let badge = if plugin.is_default {
        Some(seal("Bundled"))
    } else {
        (plugin.marketplace == uze_application::BUILT_IN_MARKETPLACE).then(|| seal("Official"))
    };
    Card {
        name: &plugin.name,
        badge,
        description: plugin.description.as_deref().unwrap_or_default(),
        caption: Span::styled(brings(plugin), theme::fg(Token::TextMuted)),
        state: Some(if plugin.installed {
            let (word, token) = standing(model, plugin);
            Span::styled(word, theme::fg(token))
        } else {
            available()
        }),
    }
}

/// `3 skills · 1 agent`: what it brings, a kind it has none of left out.
fn brings(plugin: &MarketplacePluginSummary) -> String {
    let brings = plugin.brings;
    [
        (brings.skills, "skill"),
        (brings.agents, "agent"),
        (brings.hooks, "hook"),
        (brings.mcp, "mcp server"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, noun)| counted(count, noun))
    .collect::<Vec<_>>()
    .join(" · ")
}

/// Where an installed plugin stands.
///
/// One slot, and "updated" wins it: the badge is only ever raised by an
/// update that just landed, which is exactly what makes the plugin current.
fn standing(model: &TuiModel, plugin: &MarketplacePluginSummary) -> (String, Token) {
    let id = model.marketplace_plugin_id(plugin);
    if model.was_just_updated(&id) {
        return ("Updated".to_owned(), Token::StateSuccess);
    }
    if let Some(gap) = requirement_gaps(model, &id).first() {
        return (format!("Needs {}", gap.executable), Token::StateWarning);
    }
    match &plugin.freshness.state {
        FreshnessState::Behind {
            commits: Some(commits),
        } => (
            format!("{} {commits} behind", theme::glyph(Symbol::ArrowUp)),
            Token::StateWarning,
        ),
        FreshnessState::Behind { commits: None } => (
            format!("{} Update", theme::glyph(Symbol::ArrowUp)),
            Token::StateWarning,
        ),
        FreshnessState::Linked { .. } => ("Linked".to_owned(), Token::Accent),
        _ => ("Installed".to_owned(), Token::StateSuccess),
    }
}

/// The drawer's foot for `plugin`, and for a resource of it.
pub(super) fn status(model: &TuiModel, plugin: &MarketplacePluginSummary) -> Status {
    if !plugin.installed {
        return Status::new(Token::TextDim, "Available", "");
    }
    let (word, token) = standing(model, plugin);
    let note = if plugin.freshness.behind() {
        format!("New revision from {}", plugin.marketplace)
    } else if plugin.is_default {
        "Bundled with uze, which puts it back when it is missing".to_owned()
    } else {
        plugin
            .installed_at_unix
            .map(|at| format!("Installed or updated {}", ago(at)))
            .unwrap_or_default()
    };
    Status::new(token, word, note)
}

pub(super) fn detail<'a>(
    model: &TuiModel,
    plugin: &MarketplacePluginSummary,
    width: usize,
) -> Detail<'a> {
    let id = model.marketplace_plugin_id(plugin);
    let mut body = Body::headed(
        &format!("plugin · {}", plugin.marketplace),
        &plugin.name,
        width,
    );
    body.paragraph(
        plugin.description.as_deref().unwrap_or_default(),
        Token::TextSecondary,
    );
    body.paragraph(&plugin.keywords.join(", "), Token::TextMuted);
    body.air(1);
    if let Some(category) = &plugin.category {
        body.field("category", category, Token::TextSecondary);
    }
    if let Some(revision) = plugin_revision(model, plugin) {
        let value = match revision {
            Revision::Commit { short, age, .. } => format!("{short} · {age}"),
            Revision::Bundled { version } => format!("ships with uze {version}"),
            Revision::Checkout { path } => format!("follows {}", path.display()),
        };
        body.field("revision", &value, Token::TextTertiary);
    }
    if plugin.installed {
        // Whether it reaches the harnesses: what its status cannot say.
        let health = plugin_health(model.remembered.doctor.as_ref(), &id);
        if health != "unknown" {
            let tone = if health == "ready" {
                Token::TextSecondary
            } else {
                Token::StateWarning
            };
            body.field("health", health, tone);
        }
        // What the machine lacks for it, each a click away from the command
        // that installs it, typed into a shell for the person to run.
        for gap in requirement_gaps(model, &id) {
            let tone = if gap.denies_while_unmet.is_empty() {
                Token::StateWarning
            } else {
                Token::StateDanger
            };
            match &gap.install_command {
                Some(command) => body.field_answering(
                    "needs",
                    &gap_text(gap),
                    tone,
                    &Hit::TypeInShell(command.clone()),
                ),
                None => body.field("needs", &gap_text(gap), tone),
            }
        }
    }
    match model.selected_resources() {
        None => body.paragraph("Reading what it brings…", Token::TextDim),
        Some(groups) => {
            for (kind, resources) in groups {
                body.section(kind_key(kind));
                for resource in resources {
                    body.row(
                        &resource.name,
                        Token::TextSecondary,
                        Hit::PluginResource(Some(resource.identity.clone())),
                        model.hovered.as_ref(),
                    );
                }
            }
        }
    }
    Detail {
        subject: id,
        body,
        status: status(model, plugin),
        errors: &[],
    }
}

/// The revision whichever detail matches this plugin carries: what you
/// have when it is installed, what you would be getting when it is not.
fn plugin_revision<'a>(
    model: &'a TuiModel,
    plugin: &MarketplacePluginSummary,
) -> Option<&'a Revision> {
    if plugin.installed {
        let id = model.marketplace_plugin_id(plugin);
        model
            .plugin_detail
            .as_ref()
            .filter(|detail| detail.plugin.id == id)
            .and_then(|detail| detail.revision.as_ref())
    } else {
        model
            .marketplace_detail
            .as_ref()
            .filter(|detail| {
                detail.summary.name == plugin.name
                    && detail.summary.marketplace == plugin.marketplace
            })
            .and_then(|detail| detail.revision.as_ref())
    }
}

/// What the machine lacks for the installed package `id`, as the last
/// resolution found it.
fn requirement_gaps<'a>(model: &'a TuiModel, id: &str) -> &'a [RequirementLine] {
    model
        .remembered
        .plugins
        .iter()
        .find(|summary| summary.id == id)
        .map_or(&[], |summary| summary.requirement_gaps.as_slice())
}

/// One gap as the panel's field reads it: what is missing, what that costs,
/// and whether a click hands over the command that closes it.
fn gap_text(gap: &RequirementLine) -> String {
    let state = match &gap.status {
        RequirementStatus::TooOld { found, minimum } => {
            format!("{} {found}, needs {minimum}", gap.executable)
        }
        _ => format!("{} missing", gap.executable),
    };
    let cost = match gap.denies_while_unmet.as_slice() {
        [] => String::new(),
        [hook] => format!(" · `{hook}` denies until then"),
        hooks => format!(" · {} hooks deny until then", hooks.len()),
    };
    let action = if gap.install_command.is_some() {
        " · click to type in a shell"
    } else {
        " · install by hand"
    };
    format!("{state}{cost}{action}")
}

/// A resource kind as the panel's grid names it.
fn kind_key(kind: CapabilityKind) -> &'static str {
    match kind {
        CapabilityKind::AgentSkill => "skills",
        CapabilityKind::Agent => "agents",
        CapabilityKind::Hook => "hooks",
        CapabilityKind::Mcp => "mcp",
    }
}

/// How long ago `at_unix` was, in the largest whole unit: `just now`,
/// `5m ago`, `3h ago`, `2d ago`.
fn ago(at_unix: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(at_unix, |elapsed| elapsed.as_secs());
    match now.saturating_sub(at_unix) {
        seconds if seconds < 60 => "just now".to_owned(),
        seconds if seconds < 3_600 => format!("{}m ago", seconds / 60),
        seconds if seconds < 86_400 => format!("{}h ago", seconds / 3_600),
        seconds => format!("{}d ago", seconds / 86_400),
    }
}

/// Attachment health for one plugin, derived from the doctor report every
/// refresh carries — never fetched per row, so the status line always has
/// a real answer instead of a masked placeholder.
fn plugin_health(doctor: Option<&DoctorReport>, plugin: &str) -> &'static str {
    let Some(state) = doctor
        .and_then(|doctor| doctor.attachments.iter().find(|item| item.plugin == plugin))
        .map(|item| &item.state)
    else {
        return "unknown";
    };
    if state.drifted + state.conflicts + state.blocked > 0 {
        "needs attention"
    } else if state.missing > 0 {
        "missing"
    } else {
        "ready"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_is_said_in_its_largest_whole_unit() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert_eq!(ago(now), "just now");
        assert_eq!(ago(now - 5 * 60), "5m ago");
        assert_eq!(ago(now - 3 * 3_600), "3h ago");
        assert_eq!(ago(now - 2 * 86_400), "2d ago");
    }
}
