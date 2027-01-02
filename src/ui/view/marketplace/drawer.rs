//! The Marketplace's drawer: what it describes, its body folded and scrolled
//! in one place, and the foot every drawer ends with.

use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use uze_application::application::offers::ActionOffer;
use uze_keys::Action;

use super::{extension, market, plugin, preferences, preview};
use crate::ui::hit::Hit;
use crate::ui::marketplace::Entry;
use crate::ui::model::TuiModel;
use crate::ui::theme::{self, Token};
use crate::ui::view::{
    DrawerStatus, FIELD_KEY_WIDTH, drawer_body_and_footer, render_drawer_footer,
};
use crate::ui::widget::{Scrollbar, banner, definitions, row, text};

/// What the drawer says of the thing in front.
pub(super) struct Detail<'a> {
    /// Which thing it is: another one is read from its top.
    pub(super) subject: String,
    pub(super) body: Body,
    pub(super) status: Status,
    /// What was wrong with it, over the foot.
    pub(super) errors: &'a [String],
}

/// Where it stands, as the foot says it.
pub(super) struct Status {
    pub(super) tone: Token,
    pub(super) headline: String,
    pub(super) note: String,
}

impl Status {
    pub(super) fn new(tone: Token, headline: impl Into<String>, note: impl Into<String>) -> Self {
        Self {
            tone,
            headline: headline.into(),
            note: note.into(),
        }
    }

    /// The word alone, as a card ends with it.
    pub(super) fn word(self) -> Span<'static> {
        Span::styled(self.headline, theme::fg(self.tone))
    }
}

pub(super) fn render(
    frame: &mut ratatui::Frame<'_>,
    inner: Rect,
    model: &TuiModel,
    hits: &mut Vec<(Rect, Hit)>,
) {
    // Preferences are controls of the body, a click away: a button for them
    // would only repeat what the rows already offer.
    let offers: Vec<ActionOffer> = model
        .market_offers()
        .into_iter()
        .filter(|offer| offer.action != Action::EditPreferences)
        .collect();
    let (room, foot) = drawer_body_and_footer(inner, &offers);
    let width = usize::from(room.width);
    let detail = match (model.market_in_front(), model.selected_entry()) {
        (Some(name), _) => market::detail(model, name, width),
        (None, Some(Entry::Plugin(plugin))) => match model.resource_in_front() {
            Some(resource) => preview::detail(model, plugin, resource, width),
            None => plugin::detail(model, plugin, width),
        },
        (None, Some(Entry::Extension(extension))) => extension::detail(model, extension, width),
        (None, None) => return,
    };
    render_body(frame, room, model, &detail, hits);
    render_drawer_footer(
        frame,
        foot,
        DrawerStatus {
            color: theme::color(detail.status.tone),
            headline: &detail.status.headline,
            subtitle: &detail.status.note,
        },
        &offers,
        model.hovered_offer,
        None,
        hits,
    );
}

fn render_body(
    frame: &mut ratatui::Frame<'_>,
    room: Rect,
    model: &TuiModel,
    detail: &Detail<'_>,
    hits: &mut Vec<(Rect, Hit)>,
) {
    let body = &detail.body;
    let mut area = room;
    if !detail.errors.is_empty() {
        let title = match detail.errors.len() {
            1 => "the last compile has an error".to_owned(),
            count => format!("the last compile has {count} errors"),
        };
        // The room under what the drawer says, a blank row apart.
        let taken = u16::try_from(body.lines.len() + 1)
            .unwrap_or(u16::MAX)
            .min(room.height);
        let under = Rect {
            y: room.y + taken,
            height: room.height - taken,
            ..room
        };
        let banner = banner::render_folded(frame, under, &title, detail.errors);
        area.height = room.height.saturating_sub(banner.height);
    }
    // While the keys are on the preferences, what the one they are on holds
    // stands out of the scroll, in sight whichever row it is.
    if let Some(editor) = &model.preferences {
        area.height -= preferences::render_detail(frame, area, editor);
    }
    let visible = usize::from(area.height);
    let first = {
        let mut scroll = model.market().drawer.borrow_mut();
        if scroll.subject != detail.subject {
            scroll.subject.clone_from(&detail.subject);
            scroll.first = 0;
        }
        scroll.first = scroll.first.min(body.lines.len().saturating_sub(visible));
        if let Some(line) = body.in_sight {
            scroll.first = scroll.first.clamp((line + 1).saturating_sub(visible), line);
        }
        scroll.first
    };
    // In the drawer's own margin, so it never stands over what it scrolls.
    if let Some(bar) = Scrollbar::measure(
        Rect::new(area.right() + 1, area.y, 1, area.height),
        visible,
        body.lines.len(),
    ) {
        bar.render(frame, first);
    }
    let shown: Vec<Line<'static>> = body
        .lines
        .iter()
        .skip(first)
        .take(visible)
        .cloned()
        .collect();
    frame.render_widget(Paragraph::new(shown), area);
    for target in &body.targets {
        let Some(row) = target.line.checked_sub(first).filter(|row| *row < visible) else {
            continue;
        };
        let width = target.width.min(area.width.saturating_sub(target.x));
        if width > 0 {
            hits.push((
                Rect::new(area.x + target.x, area.y + row as u16, width, 1),
                target.hit.clone(),
            ));
        }
    }
    // Last, so every target in the body answers before it.
    hits.push((area, Hit::DrawerBody));
}

/// Something of the body that answers a click.
struct Target {
    line: usize,
    x: u16,
    width: u16,
    hit: Hit,
}

/// The drawer's body, folded to its width as it is built, so a row's place
/// on screen is its index.
pub(super) struct Body {
    pub(super) width: usize,
    pub(super) lines: Vec<Line<'static>>,
    targets: Vec<Target>,
    /// The line the keyboard is on, which the scroll follows.
    pub(super) in_sight: Option<usize>,
}

impl Body {
    /// A body opening as each does: what kind of thing it is, and its name.
    pub(super) fn headed(kind: &str, name: &str, width: usize) -> Self {
        let mut body = Self {
            width: width.max(1),
            lines: Vec::new(),
            targets: Vec::new(),
            in_sight: None,
        };
        let kind = text::elide(kind, body.width);
        body.lines.push(crate::ui::view::section_label(&kind));
        body.lines.push(Line::from(Span::styled(
            text::elide(name, body.width),
            Style::default()
                .fg(theme::color(Token::TextBright))
                .add_modifier(Modifier::BOLD),
        )));
        body
    }

    pub(super) fn air(&mut self, rows: usize) {
        self.lines
            .extend(std::iter::repeat_n(Line::default(), rows));
    }

    /// A paragraph, a row apart from what is over it.
    pub(super) fn paragraph(&mut self, said: &str, token: Token) {
        if !said.is_empty() {
            self.air(1);
            self.prose(said, token);
        }
    }

    pub(super) fn prose(&mut self, said: &str, token: Token) {
        self.lines.extend(
            text::fold(said, self.width)
                .into_iter()
                .map(|row| Line::from(Span::styled(row, theme::fg(token)))),
        );
    }

    pub(super) fn section(&mut self, heading: &str) {
        self.air(1);
        self.lines.push(crate::ui::view::section_label(heading));
    }

    /// `key` in the column every screen's drawer shares, `value` beside it.
    pub(super) fn field(&mut self, key: &str, value: &str, token: Token) {
        self.define(
            &[(key.to_owned(), value.to_owned(), token)],
            Token::TextDim,
            definitions::Column::Fixed(FIELD_KEY_WIDTH),
        );
    }

    /// [`Self::field`], its every row answering a click and lit with the
    /// others under the pointer.
    pub(super) fn field_answering(
        &mut self,
        key: &str,
        value: &str,
        token: Token,
        hit: &Hit,
        hovered: Option<&Hit>,
    ) {
        let from = self.lines.len();
        self.field(key, value, token);
        for line in from..self.lines.len() {
            if hovered == Some(hit) {
                self.light(line);
            }
            self.target(line, 0, self.width as u16, hit.clone());
        }
    }

    /// Puts the pointer's ground under the whole of `line`.
    fn light(&mut self, line: usize) {
        row::pad_to(
            &mut self.lines[line].spans,
            self.width as u16,
            theme::color(Token::SurfaceHover),
        );
    }

    /// A section of rows, each a name and what it says.
    pub(super) fn table(&mut self, heading: &str, rows: &[(String, String, Token)]) {
        if !rows.is_empty() {
            self.section(heading);
            self.define(rows, Token::TextCode, definitions::Column::Fit);
        }
    }

    /// One row that answers a click, lit under the pointer.
    pub(super) fn row(&mut self, said: &str, token: Token, hit: Hit, hovered: Option<&Hit>) {
        let line = self.lines.len();
        self.lines.push(Line::from(Span::styled(
            text::elide(said, self.width),
            theme::fg(token),
        )));
        if hovered == Some(&hit) {
            self.light(line);
        }
        self.target(line, 0, self.width as u16, hit);
    }

    pub(super) fn target(&mut self, line: usize, x: u16, width: u16, hit: Hit) {
        self.targets.push(Target {
            line,
            x,
            width,
            hit,
        });
    }

    fn define(
        &mut self,
        rows: &[(String, String, Token)],
        ink: Token,
        column: definitions::Column,
    ) {
        let entries: Vec<_> = rows
            .iter()
            .map(|(name, said, token)| definitions::Entry {
                name,
                said,
                name_style: theme::fg(ink),
                said_style: theme::fg(*token),
            })
            .collect();
        self.lines.extend(
            definitions::lines(&entries, column, self.width)
                .into_iter()
                .flatten(),
        );
    }
}
