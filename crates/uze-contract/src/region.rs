//! The regions a surface has beside its body, and what each may hold.
//!
//! A surface is a body, the nodes at the top level of its view, and a closed
//! set of named regions the host places. Each region has a default the host
//! draws, which the view replaces. [`REGIONS`] is the one table that says
//! which surface has which region and what goes in it: the check, the
//! binder, the editor and the generated reference all read it.

use serde::{Deserialize, Serialize};

use crate::catalog::NodeName;
use crate::compiled::Item;
use crate::manifest::Slot;

/// The directive a view writes its header's regions in.
pub const HEADER: &str = "header";

/// The most cells a `Text` or a `Badge` takes on a header's row, and the
/// widest `min-width` a node there may ask for.
pub const HEADER_NODE_MAX: u16 = 24;

/// What no node on a header's row takes: how many stand there, how they
/// share the row and how they are cut are the host's.
pub const HEADER_REFUSED_PROPS: &[&str] =
    &["each", "grow", "sticky", "truncate", "marquee", "primary"];

/// A named place of a surface the host lays out and a view may fill.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub enum Region {
    HeaderTitle,
    HeaderTrailing,
}

impl Region {
    /// The word the region is written with, inside [`HEADER`].
    pub fn name(self) -> &'static str {
        match self {
            Self::HeaderTitle => "title",
            Self::HeaderTrailing => "trailing",
        }
    }

    pub fn doc(self) -> &'static str {
        match self {
            Self::HeaderTitle => {
                "The start of the header's row: a text in place of the manifest's title, one `Tabs`, or `#false` for nothing."
            }
            Self::HeaderTrailing => {
                "The end of the header's row: compact nodes, laid out and cut by the host."
            }
        }
    }

    /// What stands there when the view says nothing of it.
    pub fn default_doc(self) -> &'static str {
        match self {
            Self::HeaderTitle => "the surface's title, from the manifest",
            Self::HeaderTrailing => "nothing",
        }
    }

    /// The region `name` writes inside [`HEADER`], on any surface.
    pub fn in_header(name: &str) -> Option<Self> {
        REGIONS
            .iter()
            .map(|spec| spec.region)
            .find(|region| region.name() == name)
    }
}

/// What a view puts in a region.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fill {
    /// Nothing, not even the default.
    Hidden,
    /// Literal text.
    Text(String),
    Nodes(Vec<Item>),
}

impl Fill {
    pub fn items(&self) -> &[Item] {
        match self {
            Self::Nodes(items) => items,
            Self::Hidden | Self::Text(_) => &[],
        }
    }
}

/// One region of one kind of surface.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RegionSpec {
    pub region: Region,
    pub slot: Slot,
    /// It takes a literal text.
    pub text: bool,
    /// `#false` leaves it empty.
    pub hides: bool,
    pub nodes: &'static [NodeName],
}

pub const REGIONS: &[RegionSpec] = &[
    RegionSpec {
        region: Region::HeaderTitle,
        slot: Slot::Drawer,
        text: true,
        hides: true,
        nodes: &[NodeName::Tabs],
    },
    RegionSpec {
        region: Region::HeaderTrailing,
        slot: Slot::Drawer,
        text: false,
        hides: false,
        nodes: &[
            NodeName::Text,
            NodeName::Badge,
            NodeName::Icon,
            NodeName::Pips,
            NodeName::Elapsed,
            NodeName::Activity,
            NodeName::Tabs,
            NodeName::Button,
        ],
    },
];

/// What `region` is on a surface standing in `slot`, or `None` when that
/// surface has no such region.
pub fn region_of(region: Region, slot: Slot) -> Option<&'static RegionSpec> {
    REGIONS
        .iter()
        .find(|spec| spec.region == region && spec.slot == slot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_says_which_surfaces_have_it_and_what_it_holds() {
        let title = region_of(Region::HeaderTitle, Slot::Drawer).expect("a drawer has a title");
        assert!(title.text && title.hides);
        assert_eq!(title.nodes, [NodeName::Tabs]);

        let trailing = region_of(Region::HeaderTrailing, Slot::Drawer).expect("and an end");
        assert!(!trailing.text && !trailing.hides);
        for held in [NodeName::Badge, NodeName::Tabs, NodeName::Button] {
            assert!(trailing.nodes.contains(&held), "{held:?}");
        }
        for kept_out in [NodeName::List, NodeName::Toggle, NodeName::Kbd] {
            assert!(!trailing.nodes.contains(&kept_out), "{kept_out:?}");
        }

        for slot in [
            Slot::View,
            Slot::Section,
            Slot::Status,
            Slot::Band,
            Slot::Overlay,
            Slot::Bar,
        ] {
            assert_eq!(region_of(Region::HeaderTitle, slot), None, "{slot:?}");
            assert_eq!(region_of(Region::HeaderTrailing, slot), None, "{slot:?}");
        }
    }

    #[test]
    fn a_region_is_written_once_per_surface_and_says_what_it_is() {
        for spec in REGIONS {
            let same = |other: &&RegionSpec| other.region == spec.region && other.slot == spec.slot;
            assert_eq!(REGIONS.iter().filter(same).count(), 1, "{spec:?}");
            assert_eq!(Region::in_header(spec.region.name()), Some(spec.region));
            assert!(!spec.region.doc().is_empty());
        }
        assert_eq!(Region::in_header("leading"), None);
    }
}
