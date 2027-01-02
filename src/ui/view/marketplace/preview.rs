//! One of a plugin's resources, read in the drawer.

use std::cell::RefCell;

use ratatui::text::{Line, Span};
use uze_application::CapabilityKind;
use uze_application::application::{MarketplacePluginSummary, PluginCapability};

use super::drawer::{Body, Detail};
use super::plugin;
use crate::ui::hit::Hit;
use crate::ui::model::TuiModel;
use crate::ui::theme::{self, Symbol, Token};
use crate::ui::widget::text;

pub(super) fn detail<'a>(
    model: &TuiModel,
    plugin: &MarketplacePluginSummary,
    resource: &PluginCapability,
    width: usize,
) -> Detail<'a> {
    let mut body = Body::headed(
        &format!("{} · {}", resource_kind_label(resource.kind), plugin.name),
        &resource.name,
        width,
    );
    let back = Hit::PluginResource(None);
    let back_to = format!("{} {}", theme::glyph(Symbol::StepPrevious), plugin.name);
    if !resource.preview.path.is_empty() {
        body.lines.push(Line::from(Span::styled(
            text::elide_head(&resource.preview.path, width),
            theme::fg(Token::TextMuted),
        )));
    }
    body.air(1);
    body.row(&back_to, Token::TextSecondary, back, model.hovered.as_ref());
    body.air(1);
    body.lines.extend(rows(resource, width));
    Detail {
        subject: format!("{}/{}", plugin.name, resource.identity),
        body,
        status: plugin::status(model, plugin),
        errors: &[],
    }
}

/// What a resource is, as the panel heads it.
fn resource_kind_label(kind: CapabilityKind) -> &'static str {
    match kind {
        CapabilityKind::AgentSkill => "skill",
        CapabilityKind::Agent => "agent",
        CapabilityKind::Hook => "hook",
        CapabilityKind::Mcp => "mcp server",
    }
}

/// A resource's text as the drawer renders it: Markdown as Markdown,
/// frontmatter included, and a JSON definition as highlighted JSON.
fn preview_markdown(resource: &PluginCapability) -> String {
    let text = &resource.preview.text;
    match resource.kind {
        CapabilityKind::Mcp | CapabilityKind::Hook => format!("```json\n{text}\n```\n"),
        CapabilityKind::AgentSkill | CapabilityKind::Agent => text.clone(),
    }
}

/// The last preview folded, and what it was folded from.
struct Rendered {
    identity: String,
    theme: String,
    text: String,
    width: usize,
    rows: Vec<Line<'static>>,
}

thread_local! {
    static RENDERED: RefCell<Option<Rendered>> = const { RefCell::new(None) };
}

/// `resource`'s text folded to `width`.
///
/// Rendered once per resource, text, theme and width rather than once per
/// frame: a Markdown parse and a syntect pass over every fenced block cost
/// milliseconds for a long skill, and the drawer is redrawn on every
/// keystroke, pointer move and tick. Kept here rather than on the model
/// because it is a cost of drawing, not state anything else reads; one
/// entry because the drawer shows one resource.
fn rows(resource: &PluginCapability, width: usize) -> Vec<Line<'static>> {
    let theme = uze_theme::active().syntax_theme().to_owned();
    RENDERED.with_borrow_mut(|cached| {
        let current = cached.take().filter(|cached| {
            cached.identity == resource.identity
                && cached.width == width
                && cached.theme == theme
                && cached.text == resource.preview.text
        });
        let rendered = current.unwrap_or_else(|| Rendered {
            rows: uze_extensions::shared::markdown::render(
                &preview_markdown(resource),
                &theme,
                width,
            )
            .iter()
            .flat_map(|line| crate::ui::extension_view::prose_rows(line, width))
            .collect(),
            identity: resource.identity.clone(),
            theme,
            text: resource.preview.text.clone(),
            width,
        });
        cached.insert(rendered).rows.clone()
    })
}
