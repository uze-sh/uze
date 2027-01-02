//! What a view asks of its fixture and does not get, a field it lacks or an
//! icon it names that there is none of, an `id` its form's item should have,
//! found by binding it the way the
//! workspace does: once for every choice of every `Tabs` it declares, since
//! a field under a second tab is never reached while the first one shows.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use uze_contract::{Binding, CompiledExtension, CompiledView, Item, NodeName, Span};

use super::{Absence, DeclaredExtension, TraceNode};

/// Past this many combinations of tab choices, each tab is bound once with
/// the others at their first, rather than every combination.
pub const TAB_COMBINATIONS_MAX: usize = 64;

/// What a fixture leaves one of a surface's nodes without.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Gap {
    /// The field the node reaches for.
    Field(String),
    /// An icon: the fixture gives a name none has.
    Icon(String),
    /// The `id` of the item a `Form` is for: what is typed in the form ends
    /// when any of the item changes.
    FormItemId,
}

/// A [`Gap`], and the node and the fixture it is between.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureGap {
    pub surface: String,
    /// The view file, as the manifest names it.
    pub view: String,
    /// The fixture the source is fed by.
    pub fixture: String,
    pub span: Span,
    pub gap: Gap,
}

/// Every [`Gap`] between the surfaces of `compiled` and their fixtures,
/// once per view and place. `fixtures` holds each source's
/// fixture that read; a surface whose source has none is left alone.
pub fn fixture_gaps(
    compiled: &CompiledExtension,
    fixtures: &BTreeMap<String, Value>,
    locale: &str,
) -> Vec<FixtureGap> {
    let mut found = Vec::new();
    let mut said = BTreeSet::new();
    for surface in &compiled.manifest.surfaces {
        let Some(fixture) = compiled
            .manifest
            .source(&surface.source)
            .and_then(|source| source.fixture().map(str::to_owned))
            .filter(|_| fixtures.contains_key(&surface.source))
        else {
            continue;
        };
        let Some(view) = compiled.views.get(&surface.view) else {
            continue;
        };
        for choices in tab_choices(view) {
            let mut engine = DeclaredExtension::new(compiled.clone(), locale);
            for (source, data) in fixtures {
                engine.set_data(source.clone(), Ok(data.clone()));
            }
            for (id, value) in choices {
                engine.set_ui(&surface.id, id, value);
            }
            let Some(trace) = engine.trace(&surface.id) else {
                continue;
            };
            let mut missing = Vec::new();
            for nodes in trace.lists() {
                collect(nodes, &mut missing);
            }
            for (span, gap) in missing {
                // Two surfaces drawing one view over one source, or two
                // choices of a tab drawing one node, find the same field
                // missing at the same place: said once.
                if said.insert((surface.view.clone(), span.offset, gap.clone())) {
                    found.push(FixtureGap {
                        surface: surface.id.clone(),
                        view: surface.view.clone(),
                        fixture: fixture.clone(),
                        span,
                        gap,
                    });
                }
            }
        }
    }
    found.sort_by(|a, b| (&a.view, a.span.offset).cmp(&(&b.view, b.span.offset)));
    found
}

/// Every field a node was not drawn for because the data lacks it, and
/// every name it gave that no icon has, and every form for an item with no
/// `id`. A `when`
/// that some item answered is the presence test doing its job on the
/// others, so it is said only when no item ever held the field: then it is
/// likely misspelled.
fn collect(nodes: &[TraceNode], into: &mut Vec<(Span, Gap)>) {
    for node in nodes {
        if node.for_an_unnamed_item {
            into.push((node.span, Gap::FormItemId));
        }
        for absence in &node.absent {
            let gap = match absence {
                Absence::Missing { field } | Absence::EachMissing { field } => {
                    Gap::Field(field.clone())
                }
                Absence::UnknownIcon { name } => Gap::Icon(name.clone()),
                Absence::When {
                    field,
                    missing: true,
                } if node.drawn == 0 => Gap::Field(field.clone()),
                _ => continue,
            };
            into.push((node.span, gap));
        }
        collect(&node.children, into);
    }
}

/// The UI values to bind `view` under: every combination of its tabs'
/// choices, or, past [`TAB_COMBINATIONS_MAX`], each choice of each tab
/// alone. A view with no tabs is bound once, as it opens.
fn tab_choices(view: &CompiledView) -> Vec<Vec<(String, String)>> {
    let mut tabs = Vec::new();
    for items in view.lists() {
        find_tabs(items, &mut tabs);
    }
    tabs.dedup_by(|a, b| a.0 == b.0);
    let combinations = tabs
        .iter()
        .map(|(_, values)| values.len().max(1))
        .try_fold(1usize, |product, count| product.checked_mul(count))
        .unwrap_or(usize::MAX);
    if combinations > TAB_COMBINATIONS_MAX {
        let mut each = vec![Vec::new()];
        for (id, values) in &tabs {
            for value in values {
                each.push(vec![(id.clone(), value.clone())]);
            }
        }
        return each;
    }
    tabs.iter().fold(vec![Vec::new()], |sets, (id, values)| {
        sets.iter()
            .flat_map(|set| {
                values.iter().map(move |value| {
                    let mut with = set.clone();
                    with.push((id.clone(), value.clone()));
                    with
                })
            })
            .collect()
    })
}

/// Each `Tabs` with an `id`, and the values of its tabs, in view order.
fn find_tabs(items: &[Item], into: &mut Vec<(String, Vec<String>)>) {
    for item in items {
        let Item::Node(node) = item else {
            continue;
        };
        // Each tab whose choice the view says outright; one whose label is
        // bound to data, or one a template brings, is bound as it opens.
        if node.name == NodeName::Tabs
            && let Some(Binding::Literal(Value::String(id))) = node.props.get("id")
        {
            let values: Vec<String> = node
                .children
                .iter()
                .filter_map(|child| match child {
                    Item::Node(tab) => super::bind::tab_value(tab),
                    Item::Use { .. } => None,
                })
                .collect();
            if !values.is_empty() {
                into.push((id.clone(), values));
            }
        }
        find_tabs(&node.children, into);
    }
}
