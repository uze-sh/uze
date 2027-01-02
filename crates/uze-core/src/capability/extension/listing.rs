//! What a catalogue says about an extension nobody installed: read from its
//! manifest alone, at the revision the catalogue is read at.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use uze_contract::{Clean, Manifest, Slot};

use super::document::Report;
use super::{MANIFEST_FILE, bounded, manifest};

/// An extension as its manifest describes it, cleaned to be drawn.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Listing {
    /// Empty when its manifest gives none: the entry's name stands for it.
    pub name: String,
    pub description: String,
    /// The places it takes in the workspace, in the order it declares them.
    pub surfaces: Vec<ListedSurface>,
    /// What it would ask to reach, as a manifest spells each grant, in the
    /// order an installed one reports them.
    pub wants: Vec<String>,
    /// The plugins it relies on, each `<plugin>@<marketplace>`.
    #[serde(default)]
    pub needs: Vec<String>,
}

/// One surface of a [`Listing`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ListedSurface {
    pub slot: Slot,
    pub title: String,
    /// The rows a band takes over each agent's pane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<u8>,
}

impl Listing {
    /// The listing of the extension `id` whose `extension.kdl` holds
    /// `bytes`; nothing when it cannot be read as one. What is wrong with a
    /// manifest is the check's to say, and a catalogue lists what it can.
    pub fn read(bytes: Vec<u8>, id: &str) -> Option<Self> {
        let source = bounded::decoded(bytes, MANIFEST_FILE).ok()?;
        let mut report = Report::new(MANIFEST_FILE, &source);
        let document = bounded::parse(&mut report)?;
        manifest::decode(&document, id, &mut report).map(|decoded| Self::from(&decoded.manifest))
    }
}

impl From<&Manifest> for Listing {
    fn from(manifest: &Manifest) -> Self {
        let clean = |text: &str| Clean::label(text).into_string();
        Self {
            name: clean(manifest.name.trim()),
            description: clean(&manifest.description),
            surfaces: manifest
                .surfaces
                .iter()
                .map(|surface| ListedSurface {
                    slot: surface.slot,
                    title: clean(surface.title.as_deref().unwrap_or(&manifest.name)),
                    rows: surface.band.map(|band| band.rows),
                })
                .collect(),
            wants: manifest
                .wants
                .iter()
                .map(|grant| grant.name().into_owned())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            needs: manifest
                .needed_plugins()
                .into_iter()
                .map(str::to_owned)
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(manifest: &str) -> Option<Listing> {
        Listing::read(manifest.as_bytes().to_vec(), "board")
    }

    #[test]
    fn a_manifest_alone_says_what_an_extension_is_and_where_it_stands() {
        let listed = listing(
            r#"protocol 1
id "board"
name "Board"
description "Phases and plans"
wants "read:checkout" "notify"
surface "panel" slot="section" view="panel.uze" source="phases"
surface "strip" slot="band" view="strip.uze" source="phases" title="Strip" rows=2
source "phases" script="panel.uze"
"#,
        )
        .expect("no view is read to list it");
        assert_eq!(listed.name, "Board");
        assert_eq!(listed.description, "Phases and plans");
        assert_eq!(listed.wants, ["notify", "read:checkout"]);
        let places: Vec<_> = listed
            .surfaces
            .iter()
            .map(|surface| (surface.slot, surface.title.as_str(), surface.rows))
            .collect();
        assert_eq!(
            places,
            [
                (Slot::Section, "Board", None),
                (Slot::Band, "Strip", Some(2))
            ],
            "a surface with no title takes the extension's"
        );
    }

    #[test]
    fn what_cannot_be_read_as_a_manifest_is_not_listed_from() {
        assert_eq!(listing("protocol {{{"), None);
        assert_eq!(listing("protocol 99\nid \"board\"\n"), None);
    }
}
