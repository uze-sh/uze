//! Why a surface looks as it does: the inspector's account of a build.
//!
//! The trace mirrors the compiled view, one entry per node as it was
//! written, so an author reads it against their own file. A node an `each`
//! repeats is still one entry, counting how often it was reached and drawn
//! and keeping each distinct reason it was not. A template's body is traced
//! once, apart, the way the view declares it, however many times it is used.

use std::collections::BTreeMap;

use uze_contract::compiled::Span;
use uze_contract::{CompiledView, Item, NodeName, Region};

use super::RecordedAction;

/// What [`Absence::NoRoom`] reads as, in the inspector and in a test's
/// `because=`.
pub const NO_ROOM: &str = "no room";

/// The most distinct reasons one entry keeps. Reasons repeat per item, and
/// the first few already say what the matter is.
const REASONS_MAX: usize = 8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    /// What the surface was bound to.
    pub data: DataState,
    /// What the view puts in its surface's regions.
    pub regions: BTreeMap<Region, Vec<TraceNode>>,
    /// The view's top-level nodes.
    pub items: Vec<TraceNode>,
    /// Each template's body, by name.
    pub templates: BTreeMap<String, Vec<TraceNode>>,
    /// Whether the node cap stopped the build.
    pub folded: bool,
    /// The actions pressed on this surface, oldest first.
    pub recorded: Vec<RecordedAction>,
}

impl Trace {
    /// Every list of entries it holds, in the order the view is bound.
    pub fn lists(&self) -> impl Iterator<Item = &[TraceNode]> {
        self.regions
            .values()
            .chain(std::iter::once(&self.items))
            .chain(self.templates.values())
            .map(Vec::as_slice)
    }
}

/// Whether there was data to bind.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum DataState {
    #[default]
    Bound,
    /// The source has answered nothing yet.
    Waiting,
    /// The source failed, saying why.
    Failed(String),
    /// The host would not ask the source, saying why.
    Withheld(String),
    /// The source does not apply where the surface stands, saying why.
    NotHere(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TraceNode {
    pub entry: TraceEntry,
    pub span: Span,
    /// How many times the build considered it: once per item of an
    /// enclosing `each`, and never when its parent was not drawn.
    pub reached: u32,
    pub drawn: u32,
    /// Why it was not drawn, or, for a `List` or `Table` repeating its
    /// rows, why it has none.
    pub absent: Vec<Absence>,
    /// The nodes it put on the header's row, by node id: what the host
    /// answers it left out.
    pub(super) heads: Vec<usize>,
    /// Whether it is a `Form` drawn for an item with no `id`.
    pub(super) for_an_unnamed_item: bool,
    pub children: Vec<TraceNode>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TraceEntry {
    Node(NodeName),
    /// `use "name"`.
    Use(String),
}

/// Why a node was not drawn.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Absence {
    /// `when` named a field that is missing (`missing`), or one that is
    /// there but not present: `null`, `false`, `""`, `0` or `[]`.
    When { field: String, missing: bool },
    /// `unless` named a field that is present.
    Unless { field: String },
    /// `show` asked for a UI value the host does not hold.
    Show {
        id: String,
        value: String,
        actual: Option<String>,
    },
    /// None of `show-any`'s pairs held.
    ShowAny,
    /// `each` named a field that is missing.
    EachMissing { field: String },
    /// `each` named an empty list.
    EachEmpty { field: String },
    /// `each` named something that is not a list.
    EachNotList { field: String },
    /// A property bound to exactly one reference whose field is missing.
    Missing { field: String },
    /// The view had reached the node cap.
    CapReached,
    /// `use` named a template the view does not declare.
    UnknownTemplate,
    /// An `Icon` was given a name no icon has.
    UnknownIcon { name: String },
    /// A `Text` drawn as the text it is, its `href` being no address this
    /// extension may open.
    NotALink { why: uze_contract::AddressRefused },
    /// A node that only means something inside another (a `Mark` outside
    /// `Marks`, a `Segment` outside `Progress`, a `Tab` outside `Tabs`).
    Misplaced,
    /// The header's row was too narrow for it at the last frame.
    NoRoom,
}

impl TraceNode {
    /// One entry per item, with nothing reached yet.
    pub(super) fn skeleton(items: &[Item]) -> Vec<TraceNode> {
        items.iter().map(Self::of).collect()
    }

    fn of(item: &Item) -> TraceNode {
        let (entry, span, children) = match item {
            Item::Node(node) => (
                TraceEntry::Node(node.name),
                node.span,
                Self::skeleton(&node.children),
            ),
            Item::Use { template, span } => (TraceEntry::Use(template.clone()), *span, Vec::new()),
        };
        TraceNode {
            entry,
            span,
            reached: 0,
            drawn: 0,
            absent: Vec::new(),
            heads: Vec::new(),
            for_an_unnamed_item: false,
            children,
        }
    }

    /// What each region of `view` holds, with nothing reached yet.
    pub(super) fn regions(view: &CompiledView) -> BTreeMap<Region, Vec<TraceNode>> {
        view.regions
            .iter()
            .map(|(region, fill)| (*region, Self::skeleton(fill.items())))
            .collect()
    }

    /// Says of each entry that put one of `left` on the header's row that
    /// the row had no room for it.
    pub(super) fn left_out(nodes: &mut [TraceNode], left: &[usize]) {
        for node in nodes {
            if node.heads.iter().any(|id| left.contains(id)) {
                node.absent(Absence::NoRoom);
            }
        }
    }

    pub(super) fn absent(&mut self, reason: Absence) {
        if self.absent.len() < REASONS_MAX && !self.absent.contains(&reason) {
            self.absent.push(reason);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_node_says_each_reason_once_and_no_more_than_its_share() {
        let mut node = TraceNode::of(&Item::Use {
            template: "row".to_owned(),
            span: Span::default(),
        });
        let missing = |field: usize| Absence::Missing {
            field: format!("field{field}"),
        };
        node.absent(missing(0));
        node.absent(missing(0));
        assert_eq!(node.absent, [missing(0)], "said once");
        for field in 1..REASONS_MAX + 3 {
            node.absent(missing(field));
        }
        assert_eq!(node.absent.len(), REASONS_MAX);
        assert_eq!(node.absent.last(), Some(&missing(REASONS_MAX - 1)));
    }
}
