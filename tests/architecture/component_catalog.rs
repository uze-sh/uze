//! The `showcase`, `surfaces` and `links` extensions, the page that catalogs
//! them and the extension contract say the same thing: a component that joins
//! the contract is shown and documented in the same change, and the page's
//! snippets are their source.

use std::collections::BTreeSet;
use std::path::Path;

use uze_contract::Slot;
use uze_contract::catalog::{CATALOG, PropKind};
use uze_contract::component::{BlockKind, Component};

use crate::layering::repository_root;

const EXTENSIONS: [&str; 3] = [
    "extensions/showcase",
    "extensions/surfaces",
    "extensions/links",
];
const PAGE: &str = "docs/extensions/components/README.md";
const MEDIA: &str = "docs/extensions/components/media";

fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .replace("\r\n", "\n")
}

/// Every `.kdl` and `.uze` file they are made of, their tests left out.
fn sources() -> Vec<String> {
    let mut sources = Vec::new();
    for extension in EXTENSIONS {
        for file in std::fs::read_dir(repository_root().join(extension)).unwrap() {
            let path = file.unwrap().path();
            if matches!(
                path.extension().and_then(|extension| extension.to_str()),
                Some("kdl" | "uze")
            ) {
                sources.push(read(&path));
            }
        }
    }
    sources
}

/// The words of a view that stand where a node's name does: first on a line,
/// or after a brace or a semicolon, outside text.
fn nodes_named(view: &str) -> BTreeSet<String> {
    let mut outside = String::new();
    let mut quoted = false;
    for character in view.chars() {
        if character == '"' {
            quoted = !quoted;
        } else if !quoted {
            outside.push(character);
        }
    }
    outside
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(|line| line.split(['{', '}', ';']))
        .filter_map(|statement| statement.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

fn shown() -> BTreeSet<String> {
    sources()
        .iter()
        .filter_map(|source| {
            let view = Component::read(source).ok()?.block(BlockKind::View)?;
            Some(nodes_named(&source[view.start..view.end]))
        })
        .flatten()
        .collect()
}

#[test]
fn the_showcase_shows_every_component_of_the_contract() {
    let shown = shown();
    let missing: Vec<_> = CATALOG
        .iter()
        .map(|spec| spec.name.as_str())
        .filter(|name| !shown.contains(*name))
        .collect();
    assert!(
        missing.is_empty(),
        "{missing:?} joined the contract's catalog and no screen of {EXTENSIONS:?} shows them: add each \
         to the screen of its family, a scene to .demo/components/record.py and a section to {PAGE}"
    );
}

#[test]
fn the_showcase_stands_in_every_slot() {
    let sources = sources().concat();
    for slot in Slot::NAMES {
        assert!(
            sources.contains(&format!("slot=\"{slot}\"")),
            "no surface of {EXTENSIONS:?} stands in the `{slot}` slot"
        );
    }
}

/// Both halves of a region's place: a drawer writes it, and the page shows
/// the KDL that does.
#[test]
fn the_showcase_and_its_page_show_every_region() {
    let shown = shown();
    let page = read(&repository_root().join(PAGE));
    let snippets = snippets(&page);
    for spec in uze_contract::REGIONS {
        let (directive, name) = (spec.region.directive(), spec.region.name());
        let fills = |nodes: &BTreeSet<String>| nodes.contains(directive) && nodes.contains(name);
        assert!(
            fills(&shown),
            "no surface of {EXTENSIONS:?} fills its {}",
            spec.region.label()
        );
        assert!(
            snippets.iter().any(|snippet| fills(&nodes_named(snippet))),
            "{PAGE} shows no KDL that fills the {}",
            spec.region.label()
        );
    }
}

/// The blocks fenced as KDL in the page, in order.
fn snippets(page: &str) -> Vec<String> {
    page.split("```kdl\n")
        .skip(1)
        .map(|rest| rest.split("```").next().unwrap_or_default().to_owned())
        .collect()
}

/// `lines` with the indentation they all share taken off.
fn dedented(lines: &[&str]) -> String {
    let indent = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|line| format!("{}\n", line.get(indent..).unwrap_or_default()))
        .collect()
}

fn holds(source: &str, snippet: &str) -> bool {
    let lines: Vec<&str> = source.lines().collect();
    lines
        .windows(snippet.lines().count().max(1))
        .any(|window| dedented(window) == snippet)
}

#[test]
fn every_snippet_of_the_catalog_page_is_the_showcases_source() {
    let sources = sources();
    let snippets = snippets(&read(&repository_root().join(PAGE)));
    assert!(!snippets.is_empty(), "{PAGE} shows no KDL");
    for snippet in snippets {
        assert!(
            sources.iter().any(|source| holds(source, &snippet)),
            "{PAGE} shows KDL that is not in {EXTENSIONS:?}, so its recording shows something else:\n\
             {snippet}"
        );
    }
}

/// The page's `###` sections, each as its heading and its body.
fn sections(page: &str) -> Vec<(&str, &str)> {
    page.split("\n### ")
        .skip(1)
        .map(|section| section.split("\n## ").next().unwrap_or_default())
        .filter_map(|section| section.split_once('\n'))
        .collect()
}

#[test]
fn every_component_has_a_section_that_shows_it() {
    let page = read(&repository_root().join(PAGE));
    let sections = sections(&page);
    for spec in CATALOG {
        let name = spec.name.as_str();
        let (_, body) = sections
            .iter()
            .find(|(heading, _)| heading.contains(&format!("`{name}`")))
            .unwrap_or_else(|| panic!("{PAGE} has no section for `{name}`"));
        assert!(
            recordings(body)
                .iter()
                .any(|file| repository_root().join(MEDIA).join(file).is_file()),
            "{PAGE}: the section of `{name}` shows no recording of it"
        );
        assert!(
            snippets(body)
                .iter()
                .any(|snippet| nodes_named(snippet).contains(name)),
            "{PAGE}: the section of `{name}` shows no KDL that uses it"
        );
    }
}

/// The files of [`MEDIA`] `page` shows.
fn recordings(page: &str) -> BTreeSet<String> {
    page.split("(media/")
        .skip(1)
        .filter_map(|rest| rest.split(')').next())
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_catalog_page_shows_every_recording_and_no_other() {
    let page = read(&repository_root().join(PAGE));
    let shown = recordings(&page);
    let recorded: BTreeSet<String> = std::fs::read_dir(repository_root().join(MEDIA))
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(
        shown, recorded,
        "{PAGE} on the left, {MEDIA} on the right: record with .demo/components/record.py"
    );
}

/// A property that takes an address, and the action that opens one: each is
/// used by the showcase and by the KDL its page shows.
#[test]
fn the_showcase_shows_every_address_and_the_action_that_opens_one() {
    let page = read(&repository_root().join(PAGE));
    let addresses = CATALOG
        .iter()
        .flat_map(|spec| spec.props)
        .filter(|(_, kind)| *kind == PropKind::Address)
        .map(|(name, _)| (*name, format!(" {name}=\"https://")));
    let action = ("open-url", "open-url \"https://".to_owned());
    for (name, written) in addresses.chain([action]) {
        assert!(
            sources().iter().any(|source| source.contains(&written)),
            "no screen of {EXTENSIONS:?} uses `{name}`"
        );
        let (_, body) = sections(&page)
            .into_iter()
            .find(|(heading, _)| heading.contains(&format!("`{name}`")))
            .unwrap_or_else(|| panic!("{PAGE} has no section for `{name}`"));
        assert!(
            snippets(body)
                .iter()
                .any(|snippet| snippet.contains(&written)),
            "{PAGE}: the section of `{name}` shows no KDL that uses it"
        );
    }
}
