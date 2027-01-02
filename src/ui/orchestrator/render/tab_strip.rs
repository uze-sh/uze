//! The tab strip: the selected agent, its shells, the surface buttons and the notice chip.

use super::*;

/// Which frame a working agent shows at `tick`: the theme's frames in
/// order, one per tick, never resting. The frames are authored as one
/// continuous cycle (the default grows and shrinks back to where it
/// started), so a loop through them is a steady pulse. A walk that paused
/// on a frame for a few ticks read as the indicator stalling.
pub(in crate::ui::orchestrator) fn agent_activity_frame(tick: usize) -> String {
    theme::frame(Symbol::StatusWorking, tick)
}

/// The horizontal tab strip above the pane: the *selected space's* shell
/// tabs only — agent tabs live exclusively in the sidebar now (see
/// [`render_sidebar`]), so a tab [`agent_identity_for_tab`] recognizes
/// never appears here, the same way a shell tab never appears in the
/// sidebar; other spaces' shell tabs don't appear here either, only the
/// currently selected space's. An active-tab marker in `theme::color(Token::Accent)`/bold-bright
/// text, wrapped in the same neutral [`theme::color(Token::SurfaceRaised)`] chip the
/// sidebar already uses for "this is where you are" (its active space's
/// envelope, its agent tab rows) — this strip used to skip that fill and
/// lean on text weight alone, which read as a lighter kind of "selected"
/// than everywhere else in the TUI. A dim close mark per tab once
/// more than one exists in the selected space, and a trailing "+" opening
/// another shell in it.
/// What the bar's leading slot holds: the context the pane is showing.
/// The trailing slot — the surfaces, what the work changed, what can be
/// done to it — is the same in every one of them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::ui::orchestrator) enum LeadingSlot {
    /// The selected agent and the shells opened beside it.
    AgentTabs,
    /// An open surface's own navigation, which its caller draws into the
    /// slot this hands back once the surface itself is drawn.
    Surface,
}

/// Draws the bar and answers with its leading slot: where the agent tabs
/// were drawn, or the room left for the open surface's navigation.
pub(in crate::ui::orchestrator) fn render_tab_strip(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    model: &WorkspaceModel,
    identities: &[AgentIdentity],
    leading: LeadingSlot,
    hits: &mut Vec<(Rect, WorkspaceHit)>,
) -> Rect {
    // No left padding: the pane below sits flush against the divider (see
    // `compute_layout`'s own `content_rows[1].x`, with no left inset
    // either), so the first tab's marker has to start at that same column
    // or it reads as offset from whatever the pane shows directly under it
    // — a shell prompt in particular, which starts flush at column 0 too.
    let inner = Rule::new(Edge::Bottom)
        .padding(Padding::new(0, 1, 0, 0))
        .render(frame, area);

    let Some(session) = &model.session else {
        frame.render_widget(
            Paragraph::new(Span::styled("connecting…", theme::fg(Token::TextMuted))),
            inner,
        );
        return inner;
    };

    // In the focused layout the strip's left edge is the way back to the
    // sidebar, and then the space the agent in front is in, which opens the
    // menu of agents. Laid out before anything else: what the strip draws
    // starts after it, and it is drawn last, over whatever a narrow
    // terminal pushed there.
    let lead = model.agent_chip(identities).map(|(space, attention)| {
        let leave = theme::glyph(Symbol::FocusLeave);
        let leave_width = theme::width(Symbol::FocusLeave);
        let divider = theme::glyph(Symbol::TreeColumnDivider);
        let divider_width = theme::width(Symbol::TreeColumnDivider);
        let mut chip = space;
        if attention {
            chip.push_str(&format!(" {}", theme::glyph(Symbol::MarkAttention)));
        }
        chip.push_str(&format!(" {}", theme::glyph(Symbol::ChevronRight)));
        // The space belongs to the agent's tabs: with a surface in the pane
        // the strip is that surface's, and a space there would read as a
        // breadcrumb that opens a menu of agents.
        let chip_width = match leading {
            LeadingSlot::AgentTabs => (Span::raw(chip.as_str()).width() as u16)
                .min(inner.width.saturating_sub(leave_width + divider_width + 4) / 2 + 1),
            LeadingSlot::Surface => 0,
        };
        // The way back, a hairline, the chip, and the air after it. A strip
        // too narrow for the chip keeps the way back alone.
        let with_chip =
            1 + leave_width + 1 + divider_width + 1 + chip_width + u16::from(chip_width > 0);
        let chip_width = if with_chip > inner.width {
            0
        } else {
            chip_width
        };
        let total = if chip_width == 0 {
            1 + leave_width + 1 + divider_width + 1
        } else {
            with_chip
        };
        (
            leave,
            leave_width,
            divider,
            divider_width,
            chip,
            chip_width,
            attention,
            total,
        )
    });
    let lead_width = lead.as_ref().map_or(0, |lead| lead.7);
    let held = inner;
    let inner = Rect::new(
        inner.x + lead_width.min(inner.width),
        inner.y,
        inner.width.saturating_sub(lead_width),
        inner.height,
    );
    let draw_lead = |frame: &mut ratatui::Frame<'_>, hits: &mut Vec<(Rect, WorkspaceHit)>| {
        let Some((leave, leave_width, divider, divider_width, chip, chip_width, attention, _)) =
            &lead
        else {
            return;
        };
        let back = Rect::new(held.x, held.y, 1 + leave_width, 1);
        let back_ink = match chip_state(model, WorkspaceHit::LeaveFocus) {
            ChipState::Resting => Token::TextMuted,
            ChipState::Hovered => Token::TextPrimary,
            ChipState::Pressed => Token::TextBright,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(format!(" {leave}"), theme::fg_bold(back_ink))),
            back,
        );
        hits.push((back, WorkspaceHit::LeaveFocus));
        frame.render_widget(
            Paragraph::new(Span::styled(
                divider.to_owned(),
                theme::fg(Token::SurfaceHover),
            )),
            Rect::new(back.right() + 1, held.y, *divider_width, 1),
        );
        if *chip_width == 0 {
            return;
        }
        let rect = Rect::new(back.right() + 1 + divider_width + 1, held.y, *chip_width, 1);
        let ink = match chip_state(model, WorkspaceHit::OpenAgentMenu) {
            ChipState::Resting if *attention => Token::StateWarning,
            ChipState::Resting => Token::TextSecondary,
            _ => Token::TextBright,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(
                text::elide(chip, usize::from(*chip_width)),
                theme::fg(ink),
            )),
            rect,
        );
        hits.push((rect, WorkspaceHit::OpenAgentMenu));
    };

    // The header's right end goes down first — before a tab is measured,
    // let alone drawn — and that order is the whole arrangement. The
    // controls take the columns they need from the right edge inward, and
    // what they leave is the room the tab side then has: neither what the
    // workspace *says* nor how many shells are open can move something
    // the operator is about to *press*, and no tab can be laid over one.
    // A message takes whatever is left after both, ending in a divider
    // that keeps it apart from the controls.
    //
    // Three zones, in one order, reading left to right: what the work is
    // *doing* (the delivery notification), what it has *changed*, and
    // what can be *done* to it. Muted hairlines between them, because
    // they answer three different questions and a reader looking for one
    // of them should not have to sort the row out first. Each hairline
    // belongs to the zone on its left and goes when that zone does, so
    // the strip never draws a divider with nothing on one side of it.
    let mut trailing_right = inner.right();
    let mut surfaces_left: Option<u16> = None;
    // Everything at this end is about a project, and a project is what an
    // agent works in: a shell of the space belongs to none, wherever it
    // stands, so with one in front the end of the strip is empty.
    let agent_context = model.agent_directory_in_front().is_some();
    // The agent's own door, at the strip's edge and apart from the
    // surfaces: those are about the checkout in front, this is about the
    // agent as a whole — its prompts, and its project's settings, plugins,
    // memory and worktrees.
    if agent_context {
        // A quiet "more" rather than a labelled button: it is always there
        // and rarely the errand, so it does not compete with the surfaces
        // for the eye. At rest it stands on the surfaces' own ground, so it
        // reads as a region the size it is lit at rather than a glyph
        // floating off the hairline; open, it is lit the way a surface's
        // button is; under the pointer, the hover ground.
        //
        // It takes the strip's right padding, so its ground reaches the
        // edge.
        let label = format!(" {} ", theme::glyph(Symbol::MarkMore));
        let width = Span::raw(label.as_str()).width() as u16;
        let right = area.right().min(trailing_right + 1);
        let rect = Rect::new(right.saturating_sub(width), inner.y, width, 1);
        let style = match chip_state(model, WorkspaceHit::OpenOverview) {
            _ if model.space_overview.is_some() => {
                theme::fg(Token::SurfaceBackground).bg(theme::color(Token::TextBright))
            }
            ChipState::Resting => {
                theme::fg(Token::TextMuted).bg(theme::color(Token::SurfaceRaised))
            }
            _ => theme::fg(Token::TextBright).bg(theme::color(Token::SurfaceHover)),
        };
        frame.render_widget(Paragraph::new(Span::styled(label, style)), rect);
        hits.push((rect, WorkspaceHit::OpenOverview));
        // Its own ground sets it apart from the surfaces, which are about
        // the checkout in front rather than the space: one column of air
        // between the two, and no hairline, which beside two grounds read
        // as a third thing.
        trailing_right = ZoneEdge::Filled.left_of(rect.x);
    }

    // ── actions ────────────────────────────────────────────────────────
    // The extensions are one group of buttons, not chips with air
    // between them: each puts its surface where the pane is — the
    // same kind of errand — and one continuous ground says that, where
    // detached chips read as unrelated controls.
    //
    // All are always there — a checkout always has a shape, files and
    // an answer to what it intends, even when that answer is "no layout"
    // — which is what lets them be the fixed set the eye learns, with
    // every zone that comes and goes sitting to the left of them. The one
    // exception is the operator's own: an extension switched off takes
    // its button with it, and all three off take the group.
    //
    // No bold: words side by side at the same weight read as one
    // strip of controls, and bold made each of them claim the row on its
    // own. The pair of glyphs at the tab side's end is the other way
    // round, and says why in its own place.
    if agent_context {
        // The one standing in the pane wears the strip's one highlight —
        // the pane shows one thing, so the strip lights one thing, and
        // while a surface is up that is its button, not the tab it
        // covers. Said by the ground, not by the word's hue or weight.
        // In the order a change is read: what it intends, what it was
        // described as, and what it is.
        // UZE's own surfaces only: an extension's views and drawers have their
        // doors in the bar under the agent area (`render_bar`), so nothing
        // an extension adds reads as part of the product.
        let built_in = [
            (
                spec::CATALOG.id,
                WorkspaceHit::OpenSpec,
                Symbol::Spec,
                "spec",
                model.showing(spec::CATALOG.id),
            ),
            (
                architect::CATALOG.id,
                WorkspaceHit::OpenArchitect,
                Symbol::Architect,
                // Short, as the other two are: three errands in one group,
                // and the strip's room is the tabs' before it is the
                // buttons'.
                "arch",
                model.showing(architect::CATALOG.id),
            ),
            (
                code::CATALOG.id,
                WorkspaceHit::OpenFiles,
                Symbol::Code,
                "code",
                model.showing(uze_extensions::code::CATALOG.id),
            ),
        ]
        .into_iter()
        .filter(|(extension, ..)| model.offers_extension(extension))
        .map(|(_, hit, symbol, name, open)| GroupButton {
            hit,
            label: surface_label(symbol, name),
            hue: theme::color(Token::TextSecondary),
            strong: false,
            lit: open,
            switch: true,
        });
        let buttons: Vec<GroupButton> = built_in.collect();
        if !buttons.is_empty() {
            let width = group_width(&buttons);
            let rect = Rect::new(trailing_right.saturating_sub(width), inner.y, width, 1);
            let (spans, group_hits) =
                button_group(model, &buttons, Token::SurfaceRaised, (rect.x, rect.y));
            hits.extend(group_hits);
            frame.render_widget(Paragraph::new(Line::from(spans)), rect);
            trailing_right = ZoneEdge::Filled.left_of(rect.x);
            surfaces_left = Some(rect.x);
        }
    }

    // ── git changes ────────────────────────────────────────────────────
    // What changed, in the two numbers and nothing else — its own zone
    // and never a ground of its own. There are two extensions, so there
    // are two dedicated buttons; a third filled thing beside them read as
    // a third surface to open rather than as a count of the work sitting
    // next to the ways in, and a plate sliding in under the pointer put
    // the button back the moment anyone went near it.
    //
    // It is still a door, and the hue is what says so: the counts sit at
    // their muted strength and come up to full under the pointer. The
    // colour is the badge's whole message — green is additions, red is
    // deletions — so it cannot be given up at rest the way a grey label
    // could; holding it back and letting the pointer restore it says
    // "this answers you" without anything being drawn.
    //
    // Only there when the checkout has changes against its target: a clean
    // checkout has nothing to review, so no door (its key still opens it).
    // What it says is the review's own answer (`door_badge`): the counts
    // against the target.
    //
    // What the checkout owes its upstream shares the zone, left of the
    // counts: it is the same checkout's git state. What a pull would bring
    // is the pull itself, as an editor's sync count is; what a push would
    // send is only reported.
    let badge = agent_context.then(|| model.review_door_badge()).flatten();
    let upstream = model
        .focused_cwd()
        .filter(|_| agent_context)
        .and_then(|cwd| upstream_sync(model, &cwd));
    // No hairline against the surfaces: their group stands on a ground of
    // its own, and a rule beside a filled edge says it again. The counts'
    // own inset is the air between them.
    if (badge.is_some() || upstream.is_some())
        && let Some(edge) = surfaces_left
    {
        trailing_right = edge;
    }
    if let Some(badge) = &badge {
        let hit = WorkspaceHit::OpenChanges;
        let full = model.showing(uze_extensions::review::CATALOG.id)
            || !matches!(chip_state(model, hit), ChipState::Resting);
        let mut spans = vec![Span::raw(" ")];
        for span in &badge.spans {
            let token = crate::ui::extension_view::token(span.role);
            let colour = if full {
                theme::color(token)
            } else {
                theme::color(held_back(token))
            };
            spans.push(Span::styled(span.text.clone(), Style::default().fg(colour)));
        }
        spans.push(Span::raw(" "));
        let width = spans.iter().map(Span::width).sum::<usize>() as u16;
        let rect = Rect::new(trailing_right.saturating_sub(width), inner.y, width, 1);
        frame.render_widget(Paragraph::new(Line::from(spans)), rect);
        hits.push((rect, hit));
        trailing_right = if upstream.is_none() {
            ZoneEdge::Bare.left_of(rect.x)
        } else {
            rect.x
        };
    }
    if let Some(upstream) = upstream {
        let pulling = model.remembered.pull_pending;
        let pull_hue = if model.hovered == Some(WorkspaceHit::PullTarget) && !pulling {
            theme::lifted(Token::StateDanger)
        } else {
            theme::color(Token::StateDanger)
        };
        let count = |arrow: Symbol, count: usize, style: Style| {
            (count > 0).then(|| Span::styled(format!("{}{count}", theme::glyph(arrow)), style))
        };
        let pull = count(
            Symbol::SyncBehind,
            upstream.pull,
            Style::default().fg(pull_hue),
        );
        let push = count(
            Symbol::SyncAhead,
            upstream.push,
            theme::fg(Token::StateSuccess),
        );
        let pull_width = pull.as_ref().map_or(0, |span| span.width() as u16);
        let sync: Vec<Span> = pull.into_iter().chain(push).collect();
        // Two readings of numbers side by side (`↓9 +17 -7`) read as one,
        // so a separator stands between them; the changes' own inset is
        // the space after it.
        let trailing = if badge.is_some() {
            Span::styled(
                theme::glyph(Symbol::HintSeparator).trim_end().to_owned(),
                theme::fg(Token::TextFaint),
            )
        } else {
            Span::raw(" ")
        };
        let line = Line::from([vec![Span::raw(" ")], sync, vec![trailing]].concat());
        let width = line.width() as u16;
        let rect = Rect::new(trailing_right.saturating_sub(width), inner.y, width, 1);
        frame.render_widget(Paragraph::new(line), rect);
        if pull_width > 0 && !pulling {
            hits.push((
                Rect::new(rect.x + 1, rect.y, pull_width, 1),
                WorkspaceHit::PullTarget,
            ));
        }
        trailing_right = ZoneEdge::Bare.left_of(rect.x);
    }

    // ── small notifications ────────────────────────────────────────────
    // Where the work stands, as a status on no ground: a report in its
    // state's muted hue, or an action in the full hue, in bold. Ready work
    // is always an action, and a click on it delivers, as the deliver key
    // does; any other state is one when the project declares an
    // instruction for it, and a click sends that instruction.
    //
    // Only what UZE cut. An agent in the project's own root is on the
    // operator's branch, and what happens to it is theirs to ask for. Its
    // state is still drawn in the sidebar — where the work stands is a
    // fact either way — but this zone is about work UZE isolated.
    if let Some(tab) = model.selected_tab()
        && let Some(task) = model.tab_task(tab)
        && task.isolated
        && let state = model.drawn_state(task)
        && let Some((text, hue)) = status_notification(task, &state, model.tick)
    {
        trailing_right = render_zone_hairline(frame, inner, trailing_right, ZoneEdge::Bare);
        let answered = model.status_answer(task).is_some();
        let hit = if answered {
            WorkspaceHit::StatusAction(tab)
        } else {
            WorkspaceHit::StatusReport(tab)
        };
        let kind = match answered {
            true => StatusKind::Action {
                hovered: model.hovered == Some(hit),
            },
            false => StatusKind::Report,
        };
        let status = Status::new(&text, hue, theme::muted(hue), kind);
        let rect = status.rect_ending_at(trailing_right, inner.y);
        status.render(frame, rect);
        hits.push((rect, hit));
        trailing_right = ZoneEdge::Bare.left_of(rect.x);
    }

    // Where the tab side must stop. The controls at the right end are
    // laid out before a single tab is drawn, so the strip's own buttons
    // can never end up under one of them: a strip too narrow for both
    // loses a tab's tail, which the strip can scroll back to, rather than
    // the button that makes the next tab, which nothing else offers.
    let limit = trailing_right;
    match leading {
        LeadingSlot::AgentTabs => {
            let slot = Rect::new(inner.x, inner.y, limit.saturating_sub(inner.x), 1);
            render_agent_tabs(frame, slot, model, identities, session, hits);
            // Over the tabs' tail, as it always was: a message takes the
            // room the actions left, whatever the tabs had put there.
            render_notice_chip(frame, model, inner, trailing_right);
            draw_lead(frame, hits);
            slot
        }
        // Here the message goes first and the slot ends where it begins,
        // because the surface's navigation is drawn into it afterwards.
        LeadingSlot::Surface => {
            let notice_left = render_notice_chip(frame, model, inner, trailing_right);
            draw_lead(frame, hits);
            Rect::new(inner.x, inner.y, notice_left.saturating_sub(inner.x), 1)
        }
    }
}

/// The leading slot with no surface open: the selected agent, the shells
/// opened beside it, and a "+" for another, in `slot`.
fn render_agent_tabs(
    frame: &mut ratatui::Frame<'_>,
    slot: Rect,
    model: &WorkspaceModel,
    identities: &[AgentIdentity],
    session: &Session,
    hits: &mut Vec<(Rect, WorkspaceHit)>,
) {
    let limit = slot.right();
    // Scoped to the selected space — switching spaces (sidebar) switches
    // which shells this strip shows, the actual "don't mix projects"
    // payoff of spaces existing at all.
    let space = session.selected_space();
    // …and, within it, to one context: the agent in front of the person
    // followed by the shells opened alongside it, never another agent's.
    // A `None` context is the space's own — its bootstrap shell and
    // anything opened with no agent selected.
    let context = context_agent(model, identities);
    let strip = strip_tabs(space, context, identities);
    // Closability is a per-space rule (the server refuses a removal that
    // would empty a space — see `Session::remove_tab`), so it's judged
    // against every tab in the selected space, not just the ones this
    // strip goes on to show. A close that would take the last of them
    // still goes through: `close_tab_keeping_a_shell` opens the space's
    // replacement first.
    let can_close = space.tabs.len() > 1;
    let mut spans = Vec::new();
    let mut x = slot.x;
    let strip_len = strip.len();
    // Where to draw the drag's insertion indicator, if anywhere — captured
    // during the loop below but drawn only after `spans`' one accumulated
    // `Line` covering the whole strip is painted, since that single later
    // render would otherwise cover over a bar drawn mid-loop (unlike the
    // sidebar's per-row renders, every chip here shares that one `Line`).
    let mut drop_indicator: Option<Rect> = None;
    for (strip_index, tab) in strip.into_iter().enumerate() {
        if x >= limit {
            break;
        }
        let is_last = strip_index + 1 == strip_len;
        let is_agent = Some(tab.id) == context;
        let selected = tab.id == space.selected_tab;
        let marker_fg = if selected {
            theme::color(Token::Accent)
        } else {
            theme::color(Token::TextFaint)
        };
        let label_style = if selected {
            Style::default()
                .fg(theme::color(Token::TextBright))
                .add_modifier(Modifier::BOLD)
        } else {
            theme::fg(Token::TextInactive)
        };
        // A shell running a program says so in the success hue, selected
        // or not: the accent already means "you are here", and the star is
        // the agents' alone. One whose program ended out of sight keeps a
        // check until it is looked at, the way an agent's turn does.
        let running = !is_agent && !tab.pane.runs_a_shell();
        let finished = !is_agent && !running && model.finished_out_of_sight(tab.pane.id);
        let marker = Span::styled(
            // The agent leading the strip wears the same mark the button
            // that creates one does, so the first chip reads as the agent
            // this context is about rather than another shell.
            format!(
                "{} ",
                theme::glyph(if is_agent {
                    Symbol::MarkSparkle
                } else if running {
                    Symbol::StatusRunning
                } else if finished {
                    Symbol::StatusCompleted
                } else if selected {
                    Symbol::StatusSelected
                } else {
                    Symbol::StatusIdle
                })
            ),
            Style::default().fg(if running || finished {
                theme::color(Token::StateSuccess)
            } else if is_agent && !selected {
                theme::color(Token::TextInactive)
            } else {
                marker_fg
            }),
        );
        let renaming_this = model
            .renaming
            .as_ref()
            .filter(|(target, _)| *target == RenameTarget::Tab(tab.id))
            .map(|(_, buffer)| buffer);
        let tab_label = match renaming_this {
            Some(buffer) => rename_spans(buffer),
            // One name per agent across the whole frame: the tab's own
            // label, which is what the sidebar draws and what renaming
            // edits. A working agent's task carries a label of its own
            // (the prompt's slug, or the bare task identifier when it has
            // no prompt) — showing that here left the same agent reading
            // as "engineer" in the sidebar and "gic3jz" up top. A shell
            // nobody named reads as what it runs (see `strip_label`).
            None => vec![Span::styled(strip_label(tab).to_owned(), label_style)],
        };
        // An agent is never closed by a stray click — that stays a
        // right-click and a confirmation in the sidebar (see `ContextMenu`),
        // the same rule that keeps the sidebar's own agent rows unclosable.
        let show_close = renaming_this.is_none() && can_close && !is_agent;
        let close_width = theme::width(Symbol::MarkClose);
        // In the focused layout the agent in front is also where the menu
        // of agents opens from: a chevron at its end says so.
        let menu_mark = is_agent && model.focus && renaming_this.is_none();
        let menu_width = theme::width(Symbol::Dropdown);
        let content_width = marker.width() as u16
            + tab_label.iter().map(Span::width).sum::<usize>() as u16
            + if show_close { 1 + close_width } else { 0 }
            + if menu_mark { 1 + menu_width } else { 0 };
        // 1 column of padding on each side, reserved whether or not this
        // tab is selected — only the theme::color(Token::SurfaceRaised) fill toggles with
        // `selected`, never the width. Sizing the chip itself to
        // `selected` used to mean every tab shifted horizontally the
        // moment selection moved past it, reading as the whole strip
        // "resizing" on every tab switch instead of just recoloring.
        let chip_start = x;
        let chip_width = content_width + 2 * chip::PAD;

        let mut chip = vec![Span::raw(" ")];
        chip.push(marker);
        chip.extend(tab_label);
        if show_close {
            chip.push(Span::raw(" "));
            chip.push(Span::styled(
                theme::glyph(Symbol::MarkClose),
                theme::fg(widget::mark::close_tone(chip_state(
                    model,
                    WorkspaceHit::CloseTab(tab.id),
                ))),
            ));
            hits.push((
                Rect::new(
                    chip_start + chip::PAD + content_width - close_width,
                    slot.y,
                    close_width,
                    1,
                ),
                WorkspaceHit::CloseTab(tab.id),
            ));
        }
        if menu_mark {
            let ink = match chip_state(model, WorkspaceHit::OpenAgentMenu) {
                ChipState::Resting if !model.menu_open => Token::TextMuted,
                _ => Token::TextBright,
            };
            chip.push(Span::raw(" "));
            chip.push(Span::styled(
                theme::glyph(Symbol::Dropdown),
                theme::fg_bold(ink),
            ));
            hits.push((
                Rect::new(
                    chip_start + chip::PAD + content_width - menu_width,
                    slot.y,
                    menu_width,
                    1,
                ),
                WorkspaceHit::OpenAgentMenu,
            ));
        }
        chip.push(Span::raw(" "));
        // A tab is a control too, and the pointer says so — one shade
        // under the selected chip's own fill, so hovering an unselected
        // tab never reads as having already switched to it.
        if selected {
            row::pad_to(&mut chip, chip_width, theme::color(Token::SurfaceRaised));
        } else if model.hovered == Some(WorkspaceHit::SelectTab(tab.id)) {
            row::pad_to(
                &mut chip,
                chip_width,
                theme::color(Token::SurfaceRaisedSubtle),
            );
        }
        hits.push((
            Rect::new(chip_start, slot.y, chip_width, 1),
            WorkspaceHit::SelectTab(tab.id),
        ));
        // Same convention as the sidebar's own indicator two functions
        // away: an accent bar on the target chip's own leading column —
        // dropping at the end of the strip lands the bar on the last
        // chip too, not on a slot past it.
        if model.dragging_tab.is_some_and(|dragging| {
            dragging.is_pending_drop_row(TabDragGroup::Strip(space.id, context), tab.id, is_last)
        }) {
            drop_indicator = Some(Rect::new(chip_start, slot.y, 1, 1));
        }
        spans.extend(chip);
        // Just 1 column between chips, not 3 — each chip already reserves
        // its own 1-column pad on both sides (see `PAD` above), so a full
        // 3-column gap on top of that read as too much air once every tab
        // carried that padding, not just the selected one.
        spans.push(Span::raw(" "));
        x += chip_width + 1;
        // A "/" closes the agent leading the strip off from the shells
        // opened beside it, and from the "+" that opens another: two kinds
        // of tab, and without it the gap after the agent read as just
        // another gap between shells. No leading space — the chip's own
        // trailing gap is one — so it sits one column off either side.
        // `TextFaint`, the hue of the zone hairlines on this same backdrop:
        // a separator is not text, and the brighter `TextMuted` made it
        // read as one more word in the strip.
        if is_agent && x < limit {
            spans.push(Span::styled("/", theme::fg(Token::TextFaint)));
            spans.push(Span::raw(" "));
            x += 2;
        }
    }
    // A bold "+" creates a new shell tab directly. It stays neutral, just
    // bolder, being the plain action; a new agent is asked for on its
    // space's header in the sidebar (see `push_trailing_controls`), which
    // is where the space it lands in is named.
    //
    // `SurfaceRaisedBright` backs it where the actions take the plain
    // `SurfaceRaised`: a bare glyph has no word's weight carrying it, and
    // at the plain strength it reads as barely there.
    let buttons = [GroupButton {
        hit: WorkspaceHit::NewTab,
        label: "+".to_owned(),
        hue: theme::color(Token::TextInactive),
        strong: true,
        lit: false,
        switch: false,
    }];
    if x + group_width(&buttons) <= limit {
        let (actions, group_hits) =
            button_group(model, &buttons, Token::SurfaceRaisedBright, (x, slot.y));
        hits.extend(group_hits);
        spans.extend(actions);
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)),
        Rect::new(slot.x, slot.y, slot.width, slot.height),
    );
    if let Some(rect) = drop_indicator {
        frame.render_widget(
            Paragraph::new(theme::glyph(Symbol::BarThick)).style(theme::fg(Token::Accent)),
            rect,
        );
    }
}

/// A surface chip's label: the word, and the glyph standing for it in a
/// glyph set that actually carries one.
///
/// Two of the three shipped sets deliberately carry none. A surface is an
/// idea — the code of a checkout, the shape of a project, what changed —
/// and plain Unicode has no sign for any of them, so what a set without
/// icons can offer is a box or an arrow that means nothing here. The word
/// already says it; the glyph joins it only where there is a real one.
pub(super) fn surface_label(symbol: Symbol, name: &str) -> String {
    match theme::glyph(symbol) {
        glyph if glyph.is_empty() => name.to_string(),
        glyph => format!("{glyph} {name}"),
    }
}

/// One member of a button group: what a click on it means, the label it
/// wears, and the hue that label takes.
pub(super) struct GroupButton {
    pub(super) hit: WorkspaceHit,
    pub(super) label: String,
    pub(super) hue: Color,
    /// Bold, for a member whose label is a bare glyph. A word carries
    /// itself at any weight; a lone "+" on a lifted fill reads as barely
    /// there beside one.
    pub(super) strong: bool,
    /// Standing in the pane: the strip's one highlight, filled.
    pub(super) lit: bool,
    /// A switch rather than a push: pressing it lights it or puts it out,
    /// and that change is its answer. The press flash on top of it drew a
    /// third look between the two — lit, then the flash, then unlit.
    pub(super) switch: bool,
}

/// The columns one member of a group claims: its label, and the air each
/// side of it that is as much of the control as the label is.
pub(super) fn group_member_width(label: &str) -> u16 {
    text::laid_out(label) as u16 + 2 * chip::PAD
}

pub(super) fn group_width(buttons: &[GroupButton]) -> u16 {
    buttons
        .iter()
        .map(|button| group_member_width(&button.label))
        .sum()
}

/// A group of buttons: one continuous ground, the members meeting on
/// their own padding, each answering the pointer alone — so what lifts
/// under it is exactly what a click lands on.
///
/// Nothing is drawn between them. A divider glyph inside a group is a
/// column belonging to no member, and a group like this is only ever one
/// ground or another: the moment one member is hovered, that orphan
/// column keeps the resting fill and the seam reads as a sliver of a
/// third thing wedged between two buttons. With nothing there, the
/// members meet on their padding and the boundary *is* where the fill
/// changes — visible exactly when there is something to see, and nowhere
/// at rest. A drawn divider belongs on the flat backdrop (the zone
/// hairlines, the "/" after the agent tab), where there is no fill for
/// it to disagree with.
///
/// `resting` is the group's own fill, which is the one thing that differs
/// between the two groups on this strip: a pair of bare glyphs needs a
/// brighter one than a pair of words, having no weight or hue of its own
/// otherwise carrying it. Hover and press are the skins every other
/// control in this row wears.
///
/// It answers with spans and rects rather than drawing, because the two
/// callers place a group differently: one lays it at the strip's right
/// end in a rect of its own, the other appends it to the single line the
/// tab side is already building.
///
/// Local to the workspace's two strips (the tab strip and the bar under
/// the agent area), not in `src/ui/widget/`: both are this screen's, drawn
/// by the same module.
pub(super) fn button_group(
    model: &WorkspaceModel,
    buttons: &[GroupButton],
    resting: Token,
    origin: (u16, u16),
) -> (Vec<Span<'static>>, Vec<(Rect, WorkspaceHit)>) {
    let (mut x, y) = origin;
    let mut spans = Vec::new();
    let mut hits = Vec::new();
    for button in buttons {
        let (hue, ground) = match chip_state(model, button.hit) {
            // Filled with the brightest ink and written in the backdrop,
            // the way a strong button is: a lit member is the one thing
            // on the strip that must be found at a glance, and a shade
            // over its neighbour's plate was not enough to find it. It
            // stays lit under the pointer — it is already the answer.
            _ if button.lit => (
                theme::color(Token::SurfaceBackground),
                theme::color(Token::TextBright),
            ),
            ChipState::Resting => (button.hue, theme::color(resting)),
            ChipState::Pressed if button.switch => ChipState::Hovered.skin(button.hue),
            other => other.skin(button.hue),
        };
        let mut label = Style::default().fg(hue).bg(ground);
        if button.strong {
            label = label.add_modifier(Modifier::BOLD);
        }
        let taken = group_member_width(&button.label);
        spans.push(Span::styled(" ", Style::default().bg(ground)));
        spans.push(Span::styled(button.label.clone(), label));
        spans.push(Span::styled(" ", Style::default().bg(ground)));
        hits.push((Rect::new(x, y, taken, 1), button.hit));
        x += taken;
    }
    (spans, hits)
}

/// Whether a zone's edge is a filled surface or bare text on the strip's
/// own backdrop.
///
/// It decides one column, and that column is the whole of the alignment.
/// A filled chip's padding belongs to the control — it is lit, hovered
/// and clicked with the glyphs — so the air beside a hairline has to be a
/// column of its own. Bare text's padding *is* that air already, and
/// adding a second column put the hairline one off centre between two
/// zones: two blank columns against the unfilled side, one against the
/// filled one.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum ZoneEdge {
    Filled,
    Bare,
}

impl ZoneEdge {
    /// Where the next thing to the left may end, given this zone starts at
    /// `x`.
    pub(super) fn left_of(self, x: u16) -> u16 {
        match self {
            Self::Filled => x.saturating_sub(1),
            Self::Bare => x,
        }
    }
}

/// The hairline between two zones of the strip's right end, drawn ending
/// at `right` and answering with the column the zone to its left may end
/// at — which `next` decides, since that zone's own edge is what the air
/// beside the mark is measured against.
///
/// On the plain backdrop, where a drawn divider has no fill to disagree
/// with, and in the faintest text hue there is: it separates two things
/// that are already far apart in meaning, so it has only to be found when
/// looked for, never read. It sits outside every rect a pointer can land
/// on, and a zone draws its own before itself, so a zone with nothing to
/// say takes its divider with it.
pub(super) fn render_zone_hairline(
    frame: &mut ratatui::Frame<'_>,
    inner: Rect,
    right: u16,
    next: ZoneEdge,
) -> u16 {
    let divider = theme::glyph(Symbol::TreeColumnDivider);
    let width = Span::raw(&divider).width() as u16;
    let rect = Rect::new(right.saturating_sub(width), inner.y, width, 1);
    frame.render_widget(
        Paragraph::new(Span::styled(divider, theme::fg(Token::TextFaint))),
        rect,
    );
    next.left_of(rect.x)
}

/// How many columns the pointer's hint may take: a glance, never a line.
const STATUS_HINT_WIDTH: usize = 30;

/// What the status under the pointer means, said where the notice
/// stands. An action says what a click does: for ready work the key that
/// delivers it, which a click does too; otherwise which declared
/// instruction a click sends, by its key. A report says what its mark
/// stands for, since a mark and a number alone (`#259` and a glyph) leave
/// the reader to know the legend by heart.
///
/// The key and not the text: an instruction is a sentence, and the start
/// of one cut at a glance's width named nothing. Whoever declared it knows
/// what `on_publish` asks; the hint has only to say a click sends it.
fn status_hint(model: &WorkspaceModel) -> Option<String> {
    let tab = match model.hovered? {
        WorkspaceHit::StatusAction(tab) | WorkspaceHit::StatusReport(tab) => tab,
        WorkspaceHit::PullTarget => {
            let pull = model
                .focused_cwd()
                .and_then(|cwd| model.remembered.upstream_syncs.get(&evaluation_key(&cwd)))?
                .pull;
            return Some(format!("pull {pull} · fast-forward"));
        }
        _ => return None,
    };
    let task = model.tab_task(tab)?;
    match model.status_answer(task) {
        Some(StatusAnswer::Deliver) => {
            let chord = uze_keys::active()
                .chord_for(uze_keys::Action::DeliverTask, &[uze_keys::Scope::Workspace])?;
            Some(format!("deliver {chord}"))
        }
        Some(StatusAnswer::Send(moment)) => Some(format!("send {}", moment.key())),
        None => report_hint(task, &model.drawn_state(task)),
    }
}

/// What a status no click answers is reporting.
fn report_hint(task: &AgentView, state: &WorkStateView) -> Option<String> {
    Some(match state {
        WorkStateView::Published => "published · no request yet".to_owned(),
        WorkStateView::InReview => "in review · request open".to_owned(),
        WorkStateView::Integrating => "delivering".to_owned(),
        WorkStateView::Integrated => format!("delivered to {}", task.target),
        WorkStateView::Conflicted { .. } => "rebase paused".to_owned(),
        WorkStateView::GateFailed => "checks failed".to_owned(),
        _ => return None,
    })
}

/// The hint, in place of the notice while the pointer asks. Bounded, cut
/// with an ellipsis, and dropped rather than squeezed: with no room for it
/// whole nothing is drawn, and no control moves either way.
fn render_status_hint(
    frame: &mut ratatui::Frame<'_>,
    inner: Rect,
    actions_left: u16,
    hint: &str,
) -> u16 {
    let line = Line::from(vec![
        Span::raw(" "),
        Span::styled(
            text::elide(hint, STATUS_HINT_WIDTH),
            theme::fg(Token::TextSecondary),
        ),
        // A dot, not the zones' hairline: the hint is about the status
        // beside it, and a hairline would set it apart as a zone of its
        // own, one more vertical rule in a row already divided by them.
        Span::raw(" "),
        Span::styled(theme::glyph(Symbol::MarkDot), theme::fg(Token::TextFaint)),
        Span::raw(" "),
    ]);
    let width = line.width() as u16;
    let room = actions_left.saturating_sub(inner.x);
    if width > room {
        return actions_left;
    }
    let rect = Rect::new(actions_left - width, inner.y, width, 1);
    frame.render_widget(Paragraph::new(line), rect);
    rect.x
}

/// Everything the workspace has to say, in the one place it says it: the
/// header's own row, left of the actions and divided from them, where the
/// operator's eye already is. Nothing here is clickable and nothing here
/// moves a button — the actions were laid out before this was, and this
/// only takes the room they left.
///
/// Answers with where it begins, which is where the leading slot ends.
pub(super) fn render_notice_chip(
    frame: &mut ratatui::Frame<'_>,
    model: &WorkspaceModel,
    inner: Rect,
    actions_left: u16,
) -> u16 {
    if let Some(hint) = status_hint(model) {
        return render_status_hint(frame, inner, actions_left, &hint);
    }
    let Some(chip) = model.notice_chip() else {
        return actions_left;
    };
    let spans = vec![
        Span::raw(" "),
        // Work still running says so by moving, which is what buys the
        // words the right to be two: "delivering", not "delivering every
        // ready task…".
        Span::styled(
            match chip.busy {
                true => format!("{} ", agent_activity_frame(model.tick)),
                false => String::new(),
            },
            theme::fg(Token::Accent),
        ),
        Span::styled(
            chip.text,
            Style::default()
                .fg(theme::color(Token::TextBright))
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        // The zone divider, in the same hue and on the same plain backdrop
        // as every other hairline between the header's zones.
        // No filled chip behind any of this: a message is not a control,
        // and the raised surface is what made it read as one.
        Span::styled(
            theme::glyph(Symbol::TreeColumnDivider),
            theme::fg(Token::TextFaint),
        ),
    ];
    // Never past the strip's left edge: what does not fit is this
    // message's own tail, clipped by its rect, not the tabs beside it.
    let Some(room) = actions_left.checked_sub(inner.x).filter(|room| *room > 0) else {
        return actions_left;
    };
    let width = (spans.iter().map(Span::width).sum::<usize>() as u16).min(room);
    let rect = Rect::new(actions_left.saturating_sub(width), inner.y, width, 1);
    frame.render_widget(Paragraph::new(Line::from(spans)), rect);
    rect.x
}

/// A state hue held back to its resting strength.
fn held_back(token: Token) -> Token {
    match token {
        Token::StateSuccess => Token::StateSuccessMuted,
        Token::StateDanger => Token::StateDangerMuted,
        Token::StateWarning => Token::StateWarningMuted,
        other => other,
    }
}

#[cfg(test)]
mod activity_frame_tests {
    use super::*;

    #[test]
    fn a_working_agent_changes_frame_on_every_tick() {
        for tick in 0..100 {
            assert_ne!(
                agent_activity_frame(tick),
                agent_activity_frame(tick + 1),
                "tick {tick} rests on its frame"
            );
        }
    }
}
