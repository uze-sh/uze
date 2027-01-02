//! A view after it was read and checked: what the engine binds to data.
//!
//! Produced only by the decoder in `uze-core`, which refuses anything the
//! catalog does not allow before one of these exists, so whoever holds a
//! [`CompiledView`] may trust its shape and never parses a document again.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::Identity;
use crate::binding::{Binding, Condition, Path};
use crate::catalog::NodeName;
use crate::manifest::Manifest;
use crate::region::{Fill, Region};

/// Where something was written, in the source file: a byte offset and a
/// length. Kept on every node so the inspector and a later diagnostic can
/// point back at the line that produced what is on screen.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub offset: usize,
    pub len: usize,
}

/// An extension ready to be hosted: its manifest and every view its
/// surfaces name, compiled.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompiledExtension {
    pub identity: Identity,
    pub manifest: Manifest,
    /// By the view file's path as the manifest names it.
    pub views: BTreeMap<String, CompiledView>,
}

impl CompiledExtension {
    pub fn view_of(&self, surface: &str) -> Option<&CompiledView> {
        let surface = self.manifest.surface(surface)?;
        self.views.get(&surface.view)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CompiledView {
    /// The view file's path, relative to the extension's directory.
    pub file: String,
    /// The top-level nodes, in order.
    pub items: Vec<Item>,
    /// What the view puts in its surface's regions; one it says nothing of
    /// keeps the host's default.
    #[serde(default)]
    pub regions: BTreeMap<Region, Fill>,
    pub templates: BTreeMap<String, Vec<Item>>,
    pub lookups: Vec<Lookup>,
}

/// The most entries one bind of a view may walk: each node it considers and
/// each `use` it follows, once per place it stands and per item of an
/// `each`. What the bind spends is bounded by this, not only what it draws:
/// a template used ten times by one used ten times draws little and walks
/// a lot. A view whose templates alone expand past it is refused by the
/// check; one whose data takes it past is folded by the binder.
pub const EXPANSION_MAX: usize = 20_000;

impl CompiledView {
    /// The view's items by where they stand, in the order they are bound:
    /// each region it fills, then its body (`None`).
    pub fn parts(&self) -> impl Iterator<Item = (Option<Region>, &[Item])> {
        self.regions
            .iter()
            .map(|(region, fill)| (Some(*region), fill.items()))
            .chain(std::iter::once((None, self.items.as_slice())))
    }

    /// Every list of items the view is written in: its regions', its
    /// body's and its templates'.
    pub fn lists(&self) -> impl Iterator<Item = &[Item]> {
        self.parts()
            .map(|(_, items)| items)
            .chain(self.templates.values().map(Vec::as_slice))
    }

    /// The actions a node of the view names, drawn or not.
    pub fn named_actions(&self) -> BTreeSet<&str> {
        let mut named = BTreeSet::new();
        for items in self.lists() {
            actions_named_in(items, &mut named);
        }
        named
    }

    /// Whether the header has a row: one whose title is hidden and that
    /// holds nothing else has none.
    pub fn has_header_row(&self) -> bool {
        self.regions.get(&Region::HeaderTitle) != Some(&Fill::Hidden)
            || self.regions.contains_key(&Region::HeaderTrailing)
    }

    /// Where a header begins whose row could be left with nothing on it: no
    /// title, and every node of it drawn only at times.
    pub fn header_may_be_empty(&self) -> Option<Span> {
        if self.regions.get(&Region::HeaderTitle) != Some(&Fill::Hidden) {
            return None;
        }
        let trailing = self.regions.get(&Region::HeaderTrailing)?.items();
        let stays = trailing
            .iter()
            .any(|item| always_stands(item, &self.templates, &mut Vec::new()));
        let first = match trailing.first()? {
            Item::Node(node) => node.span,
            Item::Use { span, .. } => *span,
        };
        (!stays).then_some(first)
    }

    /// The entries one bind walks when every `each` repeats once: each
    /// node and each `use` once per place it stands, through the templates.
    /// Saturates rather than overflows. A `use` naming no template counts
    /// one, and a cycle (which the check refuses) is cut where it closes.
    pub fn expansion(&self) -> usize {
        let mut sizes = BTreeMap::new();
        self.parts().fold(0, |total: usize, (_, items)| {
            total.saturating_add(expansion_of(items, &self.templates, &mut sizes))
        })
    }

    /// Every `sticky=#true` that could not keep its node in sight, in the
    /// order they are written. The body's alone: a region never scrolls.
    pub fn misplaced_sticky(&self) -> Vec<MisplacedSticky> {
        let mut misplaced = Vec::new();
        let mut path = Vec::new();
        opening_level(&self.items, &mut path, &mut misplaced);
        for items in self.templates.values() {
            nowhere_near_the_top(items, &mut path, &mut misplaced);
        }
        misplaced
    }
}

/// A node whose `sticky` could not keep it in sight.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MisplacedSticky {
    /// Its place as child indexes, from the view's top-level items or, for
    /// one in a template, from the template's.
    pub path: Vec<usize>,
    pub span: Span,
    pub fault: StickyFault,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StickyFault {
    /// Neither at the top of the view nor directly in the one `Stack` that
    /// is all of it.
    NotOpening,
    /// Something before it scrolls.
    AfterWhatScrolls,
    /// `each` repeats it, so its height would be the data's.
    Repeated,
    /// Nothing after it scrolls.
    NothingScrolls,
}

impl StickyFault {
    pub fn said(self) -> &'static str {
        match self {
            Self::NotOpening => "only what opens the view can stay in sight",
            Self::AfterWhatScrolls => "a sticky node goes before everything that scrolls",
            Self::Repeated => "a node `each` repeats cannot stay in sight",
            Self::NothingScrolls => {
                "nothing after this node scrolls, so it has nothing to stay over"
            }
        }
    }

    pub fn suggestion(self) -> &'static str {
        match self {
            Self::NotOpening => {
                "move it to the top of the view, or directly inside the one `Stack` that holds it all"
            }
            Self::AfterWhatScrolls => "move it up, or write `sticky=#true` on every node before it",
            Self::Repeated => "wrap them in one `Row sticky=#true`",
            Self::NothingScrolls => "remove `sticky`, or put what scrolls after it",
        }
    }
}

fn opening_level(items: &[Item], path: &mut Vec<usize>, misplaced: &mut Vec<MisplacedSticky>) {
    let head = items.iter().take_while(|item| is_sticky(item)).count();
    for (index, item) in items.iter().enumerate() {
        let Item::Node(node) = item else { continue };
        path.push(index);
        let fault = match node {
            _ if !is_sticky(item) => None,
            node if node.each.is_some() && !node.name.repeats_rows() => Some(StickyFault::Repeated),
            _ if index > head => Some(StickyFault::AfterWhatScrolls),
            _ if head == items.len() => Some(StickyFault::NothingScrolls),
            _ => None,
        };
        misplaced.extend(fault.map(|fault| MisplacedSticky {
            path: path.clone(),
            span: node.span,
            fault,
        }));
        let is_the_view = path.len() == 1
            && items.len() == 1
            && node.name == NodeName::Stack
            && node.each.is_none();
        match is_the_view {
            true => opening_level(&node.children, path, misplaced),
            false => nowhere_near_the_top(&node.children, path, misplaced),
        }
        path.pop();
    }
}

fn nowhere_near_the_top(
    items: &[Item],
    path: &mut Vec<usize>,
    misplaced: &mut Vec<MisplacedSticky>,
) {
    for (index, item) in items.iter().enumerate() {
        let Item::Node(node) = item else { continue };
        path.push(index);
        if is_sticky(item) {
            misplaced.push(MisplacedSticky {
                path: path.clone(),
                span: node.span,
                fault: StickyFault::NotOpening,
            });
        }
        nowhere_near_the_top(&node.children, path, misplaced);
        path.pop();
    }
}

fn actions_named_in<'a>(items: &'a [Item], named: &mut BTreeSet<&'a str>) {
    for item in items {
        let Item::Node(node) = item else { continue };
        if let Some(Binding::Literal(serde_json::Value::String(action))) = node.props.get("action")
        {
            named.insert(action);
        }
        actions_named_in(&node.children, named);
    }
}

fn is_sticky(item: &Item) -> bool {
    matches!(
        item,
        Item::Node(node) if matches!(
            node.props.get("sticky"),
            Some(Binding::Literal(serde_json::Value::Bool(true)))
        )
    )
}

/// Whether `item` puts a node where it stands whatever the data holds.
fn always_stands<'a>(
    item: &'a Item,
    templates: &'a BTreeMap<String, Vec<Item>>,
    through: &mut Vec<&'a str>,
) -> bool {
    match item {
        Item::Node(node) => node.condition.is_none(),
        Item::Use { template, .. } if through.contains(&template.as_str()) => false,
        Item::Use { template, .. } => {
            through.push(template);
            let stands = templates
                .get(template)
                .into_iter()
                .flatten()
                .any(|item| always_stands(item, templates, through));
            through.pop();
            stands
        }
    }
}

fn expansion_of<'a>(
    items: &'a [Item],
    templates: &'a BTreeMap<String, Vec<Item>>,
    sizes: &mut BTreeMap<&'a str, usize>,
) -> usize {
    items.iter().fold(0usize, |total, item| {
        let below = match item {
            Item::Node(node) => expansion_of(&node.children, templates, sizes),
            Item::Use { template, .. } => template_expansion(template, templates, sizes),
        };
        total.saturating_add(1).saturating_add(below)
    })
}

fn template_expansion<'a>(
    template: &str,
    templates: &'a BTreeMap<String, Vec<Item>>,
    sizes: &mut BTreeMap<&'a str, usize>,
) -> usize {
    let Some((name, items)) = templates.get_key_value(template) else {
        return 0;
    };
    if let Some(size) = sizes.get(name.as_str()) {
        return *size;
    }
    sizes.insert(name, 0);
    let size = expansion_of(items, templates, sizes);
    sizes.insert(name, size);
    size
}

/// One entry of a node list: a node, or a template used in its place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Item {
    Node(Node),
    /// `use "name"`: the template's items, bound against the current item.
    Use {
        template: String,
        span: Span,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub name: NodeName,
    /// Positional arguments, already checked against the catalog's kinds.
    pub args: Vec<Binding>,
    /// Properties by name, without `each`, `when`, `unless`, `show` and
    /// `show-any`, which are lifted into [`Node::each`] and
    /// [`Node::condition`].
    pub props: BTreeMap<String, Binding>,
    /// Repeat this node once per element of the list found here.
    pub each: Option<Path>,
    pub condition: Option<Condition>,
    pub children: Vec<Item>,
    pub span: Span,
}

/// A table that maps a value to a role, a label or a symbol, so a program
/// says `partial` and the view decides that reads as `warning`.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Lookup {
    pub name: String,
    /// The locale this table speaks, or `None` for a table every locale
    /// shares.
    pub locale: Option<String>,
    /// Used when a value has no entry.
    pub default: Option<String>,
    pub entries: BTreeMap<String, String>,
}

/// The entry `table` gives `value` in `locale`: that locale's table, else
/// the one with no locale, else the first table of that name; then the
/// entry, else the table's default.
pub fn look_up<'a>(
    lookups: &'a [Lookup],
    table: &str,
    value: &str,
    locale: &str,
) -> Option<&'a str> {
    let named = || lookups.iter().filter(|lookup| lookup.name == table);
    let chosen = named()
        .find(|lookup| lookup.locale.as_deref() == Some(locale))
        .or_else(|| named().find(|lookup| lookup.locale.is_none()))
        .or_else(|| named().next())?;
    chosen
        .entries
        .get(value)
        .or(chosen.default.as_ref())
        .map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(locale: Option<&str>, entries: &[(&str, &str)], default: Option<&str>) -> Lookup {
        Lookup {
            name: "t".into(),
            locale: locale.map(str::to_owned),
            default: default.map(str::to_owned),
            entries: entries
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        }
    }

    #[test]
    fn a_lookup_follows_the_locale_then_falls_back() {
        let lookups = vec![
            table(Some("pt"), &[("next", "▶ executar fase")], None),
            table(Some("en"), &[("next", "▶ run phase")], None),
        ];
        assert_eq!(
            look_up(&lookups, "t", "next", "pt"),
            Some("▶ executar fase")
        );
        assert_eq!(look_up(&lookups, "t", "next", "en"), Some("▶ run phase"));
        assert_eq!(
            look_up(&lookups, "t", "next", "fr"),
            Some("▶ executar fase")
        );
    }

    fn text() -> Item {
        Item::Node(Node {
            name: NodeName::Text,
            args: Vec::new(),
            props: BTreeMap::new(),
            each: None,
            condition: None,
            children: Vec::new(),
            span: Span::default(),
        })
    }

    fn node(name: NodeName, sticky: bool, each: bool, children: Vec<Item>) -> Item {
        let Item::Node(mut node) = text() else {
            unreachable!("text is a node")
        };
        node.name = name;
        node.children = children;
        node.each = each.then(|| Path::parse("rows").expect("a field"));
        if sticky {
            node.props.insert(
                "sticky".into(),
                Binding::Literal(serde_json::Value::Bool(true)),
            );
        }
        Item::Node(node)
    }

    fn faults(items: Vec<Item>) -> Vec<(Vec<usize>, StickyFault)> {
        let view = CompiledView {
            items,
            ..CompiledView::default()
        };
        view.misplaced_sticky()
            .into_iter()
            .map(|misplaced| (misplaced.path, misplaced.fault))
            .collect()
    }

    #[test]
    fn sticky_stands_only_ahead_of_what_scrolls() {
        use NodeName::{Badge, List, Row, Stack, Table, Tabs};
        let tabs = || node(Tabs, true, false, Vec::new());
        let list = || node(List, false, true, Vec::new());
        let one_stack = |children| vec![node(Stack, false, false, children)];

        assert_eq!(faults(vec![tabs(), list()]), []);
        assert_eq!(faults(one_stack(vec![tabs(), tabs(), list()])), []);
        assert_eq!(faults(vec![tabs(), uses("rows", 1).remove(0)]), []);
        for rows in [List, Table] {
            assert_eq!(faults(vec![node(rows, true, true, Vec::new()), list()]), []);
        }

        assert_eq!(
            faults(vec![list(), tabs()]),
            [(vec![1], StickyFault::AfterWhatScrolls)]
        );
        assert_eq!(
            faults(one_stack(vec![
                tabs(),
                uses("head", 1).remove(0),
                tabs(),
                list()
            ])),
            [(vec![0, 2], StickyFault::AfterWhatScrolls)]
        );
        assert_eq!(
            faults(vec![node(Badge, true, true, Vec::new()), list()]),
            [(vec![0], StickyFault::Repeated)]
        );
        assert_eq!(
            faults(one_stack(vec![tabs(), tabs()])),
            [
                (vec![0, 0], StickyFault::NothingScrolls),
                (vec![0, 1], StickyFault::NothingScrolls)
            ]
        );
        assert_eq!(
            faults(vec![node(Stack, true, false, vec![list()])]),
            [(vec![0], StickyFault::NothingScrolls)]
        );
        assert_eq!(
            faults(vec![
                tabs(),
                node(List, false, true, vec![node(Row, true, false, Vec::new())])
            ]),
            [(vec![1, 0], StickyFault::NotOpening)]
        );
        assert_eq!(
            faults(vec![node(Stack, false, true, vec![tabs(), list()])]),
            [(vec![0, 0], StickyFault::NotOpening)],
            "a repeated `Stack` is not the whole view"
        );
        assert_eq!(
            faults(one_stack(vec![node(
                Stack,
                false,
                false,
                vec![tabs(), list()]
            )])),
            [(vec![0, 0, 0], StickyFault::NotOpening)]
        );

        let mut in_template = CompiledView {
            items: uses("head", 1),
            ..CompiledView::default()
        };
        in_template
            .templates
            .insert("head".into(), vec![tabs(), list()]);
        assert_eq!(
            in_template.misplaced_sticky()[0].fault,
            StickyFault::NotOpening
        );
    }

    fn uses(template: &str, times: usize) -> Vec<Item> {
        (0..times)
            .map(|_| Item::Use {
                template: template.to_owned(),
                span: Span::default(),
            })
            .collect()
    }

    #[test]
    fn a_template_fan_out_expands_to_every_entry_it_walks() {
        let mut view = CompiledView {
            items: uses("t2", 1),
            ..CompiledView::default()
        };
        view.templates.insert("t0".into(), vec![text()]);
        view.templates.insert("t1".into(), uses("t0", 10));
        view.templates.insert("t2".into(), uses("t1", 10));
        // 1 use of t2, 10 uses of t1, 100 uses of t0, 100 texts.
        assert_eq!(view.expansion(), 211);
    }

    #[test]
    fn expansion_counts_what_the_header_holds() {
        let mut view = CompiledView {
            items: uses("row", 1),
            ..CompiledView::default()
        };
        view.templates.insert("row".into(), vec![text(), text()]);
        assert_eq!(view.expansion(), 3);
        let mut trailing = uses("row", 2);
        trailing.push(text());
        view.regions
            .insert(Region::HeaderTrailing, Fill::Nodes(trailing));
        view.regions
            .insert(Region::HeaderTitle, Fill::Text("Milestone".into()));
        // The body's three, two uses of two texts, and a text.
        assert_eq!(view.expansion(), 10);
    }

    #[test]
    fn a_headers_tabs_take_no_place_from_a_sticky_head() {
        use NodeName::{List, Tabs};
        let view = CompiledView {
            items: vec![
                node(Tabs, true, false, Vec::new()),
                node(List, false, true, Vec::new()),
            ],
            regions: BTreeMap::from([(
                Region::HeaderTrailing,
                Fill::Nodes(vec![node(Tabs, false, false, Vec::new())]),
            )]),
            ..CompiledView::default()
        };
        assert_eq!(view.misplaced_sticky(), []);
    }

    #[test]
    fn a_view_compiled_without_regions_still_reads() {
        let view = CompiledView {
            file: "board.uze".into(),
            items: vec![text()],
            ..CompiledView::default()
        };
        let mut written = serde_json::to_value(&view).expect("it is written");
        written
            .as_object_mut()
            .expect("an object")
            .remove("regions")
            .expect("it names its regions");
        let read: CompiledView = serde_json::from_value(written).expect("it reads");
        assert_eq!(read, view);
    }

    #[test]
    fn a_header_has_no_row_only_when_nothing_was_written_to_stand_there() {
        let view = |regions: Vec<(Region, Fill)>| CompiledView {
            regions: regions.into_iter().collect(),
            ..CompiledView::default()
        };
        let trailing = || (Region::HeaderTrailing, Fill::Nodes(vec![text()]));
        assert!(view(vec![]).has_header_row());
        assert!(view(vec![(Region::HeaderTitle, Fill::Text("GSD".into()))]).has_header_row());
        assert!(!view(vec![(Region::HeaderTitle, Fill::Hidden)]).has_header_row());
        assert!(view(vec![(Region::HeaderTitle, Fill::Hidden), trailing()]).has_header_row());
    }

    #[test]
    fn a_twelve_level_fan_out_saturates_far_past_the_bound() {
        let mut view = CompiledView {
            items: uses("t12", 1),
            ..CompiledView::default()
        };
        view.templates.insert("t0".into(), vec![text()]);
        for level in 1..=12 {
            view.templates
                .insert(format!("t{level}"), uses(&format!("t{}", level - 1), 10));
        }
        assert!(view.expansion() > EXPANSION_MAX);
    }

    #[test]
    fn a_cycle_or_a_missing_template_is_counted_once() {
        let mut view = CompiledView {
            items: uses("a", 1),
            ..CompiledView::default()
        };
        view.templates.insert("a".into(), uses("b", 1));
        view.templates.insert("b".into(), uses("a", 1));
        assert_eq!(view.expansion(), 3);
        let missing = CompiledView {
            items: uses("nowhere", 2),
            ..CompiledView::default()
        };
        assert_eq!(missing.expansion(), 2);
    }

    #[test]
    fn a_missing_value_draws_the_default() {
        let lookups = vec![table(None, &[("partial", "warning")], Some("muted"))];
        assert_eq!(look_up(&lookups, "t", "partial", "pt"), Some("warning"));
        assert_eq!(look_up(&lookups, "t", "other", "pt"), Some("muted"));
        assert_eq!(look_up(&lookups, "missing", "x", "pt"), None);
    }
}
