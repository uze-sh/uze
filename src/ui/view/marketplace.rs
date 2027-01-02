//! TUI view — the Marketplace route: what can be had for this machine and
//! what runs here, as one catalogue.
//!
//! A menu of kinds and, under `from`, of marketplaces; the cards of the kind
//! chosen, a marketplace's under its heading; and a drawer describing what
//! the keyboard is on, ending in what can be done about it. Nothing folds: a
//! plugin's resources are read in the drawer, and an extension is installed,
//! allowed and switched there too.

mod drawer;
mod extension;
mod market;
mod places;
mod plugin;
pub(crate) mod preferences;
mod preview;

use ratatui::{
    layout::Rect,
    style::Modifier,
    text::{Line, Span},
    widgets::Paragraph,
};
use uze_application::application::MarketplaceSummary;

use super::bands::{Band, Bands};
use super::catalog::{self, Badge, render_card};
use super::plural;
use crate::ui::content_area;
use crate::ui::hit::Hit;
use crate::ui::marketplace::{Entry, MenuRow, Pane, Shown};
use crate::ui::model::{Focus, ResizablePanel, Route, TuiModel};
use crate::ui::theme::{self, Symbol, Token};
use crate::ui::widget::{
    RowState,
    field::SEARCH_LEAD,
    hint::Hints,
    message, screen_header,
    segmented::{Segment, segmented},
    side_menu, text,
};

/// Below this many columns the drawer goes and the cards take the width.
const NARROW: u16 = 64;
/// From this many, the menu stands beside the cards; under it, across the top.
const MENU_BESIDE: u16 = 130;
const PAD: u16 = crate::ui::CONTENT_INSET_LEFT;

pub(crate) fn render_marketplace(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    model: &TuiModel,
    hits: &mut Vec<(Rect, Hit)>,
) {
    let content = content_area(area);
    let drawer_width = if area.width < NARROW {
        0
    } else {
        super::drawer_width(ResizablePanel::Drawer, model, content)
    };
    let left = Rect::new(
        area.x + PAD,
        area.y,
        (content.right() - drawer_width).saturating_sub(area.x + 2 * PAD),
        area.height,
    );
    let listed = model.listed();
    let window = render_left(frame, left, area.width >= MENU_BESIDE, model, &listed, hits);
    if drawer_width > 0 {
        let inner = super::drawer(frame, content, ResizablePanel::Drawer, model, hits);
        drawer::render(frame, inner, model, hits);
        if let Some((list, window)) = window {
            super::scrollbar_on_drawer_rule(frame, content, model, list, window, hits, None);
        }
    }
}

/// The cards' area, and its window for a scrollbar: the rows in sight, all
/// of them, and the first.
type CardsWindow = (Rect, (usize, usize, usize));

fn render_left(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    menu_beside: bool,
    model: &TuiModel,
    listed: &[Entry<'_>],
    hits: &mut Vec<(Rect, Hit)>,
) -> Option<CardsWindow> {
    let mut rows = crate::ui::Rows::over(area);
    render_header(frame, rows.next(1)?, model, hits);
    rows.gap();
    let top = rows.next(1)?.y;
    let body = Rect::new(area.x, top, area.width, area.bottom() - top);
    let cards = if menu_beside {
        let menu = Rect {
            width: side_menu::WIDTH.min(body.width),
            ..body
        };
        render_menu(frame, menu, model, hits);
        let x = menu.right() + side_menu::GAP;
        Rect {
            x,
            width: body.right().saturating_sub(x),
            ..body
        }
    } else {
        let taken = render_menu_across(frame, body, model, hits) + 1;
        Rect {
            y: body.y + taken,
            height: body.height.saturating_sub(taken),
            ..body
        }
    };
    let mut rows = crate::ui::Rows::over(cards);
    render_narrowing(frame, &mut rows, model, hits)?;
    rows.gap();
    let top = rows.next(1)?.y;
    let cards = Rect::new(cards.x, top, cards.width, cards.bottom() - top);
    if listed.is_empty() {
        let (title, hint) = empty_message(model);
        message::render_message(
            frame,
            cards,
            &title,
            hint.as_deref(),
            theme::color(Token::TextMuted),
        );
        return None;
    }
    Some((cards, render_cards(frame, cards, model, listed, hits)))
}

/// The screen's name and what it holds, and what registers another
/// marketplace: the one offer here that is about no card.
fn render_header(
    frame: &mut ratatui::Frame<'_>,
    rect: Rect,
    model: &TuiModel,
    hits: &mut Vec<(Rect, Hit)>,
) {
    let scopes = model.scopes();
    let offer = Hints::new(&scopes)
        .key(uze_keys::Action::AddMarketplace)
        .hovered(model.hovered_offer);
    let note = Span::styled(
        counted(model.markets().len(), "marketplace"),
        theme::fg(Token::TextMuted),
    );
    let heading = screen_header::inline(frame, rect, Route::Marketplace.label(), note, Some(offer));
    hits.extend(model.hint_targets(heading.offers));
}

/// A row of the menu as both of its shapes draw it: its word, how many it
/// lists, and how many of those have an update.
struct Choice {
    row: MenuRow,
    label: String,
    count: usize,
    updates: usize,
}

fn choices(model: &TuiModel) -> Vec<Choice> {
    let entries = model.entries(model.market().kind);
    let choice = |row: MenuRow, label: &str, entries: &[Entry<'_>]| Choice {
        row,
        label: label.to_owned(),
        count: entries.len(),
        updates: entries.iter().filter(|entry| entry.behind()).count(),
    };
    model
        .menu_rows()
        .into_iter()
        .map(|row| match &row {
            MenuRow::Kind(kind) => choice(row.clone(), kind.label(), &model.entries(*kind)),
            MenuRow::From(None) => choice(row, "all", &entries),
            MenuRow::From(Some(market)) => {
                let theirs: Vec<Entry<'_>> = entries
                    .iter()
                    .filter(|entry| entry.market() == market)
                    .copied()
                    .collect();
                choice(row.clone(), market, &theirs)
            }
        })
        .collect()
}

fn keys_on(model: &TuiModel, pane: Pane) -> bool {
    model.focus == Focus::Content && model.market().pane == pane
}

fn updates_mark(updates: usize) -> Option<Span<'static>> {
    (updates > 0).then(|| {
        Span::styled(
            format!("{} {updates}", theme::glyph(Symbol::ArrowUp)),
            theme::fg(Token::StateWarning),
        )
    })
}

fn render_menu(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    model: &TuiModel,
    hits: &mut Vec<(Rect, Hit)>,
) {
    let mut rows = crate::ui::Rows::over(area);
    let mut under_from = false;
    for choice in choices(model) {
        if !under_from && matches!(choice.row, MenuRow::From(_)) {
            under_from = true;
            rows.gap();
            if let Some(rect) = rows.next(1) {
                let mut heading = super::section_label("from");
                heading.spans.insert(0, Span::raw("  "));
                frame.render_widget(Paragraph::new(heading), rect);
            }
        }
        let Some(rect) = rows.next(1) else {
            return;
        };
        let hit = Hit::MarketMenu(choice.row.clone());
        let mut trailing = Vec::new();
        if let Some(mark) = updates_mark(choice.updates) {
            trailing.push(mark);
            trailing.push(Span::raw("  "));
        }
        trailing.push(Span::styled(
            choice.count.to_string(),
            theme::fg(Token::TextMuted),
        ));
        side_menu::render(
            frame,
            rect,
            side_menu::Choice {
                label: &choice.label,
                chosen: model.menu_chosen(&choice.row),
                empty: choice.count == 0,
                keys: keys_on(model, Pane::Menu) && model.market().cursor == choice.row,
                hovered: model.hovered.as_ref() == Some(&hit),
                trailing,
            },
        );
        hits.push((rect, hit));
    }
}

/// The menu where the cards need the width: its kinds on one row and its
/// marketplaces on the next, each running on to another when it is full.
/// Answers how many rows it took.
fn render_menu_across(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    model: &TuiModel,
    hits: &mut Vec<(Rect, Hit)>,
) -> u16 {
    const LEAD: &str = " from ";
    const GAP: u16 = 1;
    let mut at = (area.x, area.y);
    let mut under_from = false;
    for choice in choices(model) {
        if !under_from && matches!(choice.row, MenuRow::From(_)) {
            under_from = true;
            at = (area.x, at.1 + 1);
            if at.1 < area.bottom() {
                frame.render_widget(
                    Paragraph::new(Span::styled(LEAD, theme::fg(Token::TextDim))),
                    Rect::new(at.0, at.1, area.width, 1),
                );
            }
            at.0 += LEAD.len() as u16;
        }
        let hit = Hit::MarketMenu(choice.row.clone());
        let keys = keys_on(model, Pane::Menu) && model.market().cursor == choice.row;
        let chosen = model.menu_chosen(&choice.row);
        let label = text::elide(&choice.label, usize::from(area.width / 2));
        let mut spans = vec![
            Span::raw(" "),
            Span::styled(label, theme::fg(side_menu::tone(chosen, choice.count == 0))),
            Span::styled(format!(" {} ", choice.count), theme::fg(Token::TextMuted)),
        ];
        if let Some(mark) = updates_mark(choice.updates) {
            spans.extend([mark, Span::raw(" ")]);
        }
        let mut line = Line::from(spans);
        let width = line.width() as u16;
        if at.0 + width > area.right() && at.0 > area.x {
            at = (area.x, at.1 + 1);
        }
        if at.1 >= area.bottom() {
            break;
        }
        if let Some(ground) = side_menu::ground(chosen, keys, model.hovered.as_ref() == Some(&hit))
        {
            line = line.style(ratatui::style::Style::default().bg(theme::color(ground)));
        }
        let rect = Rect::new(at.0, at.1, width.min(area.right() - at.0), 1);
        frame.render_widget(Paragraph::new(line), rect);
        hits.push((rect, hit));
        at.0 += width + GAP;
    }
    at.1 + 1 - area.y
}

/// What narrows the cards: the search, and where they stand, beside it or,
/// where that would leave it no room to be read in, over it.
fn render_narrowing(
    frame: &mut ratatui::Frame<'_>,
    rows: &mut crate::ui::Rows,
    model: &TuiModel,
    hits: &mut Vec<(Rect, Hit)>,
) -> Option<()> {
    const GAP: u16 = 2;
    let rect = rows.next(1)?;
    let screen = model.market();
    let segments = Shown::ALL.map(|shown| Segment {
        label: shown.label(),
        target: Some(Hit::MarketShown(shown)),
        hovered: model.hovered == Some(Hit::MarketShown(shown)),
    });
    let open = Shown::ALL.iter().position(|shown| *shown == screen.shown);
    let (mut line, placed) = segmented(&segments, open.unwrap_or(0));
    if keys_on(model, Pane::Shown) {
        line =
            line.style(ratatui::style::Style::default().bg(theme::color(Token::SurfaceSelected)));
    }
    let placeholder = format!("filter {}…", screen.kind.label());
    let width = (line.width() as u16).min(rect.width);
    let readable = SEARCH_LEAD + text::columns(&placeholder);
    let beside = usize::from(rect.width) >= readable + usize::from(GAP + width);
    let (choice, search) = if beside {
        (
            Rect::new(rect.right() - width, rect.y, width, 1),
            Rect {
                width: rect.width - width - GAP,
                ..rect
            },
        )
    } else {
        (Rect { width, ..rect }, rows.next(1)?)
    };
    frame.render_widget(Paragraph::new(line), choice);
    for (x, width, hit) in placed {
        hits.push((Rect::new(choice.x + x, rect.y, width, 1), hit));
    }
    super::filter_box(
        frame,
        search,
        &screen.list.filter,
        &placeholder,
        model.filtering,
    );
    hits.push((search, Hit::FocusFilter));
    Some(())
}

/// What the cards' room says when nothing is listed.
fn empty_message(model: &TuiModel) -> (String, Option<String>) {
    let screen = model.market();
    let kind = screen.kind.label();
    if !screen.list.filter.trim().is_empty() {
        return (
            "Nothing matches".to_owned(),
            Some(format!("clear the filter to see all {kind}")),
        );
    }
    match screen.shown {
        _ if model.remembered.resolved_at.is_none() => {
            ("Reading the marketplaces".to_owned(), None)
        }
        Shown::Updates => ("Everything is up to date".to_owned(), None),
        Shown::Installed => (
            format!("No {kind} installed"),
            Some("choose all to see what you can install".to_owned()),
        ),
        Shown::All => (
            format!("No {kind}"),
            screen
                .from
                .as_ref()
                .map(|market| format!("{market} offers none")),
        ),
    }
}

/// The cards: under each marketplace's heading, or, with one chosen in the
/// menu, alone, since it and the drawer already name it.
fn render_cards(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    model: &TuiModel,
    listed: &[Entry<'_>],
    hits: &mut Vec<(Rect, Hit)>,
) -> (usize, usize, usize) {
    let screen = model.market();
    let mut sections: Vec<(Option<&str>, Vec<usize>)> = Vec::new();
    for (position, entry) in listed.iter().enumerate() {
        let heading =
            (screen.from.is_none() || !model.chooses_marketplace()).then(|| entry.market());
        match sections.last_mut() {
            Some((last, cards)) if *last == heading => cards.push(position),
            _ => sections.push((heading, vec![position])),
        }
    }
    let shape = catalog::shape(area.width);
    let bands = Bands::of(sections, shape.columns, shape.height, true);
    let window = bands.window(&screen.list.scroll, screen.list.selected, area.height);
    for (y, band) in bands.shown(&window, area) {
        match band {
            Band::Gap => {}
            Band::Heading(market) => {
                let rect = Rect::new(area.x, y, area.width, 1);
                let hit = Hit::MarketMenu(MenuRow::From(Some((*market).to_owned())));
                let hovered = model.hovered.as_ref() == Some(&hit);
                frame.render_widget(
                    Paragraph::new(market_heading(market, model.summary_of(market), hovered)),
                    rect,
                );
                hits.push((rect, hit));
            }
            Band::Cards(cards) => {
                let line = shape.lay(
                    Rect::new(area.x, y, area.width, shape.height),
                    cards.len(),
                    0,
                );
                for (column, rect) in line.cards {
                    let position = cards[column];
                    let hit = Hit::MarketCard(position);
                    let state = RowState::of(
                        position == screen.list.selected && screen.pane != Pane::Menu,
                        model.hovered.as_ref() == Some(&hit),
                    );
                    let card = match listed[position] {
                        Entry::Plugin(plugin) => plugin::card(model, plugin),
                        Entry::Extension(extension) => extension::card(model, extension),
                    };
                    render_card(frame, rect, card, state);
                    hits.push((rect, hit));
                }
            }
        }
    }
    (usize::from(area.height), window.rows, window.above)
}

/// A marketplace over its cards: its name and where it comes from.
fn market_heading(
    market: &str,
    summary: Option<&MarketplaceSummary>,
    hovered: bool,
) -> Line<'static> {
    let tone = if hovered {
        Token::TextBright
    } else {
        Token::TextSecondary
    };
    let source = match summary {
        None => market::unregistered(market).to_owned(),
        Some(summary) if summary.linked_to.is_some() => "linked".to_owned(),
        Some(summary) => summary
            .homepage
            .as_deref()
            .unwrap_or(&summary.source)
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .trim_end_matches(".git")
            .to_owned(),
    };
    Line::from(vec![
        Span::styled(
            market.to_owned(),
            theme::fg(tone).add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(source, theme::fg(Token::TextDim)),
    ])
}

/// uze's seal on a card, as a marketplace's verified publisher wears one:
/// `Bundled` for what ships inside uze, `Official` for what uze publishes.
fn seal(label: &'static str) -> Badge {
    Badge {
        mark: theme::glyph(Symbol::MarkOfficial),
        label,
        color: theme::color(Token::StateInfo),
    }
}

/// The state of every kind of thing before it is installed.
const AVAILABLE: &str = "Available";

/// The state of what `market` has something newer of.
fn behind_status(market: &str) -> drawer::Status {
    drawer::Status::new(
        Token::StateWarning,
        format!("{} Update", theme::glyph(Symbol::ArrowUp)),
        newer_from(market),
    )
}

fn newer_from(market: &str) -> String {
    format!("New revision from {market}")
}

fn counted(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", plural(count))
}

/// What the keys do on this screen beyond moving, in the footer.
pub(crate) fn hints<'a>(hints: Hints<'a>, model: &TuiModel) -> Hints<'a> {
    use uze_keys::Action;
    if model.focus != Focus::Content {
        return hints;
    }
    match model.market().pane {
        Pane::Menu => hints.named(Action::FocusContent, model.market().kind.label()),
        Pane::Shown => hints.run(Action::FocusSidebar, Action::FocusContent, "show"),
        Pane::Cards => {
            let hints = hints.named(Action::FocusSidebar, "menu");
            let brings = model
                .selected_resources()
                .is_some_and(|groups| !groups.is_empty());
            if brings {
                hints.named(Action::FocusContent, "read")
            } else {
                hints
            }
        }
        Pane::Resource => hints.named(Action::FocusSidebar, "back"),
    }
}
