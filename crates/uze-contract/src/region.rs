//! The regions a surface has beside its body, and what each may hold.
//!
//! A surface is a body, the nodes at the top level of its view, and a closed
//! set of named regions the host places. Each region has a default the host
//! draws, which the view replaces. [`REGIONS`] is the one table that says
//! which surface has which region and what goes in it. The check, the editor
//! and the generated reference read it. The binder binds the regions the
//! check let through, and the workspace draws them: a test there draws each
//! node the table allows.

use serde::{Deserialize, Serialize};

use crate::catalog::NodeName;
use crate::compiled::Item;
use crate::manifest::Slot;

/// The directive a view writes its header's regions in.
pub const HEADER: &str = "header";

/// The most cells a `Text` or a `Badge` takes on a header's row, and the
/// widest `min-width` a node there may ask for.
pub const HEADER_NODE_MAX: u16 = 24;

/// The most nodes a region's end of a header's row is written with. What a
/// template places counts once for each place it is used.
pub const HEADER_TRAILING_MAX: usize = 8;

/// What no node on a header's row takes: how many stand there, how they
/// share the row and how they are cut are the host's, and a link there
/// would have no key.
pub const HEADER_REFUSED_PROPS: &[&str] = &[
    "each", "grow", "sticky", "truncate", "marquee", "primary", "href",
];

/// A named place of a surface the host lays out and a view may fill.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub enum Region {
    HeaderTitle,
    HeaderTrailing,
}

impl Region {
    /// The directive the region is written in, at the top of a view.
    pub fn directive(self) -> &'static str {
        match self {
            Self::HeaderTitle | Self::HeaderTrailing => HEADER,
        }
    }

    /// The word the region is written with, inside its directive.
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

    /// What the region is called where there is more than one directive's:
    /// its directive and its name.
    pub fn label(self) -> String {
        format!("{} {}", self.directive(), self.name())
    }

    /// Whether nothing stands there until a view fills it.
    pub fn starts_empty(self) -> bool {
        match self {
            Self::HeaderTitle => false,
            Self::HeaderTrailing => true,
        }
    }

    /// The region `name` writes inside `directive`, on any surface.
    pub fn named(directive: &str, name: &str) -> Option<Self> {
        REGIONS
            .iter()
            .map(|spec| spec.region)
            .find(|region| region.directive() == directive && region.name() == name)
    }

    /// The region `name` writes, whatever directive it belongs to.
    pub fn any_named(name: &str) -> Option<Self> {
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

/// What a view may put in a region that every surface drawing it has.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Held {
    pub region: Region,
    pub text: bool,
    pub hides: bool,
    pub nodes: Vec<NodeName>,
}

/// What `region` takes of a view drawn by surfaces in `slots`, by `table`:
/// what every one of them that has the region takes. With none that has it,
/// or none known, what every surface in the table takes. `None` when the
/// table has no such region.
pub fn held_in(table: &[RegionSpec], region: Region, slots: &[Slot]) -> Option<Held> {
    let rows = || table.iter().filter(|spec| spec.region == region);
    let drawn = |spec: &&RegionSpec| slots.contains(&spec.slot);
    let any = rows().any(|spec| drawn(&spec));
    rows()
        .filter(|spec| !any || drawn(spec))
        .fold(None, |held: Option<Held>, spec| {
            Some(match held {
                None => Held {
                    region,
                    text: spec.text,
                    hides: spec.hides,
                    nodes: spec.nodes.to_vec(),
                },
                Some(mut held) => {
                    held.text &= spec.text;
                    held.hides &= spec.hides;
                    held.nodes.retain(|node| spec.nodes.contains(node));
                    held
                }
            })
        })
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
            let (directive, name) = (spec.region.directive(), spec.region.name());
            assert_eq!(Region::named(directive, name), Some(spec.region));
            assert_eq!(
                Region::named("foot", name),
                None,
                "{name} is its directive's"
            );
            assert_eq!(spec.region.label(), format!("{directive} {name}"));
            assert!(!spec.region.doc().is_empty());
        }
        assert_eq!(Region::named(HEADER, "leading"), None);
    }

    #[test]
    fn what_a_region_takes_is_what_every_surface_drawing_the_view_takes() {
        let section = RegionSpec {
            region: Region::HeaderTrailing,
            slot: Slot::Section,
            text: true,
            hides: false,
            nodes: &[NodeName::Badge, NodeName::List],
        };
        let table: Vec<RegionSpec> = REGIONS.iter().copied().chain([section]).collect();
        let nodes = |slots: &[Slot]| {
            held_in(&table, Region::HeaderTrailing, slots)
                .expect("in the table")
                .nodes
        };
        assert_eq!(nodes(&[Slot::Section]), section.nodes);
        assert!(nodes(&[Slot::Drawer]).contains(&NodeName::Button));
        for both in [&[Slot::Drawer, Slot::Section][..], &[], &[Slot::Band]] {
            assert_eq!(nodes(both), [NodeName::Badge], "{both:?}");
        }
        let fixed = RegionSpec {
            region: Region::HeaderTitle,
            slot: Slot::Section,
            text: false,
            hides: false,
            nodes: &[],
        };
        let table: Vec<RegionSpec> = REGIONS.iter().copied().chain([fixed]).collect();
        let both = [Slot::Drawer, Slot::Section];
        let held = held_in(&table, Region::HeaderTitle, &both).expect("in the table");
        assert!(!held.text && !held.hides, "only one of them takes it");
        assert_eq!(held_in(&[], Region::HeaderTitle, &[Slot::Drawer]), None);
    }
}
