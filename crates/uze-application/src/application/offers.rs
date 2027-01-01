//! What can be done to a thing, decided once.
//!
//! A screen that acts on rows needs its surfaces to agree about the same
//! question: the buttons in its detail view, the index of everything, and
//! the keyboard. They agree because they read one list — this one — rather
//! than each re-deriving it from the same fields and drifting.
//!
//! It also settles where the decision lives. Whether a plugin can be
//! updated is a fact about the plugin, not a rendering concern, and a
//! presentation layer that filtered on `installed && update_available`
//! itself was one refactor away from disagreeing with the CLI about it.
//!
//! An offer that is *not* available carries why, for a surface with room to
//! say it; the detail view draws only what can be done now.

use serde::Serialize;
use uze_keys::Action;

use super::ExtensionSummary;
use super::lifecycle::remove::is_protected_plugin;
use super::read_models::{
    FreshnessState, HarnessHealth, MarketplacePluginSummary, MarketplaceSummary,
};

/// One thing that can be done to one entity, and whether it can be done
/// now.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ActionOffer {
    pub action: Action,
    pub availability: Availability,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Availability {
    Available,
    /// Why not, in words a person reads.
    Unavailable(String),
    /// What the person would do next, once they did what these words say:
    /// shown in its place rather than left out.
    Waiting(String),
}

impl ActionOffer {
    fn available(action: Action) -> ActionOffer {
        ActionOffer {
            action,
            availability: Availability::Available,
        }
    }

    fn unavailable(action: Action, reason: impl Into<String>) -> ActionOffer {
        ActionOffer {
            action,
            availability: Availability::Unavailable(reason.into()),
        }
    }

    /// `action`, unavailable when there is a `reason` it is.
    fn unless(reason: Option<&str>, action: Action) -> ActionOffer {
        match reason {
            Some(reason) => ActionOffer::unavailable(action, reason),
            None => ActionOffer::available(action),
        }
    }

    pub fn is_available(&self) -> bool {
        self.availability == Availability::Available
    }

    /// Whether this is drawn where a person acts: what they can do, and what
    /// waits for them to do something else first.
    pub fn is_shown(&self) -> bool {
        !matches!(self.availability, Availability::Unavailable(_))
    }

    /// Why this cannot be done now, or `None` when it can.
    pub fn reason(&self) -> Option<&str> {
        match &self.availability {
            Availability::Available => None,
            Availability::Unavailable(reason) | Availability::Waiting(reason) => Some(reason),
        }
    }
}

impl MarketplacePluginSummary {
    pub fn offers(&self) -> Vec<ActionOffer> {
        entry_offers(
            self.installed,
            not_updatable(&self.freshness.state),
            is_protected_plugin(&self.marketplace, &self.name)
                .then_some("bundled with uze, which puts it back when it is missing"),
        )
    }
}

impl ExtensionSummary {
    /// What can be done to it: what installing, updating and removing it
    /// offer, then `standing`, what it offers where it stands, once it is
    /// installed. Only the workspace updates one, so it offers to while
    /// nothing says whether there is anything newer.
    pub fn offers(&self, standing: Vec<ActionOffer>) -> Vec<ActionOffer> {
        let current = match &self.freshness.state {
            FreshnessState::Unpinned | FreshnessState::NotChecked => None,
            compared => not_updatable(compared),
        };
        let mut offers = entry_offers(self.installed, current, None);
        if self.installed {
            offers.splice(0..0, standing);
        }
        offers
    }
}

/// What can be done to an entry of a marketplace, whatever its kind:
/// `current` is why it cannot be updated, and `kept` why it cannot be taken
/// off.
fn entry_offers(installed: bool, current: Option<&str>, kept: Option<&str>) -> Vec<ActionOffer> {
    let unavailable = ActionOffer::unavailable;
    if !installed {
        return vec![
            ActionOffer::available(Action::InstallPlugin),
            unavailable(Action::UpdatePlugin, "not installed"),
            unavailable(Action::RemovePlugin, "not installed"),
        ];
    }
    vec![
        unavailable(Action::InstallPlugin, "already installed"),
        ActionOffer::unless(current, Action::UpdatePlugin),
        ActionOffer::unless(kept, Action::RemovePlugin),
    ]
}

impl MarketplaceSummary {
    /// Adding another is not an offer about this one, so it is not here:
    /// it is reached from the screen, whichever marketplace is selected.
    pub fn offers(&self) -> Vec<ActionOffer> {
        let built_in = self.name == uze_core::manifest::BUILT_IN_MARKETPLACE;
        let current = if built_in {
            Some("ships inside uze, so there is nothing to fetch")
        } else if self.linked_to.is_some() {
            Some("linked to a checkout on this machine, which is what it follows")
        } else {
            None
        };
        vec![
            ActionOffer::unless(current, Action::FetchMarketplace),
            ActionOffer::unless(
                built_in.then_some("ships inside uze, so there is nothing to take off the machine"),
                Action::RemoveMarketplace,
            ),
        ]
    }
}

impl HarnessHealth {
    /// One action, and it is always on offer, because setting a harness up
    /// is what UZE does to *any* card in the catalog: `setup` provisions
    /// through the vendor's own official route — installing what is not on
    /// the machine, updating what is — and then configures it to receive
    /// plugins.
    ///
    /// Refusing it for a harness that is absent read the state backwards.
    /// The catalog then offered setup only where setup had already been
    /// done, and offered nothing at all on the one card where there was
    /// something to do; the CLI meanwhile listed exactly those absent
    /// harnesses to pick from (`choose_harnesses`), which is the same
    /// question answered two ways.
    pub fn offers(&self) -> Vec<ActionOffer> {
        vec![ActionOffer::available(Action::SetupHarness)]
    }
}

/// Why something that stands at `state` has nothing to be updated to.
fn not_updatable(state: &FreshnessState) -> Option<&'static str> {
    match state {
        FreshnessState::Behind { .. } => None,
        FreshnessState::UpToDate => Some("already up to date"),
        FreshnessState::Linked { .. } => {
            Some("linked to a checkout on this machine, which is what it follows")
        }
        FreshnessState::Unpinned => Some("installed from a source no marketplace tracks"),
        FreshnessState::NotChecked => Some("its marketplace could not be compared against"),
    }
}

/// The machine's switch for an extension: whether the workspace offers it.
fn switch_offers(enabled: bool) -> Vec<ActionOffer> {
    vec![
        ActionOffer::unless(
            enabled.then_some("already enabled"),
            Action::EnableExtension,
        ),
        ActionOffer::unless(
            (!enabled).then_some("already disabled"),
            Action::DisableExtension,
        ),
    ]
}

/// What can be done to a built-in extension: its switch, and its
/// preferences when it declares any, which are the machine's like the
/// switch. A free function: the entry belongs to `uze-extensions`, which
/// knows nothing of this crate.
pub fn builtin_extension_offers(enabled: bool, has_preferences: bool) -> Vec<ActionOffer> {
    let mut offers = switch_offers(enabled);
    if has_preferences {
        offers.push(ActionOffer::available(Action::EditPreferences));
    }
    offers.push(ActionOffer::unavailable(
        Action::RemovePlugin,
        "ships inside uze, so it is switched off rather than removed",
    ));
    offers
}

/// What an installed extension offers where it stands: where the agent
/// the screen was opened over does. One that runs code is enabled and
/// disabled there, after consent; one that runs nothing or does not compile
/// has only the machine's switch. Seen over no agent (`over_an_agent`
/// false), one that runs code is enabled nowhere: its switch is not what
/// holds it back, so flipping it would answer the click with nothing.
pub fn standing_offers(
    switched_on: bool,
    standing: Option<&super::ExtensionReport>,
    over_an_agent: bool,
) -> Vec<ActionOffer> {
    let mut offers = enabling_offers(switched_on, standing, over_an_agent);
    // Preferences are the machine's: they are set in any condition the
    // extension stands in, here or in no project.
    if standing.is_some_and(|standing| !standing.preferences.is_empty()) {
        offers.push(ActionOffer::available(Action::EditPreferences));
    }
    offers
}

/// What a declared extension offers while the screen has not read where it
/// stands: its switch depends on that, so neither way is.
pub fn unread_extension_offers() -> Vec<ActionOffer> {
    [Action::EnableExtension, Action::DisableExtension]
        .map(|action| ActionOffer::unavailable(action, "reading where it stands"))
        .to_vec()
}

/// What switching a declared extension, and finding its programs, offers
/// where it stands.
fn enabling_offers(
    switched_on: bool,
    standing: Option<&super::ExtensionReport>,
    over_an_agent: bool,
) -> Vec<ActionOffer> {
    use super::ExtensionCondition as Condition;
    if !over_an_agent
        && switched_on
        && standing.is_some_and(|standing| {
            matches!(
                standing.condition,
                Condition::NeedsConsent | Condition::NeedsEnabling | Condition::Held
            )
        })
    {
        let mut offers = switch_offers(switched_on);
        offers[0] = ActionOffer {
            action: Action::EnableExtension,
            availability: Availability::Waiting(
                "it is enabled where an agent stands: open one, then enable it here".to_owned(),
            ),
        };
        return offers;
    }
    let Some(standing) = standing.filter(|standing| {
        matches!(
            standing.condition,
            Condition::NeedsConsent
                | Condition::NeedsEnabling
                | Condition::Enabled
                | Condition::Held
        )
    }) else {
        return switch_offers(switched_on);
    };
    let enabled_here = switched_on && standing.condition == Condition::Enabled;
    let enable = if enabled_here {
        ActionOffer::unavailable(Action::EnableExtension, "already enabled here")
    } else {
        ActionOffer::available(Action::EnableExtension)
    };
    let disable = if standing.condition == Condition::Enabled {
        ActionOffer::available(Action::DisableExtension)
    } else {
        ActionOffer::unavailable(Action::DisableExtension, "not enabled here")
    };
    // Programs were pinned when it was allowed; one installed since, or
    // moved, is found again only when the operator asks.
    let resolve = (!standing.programs.is_empty()
        && !matches!(standing.condition, Condition::NeedsConsent))
    .then(|| ActionOffer::available(Action::ResolvePrograms));
    let mut offers = vec![enable, disable];
    offers.extend(resolve);
    offers
}

/// Moving a declared extension's row in the sidebar's header one place,
/// up and down, as far as the operator's order lets it go each way.
pub fn status_order_offers(can_move_up: bool, can_move_down: bool) -> Vec<ActionOffer> {
    vec![
        if can_move_up {
            ActionOffer::available(Action::MoveItemUp)
        } else {
            ActionOffer::unavailable(Action::MoveItemUp, "its row is already the first")
        },
        if can_move_down {
            ActionOffer::available(Action::MoveItemDown)
        } else {
            ActionOffer::unavailable(Action::MoveItemDown, "its row is already the last")
        },
    ]
}

/// What can be done to one line of the Keys screen. A free function for
/// the same reason as [`builtin_extension_offers`]: the line is the keymap's, and
/// all this needs to know about it is whether the operator changed it.
pub fn key_offers(customised: bool) -> Vec<ActionOffer> {
    vec![
        ActionOffer::available(Action::ChangeKey),
        if customised {
            ActionOffer::available(Action::ResetKey)
        } else {
            ActionOffer::unavailable(Action::ResetKey, "already the key uze ships with")
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ExtensionCondition;
    use crate::application::read_models::Freshness;

    fn plugin(
        installed: bool,
        update: Option<bool>,
        marketplace: &str,
    ) -> MarketplacePluginSummary {
        MarketplacePluginSummary {
            marketplace: marketplace.to_owned(),
            name: "uze".to_owned(),
            description: None,
            keywords: Vec::new(),
            brings: Default::default(),
            category: None,
            installed,
            freshness: match update {
                Some(true) => Freshness {
                    state: FreshnessState::Behind { commits: None },
                    established_at_unix: Some(0),
                },
                Some(false) => Freshness {
                    state: FreshnessState::UpToDate,
                    established_at_unix: Some(0),
                },
                None => Freshness::not_checked(),
            },
            installed_at_unix: None,
            is_default: false,
        }
    }

    fn offer(plugin: &MarketplacePluginSummary, action: Action) -> ActionOffer {
        plugin
            .offers()
            .into_iter()
            .find(|offer| offer.action == action)
            .expect("every action is offered, available or not")
    }

    #[test]
    fn an_uninstalled_plugin_can_be_installed_and_nothing_else() {
        let plugin = plugin(false, None, "community");
        assert!(offer(&plugin, Action::InstallPlugin).is_available());
        assert_eq!(
            offer(&plugin, Action::UpdatePlugin).reason(),
            Some("not installed")
        );
        assert_eq!(
            offer(&plugin, Action::RemovePlugin).reason(),
            Some("not installed")
        );
    }

    /// Pressing update on a plugin with no update used to do nothing at
    /// all, which reads as broken. It is now an offer that says why.
    #[test]
    fn an_action_that_cannot_run_says_why_rather_than_doing_nothing() {
        let current = plugin(true, Some(false), "community");
        assert!(!offer(&current, Action::UpdatePlugin).is_available());
        assert_eq!(
            offer(&current, Action::UpdatePlugin).reason(),
            Some("already up to date")
        );

        let unknown = plugin(true, None, "community");
        assert!(
            offer(&unknown, Action::UpdatePlugin)
                .reason()
                .is_some_and(|reason| reason.contains("compared")),
            "an unknown comparison is not the same answer as no update"
        );
    }

    #[test]
    fn a_bundled_plugin_is_not_removable_and_the_row_says_so() {
        let official = plugin(true, Some(false), uze_core::manifest::BUILT_IN_MARKETPLACE);
        assert_eq!(
            offer(&official, Action::RemovePlugin).reason(),
            Some("bundled with uze, which puts it back when it is missing")
        );
        assert!(offer(&plugin(true, None, "community"), Action::RemovePlugin).is_available());
    }

    /// The rest of the official marketplace is not bundled: uze never puts
    /// it back, so taking it off is the operator's to do.
    #[test]
    fn an_official_plugin_uze_does_not_bundle_is_removable() {
        let mut focus = plugin(true, Some(false), uze_core::manifest::BUILT_IN_MARKETPLACE);
        focus.name = "focus".to_owned();
        assert!(offer(&focus, Action::RemovePlugin).is_available());
    }

    /// Every list row answers "what can be done to this" with something.
    /// A row that answered with nothing would be a menu that opens empty,
    /// which reads exactly like the silent no-op this replaced.
    #[test]
    fn a_row_always_has_at_least_one_thing_that_can_be_done_to_it() {
        for offers in [
            plugin(false, None, "community").offers(),
            plugin(true, Some(true), "community").offers(),
            builtin_extension_offers(true, false),
            builtin_extension_offers(false, false),
        ] {
            assert!(offers.iter().any(ActionOffer::is_available), "{offers:?}");
        }
    }

    #[test]
    fn every_offer_carries_the_words_a_surface_prints() {
        for offer in plugin(true, Some(true), "community").offers() {
            assert!(!offer.action.label().is_empty());
        }
        assert!(
            Action::RemovePlugin.destructive(),
            "a menu decides where to put an entry from this, not from a list of its own"
        );
    }

    fn standing(
        condition: crate::application::ExtensionCondition,
    ) -> crate::application::ExtensionReport {
        crate::application::ExtensionReport {
            id: "band".to_owned(),
            marketplace: "market".to_owned(),
            name: "Board".to_owned(),
            grants: vec!["read:checkout".to_owned()],
            condition,
            new_grants: Vec::new(),
            enabled_in: Vec::new(),
            enabled_everywhere: false,
            reaches_agents: false,
            runs_scripts: true,
            updated_at: None,
            needs_checkout: Vec::new(),
            checkout_refused: None,
            offer_declined: false,
            errors: Vec::new(),
            programs: Vec::new(),
            confined: None,
            preferences: Vec::new(),
            band_rows: None,
            digest: None,
            registers: None,
        }
    }

    fn with_a_program(
        mut report: crate::application::ExtensionReport,
    ) -> crate::application::ExtensionReport {
        report.programs.push(crate::application::ProgramPin {
            name: "sh".to_owned(),
            path: None,
            unresolved: None,
            runs_anything: true,
            reads: Vec::new(),
            packaged: false,
        });
        report
    }

    /// An extension nobody installed has one thing to do with it, and an
    /// installed one is enabled, updated and removed from one list.
    #[test]
    fn an_extension_is_managed_from_one_list_once_installed() {
        let mut extension = ExtensionSummary {
            identity: uze_contract::Identity::parse("band@market").unwrap(),
            listing: Default::default(),
            category: None,
            installed: false,
            linked: false,
            freshness: Freshness::not_checked(),
            unmet: Vec::new(),
            errors: Vec::new(),
        };
        let standing = || standing_offers(true, Some(&standing(ExtensionCondition::Enabled)), true);
        let available = |extension: &ExtensionSummary| -> Vec<Action> {
            extension
                .offers(standing())
                .into_iter()
                .filter(ActionOffer::is_available)
                .map(|offer| offer.action)
                .collect()
        };
        assert_eq!(available(&extension), [Action::InstallPlugin]);
        extension.installed = true;
        extension.freshness.state = FreshnessState::Behind { commits: None };
        assert_eq!(
            available(&extension),
            [
                Action::DisableExtension,
                Action::UpdatePlugin,
                Action::RemovePlugin
            ]
        );
        extension.freshness = Freshness::not_checked();
        assert!(
            available(&extension).contains(&Action::UpdatePlugin),
            "only the workspace updates it, so not knowing is no reason to refuse"
        );
        extension.freshness.state = FreshnessState::UpToDate;
        assert!(!available(&extension).contains(&Action::UpdatePlugin));
    }

    fn find(offers: &[ActionOffer], action: Action) -> Option<&ActionOffer> {
        offers.iter().find(|offer| offer.action == action)
    }

    fn found(offers: &[ActionOffer], action: Action) -> &ActionOffer {
        find(offers, action).unwrap_or_else(|| panic!("{action:?} is offered: {offers:?}"))
    }

    #[test]
    fn only_the_bundled_marketplace_cannot_be_removed() {
        let summary = |name: &str| MarketplaceSummary {
            name: name.to_owned(),
            source: "somewhere".to_owned(),
            homepage: None,
            plugin_count: 0,
            extension_count: 0,
            linked_to: None,
            read_in_place: false,
        };
        let bundled = summary(uze_core::manifest::BUILT_IN_MARKETPLACE).offers();
        assert!(!found(&bundled, Action::RemoveMarketplace).is_available());
        let community = summary("community").offers();
        assert!(found(&community, Action::RemoveMarketplace).is_available());
    }

    #[test]
    fn a_harness_can_always_be_set_up() {
        for present in [false, true] {
            let harness =
                crate::application::read_models::tests::harness(present, "not configured");
            assert!(found(&harness.offers(), Action::SetupHarness).is_available());
        }
    }

    #[test]
    fn a_builtin_extension_offers_its_preferences_only_when_it_declares_some() {
        let with = builtin_extension_offers(true, true);
        assert!(found(&with, Action::EditPreferences).is_available());
        assert!(found(&with, Action::DisableExtension).is_available());
        assert!(
            found(&with, Action::RemovePlugin)
                .reason()
                .is_some_and(|reason| reason.contains("inside uze")),
            "{with:?}"
        );
        let without = builtin_extension_offers(false, false);
        assert!(find(&without, Action::EditPreferences).is_none());
        assert!(found(&without, Action::EnableExtension).is_available());
    }

    #[test]
    fn a_declared_extension_offers_preferences_when_it_declares_some() {
        let mut report = standing(ExtensionCondition::Enabled);
        assert!(
            find(
                &standing_offers(true, Some(&report), true),
                Action::EditPreferences
            )
            .is_none()
        );
        report.preferences.push(crate::application::PreferenceRow {
            name: "depth".to_owned(),
            label: "Depth".to_owned(),
            kind: "number",
            value: serde_json::json!(1),
            values: Vec::new(),
            default: serde_json::json!(1),
            min: None,
            max: None,
        });
        assert!(
            found(
                &standing_offers(true, Some(&report), false),
                Action::EditPreferences
            )
            .is_available(),
            "preferences are the machine's, set with or without a project"
        );
    }

    /// With no agent in front there is no place to enable one that runs
    /// code in, so its enable says where to go instead of flipping a switch
    /// that changes nothing; over an agent, the same extension can be.
    #[test]
    fn an_extension_enabled_by_place_is_enabled_from_over_an_agent() {
        let report = standing(ExtensionCondition::NeedsEnabling);
        let outside = standing_offers(true, Some(&report), false);
        assert!(
            found(&outside, Action::EnableExtension)
                .reason()
                .is_some_and(|reason| reason.contains("where an agent stands")),
            "{outside:?}"
        );
        assert!(found(&outside, Action::EnableExtension).is_shown());
        let inside = standing_offers(true, Some(&report), true);
        assert!(found(&inside, Action::EnableExtension).is_available());
        assert!(!found(&inside, Action::DisableExtension).is_available());

        let switched_off = standing_offers(false, Some(&report), false);
        assert!(
            found(&switched_off, Action::EnableExtension).is_available(),
            "switching it on is the machine's, and it is off: {switched_off:?}"
        );
        let runs_nothing = standing(ExtensionCondition::FixturesOnly);
        let machine = standing_offers(true, Some(&runs_nothing), false);
        assert_eq!(machine, switch_offers(true), "only the machine's switch");
    }

    #[test]
    fn an_extension_enabled_here_can_be_disabled_and_not_enabled_again() {
        let enabled = standing_offers(true, Some(&standing(ExtensionCondition::Enabled)), true);
        assert!(!found(&enabled, Action::EnableExtension).is_available());
        assert!(found(&enabled, Action::DisableExtension).is_available());

        let switched_off =
            standing_offers(false, Some(&standing(ExtensionCondition::Enabled)), true);
        assert!(
            found(&switched_off, Action::EnableExtension).is_available(),
            "the machine's switch is off, so it is not enabled here"
        );
    }

    #[test]
    fn programs_are_found_again_only_once_consented_to() {
        let enabled = with_a_program(standing(ExtensionCondition::Enabled));
        assert!(
            found(
                &standing_offers(true, Some(&enabled), true),
                Action::ResolvePrograms
            )
            .is_available()
        );
        let unconsented = with_a_program(standing(ExtensionCondition::NeedsConsent));
        assert!(
            find(
                &standing_offers(true, Some(&unconsented), true),
                Action::ResolvePrograms
            )
            .is_none()
        );
        let without = standing(ExtensionCondition::Enabled);
        assert!(
            find(
                &standing_offers(true, Some(&without), true),
                Action::ResolvePrograms
            )
            .is_none()
        );
    }

    #[test]
    fn a_row_moves_only_where_there_is_room() {
        let middle = status_order_offers(true, true);
        assert!(found(&middle, Action::MoveItemUp).is_available());
        assert!(found(&middle, Action::MoveItemDown).is_available());
        let first = status_order_offers(false, true);
        assert!(!found(&first, Action::MoveItemUp).is_available());
        let last = status_order_offers(true, false);
        assert!(!found(&last, Action::MoveItemDown).is_available());
    }

    #[test]
    fn a_key_resets_only_once_customised() {
        let shipped = key_offers(false);
        assert!(found(&shipped, Action::ChangeKey).is_available());
        assert!(!found(&shipped, Action::ResetKey).is_available());
        assert!(found(&key_offers(true), Action::ResetKey).is_available());
    }
}
