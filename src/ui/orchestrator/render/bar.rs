//! The bar under the agent area: what plugins add to the workspace, kept
//! apart from the tab strip, whose doors are UZE's own. The tab strip's
//! mirror: a hairline toward the pane, then one row, on the same column.

use super::*;
use crate::ui::orchestrator::declared::{HostedSlot, folded, is_withheld};
use tab_strip::{GroupButton, button_group, group_member_width, group_width};
use uze_extensions::contract::SurfaceSlot;
use uze_extensions::view::{PROSE_INSET, View};

/// The most an item of the bar takes, so one extension's line cannot push
/// every other off it.
const ITEM_MAX: u16 = super::BAR_ITEM_MAX;
/// The columns kept between the bar's groups and items.
const GAP: u16 = 1;
/// The air between two items, counted from what each draws rather than
/// from the room it asked for, whose inset doubled the gap. Three columns:
/// the faint dot that parts two items has a space on each side of it.
const ITEM_GAP: u16 = 3;
/// The most a plugin's door's name takes of the bar: a title is the
/// plugin's to make long.
const DOOR_LABEL: usize = 16;
/// The fewest columns of a door's name worth drawing cut: under it the
/// door is left out.
const DOOR_LABEL_LEAST: usize = 4;

/// Draws the bar into `area`: on its left the doors to the views and
/// drawers plugins declare, then the items that stand on the left; on its
/// right the items that stand on the right. UZE's own parts take their
/// room first and an extension's share what is left ([`arrange`]). Answers
/// whether anything in it moves with the clock.
pub(super) fn render_bar(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    model: &WorkspaceModel,
    hits: &mut Vec<(Rect, WorkspaceHit)>,
) -> bool {
    let row = Rule::new(Edge::Top)
        .padding(Padding::new(0, 1, 0, 0))
        .render(frame, area);
    let mut left_x = row.x;
    let mut right_x = row.right();
    let mut animates = false;

    // The door to the management modal is UZE's, and always at the right
    // end, so it is where it was whatever form the sidebar is in. The one
    // button of the bar: the accent behind it, a little lifted under the
    // pointer, so the way into everything UZE manages stands apart
    // from the muted items beside it.
    let held = chip_state(model, WorkspaceHit::OpenManage) != ChipState::Resting;
    let door = widget::Button::new(
        format!("{} uze", theme::glyph(Symbol::Manage)),
        Token::Accent,
    )
    .solid(1)
    .strong(held);
    let door_width = door.width().min(row.width);
    let door_rect = Rect::new(right_x.saturating_sub(door_width), row.y, door_width, 1);
    door.render(frame, door_rect);
    hits.push((door_rect, WorkspaceHit::OpenManage));
    right_x = door_rect.x.saturating_sub(GAP);

    // One warning for every extension that needs the operator, beside the
    // door that leads to where they answer it. It keeps its room ahead of
    // the restart, and says its count alone where its noun has none.
    let attention = model.needing_attention().len();
    let warning = (attention > 0)
        .then(|| {
            let mark = theme::glyph(Symbol::MarkAttention);
            let noun = if attention == 1 { "issue" } else { "issues" };
            longest_fitting(
                [
                    format!("{mark} {attention} {noun}"),
                    format!("{mark} {attention}"),
                ],
                right_x.saturating_sub(row.x),
            )
        })
        .flatten();
    let kept = warning.as_deref().map_or(0, |label| width_of(label) + GAP);

    // The restart into an installed release takes the right end before
    // anything a plugin puts there: it is UZE's, and the one thing in the
    // bar that is news. Text on the bar's own ground, in the hue of what
    // went well: no fill behind it.
    let restart = model.release_waiting().and_then(|version| {
        let mark = theme::glyph(Symbol::ArrowUp);
        longest_fitting(
            [
                format!("{mark} v{version} · restart"),
                format!("{mark} restart"),
            ],
            right_x.saturating_sub(row.x).saturating_sub(kept),
        )
    });
    if let Some(label) = restart {
        let rect = render_notice(
            frame,
            (right_x, row.y),
            model,
            label,
            (Token::StateSuccess, WorkspaceHit::RestartIntoRelease),
            hits,
        );
        right_x = rect.x.saturating_sub(GAP);
    }
    let mut warning_x: Option<u16> = None;
    if let Some(label) = warning {
        let rect = render_notice(
            frame,
            (right_x, row.y),
            model,
            label,
            (Token::StateWarning, WorkspaceHit::ReviewAttention),
            hits,
        );
        warning_x = Some(rect.x);
        right_x = rect.x.saturating_sub(ITEM_GAP);
    }

    let (doors, items) = arrange(model, left_x, right_x);
    if !doors.is_empty() {
        let rect = Rect::new(left_x, row.y, group_width(&doors), 1);
        let (spans, group_hits) =
            button_group(model, &doors, Token::SurfaceRaised, (rect.x, rect.y));
        hits.extend(group_hits);
        frame.render_widget(Paragraph::new(Line::from(spans)), rect);
        left_x = rect.right().saturating_add(GAP);
    }

    // The right end goes down first, from the edge inward, so an item on
    // the left can never take the room of one on the right.
    let mut right_inner = warning_x;
    let mut left_end: Option<u16> = None;
    for item in items.iter().filter(|item| item.right).rev() {
        let width = item.width;
        if left_x.saturating_add(width) > right_x {
            break;
        }
        let x = right_x - width;
        let rect = Rect::new(x, row.y, width, 1);
        animates |= render_item(frame, rect, model, item, hits);
        let drawn = drawn_columns(frame, rect);
        if let Some((first, last)) = drawn {
            if let Some(inner) = right_inner {
                part_items(frame, row.y, last + 1, inner);
            }
            right_inner = Some(first);
        }
        let drawn_from = drawn.map_or(x, |(first, _)| first);
        right_x = drawn_from.saturating_sub(ITEM_GAP);
    }
    for item in items.iter().filter(|item| !item.right) {
        let width = item.width;
        if left_x.saturating_add(width) > right_x {
            break;
        }
        let rect = Rect::new(left_x, row.y, width, 1);
        animates |= render_item(frame, rect, model, item, hits);
        let drawn = drawn_columns(frame, rect);
        if let Some((first, last)) = drawn {
            if let Some(end) = left_end {
                part_items(frame, row.y, end, first);
            }
            left_end = Some(last + 1);
        }
        let drawn_to = drawn.map_or(rect.right(), |(_, last)| last + 1);
        left_x = drawn_to.saturating_add(ITEM_GAP);
    }
    animates
}

/// The columns `label` takes.
fn width_of(label: &str) -> u16 {
    Span::raw(label).width() as u16
}

/// The first of `labels`, longest first, that fits in `room` columns.
fn longest_fitting<const N: usize>(labels: [String; N], room: u16) -> Option<String> {
    labels.into_iter().find(|label| width_of(label) <= room)
}

/// One of UZE's own notices, ending where `end` stands: text in the hue of
/// what it says, a stronger version of it under the pointer at the same
/// weight. Answers where it was drawn.
fn render_notice(
    frame: &mut ratatui::Frame<'_>,
    end: (u16, u16),
    model: &WorkspaceModel,
    label: String,
    (token, hit): (Token, WorkspaceHit),
    hits: &mut Vec<(Rect, WorkspaceHit)>,
) -> Rect {
    let width = width_of(&label);
    let rect = Rect::new(end.0.saturating_sub(width), end.1, width, 1);
    let ink = match chip_state(model, hit) {
        ChipState::Resting => theme::color(token),
        ChipState::Hovered => theme::lifted(token),
        ChipState::Pressed => theme::lifted_ink(theme::lifted(token)),
    };
    frame.render_widget(
        Paragraph::new(Span::styled(label, Style::default().fg(ink))),
        rect,
    );
    hits.push((rect, hit));
    rect
}

/// An extension's item with something to draw: its line, what a click on it
/// opens, and the columns it asks for, the host's inset included.
struct BarItem<'a> {
    slot: &'a HostedSlot,
    view: View,
    target: Option<WorkspaceHit>,
    width: u16,
    right: bool,
}

/// What extensions put between `left` and `right`: the doors, then the
/// items. Doors come first, the last one cut and those after it left out
/// where the room ends; then the items on the right from the edge inward,
/// then those on the left. An item with no room left is not drawn, and what
/// it opens gets a door like any other: an item is a door only while it is
/// on the bar.
fn arrange(model: &WorkspaceModel, left: u16, right: u16) -> (Vec<GroupButton>, Vec<BarItem<'_>>) {
    let mut items = drawable_items(model);
    loop {
        let doors = fitting_doors(model, &items, right.saturating_sub(left));
        let start = match doors.is_empty() {
            true => left,
            false => left + group_width(&doors) + GAP,
        };
        match first_without_room(&items, start, right) {
            Some(at) => items.remove(at),
            None => return (doors, items),
        };
    }
}

/// The items that draw something here. One that is told nothing draws
/// none: why is the same sentence for every extension, and the bar's
/// warning counts it instead.
fn drawable_items(model: &WorkspaceModel) -> Vec<BarItem<'_>> {
    model
        .bar_items()
        .into_iter()
        .filter_map(|slot| {
            let view = model
                .bar_item_view(slot)
                .filter(|view| !is_withheld(view))?;
            let uze_extensions::view::Content::Tree { root, .. } = &view.content else {
                return None;
            };
            let width = crate::ui::extension_view::tree::tree_width(root)
                .saturating_add(PROSE_INSET * 2)
                .clamp(1, ITEM_MAX);
            Some(BarItem {
                slot,
                // One line: a text is cut where the item ends, never wrapped.
                view: folded(view),
                target: model.bar_target(slot),
                width,
                right: matches!(slot.surface.slot, SurfaceSlot::Bar { right: true }),
            })
        })
        .collect()
}

/// The doors of what no item in `items` opens, as many as `room` columns
/// hold, lowercase whatever a manifest titles them: every button UZE draws
/// is, and a plugin's is drawn by UZE.
fn fitting_doors(model: &WorkspaceModel, items: &[BarItem<'_>], room: u16) -> Vec<GroupButton> {
    let mut doors: Vec<GroupButton> = Vec::new();
    for slot in model.bar_doors() {
        let (hit, lit) = match slot.is_drawer() {
            true => (
                WorkspaceHit::ToggleDrawer(slot.id),
                model.open_drawer() == Some(slot.id),
            ),
            false => (
                WorkspaceHit::OpenDeclared(slot.id),
                model.open_slot == Some(slot.id),
            ),
        };
        if items.iter().any(|item| item.target == Some(hit)) {
            continue;
        }
        let whole = door_label(&slot.surface.title);
        let left = usize::from(room.saturating_sub(group_width(&doors) + group_member_width("")));
        let cut = text::columns(&whole) > left;
        if cut && left < DOOR_LABEL_LEAST {
            break;
        }
        doors.push(GroupButton {
            hit,
            label: text::elide(&whole, left),
            hue: theme::color(Token::TextSecondary),
            strong: false,
            lit,
            switch: true,
        });
        if cut {
            break;
        }
    }
    doors
}

/// The first of `items`, in the order they are laid down, that does not fit
/// between `left` and `right`. Each is counted as [`render_bar`] places it:
/// it needs the room it asks for, and the next one starts from what it
/// draws, inside its inset.
fn first_without_room(items: &[BarItem<'_>], mut left: u16, mut right: u16) -> Option<usize> {
    let numbered = || items.iter().enumerate();
    for (at, item) in numbered().filter(|(_, item)| item.right).rev() {
        if left.saturating_add(item.width) > right {
            return Some(at);
        }
        let drawn = item.width.saturating_sub(PROSE_INSET * 2);
        right = right.saturating_sub(drawn + ITEM_GAP);
    }
    for (at, item) in numbered().filter(|(_, item)| !item.right) {
        if left.saturating_add(item.width) > right {
            return Some(at);
        }
        left = left.saturating_add(item.width.saturating_sub(PROSE_INSET) + ITEM_GAP);
    }
    None
}

/// The faint dot between two items, in the middle of the air `from..to`
/// they leave: the only thing that says where one ends and the next
/// begins, quiet enough not to read as an item itself.
fn part_items(frame: &mut ratatui::Frame<'_>, y: u16, from: u16, to: u16) {
    let glyph = theme::glyph(Symbol::HintSeparator);
    let mark = glyph.trim();
    let width = Span::raw(mark).width() as u16;
    if to < from.saturating_add(width + 2) {
        return;
    }
    let x = from + (to - from - width) / 2;
    frame.render_widget(
        Paragraph::new(Span::styled(
            mark.to_owned(),
            Style::default().fg(theme::color(Token::TextFaint)),
        )),
        Rect::new(x, y, width, 1),
    );
}

/// The first and last columns of `rect` an item drew something in.
fn drawn_columns(frame: &mut ratatui::Frame<'_>, rect: Rect) -> Option<(u16, u16)> {
    let buffer = frame.buffer_mut();
    let drawn = |x: u16| {
        buffer
            .cell((x, rect.y))
            .is_some_and(|cell| cell.symbol() != " ")
    };
    let first = (rect.x..rect.right()).find(|&x| drawn(x))?;
    let last = (rect.x..rect.right()).rev().find(|&x| drawn(x))?;
    Some((first, last))
}

/// One item: its view, then a target under it for what it opens, so a
/// button it draws answers first and the rest of it opens its surface.
fn render_item(
    frame: &mut ratatui::Frame<'_>,
    rect: Rect,
    model: &WorkspaceModel,
    item: &BarItem<'_>,
    hits: &mut Vec<(Rect, WorkspaceHit)>,
) -> bool {
    let drawn_from = hits.len();
    let animates = render_docked_slot(frame, rect, model, item.slot.id, &item.view, hits);
    if item.right {
        flush_right(frame, rect, &mut hits[drawn_from..]);
    }
    if let Some(target) = item.target {
        // The target is what the item drew, not the room it asked for: the
        // next item stands in that room's margin, and must answer there.
        let drawn = drawn_columns(frame, rect).map_or(rect, |(first, last)| {
            Rect::new(first, rect.y, last + 1 - first, 1)
        });
        // A door like the bar's own: held back at rest, lifted in its
        // own hues under the pointer.
        match model.hovered.as_ref() == Some(&target) {
            true => widget::lift(frame, drawn),
            false => widget::hold_back(frame, drawn),
        }
        hits.push((drawn, target));
    }
    animates
}

/// Moves what an item on the right drew against the bar's right end. Its
/// width is what it asks for, and a field that can grow (an `Elapsed`
/// keeping room for `1h04m`) asks for more than it draws now: the room it
/// keeps then stood at the end, a gap between the item and the edge. Kept
/// on the inside instead, the item never moves while its text grows into
/// it. Its targets move with it.
fn flush_right(frame: &mut ratatui::Frame<'_>, rect: Rect, hits: &mut [(Rect, WorkspaceHit)]) {
    let buffer = frame.buffer_mut();
    let row = rect.y;
    let last = (rect.x..rect.right()).rev().find(|&x| {
        buffer
            .cell((x, row))
            .is_some_and(|cell| cell.symbol() != " ")
    });
    let Some(last) = last else {
        return;
    };
    let shift = rect.right().saturating_sub(1).saturating_sub(last);
    if shift == 0 {
        return;
    }
    let blank = buffer[(rect.right() - 1, row)].clone();
    for x in (rect.x..=last).rev() {
        let cell = buffer[(x, row)].clone();
        buffer[(x + shift, row)] = cell;
    }
    for x in rect.x..rect.x + shift {
        buffer[(x, row)] = blank.clone();
    }
    for (hit, _) in hits {
        hit.x = hit
            .x
            .saturating_add(shift)
            .min(rect.right().saturating_sub(hit.width));
    }
}

/// A door's label: its surface's title in lowercase, cut to fit.
fn door_label(title: &str) -> String {
    text::elide(&title.to_lowercase(), DOOR_LABEL)
}
