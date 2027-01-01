//! Whether every icon a view's own text names is one of the host's or one
//! the manifest declares: an `Icon`'s argument, and what a lookup table an
//! `Icon` reads may answer. A name the data gives is looked at as it is
//! drawn.

use std::collections::{BTreeMap, BTreeSet};

use kdl::{KdlDocument, KdlNode, KdlValue};
use uze_contract::icons::{ICONS, is_vocabulary};
use uze_contract::{Binding, CompiledView, Item, NodeName};

use super::document::{Place, Report, nearest};

/// How many names a suggestion offers.
const OFFERED_MAX: usize = 3;

/// What an `Icon` reads of a table.
#[derive(Default)]
struct Read {
    /// Any entry, by a value of the data.
    any: bool,
    /// Entries named outright.
    keys: BTreeSet<String>,
}

/// Reports every icon `view` names that neither the host nor `declared`
/// has, those of the tables `document` declares too when it is given.
pub fn are_named(
    view: &CompiledView,
    document: Option<&KdlDocument>,
    declared: &[&str],
    report: &mut Report<'_>,
) {
    let mut tables = BTreeMap::new();
    let parts = view.parts().map(|(_, items)| items);
    for items in parts.chain(view.templates.values().map(Vec::as_slice)) {
        arguments(items, declared, &mut tables, report);
    }
    for node in document.map(KdlDocument::nodes).unwrap_or_default() {
        if node.name().value() == "lookup"
            && let Some(read) = node
                .get(0)
                .and_then(KdlValue::as_string)
                .and_then(|name| tables.get(name))
        {
            table(node, read, declared, report);
        }
    }
}

/// Judges each `Icon`'s literal argument, and gathers the tables the rest
/// read.
fn arguments(
    items: &[Item],
    declared: &[&str],
    tables: &mut BTreeMap<String, Read>,
    report: &mut Report<'_>,
) {
    for item in items {
        let Item::Node(node) = item else {
            continue;
        };
        if node.name == NodeName::Icon {
            match node.args.first() {
                Some(Binding::Literal(serde_json::Value::String(name))) => {
                    judge(name, node.span.offset, declared, report);
                }
                Some(Binding::Lookup { table, .. }) => {
                    tables.entry(table.clone()).or_default().any = true;
                }
                Some(Binding::Label { table, key }) => {
                    let read = tables.entry(table.clone()).or_default();
                    read.keys.insert(key.clone());
                }
                _ => {}
            }
        }
        arguments(&node.children, declared, tables, report);
    }
}

/// Judges what `read` may get out of one `lookup`. An empty entry is how a
/// table says no icon.
fn table(lookup: &KdlNode, read: &Read, declared: &[&str], report: &mut Report<'_>) {
    let held = lookup
        .children()
        .map(KdlDocument::nodes)
        .unwrap_or_default();
    for entry in held {
        if !read.any && !read.keys.contains(entry.name().value()) {
            continue;
        }
        if let Some(name) = entry.get(0).and_then(KdlValue::as_string)
            && !name.is_empty()
        {
            judge(name, entry.name().offset(), declared, report);
        }
    }
    let answers = |key: &String| held.iter().any(|entry| entry.name().value() == key);
    if !read.any && read.keys.iter().all(answers) {
        return;
    }
    // The first, as the decoder keeps: one given twice it has already said.
    let default = lookup.entries().iter().find(|entry| {
        entry
            .name()
            .is_some_and(|property| property.value() == "default")
    });
    if let Some(entry) = default
        && let Some(name) = entry.value().as_string()
        && !name.is_empty()
    {
        judge(name, entry.offset(), declared, report);
    }
}

fn judge(name: &str, offset: usize, declared: &[&str], report: &mut Report<'_>) {
    if is_vocabulary(name) || declared.contains(&name) {
        return;
    }
    let offered: Vec<String> = close_to(name, declared)
        .iter()
        .map(|icon| format!("`{icon}`"))
        .collect();
    report.at(
        offset,
        format!("there is no icon `{name}`"),
        Some(match offered.as_slice() {
            [] => "name one the uze:author Skill lists in its `references/reference.md`, or \
                   declare it in the manifest with `icon \"…\" nerd=… unicode=… ascii=…`"
                .to_owned(),
            [only] => format!("did you mean {only}?"),
            [first @ .., last] => format!("did you mean {} or {last}?", first.join(", ")),
        }),
    );
}

/// The icons `name` may have meant: the one spelled almost like it, or else
/// those sharing one of its words, an icon that is the whole word first.
fn close_to<'n>(name: &str, declared: &[&'n str]) -> Vec<&'n str> {
    let known: Vec<&str> = ICONS
        .iter()
        .map(|(icon, _)| *icon)
        .chain(declared.iter().copied())
        .collect();
    let longest = known.iter().map(|icon| icon.chars().count()).max();
    if name.chars().count() > longest.unwrap_or_default() + 2 {
        return Vec::new();
    }
    if let Some(near) = nearest(name, &known) {
        return vec![near];
    }
    let words: Vec<String> = name
        .split('-')
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let mut sharing: Vec<&str> = known
        .into_iter()
        .filter(|icon| {
            icon.split('-')
                .any(|part| words.iter().any(|word| word == part))
        })
        .collect();
    sharing.sort_by_key(|icon| icon.contains('-'));
    sharing.truncate(OFFERED_MAX);
    sharing
}
