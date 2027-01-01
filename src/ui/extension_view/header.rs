//! The row that heads a surface: its title, or what the view puts in its
//! place, at the start, and the view's compact nodes at the end.
//!
//! [`arrange`] decides which nodes stand, where each starts and how wide it
//! is, from the row at rest: without the pointer, without a slide, and with
//! a clock at its widest. Drawing only inks that arrangement, and a hit is
//! the rect it drew in, so nothing the pointer or a beat of the clock does
//! moves a cell of the row.

use uze_contract::HEADER_NODE_MAX;
use uze_extensions::view::{Header, Heading, Node, NodeAct, NodeKind, Tab};

use super::tree::{
    COUNTDOWN_WIDTH, Clock, ELAPSED_WIDTH, TreeFrame, activity_line, badge_line, button,
    clock_said, draws_nothing, natural, pips_line, tree_animates,
};
use super::*;
use crate::ui::widget::{Button, segmented::Segment, segmented::segmented};

/// The least room between the title and what ends the row.
const TITLE_GAP: u16 = 2;
/// Between two nodes at the row's end.
const NODE_GAP: u16 = 1;
/// The fewest cells a title is cut to before something else gives way.
const TITLE_MIN: u16 = 12;
/// Between the last tab drawn and what says how many were not.
const MORE_GAP: u16 = 1;

/// What one frame of a header left behind.
#[derive(Clone, Debug, Default)]
pub(crate) struct Headed {
    /// The room under it, where the surface's body is drawn.
    pub(crate) under: Rect,
    /// The nodes it had no room for, by node id.
    pub(crate) left_out: Vec<usize>,
    /// Whether anything on it moves with the clock.
    pub(crate) animates: bool,
}

impl Headed {
    /// A surface with no row of its own over `area`.
    pub(crate) fn none(area: Rect) -> Self {
        Self {
            under: area,
            ..Self::default()
        }
    }
}

/// The header of `view`: what its author made of it, or for one that is not
/// an author's the surface's own title. `None` is a surface with no such row.
pub(crate) fn header_of(view: &View) -> Option<&Header> {
    static HOSTS: Header = Header {
        title: Heading::Surface,
        trailing: Vec::new(),
    };
    match &view.content {
        Content::Tree { header, .. } => header.as_ref(),
        _ => Some(&HOSTS),
    }
}

/// What a header of `rows` rows leaves of `area`.
pub(crate) fn under_header(area: Rect, rows: u16) -> Rect {
    let rows = rows.min(area.height);
    Rect {
        y: area.y + rows,
        height: area.height - rows,
        ..area
    }
}

/// A surface headed by its own title and nothing else, answering the room
/// left under it.
pub(crate) fn render_title(frame: &mut ratatui::Frame<'_>, area: Rect, title: &str) -> Rect {
    let header = Header::default();
    let held = TreeFrame::now(None);
    render_header(frame, area, title, Some(&header), held, &mut Vec::new()).under
}

/// Draws `header` across the top of `area`, `title` being the surface's own
/// name: muted, as UZE's own surfaces head theirs. Whose the surface is (the
/// plugin and its marketplace) is the Extensions screen's and the consent's
/// to say, never this row's. With no header there is no row.
pub(crate) fn render_header(
    frame: &mut ratatui::Frame<'_>,
    area: Rect,
    title: &str,
    header: Option<&Header>,
    held: TreeFrame,
    hits: &mut Vec<(Rect, ViewHit)>,
) -> Headed {
    let Some(header) = header.filter(|_| area.height > 0) else {
        return Headed::none(area);
    };
    let arranged = arrange(title, header, area.width, held.clock);
    let row = Rect { height: 1, ..area };
    for placed in &arranged.placed {
        placed.render(frame, row, held.hovered, hits);
    }
    Headed {
        under: under_header(area, 1),
        left_out: arranged.left_out,
        animates: arranged.placed.iter().any(|placed| placed.animates),
    }
}

/// The row at rest.
struct Arranged {
    placed: Vec<Placed>,
    left_out: Vec<usize>,
}

/// Something standing on the row, from column `x` of it.
struct Placed {
    x: u16,
    width: u16,
    what: Piece,
    animates: bool,
}

#[derive(Clone)]
enum Piece {
    /// Ink alone: it answers nothing.
    Quiet {
        line: Line<'static>,
        at_end: bool,
    },
    Tabs(Segments),
    Button {
        node: usize,
        label: String,
    },
}

/// A `Tabs` as the row draws it: the tabs that stand, by their place among
/// all of them, and how many do not.
#[derive(Clone)]
struct Segments {
    node: usize,
    labels: Vec<String>,
    first: usize,
    chosen: usize,
    more: Option<String>,
}

/// A node on its way to the row, and the cells it takes whole.
struct Candidate<'n> {
    node: &'n Node,
    width: u16,
    kind: Standing<'n>,
}

enum Standing<'n> {
    Quiet { line: Line<'static>, at_end: bool },
    Tabs(&'n [Tab]),
    Button(&'n str),
}

impl<'n> Candidate<'n> {
    /// `None` for a node that draws nothing at all, such as an icon the
    /// glyph set has no glyph for: it takes no cell and no gap.
    fn of(node: &'n Node, clock: Clock) -> Option<Self> {
        let (kind, width) = match &node.kind {
            NodeKind::Tabs { tabs } => (Standing::Tabs(tabs), strip_width(tabs)),
            NodeKind::Button { label, .. } => {
                let width = neutral(label, false).width();
                return Some(Self {
                    node,
                    width,
                    kind: Standing::Button(label),
                });
            }
            _ => {
                let (line, own, at_end) = quiet(node, clock)?;
                let width = own.max(node.min_width.min(HEADER_NODE_MAX));
                (Standing::Quiet { line, at_end }, width)
            }
        };
        (width > 0).then_some(Self { node, width, kind })
    }

    fn is_quiet(&self) -> bool {
        matches!(self.kind, Standing::Quiet { .. })
    }

    fn is_button(&self) -> bool {
        matches!(self.kind, Standing::Button(_))
    }
}

/// A quiet node's line, the cells it takes whatever the clock says, and
/// whether it is drawn against their end.
fn quiet(node: &Node, clock: Clock) -> Option<(Line<'static>, u16, bool)> {
    if draws_nothing(node) {
        return None;
    }
    let (line, least, at_end) = match &node.kind {
        NodeKind::Text { spans, .. } => (capped(spans), 0, false),
        NodeKind::Badge { text: label, role } => {
            (badge_line(label, *role, HEADER_NODE_MAX), 0, false)
        }
        NodeKind::Icon { glyph, role } => {
            let (drawn, _) = theme::icon(glyph);
            let ink = Style::default().fg(color(*role));
            (Line::from(TextSpan::styled(drawn, ink)), 0, false)
        }
        NodeKind::Pips { done, total } => (pips_line(*done, *total), 0, false),
        NodeKind::Activity { busy } => (activity_line(*busy, clock), natural(node), false),
        NodeKind::Elapsed {
            since_ms,
            until_ms,
            role,
        } => {
            let said = clock_said(*since_ms, *until_ms, clock)?;
            let widest = match until_ms {
                Some(_) => COUNTDOWN_WIDTH,
                None => ELAPSED_WIDTH,
            };
            let ink = Style::default().fg(color(*role));
            (Line::from(TextSpan::styled(said, ink)), widest, true)
        }
        _ => return None,
    };
    let own = line
        .spans
        .iter()
        .map(|span| cells(&span.content))
        .fold(0, u16::saturating_add);
    Some((line, own.max(least), at_end))
}

/// `spans` on one line, cut at [`HEADER_NODE_MAX`] cells.
fn capped(spans: &[Span]) -> Line<'static> {
    let whole: String = spans.iter().map(|span| span.text.as_str()).collect();
    let kept = text::elide_laid_out(&whole, usize::from(HEADER_NODE_MAX));
    if kept == whole {
        return Line::from(spans.iter().map(styled).collect::<Vec<_>>());
    }
    let mark = theme::glyph(Symbol::Ellipsis);
    let mut left = kept.strip_suffix(&mark).unwrap_or_default().len();
    let mut drawn = Vec::new();
    for span in spans {
        let mut piece = styled(span);
        let take = span.text.len().min(left);
        left -= take;
        let ends = take < span.text.len();
        let mut text = span.text.get(..take).unwrap_or_default().to_owned();
        if ends {
            text.push_str(&mark);
        }
        piece.content = text.into();
        drawn.push(piece);
        if ends {
            break;
        }
    }
    Line::from(drawn)
}

fn cells(said: &str) -> u16 {
    u16::try_from(text::laid_out(said)).unwrap_or(u16::MAX)
}

fn neutral(label: &str, hovered: bool) -> Button {
    button(label, false, hovered)
}

fn separator_width() -> u16 {
    cells(&theme::glyph(Symbol::HintSeparator))
}

fn tab_widths(tabs: &[Tab]) -> Vec<u16> {
    tabs.iter().map(|tab| cells(&tab.label)).collect()
}

fn strip_width(tabs: &[Tab]) -> u16 {
    strip::width(&tab_widths(tabs), separator_width())
}

/// The tabs of `tabs` that stand in `room` cells, and the cells they and
/// the mark for the rest take.
fn segments_in(node: usize, tabs: &[Tab], room: u16) -> (Segments, u16) {
    let widths = tab_widths(tabs);
    let chosen = strip::chosen(tabs);
    let range = strip::standing(&widths, chosen, separator_width(), room);
    let used = strip::width(&widths[range.clone()], separator_width()).min(room);
    let more = strip::more(tabs.len() - range.len())
        .filter(|more| used.saturating_add(MORE_GAP + cells(more)) <= room);
    let taken = more
        .as_ref()
        .map_or(used, |more| used + MORE_GAP + cells(more));
    let labels = tabs[range.clone()]
        .iter()
        .map(|tab| text::elide_laid_out(&tab.label, usize::from(room)))
        .collect();
    let segments = Segments {
        node,
        labels,
        first: range.start,
        chosen,
        more,
    };
    (segments, taken)
}

/// What the row still holds while it is made to fit.
struct Row<'n> {
    /// The cells inside the row's padding.
    room: u16,
    /// A text title, while it stands.
    title: Option<String>,
    /// A `Tabs` standing for the title.
    lead: Option<Candidate<'n>>,
    trailing: Vec<Candidate<'n>>,
}

impl<'n> Row<'n> {
    fn title_min(&self) -> u16 {
        self.title
            .as_deref()
            .map_or(0, |title| cells(title).min(TITLE_MIN))
    }

    fn tabs(&self) -> Option<&Candidate<'n>> {
        self.lead
            .iter()
            .chain(&self.trailing)
            .find(|candidate| matches!(candidate.kind, Standing::Tabs(_)))
    }

    fn has_controls(&self) -> bool {
        self.tabs().is_some() || self.trailing.iter().any(Candidate::is_button)
    }

    /// The cells everything but the tabs takes, its gaps included, with a
    /// text title at its least.
    fn beside_the_tabs(&self) -> u16 {
        let end: u16 = self
            .trailing
            .iter()
            .filter(|candidate| !matches!(candidate.kind, Standing::Tabs(_)))
            .map(|candidate| candidate.width)
            .fold(0, u16::saturating_add);
        let between = u16::try_from(self.trailing.len().saturating_sub(1)).unwrap_or(u16::MAX);
        let start = self.title_min();
        let apart = match (start > 0 || self.lead.is_some()) && !self.trailing.is_empty() {
            true => TITLE_GAP,
            false => 0,
        };
        end.saturating_add(between.saturating_mul(NODE_GAP))
            .saturating_add(start)
            .saturating_add(apart)
    }

    fn fits_with_tabs_of(&self, tabs: u16) -> bool {
        self.beside_the_tabs().saturating_add(tabs) <= self.room
    }

    /// Takes the last of `which` off the end of the row.
    fn leave(&mut self, which: impl Fn(&Candidate<'n>) -> bool, left_out: &mut Vec<usize>) -> bool {
        let Some(at) = self.trailing.iter().rposition(which) else {
            return false;
        };
        left_out.push(self.trailing.remove(at).node.id);
        true
    }
}

/// Where everything on the row stands, `width` cells across. What is short
/// of room gives way in one order: the title down to [`TITLE_MIN`], the
/// quiet nodes, the tabs around the chosen one, the title, the buttons, and
/// last the chosen tab's end.
fn arrange(title: &str, header: &Header, width: u16, clock: Clock) -> Arranged {
    let said = match &header.title {
        Heading::Surface => Some(title.to_owned()),
        Heading::Text(text) => Some(text.clone()),
        Heading::Node(_) | Heading::Hidden => None,
    };
    let lead = match &header.title {
        Heading::Node(node) => Candidate::of(node, clock),
        _ => None,
    };
    let mut row = Row {
        room: width.saturating_sub(TRAILING_PAD.saturating_mul(2)),
        title: said.clone(),
        lead,
        trailing: header
            .trailing
            .iter()
            .filter_map(|node| Candidate::of(node, clock))
            .collect(),
    };
    let mut left_out = Vec::new();
    let whole = row.tabs().map_or(0, |tabs| tabs.width);
    while !row.fits_with_tabs_of(whole) && row.leave(Candidate::is_quiet, &mut left_out) {}
    let chosen = row.tabs().map_or(0, |candidate| match candidate.kind {
        Standing::Tabs(tabs) => cells(&tabs[strip::chosen(tabs)].label),
        _ => 0,
    });
    if row.has_controls() && !row.fits_with_tabs_of(chosen) {
        row.title = None;
    }
    while !row.fits_with_tabs_of(chosen) && row.leave(Candidate::is_button, &mut left_out) {}
    if !row.has_controls() {
        row.title = said;
    }
    Arranged {
        placed: place(row),
        left_out,
    }
}

fn place(row: Row<'_>) -> Vec<Placed> {
    let room_of_tabs = row.room.saturating_sub(row.beside_the_tabs());
    let title_min = row.title_min();
    let Row {
        room,
        title,
        lead,
        trailing,
    } = row;
    let piece = |candidate: Candidate<'_>| {
        let animates = tree_animates(candidate.node);
        let (what, width) = match candidate.kind {
            Standing::Quiet { line, at_end } => (Piece::Quiet { line, at_end }, candidate.width),
            Standing::Button(label) => (
                Piece::Button {
                    node: candidate.node.id,
                    label: label.to_owned(),
                },
                candidate.width,
            ),
            Standing::Tabs(tabs) => {
                let (segments, width) = segments_in(candidate.node.id, tabs, room_of_tabs);
                (Piece::Tabs(segments), width)
            }
        };
        Placed {
            x: TRAILING_PAD,
            width,
            what,
            animates,
        }
    };
    let mut placed: Vec<Placed> = lead.map(piece).into_iter().collect();
    let mut trailing: Vec<Placed> = trailing.into_iter().map(piece).collect();
    let gaps = u16::try_from(trailing.len().saturating_sub(1)).unwrap_or(u16::MAX);
    let end = trailing
        .iter()
        .map(|placed| placed.width)
        .fold(gaps.saturating_mul(NODE_GAP), u16::saturating_add);
    let mut x = TRAILING_PAD + room.saturating_sub(end);
    for placed in &mut trailing {
        placed.x = x;
        x = x.saturating_add(placed.width).saturating_add(NODE_GAP);
    }
    if let Some(title) = title {
        let left = match trailing.is_empty() {
            true => room,
            false => room.saturating_sub(end).saturating_sub(TITLE_GAP),
        };
        let said = text::elide_laid_out(&title, usize::from(left.max(title_min).min(room)));
        placed.push(Placed {
            x: TRAILING_PAD,
            width: cells(&said),
            what: Piece::Quiet {
                line: Line::from(TextSpan::styled(said, theme::fg(Token::TextMuted))),
                at_end: false,
            },
            animates: false,
        });
    }
    placed.extend(trailing);
    placed
}

impl Placed {
    fn render(
        &self,
        frame: &mut ratatui::Frame<'_>,
        row: Rect,
        hovered: Option<ViewHit>,
        hits: &mut Vec<(Rect, ViewHit)>,
    ) {
        let rect = Rect {
            x: row.x.saturating_add(self.x),
            width: self.width,
            ..row
        }
        .intersection(row);
        match &self.what {
            Piece::Quiet { line, at_end } => {
                let line = match at_end {
                    true => line.clone().right_aligned(),
                    false => line.clone(),
                };
                frame.render_widget(Paragraph::new(line), rect);
            }
            Piece::Button { node, label } => {
                let hit = ViewHit::Node {
                    node: *node,
                    act: NodeAct::Press,
                };
                neutral(label, hovered == Some(hit)).render(frame, rect);
                hits.push((rect, hit));
            }
            Piece::Tabs(tabs) => tabs.render(frame, rect, hovered, hits),
        }
    }
}

impl Segments {
    fn render(
        &self,
        frame: &mut ratatui::Frame<'_>,
        rect: Rect,
        hovered: Option<ViewHit>,
        hits: &mut Vec<(Rect, ViewHit)>,
    ) {
        let hit = |index: usize| ViewHit::Node {
            node: self.node,
            act: NodeAct::Tab(index),
        };
        let segments: Vec<Segment<'_, ViewHit>> = self
            .labels
            .iter()
            .zip(self.first..)
            .map(|(label, index)| Segment {
                label,
                target: Some(hit(index)),
                hovered: hovered == Some(hit(index)),
            })
            .collect();
        let (mut line, targets) = segmented(&segments, self.chosen - self.first);
        // The control's own air is the row's: its first letter stands where
        // a title's does.
        line.spans.remove(0);
        line.spans.pop();
        if let Some(more) = &self.more {
            let gap = " ".repeat(usize::from(MORE_GAP));
            line.spans.push(TextSpan::styled(
                format!("{gap}{more}"),
                theme::fg(Token::TextFaint),
            ));
        }
        frame.render_widget(Paragraph::new(line), rect);
        for (at, width, hit) in targets {
            let target = Rect {
                x: rect.x.saturating_add(at).saturating_sub(1),
                width,
                ..rect
            }
            .intersection(rect);
            if !target.is_empty() {
                hits.push((target, hit));
            }
        }
    }
}

#[cfg(test)]
mod tests;
