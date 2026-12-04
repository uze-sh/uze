//! The sidebar as a rail: one row per agent, its state and its initial,
//! over the same data the full column draws, so choosing a row is choosing
//! the agent exactly as there. Spaces are told apart by a blank row between
//! them; folds do not apply, since the rail has no headers to fold.

use super::*;
use crate::ui::widget::tip::{TIP_ROWS, Tip};
use unicode_width::UnicodeWidthChar;

/// The first character of `label` and the marks that combine with it, so a
/// wide or accented initial is drawn whole.
fn initial_of(label: &str) -> String {
    let mut chars = label.chars();
    let Some(first) = chars.next() else {
        return " ".to_owned();
    };
    let mut initial = first.to_uppercase().collect::<String>();
    initial.extend(chars.take_while(|c| c.width() == Some(0)));
    initial
}

/// Where an agent's initial stands: after the gutter and the status glyph.
const INITIAL_COLUMN: u16 = 2;

/// One row of the rail: where an agent stands, and where a blank row
/// parts two spaces.
enum RailRow<'a> {
    Gap,
    Agent {
        active_space: bool,
        agent: SidebarAgent<'a>,
    },
}

pub(in crate::ui::orchestrator) fn render_rail(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    model: &WorkspaceModel,
    identities: &[AgentIdentity],
    hits: &mut Vec<(Rect, WorkspaceHit)>,
    metrics: &mut FrameMetrics,
) {
    let inner = Rule::draggable(Edge::Right, model.dragging_sidebar).render(frame, area);
    let mut rows = Rows::over(inner);

    // The header holds the one control the column has: the mark that puts
    // it away.
    if let Some(rect) = rows.next(1) {
        let mark = theme::glyph(Symbol::SidebarHide);
        let width = theme::width(Symbol::SidebarHide);
        // Over the initials' column, so the mark stands in line with them.
        let at = Rect::new(
            (rect.x + INITIAL_COLUMN).min(rect.right().saturating_sub(width)),
            rect.y,
            width.min(rect.width),
            1,
        );
        let ink = match chip_state(model, WorkspaceHit::HideSidebar) {
            ChipState::Pressed => Token::TextBright,
            ChipState::Hovered => Token::TextPrimary,
            ChipState::Resting => Token::TextMuted,
        };
        frame.render_widget(Paragraph::new(Span::styled(mark, theme::fg_bold(ink))), at);
        hits.push((rect, WorkspaceHit::HideSidebar));
    }
    if let Some(rect) = rows.next(1) {
        draw_rule(frame, rect);
    }

    let Some(session) = &model.session else {
        return;
    };
    let mut listed: Vec<RailRow<'_>> = Vec::new();
    for space in &session.workspace.spaces {
        let tabs = agents_in_drawing_order(model, space, identities);
        if tabs.is_empty() {
            continue;
        }
        if !listed.is_empty() {
            listed.push(RailRow::Gap);
        }
        let active_space = space.id == session.workspace.selected_space;
        let last = tabs.len().saturating_sub(1);
        for (index, tab) in tabs.iter().enumerate() {
            listed.push(RailRow::Agent {
                active_space,
                agent: SidebarAgent::resolve(
                    model,
                    identities,
                    space,
                    tab,
                    index == last,
                    active_space,
                ),
            });
        }
    }

    let room = rows.remaining();
    let overflow = (listed.len() as u16).saturating_sub(room);
    metrics.tree_overflow = overflow;
    // The wheel moves the window; the agent in front is always inside it,
    // so a rail never hides where the operator is.
    let mut offset = model.remembered.tree_scroll.min(overflow);
    if let Some(current) = listed
        .iter()
        .position(|row| matches!(row, RailRow::Agent { agent, .. } if agent.is_current))
        .map(|at| at as u16)
    {
        if current < offset {
            offset = current;
        } else if room > 0 && current >= offset + room {
            offset = current + 1 - room;
        }
    }
    rows.scroll_past(offset);

    for row in &listed {
        let slot = rows.slot(1);
        if slot.is_full() {
            break;
        }
        let Some(rect) = slot.visible() else {
            continue;
        };
        match row {
            RailRow::Gap => {}
            RailRow::Agent {
                active_space,
                agent,
            } => draw_agent(frame, rect, *active_space, agent, hits),
        }
    }
}

/// The label beside the rail's row under the pointer: the agent's name,
/// its space and its harness. Drawn after the pane, since it stands over
/// it, and a hit of nothing: the pointer passes through to the row.
pub(in crate::ui::orchestrator) fn render_rail_tip(
    frame: &mut ratatui::Frame<'_>,
    rail: Rect,
    model: &WorkspaceModel,
    identities: &[AgentIdentity],
    hits: &[(Rect, WorkspaceHit)],
) {
    let Some(WorkspaceHit::SelectTab(tab)) = model.hovered else {
        return;
    };
    let Some(row) = hits.iter().find_map(|(rect, hit)| {
        (*hit == WorkspaceHit::SelectTab(tab) && rect.x < rail.right()).then_some(*rect)
    }) else {
        return;
    };
    let Some(session) = &model.session else {
        return;
    };
    let Some((space, tab)) = session.workspace.spaces.iter().find_map(|space| {
        space
            .tabs
            .iter()
            .find(|candidate| candidate.id == tab)
            .map(|found| (space, found))
    }) else {
        return;
    };
    let harness = agent_identity_for_tab(identities, tab).unwrap_or_default();
    let tip = Tip::new(&tab.label, &space.label, harness);
    let area = frame.area();
    let room = area.right().saturating_sub(rail.right());
    // The tip's name stands level with the row's, kept inside the frame.
    let y = (row.y.saturating_sub(1)).min(area.bottom().saturating_sub(TIP_ROWS));
    let rect = Rect::new(rail.right(), y, tip.width().min(room), TIP_ROWS);
    tip.render(frame, rect);
}

fn draw_rule(frame: &mut ratatui::Frame<'_>, rect: Rect) {
    frame.render_widget(
        Paragraph::new(Span::styled(
            theme::glyph(Symbol::TreeDivider).repeat(rect.width as usize),
            theme::fg(Token::BorderFaint),
        )),
        rect,
    );
}

fn draw_agent(
    frame: &mut ratatui::Frame<'_>,
    rect: Rect,
    active_space: bool,
    agent: &SidebarAgent<'_>,
    hits: &mut Vec<(Rect, WorkspaceHit)>,
) {
    let surface = if agent.is_current {
        front_ground()
    } else {
        block_ground(active_space)
    };
    let initial = initial_of(&agent.tab.label);
    let glyph = agent.status.glyph(agent.tick);
    // The status glyph carries the space that parts it from a name; a wide
    // initial takes that column, since the rail has no more to give.
    let glyph = if Span::raw(initial.as_str()).width() > 1 {
        glyph.trim_end().to_owned()
    } else {
        glyph
    };
    let mut spans = vec![
        space_gutter(active_space, agent.is_current),
        Span::styled(glyph, Style::default().fg(agent.status.color())),
        Span::styled(initial, label_style(agent.is_current, false)),
    ];
    row::pad_to(&mut spans, rect.width, surface);
    frame.render_widget(Paragraph::new(Line::from(spans)), rect);
    hits.push((rect, WorkspaceHit::SelectTab(agent.tab.id)));
}
