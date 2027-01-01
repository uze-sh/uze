//! The row that heads a surface: its title, or what the view puts in its
//! place, at the start, and the view's compact nodes at the end.
//!
//! [`arrange`] decides which nodes stand, where each starts and how wide it
//! is, from the row at rest: without the pointer, without a slide, and with
//! a clock in the cells kept for it. Drawing only inks that arrangement, and a hit is
//! the rect it drew in, so nothing the pointer or a beat of the clock does
//! moves a cell of the row.

use uze_contract::HEADER_NODE_MAX;
use uze_extensions::view::{Header, Heading, Node, NodeAct, NodeKind, Tab};

use super::tree::{
    COUNTDOWN_WIDTH, Clock, ELAPSED_WIDTH, TreeFrame, activity_line, badge_line, button, countdown,
    draws_nothing, elapsed, natural, pip_width, pips_line, tree_animates,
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

/// A node on its way to the row, and the cells it takes whole: a `Tabs`,
/// those of its chosen tab.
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

/// What a node asks of a header's row.
enum Asks<'n> {
    Cells(Candidate<'n>),
    /// Not a cell nor a gap: nothing to draw, such as an icon the glyph set
    /// has no glyph for.
    Nothing,
    /// A node no header draws, which the check lets into none. Said to be
    /// left out rather than passed over.
    Unheard,
}

/// A quiet node's line, the cells it takes whatever the clock says, and
/// whether it is drawn against their end.
type Quiet = (Line<'static>, u16, bool);

impl<'n> Asks<'n> {
    /// What `node` asks on a row of `room` cells. One wider than the row is
    /// said to be, and not laid out any further.
    fn of(node: &'n Node, clock: Clock, room: u16) -> Self {
        if draws_nothing(node) {
            return Self::Nothing;
        }
        let quiet: Option<Quiet> = match &node.kind {
            NodeKind::Tabs { tabs } if tabs.is_empty() => None,
            NodeKind::Tabs { tabs } => {
                let chosen = &tabs[strip::chosen(tabs)].label;
                return Self::Cells(Candidate {
                    node,
                    width: cells_to(chosen, room),
                    kind: Standing::Tabs(tabs),
                });
            }
            NodeKind::Button { label, .. } => {
                let width = neutral(label, false).width();
                return Self::cells(node, width, Standing::Button(label));
            }
            NodeKind::Text { spans, .. } => Some((capped(spans), 0, false)),
            NodeKind::Badge { text: label, role } => {
                Some((badge_line(label, *role, HEADER_NODE_MAX), 0, false))
            }
            NodeKind::Icon { glyph, role } => {
                let ink = Style::default().fg(color(*role));
                let drawn = TextSpan::styled(theme::icon(glyph).0, ink);
                Some((Line::from(drawn), 0, false))
            }
            NodeKind::Pips { done, total } => {
                let width = total.saturating_mul(pip_width());
                Some(match width > room {
                    true => (Line::default(), width, false),
                    false => (pips_line(*done, *total), 0, false),
                })
            }
            NodeKind::Activity { busy } => {
                Some((activity_line(*busy, clock), natural(node), false))
            }
            NodeKind::Elapsed {
                since_ms,
                until_ms,
                role,
            } => clock_said(*since_ms, *until_ms, clock).map(|(said, width)| {
                let ink = Style::default().fg(color(*role));
                (Line::from(TextSpan::styled(said, ink)), width, true)
            }),
            NodeKind::Stack { .. }
            | NodeKind::Box(_)
            | NodeKind::Row { .. }
            | NodeKind::Marks(_)
            | NodeKind::Progress { .. }
            | NodeKind::List { .. }
            | NodeKind::Table { .. }
            | NodeKind::Toggle { .. }
            | NodeKind::Log { .. }
            | NodeKind::Notice { .. }
            | NodeKind::Withheld { .. }
            | NodeKind::Rule { .. }
            | NodeKind::Details
            | NodeKind::Entry { .. }
            | NodeKind::Markdown { .. }
            | NodeKind::Code { .. }
            | NodeKind::Gauge { .. }
            | NodeKind::Chart { .. }
            | NodeKind::Stat { .. }
            | NodeKind::Digits { .. }
            | NodeKind::Kbd { .. }
            | NodeKind::Grid { .. }
            | NodeKind::Cells { .. }
            | NodeKind::Image { .. }
            | NodeKind::Sprite { .. }
            | NodeKind::Select { .. }
            | NodeKind::Field { .. }
            | NodeKind::Form { .. } => return Self::Unheard,
        };
        let Some((line, least, at_end)) = quiet else {
            return Self::Nothing;
        };
        let own = line
            .spans
            .iter()
            .map(|span| cells(&span.content))
            .fold(0, u16::saturating_add)
            .max(least);
        let width = own.max(node.min_width.min(HEADER_NODE_MAX));
        Self::cells(node, width, Standing::Quiet { line, at_end })
    }

    fn cells(node: &'n Node, width: u16, kind: Standing<'n>) -> Self {
        match width {
            0 => Self::Nothing,
            _ => Self::Cells(Candidate { node, width, kind }),
        }
    }
}

/// What a clock on a row says, and the cells it takes whatever it says: a
/// time that no longer fits them is said by its hours or its days, so a
/// beat of the clock never moves the row.
fn clock_said(since_ms: Option<u64>, until_ms: Option<u64>, clock: Clock) -> Option<(String, u16)> {
    if let Some(until) = until_ms {
        let said = countdown(until, clock.now_ms);
        let left = until.saturating_sub(clock.now_ms).div_ceil(1_000) * 1_000;
        let said = match cells(&said) <= COUNTDOWN_WIDTH {
            true => said,
            false => time_past(left),
        };
        return Some((said, COUNTDOWN_WIDTH));
    }
    let past = clock.now_ms.saturating_sub(since_ms?);
    Some((time_past(past), ELAPSED_WIDTH))
}

/// `ms` in at most [`ELAPSED_WIDTH`] cells.
fn time_past(ms: u64) -> String {
    const DAY: u64 = 86_400_000;
    const MOST_DAYS: u64 = 99_999;
    let said = elapsed(0, ms);
    match cells(&said) <= ELAPSED_WIDTH {
        true => said,
        false => format!("{}d", (ms / DAY).min(MOST_DAYS)),
    }
}

/// `spans` on one line, cut at [`HEADER_NODE_MAX`] cells.
fn capped(spans: &[Span]) -> Line<'static> {
    let most = usize::from(HEADER_NODE_MAX);
    let mut used = 0;
    let mut read = 0;
    for span in spans {
        if used > most {
            break;
        }
        used += text::laid_out_to(&span.text, most - used.min(most));
        read += 1;
    }
    let spans = &spans[..read];
    let whole: String = spans.iter().map(|span| span.text.as_str()).collect();
    let kept = text::elide_laid_out(&whole, most);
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

/// [`cells`], read no further than past `room`.
fn cells_to(said: &str, room: u16) -> u16 {
    u16::try_from(text::laid_out_to(said, usize::from(room))).unwrap_or(u16::MAX)
}

fn neutral(label: &str, hovered: bool) -> Button {
    button(label, (false, false), hovered)
}

fn separator_width() -> u16 {
    cells(&theme::glyph(Symbol::HintSeparator))
}

/// The tabs of `tabs` that stand in `room` cells, and the cells they and
/// the mark for the rest take.
fn segments_in(node: usize, tabs: &[Tab], room: u16) -> (Segments, u16) {
    let between = separator_width();
    let chosen = strip::chosen(tabs);
    let wide = |index: usize| cells_to(&tabs[index].label, room);
    let range = strip::standing(tabs.len(), chosen, between, room, wide);
    let widths: Vec<u16> = range.clone().map(wide).collect();
    let used = strip::width(&widths, between).min(room);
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

/// An end of the row.
#[derive(Clone, Copy, Eq, PartialEq)]
enum End {
    Start,
    Trailing,
}

/// The cells of the row, as what stands on it takes them.
#[derive(Clone, Copy)]
struct Room {
    cells: u16,
    /// What the start takes: a title at its least, or a `Tabs` for one.
    start: u16,
    /// What the nodes at the end take, and how many they are.
    trailing: u16,
    nodes: u16,
}

impl Room {
    fn with(self, end: End, width: u16) -> Self {
        match end {
            End::Start => Self {
                start: self.start.saturating_add(width),
                ..self
            },
            End::Trailing => Self {
                trailing: self.trailing.saturating_add(width),
                nodes: self.nodes + 1,
                ..self
            },
        }
    }

    /// The cells from the first trailing node to the row's end.
    fn trailing(self) -> u16 {
        let gaps = self.nodes.saturating_sub(1).saturating_mul(NODE_GAP);
        self.trailing.saturating_add(gaps)
    }

    fn taken(self) -> u16 {
        let apart = match self.start > 0 && self.nodes > 0 {
            true => TITLE_GAP,
            false => 0,
        };
        self.start
            .saturating_add(apart)
            .saturating_add(self.trailing())
    }

    fn left(self) -> u16 {
        self.cells.saturating_sub(self.taken())
    }

    /// Takes `width` cells at `end`, when they are there.
    fn takes(&mut self, end: End, width: u16) -> bool {
        let with = self.with(end, width);
        let fits = with.taken() <= with.cells;
        if fits {
            *self = with;
        }
        fits
    }
}

/// Where everything on the row stands, `width` cells across. The room goes
/// by rank, each given what it asks when what ranks over it leaves that: the
/// chosen tab, the buttons, the title down to [`TITLE_MIN`], the other tabs,
/// the quiet nodes, and the rest of the title. So what leaves first is what
/// ranks least, the last written before the first, and when something wide
/// leaves, whatever fits the room it gave up comes back.
fn arrange(title: &str, header: &Header, width: u16, clock: Clock) -> Arranged {
    let cells_across = width.saturating_sub(TRAILING_PAD.saturating_mul(2));
    let mut room = Room {
        cells: cells_across,
        start: 0,
        trailing: 0,
        nodes: 0,
    };
    let mut left_out = Vec::new();
    let mut asks = |node| match Asks::of(node, clock, cells_across) {
        Asks::Cells(candidate) => Some(candidate),
        Asks::Nothing => None,
        Asks::Unheard => {
            left_out.push(node.id);
            None
        }
    };
    let said = match &header.title {
        Heading::Surface => Some(title),
        Heading::Text(text) => Some(text.as_str()),
        Heading::Node(_) | Heading::Hidden => None,
    };
    let lead = match &header.title {
        Heading::Node(node) => asks(node),
        _ => None,
    };
    let trailing: Vec<Candidate<'_>> = header.trailing.iter().filter_map(asks).collect();
    let mut stands = vec![false; trailing.len()];

    let strip = lead
        .as_ref()
        .map(|lead| (End::Start, lead))
        .into_iter()
        .chain(trailing.iter().map(|node| (End::Trailing, node)))
        .find_map(|(end, candidate)| match candidate.kind {
            Standing::Tabs(tabs) => Some((end, candidate, tabs)),
            _ => None,
        });
    let chosen = strip
        .as_ref()
        .map_or(0, |(_, candidate, _)| candidate.width.min(cells_across));
    if let Some((end, ..)) = strip {
        room = room.with(end, chosen);
    }
    for (stands, candidate) in stands.iter_mut().zip(&trailing) {
        if matches!(candidate.kind, Standing::Button(_)) {
            *stands = room.takes(End::Trailing, candidate.width);
        }
    }
    let least = said.map_or(0, |said| cells_to(said, TITLE_MIN).min(TITLE_MIN));
    let bare = strip.is_none() && room.nodes == 0;
    let titled = match bare {
        true => room.takes(End::Start, least.min(cells_across)),
        false => room.takes(End::Start, least),
    };
    let strip = strip.map(|(end, candidate, tabs)| {
        let (segments, taken) = segments_in(candidate.node.id, tabs, chosen + room.left());
        match end {
            End::Start => room.start += taken - chosen,
            End::Trailing => room.trailing += taken - chosen,
        }
        (segments, taken)
    });
    for (stands, candidate) in stands.iter_mut().zip(&trailing) {
        match candidate.kind {
            Standing::Quiet { .. } => *stands = room.takes(End::Trailing, candidate.width),
            Standing::Tabs(_) => *stands = true,
            Standing::Button(_) => {}
        }
    }

    let title = said.filter(|_| titled).map(|said| {
        let least = room.start;
        text::elide_laid_out(said, usize::from(least + room.left()))
    });
    left_out.extend(
        trailing
            .iter()
            .zip(&stands)
            .filter(|(_, stands)| !**stands)
            .map(|(candidate, _)| candidate.node.id),
    );
    let standing = trailing.into_iter().zip(stands);
    let standing = standing.filter_map(|(candidate, stands)| stands.then_some(candidate));
    Arranged {
        placed: place(room, title, lead, standing, strip),
        left_out,
    }
}

/// What stands, each from its column: the title or the node in its place
/// from the start, and `trailing` up to the row's end.
fn place<'n>(
    room: Room,
    title: Option<String>,
    lead: Option<Candidate<'n>>,
    trailing: impl Iterator<Item = Candidate<'n>>,
    mut strip: Option<(Segments, u16)>,
) -> Vec<Placed> {
    let mut piece = |candidate: Candidate<'_>, x: u16| {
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
            Standing::Tabs(_) => {
                let (segments, width) = strip.take()?;
                (Piece::Tabs(segments), width)
            }
        };
        Some(Placed {
            x,
            width,
            what,
            animates,
        })
    };
    let mut placed: Vec<Placed> = lead
        .and_then(|lead| piece(lead, TRAILING_PAD))
        .into_iter()
        .collect();
    if let Some(said) = title {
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
    let mut x = TRAILING_PAD + room.cells.saturating_sub(room.trailing());
    for candidate in trailing {
        let Some(stood) = piece(candidate, x) else {
            continue;
        };
        x = x.saturating_add(stood.width).saturating_add(NODE_GAP);
        placed.push(stood);
    }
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
