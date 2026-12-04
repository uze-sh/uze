//! The focused layout's menu of agents: the sidebar's own tree of spaces
//! and agents, drawn in a card that stands over the pane under the top
//! strip. It is the same rows as the sidebar's, so choosing, renaming and
//! creating work exactly as there; what it adds is a foot, `+ space`, for
//! the control the sidebar keeps in its header.

use super::sidebar::{draw_spaces, tree_rows};
use super::*;
use ratatui::widgets::Clear;

/// The rows the card spends on its frame (the hairline above and below)
/// and its foot (a rule and the `+ space` row).
const FRAME_ROWS: u16 = 2;
const FOOT_ROWS: u16 = 2;

pub(in crate::ui::orchestrator) fn render_agent_menu(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    model: &WorkspaceModel,
    identities: &[AgentIdentity],
    hits: &mut Vec<(Rect, WorkspaceHit)>,
    metrics: &mut FrameMetrics,
) -> Option<Rect> {
    let session = model.session.as_ref()?;
    if area.height <= FRAME_ROWS + FOOT_ROWS || area.width == 0 {
        return None;
    }
    // The layout sizes the card from the last frame's measure, which a menu
    // that has just opened does not have yet: it is drawn at what the tree
    // needs now, so it never opens tall and then shrinks.
    let rearranging = model.dragging_space.is_some_and(|dragging| dragging.armed);
    let wanted = if model.recent.open {
        u16::MAX
    } else {
        tree_rows(model, session, identities, rearranging).saturating_add(FRAME_ROWS + FOOT_ROWS)
    };
    let area = Rect::new(area.x, area.y, area.width, area.height.min(wanted));
    if area.height <= FRAME_ROWS + FOOT_ROWS {
        return None;
    }
    frame.render_widget(Clear, area);
    let inner = widget::Surface::card().render(frame, area);
    let mut rows = Rows::over(inner);

    // Recent stands where the tree stands, as in the sidebar.
    if model.recent.open {
        render_recent(frame, model, &mut rows, hits, metrics);
        metrics.menu_rows = u16::MAX;
        hits.push((area, WorkspaceHit::AgentMenuSurface));
        return Some(area);
    }

    let rearranging = model.dragging_space.is_some_and(|dragging| dragging.armed);
    metrics.menu_rows =
        tree_rows(model, session, identities, rearranging).saturating_add(FRAME_ROWS + FOOT_ROWS);

    let rule = Rect::new(inner.x, inner.bottom().saturating_sub(2), inner.width, 1);
    let foot = Rect::new(inner.x, inner.bottom().saturating_sub(1), inner.width, 1);
    rows.bottom = rule.y;
    let gap_above = rows.slot(1).visible();
    draw_spaces(
        frame,
        &mut rows,
        model,
        session,
        identities,
        hits,
        metrics,
        gap_above,
        rearranging,
    );

    frame.render_widget(
        Paragraph::new(Span::styled(
            theme::glyph(Symbol::TreeDivider).repeat(rule.width as usize),
            theme::fg(Token::BorderFaint),
        )),
        rule,
    );
    let hue = match chip_state(model, WorkspaceHit::NewSpace) {
        ChipState::Hovered | ChipState::Pressed => Token::Accent,
        ChipState::Resting => Token::AccentMuted,
    };
    frame.render_widget(
        Paragraph::new(Span::styled(format!(" {}", "+ space"), theme::fg_bold(hue))),
        foot,
    );
    hits.push((foot, WorkspaceHit::NewSpace));
    // A press on the card's own ground belongs to the card, so a click on
    // a blank row never reaches the pane behind it. Last, since the first
    // rect holding a press answers it.
    hits.push((area, WorkspaceHit::AgentMenuSurface));
    Some(area)
}
