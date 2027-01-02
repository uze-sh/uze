//! The contract between a declared extension and everything that handles it.
//!
//! An extension is declared in KDL; `uze-core` reads and checks it,
//! `uze-extensions` binds it to data and describes what to draw, and the
//! workspace client draws that. Each of those needs the same definition of
//! what an extension *is*, and none of them may reach the others: the domain
//! never depends on presentation, and presentation never names the domain.
//! This crate is that definition, the way `uze-theme` is the design
//! vocabulary both the TUI and the CLI resolve against.
//!
//! Plain data and pure functions only. No I/O, no UZE crate, no rendering
//! library and no KDL parser: what arrives here has already been parsed, and
//! the client that links this crate must never be able to parse a document
//! a third party wrote (see `extension-platform`, D22).
//!
//! - [`manifest`]: what an `extension.kdl` declares.
//! - [`compiled`]: a view after it was checked, ready to bind.
//! - [`binding`]: how a compiled view refers to data and UI state.
//! - [`catalog`]: the nodes a view may name, and what each accepts.
//! - [`region`]: the places of a surface beside its body, and what each holds.
//! - [`clean`]: the one way a string an extension supplied becomes drawable.
//! - [`question`]: what an extension asks the host, and the answer.
//! - [`web`]: the address of a page an extension asks to open, judged.
//! - [`testing`]: what an extension's test file declares.
//! - `docs` (feature `schema`): the schema and reference written to
//!   `docs/extensions/`.

#![forbid(unsafe_code)]

pub mod binding;
pub mod catalog;
pub mod clean;
pub mod compiled;
pub mod component;
#[cfg(feature = "schema")]
pub mod docs;
mod drawer_key;
pub mod icons;
pub mod manifest;
pub mod question;
pub mod region;
pub mod testing;
pub mod web;

pub use binding::{Binding, Condition, Path, Scope, TextPart};
pub use catalog::{NodeName, PropKind, RoleName};
pub use clean::Clean;
pub use compiled::{
    CompiledExtension, CompiledView, EXPANSION_MAX, Item, Lookup, MisplacedSticky, Node, Span,
    StickyFault,
};
pub use drawer_key::{BOUND_KEYS, KeptKey};
pub use manifest::{
    ActionDecl, AgentEvent, AgentTarget, AutoPrompt, BAND_ROWS_MAX, BandDecl, BandPlace, BarAlign,
    BarDecl, DRAWER_SIZES, Deliver, Does, DrawerDecl, DrawerSide, EVENTS_MAX, EVERY_FLOOR,
    EventName, ExecDecl, Grant, IconDecl, KeySuggestion, MCP_TIMEOUT, MCP_TIMEOUT_MAX, Manifest,
    McpDecl, Output, PROGRAM_TIME_LIMIT, PreferenceDecl, PreferenceKind, Program, PromptText,
    SOURCE_ENTRY, Slot, SourceDecl, SourceKind, SpriteDecl, SpriteState, StoreScope, SurfaceDecl,
    Then, is_host_name, is_mcp_name, is_program_name, is_secret_value, is_site_name,
};
pub use question::{Answer, Asking, Envelope, Notification, Question, ResidentCall, Sound};
pub use region::{
    Fill, HEADER, HEADER_NODE_MAX, HEADER_REFUSED_PROPS, HEADER_TRAILING_MAX, Held, REGIONS,
    Region, RegionSpec, held_in, region_of,
};
pub use testing::{Given, GivenData, Step, StepKind, TestDecl, TestFile, ThemeName, World};
pub use web::{AddressRefused, AddressTemplate, TemplateRefused, WebAddress};

/// The extension protocol this build speaks. A manifest declaring another
/// is refused with both numbers, never guessed at.
pub const PROTOCOL: u32 = 1;

/// Ids a declared extension may not take, because a built-in extension or
/// UZE itself already answers to them.
pub const RESERVED_IDS: &[&str] = &["code", "architect", "spec", "timeline", "uze"];

/// The longest an id may be: it is part of every keymap name and of the
/// attribution the host draws, which must fit beside what it attributes.
pub const ID_MAX: usize = 32;

/// The largest file an `Image` or a sprite's sheet is read from
/// (`extension-media-and-resident`, R-S12): refused before it is decoded,
/// and kept from a program's scratch no larger.
pub const IMAGE_FILE_MAX: usize = 8 * 1024 * 1024;

/// What an `Image` names to show a file its program wrote into its run's
/// scratch: `scratch:<file>`.
pub const SCRATCH_PREFIX: &str = "scratch:";

/// Whether `id` is spelled the way an extension id must be: lowercase ASCII
/// letters, digits and single hyphens, starting with a letter, at most
/// [`ID_MAX`] long.
///
/// Narrow on purpose (S15 of the first review): an id ends up in paths,
/// keymap names and the attribution UZE draws, and a `../` or a homoglyph
/// in any of those is a way to pass for something else.
pub fn is_valid_id(id: &str) -> bool {
    let mut previous_hyphen = false;
    id.chars().enumerate().all(|(index, ch)| {
        let ok = match ch {
            'a'..='z' => true,
            '0'..='9' | '-' => index > 0,
            _ => false,
        };
        let doubled = ch == '-' && previous_hyphen;
        previous_hyphen = ch == '-';
        ok && !doubled
    }) && !id.is_empty()
        && id.len() <= ID_MAX
        && !id.ends_with('-')
}

/// An extension's identity: the name its marketplace offers it under, which
/// is the id its manifest declares, and that marketplace. What everything
/// kept about it is keyed by, so two marketplaces offering one name never
/// share anything (S4).
#[derive(
    Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct Identity {
    pub marketplace: String,
    pub id: String,
}

impl Identity {
    /// Reads `<id>@<marketplace>`; nothing when either is missing or the id
    /// is not one an extension may have.
    pub fn parse(text: &str) -> Option<Self> {
        let (id, marketplace) = text.split_once('@')?;
        (is_valid_id(id) && is_package_name(marketplace)).then(|| Self {
            marketplace: marketplace.to_owned(),
            id: id.to_owned(),
        })
    }
}

impl std::fmt::Display for Identity {
    /// `<id>@<marketplace>`: what the host attributes an extension by, and
    /// the key its records, its preferences and its actions are under.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}@{}", self.id, self.marketplace)
    }
}

/// Whether `written` names a plugin as `<plugin>@<marketplace>`.
pub fn is_plugin_reference(written: &str) -> bool {
    written
        .split_once('@')
        .is_some_and(|(plugin, marketplace)| {
            is_package_name(plugin) && is_package_name(marketplace)
        })
}

/// A package's or a marketplace's name: lowercase kebab-case, which is what
/// one is published and installed under.
fn is_package_name(part: &str) -> bool {
    part.split('-').all(|word| {
        !word.is_empty()
            && word
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_lowercase_words_joined_by_single_hyphens() {
        for good in ["gsd-band", "a", "gpu2", "agents-hud"] {
            assert!(is_valid_id(good), "{good}");
        }
        for bad in ["", "-a", "a-", "a--b", "GSD", "2fa", "a_b", "../x", "а"] {
            assert!(!is_valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn an_identity_is_written_and_read_as_its_id_and_marketplace() {
        let gsd = Identity {
            marketplace: "uze".into(),
            id: "gsd".into(),
        };
        assert_eq!(gsd.to_string(), "gsd@uze");
        assert_eq!(Identity::parse("gsd@uze"), Some(gsd));
        for bad in [
            "gsd",
            "@uze",
            "gsd@",
            "GSD@uze",
            "workspace@uze/gsd",
            "../x@uze",
            "gsd@../x",
        ] {
            assert_eq!(Identity::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_plugin_reference_is_two_package_names_around_an_at() {
        assert!(is_plugin_reference("std@cardinal"));
        assert!(is_plugin_reference("std-2@market-place"));
        for refused in [
            "std",
            "@cardinal",
            "std@",
            "Std@cardinal",
            "std@Cardinal",
            "std@car dinal",
            "std@..",
        ] {
            assert!(!is_plugin_reference(refused), "{refused}");
        }
    }

    #[test]
    fn an_id_is_at_most_thirty_two_characters() {
        assert!(is_valid_id(&"a".repeat(ID_MAX)));
        assert!(!is_valid_id(&"a".repeat(ID_MAX + 1)));
    }

    #[test]
    fn the_timeline_is_reserved_with_the_built_ins() {
        for id in ["code", "architect", "spec", "timeline", "uze"] {
            assert!(RESERVED_IDS.contains(&id), "{id}");
        }
    }
}
