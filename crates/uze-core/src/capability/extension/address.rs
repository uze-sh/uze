//! The addresses an extension's files write, in an `open-url` action and in
//! an `href`: whether each is written one of the two ways an address is, and
//! whether the manifest wants the site it opens.

use std::collections::BTreeSet;
use std::path::Path;

use uze_contract::web::AddressTemplate;
use uze_contract::{
    Binding, CompiledExtension, CompiledView, Does, Grant, Item, Output, TemplateRefused, TextPart,
};

use super::document::Report;
use super::{Diagnostic, MANIFEST_FILE, Overlay, bounded, manifest, read_file};

/// What is wrong, and what to write instead.
type Fault = (String, Option<String>);

/// How `template` is written, or why it is not an address's.
pub(super) fn written(template: &str) -> Result<AddressTemplate, Fault> {
    AddressTemplate::read(template).map_err(|refused| match refused {
        TemplateRefused::Unreadable(why) => (why, None),
        TemplateRefused::Shape => (
            format!("`{template}` is not an address"),
            Some(
                "write `https://` out and what follows it, or one reference alone, such as \
                 \"{url}\", to a field that holds the whole address"
                    .to_owned(),
            ),
        ),
        TemplateRefused::Address(why @ uze_contract::AddressRefused::Host(_)) => (
            why.to_string(),
            Some("write the site's full name, such as `https://gitlab.com/…`".to_owned()),
        ),
        TemplateRefused::Address(why) => (why.to_string(), None),
    })
}

/// Why `template`, which `who` opens, may open nothing with `sites` wanted.
pub(super) fn ungranted(
    who: &str,
    template: &AddressTemplate,
    sites: &BTreeSet<String>,
) -> Option<Fault> {
    match template.host() {
        Some(host) if sites.contains(host) => None,
        Some(host) => {
            let grant = Grant::OpenUrl(host.to_owned());
            Some((
                format!("{who} needs `{grant}`, which the manifest does not want"),
                Some(format!("add \"{grant}\" to `wants`")),
            ))
        }
        None if sites.is_empty() => Some((
            format!("{who} opens a page, and the manifest wants no `open-url:<host>`"),
            Some("add each site it opens, such as \"open-url:gitlab.com\", to `wants`".to_owned()),
        )),
        None => None,
    }
}

/// What an author should know of the addresses in `compiled`, none of it
/// wrong: each the data gives whole, where it is written, and each site
/// wanted that nothing opens.
pub fn address_notes(
    compiled: &CompiledExtension,
    dir: &Path,
    overlay: &Overlay,
) -> Vec<Diagnostic> {
    let mut notes = Vec::new();
    let mut opened = Opened::default();
    if let Ok(source) = read_file(dir, MANIFEST_FILE, overlay) {
        let mut report = Report::new(MANIFEST_FILE, &source);
        for (template, at) in in_the_manifest(compiled, &source) {
            opened.by(&template, at, &mut report);
        }
        notes.extend(report.into_diagnostics());
    }
    for (file, view) in &compiled.views {
        let Ok(source) = read_file(dir, file, overlay) else {
            continue;
        };
        let mut report = Report::new(file, &source);
        for (template, at) in in_a_view(view) {
            opened.by(&template, at, &mut report);
        }
        notes.extend(report.into_diagnostics());
    }
    let composes = compiled
        .manifest
        .sources
        .iter()
        .any(|source| source.output == Output::View);
    if !opened.any_site && !composes {
        for site in compiled.manifest.sites().difference(&opened.sites) {
            notes.push(Diagnostic::whole(
                MANIFEST_FILE,
                format!("`open-url:{site}` is wanted, and nothing opens that site"),
                Some(format!("remove \"open-url:{site}\" from `wants`")),
            ));
        }
    }
    notes
}

/// The sites an extension's templates open.
#[derive(Default)]
struct Opened {
    sites: BTreeSet<String>,
    /// Whether the data names one, which may be any it wants.
    any_site: bool,
}

impl Opened {
    fn by(&mut self, template: &AddressTemplate, at: usize, report: &mut Report<'_>) {
        match template.host() {
            Some(host) => {
                self.sites.insert(host.to_owned());
            }
            None => self.any_site = true,
        }
        if *template == AddressTemplate::HandedOver {
            report.at(
                at,
                "the data gives this address whole: it opens only on a site the manifest wants",
                None,
            );
        }
    }
}

/// Each `open-url` of the manifest in `source`, and where it is written. It
/// compiled a moment ago, so one that no longer reads gives none.
fn in_the_manifest(compiled: &CompiledExtension, source: &str) -> Vec<(AddressTemplate, usize)> {
    let mut report = Report::new(MANIFEST_FILE, source);
    let Some(decoded) = bounded::parse(&mut report)
        .and_then(|document| manifest::decode(&document, &compiled.identity.id, &mut report))
    else {
        return Vec::new();
    };
    decoded
        .manifest
        .actions
        .iter()
        .zip(&decoded.action_places)
        .filter_map(|(action, places)| match &action.does {
            Does::OpenUrl(template) => Some((AddressTemplate::read(template).ok()?, places.does)),
            _ => None,
        })
        .collect()
}

/// Each `href` of `view`, and where its node is written.
fn in_a_view(view: &CompiledView) -> Vec<(AddressTemplate, usize)> {
    fn walk(items: &[Item], into: &mut Vec<(AddressTemplate, usize)>) {
        for item in items {
            let Item::Node(node) = item else { continue };
            if let Some(template) = node.props.get("href").and_then(template_of) {
                into.push((template, node.span.offset));
            }
            walk(&node.children, into);
        }
    }
    let mut found = Vec::new();
    for items in view.lists() {
        walk(items, &mut found);
    }
    found
}

/// A compiled `href`'s binding, read as the template it was written as.
fn template_of(binding: &Binding) -> Option<AddressTemplate> {
    match binding {
        Binding::Literal(value) => {
            AddressTemplate::of(&[TextPart::Literal(value.as_str()?.to_owned())]).ok()
        }
        Binding::Text(parts) => AddressTemplate::of(parts).ok(),
        Binding::Ref(_) | Binding::Lookup { .. } | Binding::Label { .. } => {
            Some(AddressTemplate::HandedOver)
        }
    }
}
