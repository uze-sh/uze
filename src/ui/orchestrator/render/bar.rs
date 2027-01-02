//! The bar under the agent area: what extensions add to the workspace, kept
//! apart from the tab strip, whose doors are UZE's own. The tab strip's
//! mirror: a hairline toward the pane, then one row, on the same column.

use super::*;
use crate::ui::orchestrator::declared::{HostedSlot, folded, is_withheld};
use ratatui::buffer::{Buffer, Cell};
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
/// The most an extension's door's name takes of the bar: a title is the
/// extension's to make long.
const DOOR_LABEL: usize = 16;
/// The fewest columns a door's name is cut to: with no room for that the
/// door is left out.
const DOOR_LABEL_LEAST: usize = 4;

/// Draws the bar into `area`: on its left the doors to the views and
/// drawers extensions declare, then the items that stand on the left; on its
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
    let left_x = row.x;
    let mut right_x = row.right();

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
    // anything an extension puts there: it is UZE's, and the one thing in the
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

    let ways = ways_in(model, drawn_items(frame, row, model));
    let Arranged { doors, items } = arrange(ways, left_x, right_x);
    if !doors.is_empty() {
        let rect = Rect::new(left_x, row.y, group_width(&doors), 1);
        let (spans, group_hits) =
            button_group(model, &doors, Token::SurfaceRaised, (rect.x, rect.y));
        hits.extend(group_hits);
        frame.render_widget(Paragraph::new(Line::from(spans)), rect);
    }
    let mut left_end: Option<u16> = None;
    let mut right_start = warning_x;
    let mut animates = false;
    for (x, item) in &items {
        let end = x + item.width();
        lay_item(frame, (*x, row.y), model, item, hits);
        animates |= item.animates;
        match item.right {
            true => {
                if let Some(next) = right_start.replace(*x) {
                    part_items(frame, row.y, end, next);
                }
            }
            false => {
                if let Some(before) = left_end.replace(end) {
                    part_items(frame, row.y, before, *x);
                }
            }
        }
    }
    animates
}

/// The columns `label` takes.
fn width_of(label: &str) -> u16 {
    text::laid_out(label) as u16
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

/// An extension's item as it is drawn, off the bar, with what answers in
/// it. Its width is what its tree reserves, never what it shows now, so
/// neither the pointer nor the clock moves anything: a line sliding, a row
/// lit to its edges or a time growing a digit stays inside its own columns.
struct BarItem {
    target: Option<WorkspaceHit>,
    right: bool,
    cells: Vec<Cell>,
    /// Its own targets, counted from its first column.
    hits: Vec<(Rect, WorkspaceHit)>,
    animates: bool,
}

impl BarItem {
    fn width(&self) -> u16 {
        self.cells.len() as u16
    }
}

/// The door of a surface: its title in lowercase whatever a manifest writes,
/// since every button UZE draws is, and an extension's is drawn by UZE.
struct Door {
    hit: WorkspaceHit,
    label: String,
    lit: bool,
}

/// One thing an extension may have on the bar: a surface's door, the item
/// that opens that surface in its place, or an item that is no plugin
/// surface's way in.
struct WayIn {
    door: Option<Door>,
    item: Option<BarItem>,
}

/// How a [`WayIn`] stands on the bar.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Form {
    Out,
    Item,
    Door(String),
}

/// What of the extensions' is on the bar: the doors, one group from its
/// left end, and each item with the column it starts at.
struct Arranged {
    doors: Vec<GroupButton>,
    items: Vec<(u16, BarItem)>,
}

/// Decides what stands between `left` and `right`, and where: drawing and
/// hit targets follow it and decide nothing.
///
/// Every surface is first given its narrowest way in, its item or its door
/// cut to [`DOOR_LABEL_LEAST`], and those that do not fit even so are left
/// out from the end. What room remains then widens them in the same order,
/// to the item or, where that does not fit, to as much of the door as does.
/// So a surface is never lost to another's width, and one column less
/// costs at most the last way in.
fn arrange(ways: Vec<WayIn>, left: u16, right: u16) -> Arranged {
    let room = right.saturating_sub(left);
    let mut forms: Vec<Form> = ways.iter().map(narrowest).collect();
    let mut all_stand = true;
    while extent(&ways, &forms) > room {
        let Some(last) = forms.iter().rposition(|form| *form != Form::Out) else {
            break;
        };
        forms[last] = Form::Out;
        all_stand = false;
    }
    for (at, way) in ways.iter().enumerate() {
        let least = forms[at].clone();
        // A surface with no room at all, or an item that is nobody's way in
        // where a surface was left out for want of room.
        if least == Form::Out && (way.door.is_some() || !all_stand) {
            continue;
        }
        let fuller = [
            way.item.as_ref().map(|_| Form::Item),
            way.door.as_ref().map(|door| Form::Door(door.label.clone())),
        ];
        let widened = fuller.into_iter().flatten().any(|form| {
            forms[at] = form;
            extent(&ways, &forms) <= room
        });
        if widened {
            continue;
        }
        let cut = match (&way.door, &least) {
            (Some(door), Form::Door(label)) => {
                forms[at] = least.clone();
                let spare = room - extent(&ways, &forms);
                Form::Door(text::elide_laid_out(
                    &door.label,
                    usize::from(width_of(label) + spare),
                ))
            }
            _ => least,
        };
        forms[at] = cut;
    }
    place(ways, forms, left, right)
}

/// The form of `way` that takes the least of the bar. An item that is no
/// surface's way in needs none.
fn narrowest(way: &WayIn) -> Form {
    let Some(door) = &way.door else {
        return Form::Out;
    };
    let label = text::elide_laid_out(&door.label, DOOR_LABEL_LEAST);
    match &way.item {
        Some(item) if item.width() + ITEM_GAP <= group_member_width(&label) => Form::Item,
        _ => Form::Door(label),
    }
}

/// The columns the doors in `forms` take, side by side.
fn doors_width(forms: &[Form]) -> u16 {
    forms
        .iter()
        .map(|form| match form {
            Form::Door(label) => group_member_width(label),
            _ => 0,
        })
        .sum()
}

/// The columns kept before the first item: the air between two things
/// after the doors, and the inset of a line where there are none.
fn lead(doors: u16) -> u16 {
    match doors {
        0 => PROSE_INSET,
        doors => doors + ITEM_GAP,
    }
}

/// The columns `ways` take in `forms`.
fn extent(ways: &[WayIn], forms: &[Form]) -> u16 {
    let doors = doors_width(forms);
    let items = ways
        .iter()
        .zip(forms)
        .filter(|(_, form)| **form == Form::Item)
        .filter_map(|(way, _)| way.item.as_ref())
        .map(|item| item.width() + ITEM_GAP)
        .sum::<u16>();
    match items {
        0 => doors,
        items => lead(doors) + items - ITEM_GAP,
    }
}

/// Where each thing [`arrange`] kept stands: the doors at `left`, the items
/// on the left after them, those on the right from `right` inward.
fn place(ways: Vec<WayIn>, forms: Vec<Form>, left: u16, right: u16) -> Arranged {
    let mut next = left + lead(doors_width(&forms));
    let mut end = right;
    let mut arranged = Arranged {
        doors: Vec::new(),
        items: Vec::new(),
    };
    for (way, form) in ways.into_iter().zip(forms) {
        match (form, way.door, way.item) {
            (Form::Door(label), Some(door), _) => arranged.doors.push(GroupButton {
                hit: door.hit,
                label,
                hue: theme::color(Token::TextSecondary),
                strong: false,
                lit: door.lit,
                switch: true,
            }),
            (Form::Item, _, Some(item)) if item.right => {
                let x = end - item.width();
                end = x.saturating_sub(ITEM_GAP);
                arranged.items.push((x, item));
            }
            (Form::Item, _, Some(item)) => {
                let x = next;
                next += item.width() + ITEM_GAP;
                arranged.items.push((x, item));
            }
            _ => {}
        }
    }
    arranged
}

/// Everything extensions would put on the bar, in the order it is kept: the
/// doors no item stands for, the items on the right from the edge inward,
/// then those on the left. A surface two items open has the first for its
/// way in.
fn ways_in(model: &WorkspaceModel, items: Vec<BarItem>) -> Vec<WayIn> {
    let mut doors: Vec<Door> = model
        .bar_doors()
        .into_iter()
        .map(|slot| {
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
            Door {
                hit,
                label: door_label(&slot.surface.title),
                lit,
            }
        })
        .collect();
    let (right, left): (Vec<_>, Vec<_>) = items.into_iter().partition(|item| item.right);
    let opening: Vec<WayIn> = right
        .into_iter()
        .rev()
        .chain(left)
        .map(|item| WayIn {
            door: doors
                .iter()
                .position(|door| Some(door.hit) == item.target)
                .map(|at| doors.remove(at)),
            item: Some(item),
        })
        .collect();
    doors
        .into_iter()
        .map(|door| WayIn {
            door: Some(door),
            item: None,
        })
        .chain(opening)
        .collect()
}

/// The items that draw something here, each drawn on a row of its own like
/// `row`. One that is told nothing is none: why is the same sentence for
/// every extension, and the bar's warning counts it instead.
fn drawn_items(frame: &mut ratatui::Frame<'_>, row: Rect, model: &WorkspaceModel) -> Vec<BarItem> {
    let Some(ground) = frame.buffer_mut().cell((row.x, row.y)).cloned() else {
        return Vec::new();
    };
    model
        .bar_items()
        .into_iter()
        .filter_map(|slot| {
            let view = model
                .bar_item_view(slot)
                .filter(|view| !is_withheld(view))?;
            draw_item(frame, (row.x, row.y), &ground, model, slot, view)
        })
        .collect()
}

/// `slot`'s item drawn from `at` on a row of `ground` cells instead of the
/// frame; `None` when it shows nothing.
///
/// Whether it shows and what answers in it are read from the item at rest;
/// under the pointer only its cells differ.
fn draw_item(
    frame: &mut ratatui::Frame<'_>,
    at: (u16, u16),
    ground: &Cell,
    model: &WorkspaceModel,
    slot: &HostedSlot,
    view: View,
) -> Option<BarItem> {
    let uze_extensions::view::Content::Tree { root, .. } = &view.content else {
        return None;
    };
    let width = crate::ui::extension_view::tree::tree_width(root)
        .saturating_add(PROSE_INSET * 2)
        .clamp(1, ITEM_MAX);
    // One line: a text is cut where the item ends, never wrapped.
    let view = folded(view);
    let rect = Rect::new(at.0, at.1, width, 1);
    let mut draw = |pointed| {
        let mut row = Buffer::filled(rect, ground.clone());
        let mut hits = Vec::new();
        std::mem::swap(frame.buffer_mut(), &mut row);
        let animates =
            render_docked_slot_as(frame, rect, model, (slot.id, &view), pointed, &mut hits);
        std::mem::swap(frame.buffer_mut(), &mut row);
        (row.content, hits, animates)
    };
    let (mut cells, hits, mut animates) = draw(None);
    if !cells.iter().any(|cell| shows(cell, ground)) {
        return None;
    }
    if let Some(pointed) = pointed_in(model, slot.id) {
        let (lit, _, slides) = draw(Some(pointed));
        cells = lit;
        animates |= slides;
    }
    // The host's inset is drawn around a tree wide enough to have one.
    let inset = match width > PROSE_INSET * 2 {
        true => PROSE_INSET,
        false => 0,
    };
    let own = Rect::new(at.0 + inset, at.1, width - inset * 2, 1);
    Some(BarItem {
        target: model.bar_target(slot),
        right: matches!(slot.surface.slot, SurfaceSlot::Bar { right: true }),
        cells: cells[usize::from(inset)..usize::from(width - inset)].to_vec(),
        hits: hits
            .into_iter()
            .map(|(hit, answers)| (hit.intersection(own), answers))
            .filter(|(hit, _)| !hit.is_empty())
            .map(|(hit, answers)| (Rect::new(hit.x - own.x, 0, hit.width, 1), answers))
            .collect(),
        animates,
    })
}

/// Whether `cell` shows anything on a row of `ground`: a glyph, or a ground
/// of its own.
fn shows(cell: &Cell, ground: &Cell) -> bool {
    !cell.symbol().trim().is_empty() || cell.bg != ground.bg
}

/// The faint dot between two items, in the middle of the air `from..to`
/// they leave: the only thing that says where one ends and the next
/// begins, quiet enough not to read as an item itself.
fn part_items(frame: &mut ratatui::Frame<'_>, y: u16, from: u16, to: u16) {
    let glyph = theme::glyph(Symbol::HintSeparator);
    let mark = glyph.trim();
    let width = width_of(mark);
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

/// `item` laid from `at`, and a target under its own for what it opens, so
/// a button it draws answers first and the rest of it opens its surface.
fn lay_item(
    frame: &mut ratatui::Frame<'_>,
    at: (u16, u16),
    model: &WorkspaceModel,
    item: &BarItem,
    hits: &mut Vec<(Rect, WorkspaceHit)>,
) {
    let buffer = frame.buffer_mut();
    for (x, cell) in (at.0..).zip(&item.cells) {
        if let Some(drawn) = buffer.cell_mut((x, at.1)) {
            *drawn = cell.clone();
        }
    }
    hits.extend(
        item.hits
            .iter()
            .map(|(rect, hit)| (Rect::new(at.0 + rect.x, at.1, rect.width, 1), *hit)),
    );
    if let Some(target) = item.target {
        let rect = Rect::new(at.0, at.1, item.width(), 1);
        // A door like the bar's own: held back at rest, lifted in its
        // own hues under the pointer.
        match model.hovered.as_ref() == Some(&target) {
            true => widget::lift(frame, rect),
            false => widget::hold_back(frame, rect),
        }
        hits.push((rect, target));
    }
}

/// A door's label: its surface's title in lowercase, cut to fit.
fn door_label(title: &str) -> String {
    text::elide_laid_out(&title.to_lowercase(), DOOR_LABEL)
}
