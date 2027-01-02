//! The Marketplace's extensions: installing, allowing, switching and setting one up.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use crate::ui::hit::Hit;
use crate::ui::marketplace::Kind;
use crate::ui::model::TuiModel;
use crate::ui::worker::Intent;

#[test]
fn mouse_click_on_extension_row_selects_and_opens_drawer_without_fetch() {
    // Clicking an extension row behaves like arrow-key navigation —
    // selection opens the drawer, but never an async fetch (there is
    // nothing to fetch: the catalog is static, and no "Inspecting…"
    // status flash belongs on every click).
    let mut model = the_extensions();
    model.hits = vec![
        (Rect::new(0, 0, 20, 1), Hit::MarketCard(0)),
        (Rect::new(0, 1, 20, 1), Hit::MarketCard(1)),
    ];
    let intent = model.apply_mouse(
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 2,
            row: 1,
            modifiers: KeyModifiers::NONE,
        },
        Rect::new(0, 0, 100, 40),
    );
    assert_eq!(model.remembered.market.list.selected, 1);
    assert_eq!(intent, Intent::None);
}

/// Enter performs a row's first offer, here as on the Marketplace: it
/// switches an extension whichever way it is not, so the screen spends no
/// pair of letters on one toggle.
#[test]
fn enter_switches_an_extension_whichever_way_it_is_not() {
    use crate::ui::worker::Intent;

    let mut model = the_extensions();
    let selected = model.selected_extension().expect("a selection");
    let (id, name) = (selected.id(), selected.name().to_owned());
    let switched = |enabled| Intent::SwitchExtension {
        id: id.clone(),
        name: name.clone(),
        enabled,
    };
    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);

    assert_eq!(model.apply_key(enter), switched(false));
    model.disabled_extensions.insert(id.clone());
    assert_eq!(model.apply_key(enter), switched(true));
    assert!(
        model
            .selected_offers()
            .iter()
            .any(|offer| offer.action == uze_keys::Action::EnableExtension && offer.is_available())
    );
}

/// Walking the list — by arrow or by wheel — only moves the selection: a
/// switch is Enter's, and passing over an extension never changes it.
#[test]
fn walking_the_extensions_never_switches_one() {
    use crate::ui::worker::Intent;

    let mut model = the_extensions();
    assert_eq!(
        model.apply_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)),
        Intent::None
    );
    let walked_to = model.selected_extension().expect("a selection").id();
    let wheel = |model: &mut TuiModel, kind| {
        model.apply_mouse(
            MouseEvent {
                kind,
                column: 60,
                row: 10,
                modifiers: KeyModifiers::NONE,
            },
            Rect::new(0, 0, 100, 40),
        )
    };
    assert_eq!(wheel(&mut model, MouseEventKind::ScrollUp), Intent::None);
    assert_eq!(
        model.selected_extension().expect("a selection").id(),
        walked_to,
        "the wheel moved the selection"
    );
    assert!(
        model.disabled_extensions.is_empty(),
        "walking switched an extension"
    );
}

/// The Marketplace on the extensions this machine lists: the built-ins.
fn the_extensions() -> TuiModel {
    let mut model = super::support::offering(Vec::new(), Vec::new());
    model.remembered.market = super::support::on_the_cards(Kind::Extensions);
    model
}

fn surface(slot: uze_application::ExtensionSlot, title: &str) -> uze_application::ListedSurface {
    uze_application::ListedSurface {
        slot,
        title: title.to_owned(),
        rows: None,
    }
}

fn declared(errors: &[&str]) -> uze_application::ExtensionSummary {
    use uze_application::ExtensionSlot as Slot;
    uze_application::ExtensionSummary {
        identity: uze_application::ExtensionIdentity {
            marketplace: "market".to_owned(),
            id: "gsd-band".to_owned(),
        },
        listing: uze_application::ExtensionListing {
            name: "GSD".to_owned(),
            description: "Phases and plans".to_owned(),
            surfaces: vec![surface(Slot::View, "Board"), surface(Slot::Section, "Band")],
            wants: vec!["read:checkout".to_owned()],
            ..Default::default()
        },
        category: None,
        installed: true,
        linked: true,
        freshness: super::support::up_to_date(),
        unmet: Vec::new(),
        errors: errors.iter().map(|error| (*error).to_owned()).collect(),
    }
}

/// The built-ins and, after them, one extension of a marketplace, with that
/// one selected.
fn listing_a_declared_extension(errors: &[&str]) -> TuiModel {
    let mut model = TuiModel {
        marketplace_extensions: vec![declared(errors)],
        ..the_extensions()
    };
    model.remembered.market.list.selected = model.extensions.len();
    model
}

#[test]
fn a_declared_extension_is_listed_after_the_built_ins_with_whose_it_is() {
    let model = listing_a_declared_extension(&[]);
    let entries = model.extension_entries();
    assert!(matches!(
        entries.last(),
        Some(crate::ui::model::ExtensionEntry::Declared(_))
    ));
    let (terminal, _) = super::support::drawn_at(&model, 140, 40);
    let rows = super::support::buffer_rows(&terminal);
    let screen = rows.join("\n");
    assert!(screen.contains("extension · market"), "{screen}");
    assert!(screen.contains("redrawn on every save"), "{screen}");
    assert!(screen.contains("Board · view"), "the drawer: {screen}");
    assert!(screen.contains("Band · sidebar section"), "{screen}");
    assert!(!screen.contains("last compile"), "{screen}");
}

/// The bits are listed with the other built-ins, bundled, with what
/// they do in the drawer and the switch Enter flips.
#[test]
fn the_bits_are_listed_with_the_built_ins() {
    let mut model = the_extensions();
    let bits = uze_extensions::bits::CATALOG;
    model.remembered.market.list.selected = model
        .extensions
        .iter()
        .position(|extension| extension.id == bits.id)
        .expect("the bits are listed");
    let screen =
        super::support::buffer_rows(&super::support::drawn_at(&model, 140, 40).0).join("\n");
    assert!(
        screen
            .lines()
            .any(|row| row.contains("Bits") && row.contains("Bundled")),
        "{screen}"
    );
    assert!(screen.contains("Nothing to open"), "the drawer: {screen}");
    assert_eq!(
        model.apply_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
        crate::ui::worker::Intent::SwitchExtension {
            id: bits.id.to_owned(),
            name: bits.name.to_owned(),
            enabled: false,
        }
    );
}

/// Two seals, as an editor's marketplace keeps them apart: what ships
/// inside uze is `Bundled`, and what uze publishes in its marketplace is
/// `Official`; a third party's wears neither.
#[test]
fn bundled_and_official_extensions_wear_their_own_seals() {
    let mut model = listing_a_declared_extension(&[]);
    let screen = |model: &TuiModel| {
        super::support::buffer_rows(&super::support::drawn_at(model, 140, 40).0).join("\n")
    };
    let third_party = screen(&model);
    assert!(third_party.contains("Bundled"), "{third_party}");
    assert!(!third_party.contains("Official"), "{third_party}");
    model.marketplace_extensions[0].identity.marketplace = "uze".to_owned();
    let official = screen(&model);
    assert!(
        official
            .lines()
            .any(|row| row.contains("GSD") && row.contains("Official")),
        "{official}"
    );
}

#[test]
fn a_declared_extension_that_failed_says_so_on_its_card_and_in_its_drawer() {
    let mut model = listing_a_declared_extension(&[
        "board.uze:3:5: unknown node `Stak`",
        "extension.kdl:11:7: there is no grant `mcp:rtc/rtc_timesheet` (this version offers \
         `read:checkout`, `clipboard`, `open-path`, `store` and the families that end here)",
    ]);
    let (terminal, _) = super::support::drawn_at(&model, 140, 40);
    let screen = super::support::buffer_rows(&terminal).join("\n");
    assert!(screen.contains("2 errors"), "{screen}");
    assert!(screen.contains("the last compile has 2 errors"), "{screen}");
    assert!(screen.contains("unknown node `Stak`"), "{screen}");
    // A long error is folded in the drawer, never cut: its end says how
    // to fix it.
    assert!(screen.contains("that end here)"), "{screen}");

    // Switched off, its error no longer reaches the workspace, and the
    // card says only that it is off.
    model
        .disabled_extensions
        .insert(declared(&[]).identity.to_string());
    let (terminal, _) = super::support::drawn_at(&model, 140, 40);
    let rows = super::support::buffer_rows(&terminal);
    assert!(
        rows.iter()
            .any(|row| row.contains("view · sidebar") && row.contains("Disabled")),
        "{rows:#?}"
    );
}

/// The switch is the built-ins' own, keyed as the workspace host keys it.
#[test]
fn enter_switches_a_declared_extension_by_its_identity() {
    let mut model = listing_a_declared_extension(&[]);
    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(
        model.apply_key(enter),
        Intent::SwitchExtension {
            id: "gsd-band@market".to_owned(),
            name: "GSD".to_owned(),
            enabled: false,
        }
    );
    model
        .disabled_extensions
        .insert("gsd-band@market".to_owned());
    assert_eq!(
        model.apply_key(enter),
        Intent::SwitchExtension {
            id: "gsd-band@market".to_owned(),
            name: "GSD".to_owned(),
            enabled: true,
        }
    );
}

#[test]
fn the_filter_finds_a_declared_extension_by_its_marketplace() {
    let mut model = listing_a_declared_extension(&[]);
    model.remembered.market.list.selected = 0;
    model.remembered.market.list.filter = "band@market".to_owned();
    assert_eq!(model.listed().len(), 1);
    assert_eq!(
        model
            .selected_extension()
            .map(|entry| entry.name().to_owned()),
        Some("GSD".to_owned())
    );
}

/// The drawer's switch button is the key: a click on it asks what Enter
/// asks.
#[test]
fn clicking_the_drawers_switch_on_a_declared_extension_is_pressing_its_key() {
    let mut model = listing_a_declared_extension(&[]);
    let (_, hits) = super::support::drawn_at(&model, 140, 40);
    let (rect, _) = *hits
        .iter()
        .find(|(_, hit)| {
            matches!(
                hit,
                Hit::OfferedAction(
                    uze_keys::Action::EnableExtension | uze_keys::Action::DisableExtension
                )
            )
        })
        .expect("the drawer's switch is drawn");
    model.hits = hits;
    let intent = model.apply_mouse(
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        },
        Rect::new(0, 0, 140, 40),
    );
    assert_eq!(
        intent,
        Intent::SwitchExtension {
            id: "gsd-band@market".to_owned(),
            name: "GSD".to_owned(),
            enabled: false,
        }
    );
}

fn standing(condition: uze_application::ExtensionCondition) -> uze_application::ExtensionReport {
    uze_application::ExtensionReport {
        id: "gsd-band".to_owned(),
        marketplace: "market".to_owned(),
        name: "GSD".to_owned(),
        grants: vec!["read:checkout".to_owned()],
        condition,
        new_grants: Vec::new(),
        enabled_in: Vec::new(),
        enabled_everywhere: false,
        reaches_agents: false,
        runs_scripts: true,
        updated_at: None,
        needs_checkout: vec!["read:checkout".to_owned()],
        checkout_refused: None,
        offer_declined: false,
        errors: Vec::new(),
        programs: Vec::new(),
        confined: None,
        preferences: Vec::new(),
        band_rows: None,
        digest: Some("sha256:shown".to_owned()),
        registers: None,
    }
}

const PROJECT: &str = "/work/acme";

/// A declared extension that runs a script, standing as `standing` says in
/// the project the screen was opened in.
fn standing_in_a_project(standing: uze_application::ExtensionReport) -> TuiModel {
    let mut model = listing_a_declared_extension(&[]);
    model.marketplace_extensions[0].linked = false;
    model.extension_standings = vec![standing];
    model.extension_project = Some(std::path::PathBuf::from(PROJECT));
    model
}

/// What a reading over `context` answers with a declared extension that
/// runs a script enabled in `place`.
pub(super) fn reading_of_an_enabled_one(
    context: crate::ui::worker::Context,
    place: &str,
) -> crate::ui::model::RefreshData {
    crate::ui::model::RefreshData {
        read_for: context,
        marketplace_extensions: vec![declared(&[])],
        extension_standings: vec![standing(uze_application::ExtensionCondition::Enabled)],
        extension_project: Some(std::path::PathBuf::from(place)),
        ..Default::default()
    }
}

fn screen_of(model: &TuiModel) -> String {
    let (terminal, _) = super::support::drawn_at(model, 220, 44);
    super::support::buffer_rows(&terminal).join("\n")
}

fn here(consent: bool, enable: bool) -> Intent {
    Intent::ExtensionHere(crate::ui::model::ExtensionHere {
        identity: declared(&[]).identity,
        name: "GSD".to_owned(),
        project: std::path::PathBuf::from(PROJECT),
        consent,
        enable,
        switch_on: false,
        shown: Some("sha256:shown".to_owned()),
        reaches_agents: false,
        runs_scripts: true,
    })
}

/// A script is named only where a source or an action of it is one.
#[test]
fn consent_speaks_of_a_script_only_where_one_runs() {
    for runs_scripts in [true, false] {
        let mut asked = standing(uze_application::ExtensionCondition::NeedsConsent);
        asked.runs_scripts = runs_scripts;
        let mut model = standing_in_a_project(asked);
        let drawer = screen_of(&model);
        assert_eq!(
            drawer.contains("It runs a script"),
            runs_scripts,
            "{drawer}"
        );
        model.apply_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        let question = screen_of(&model);
        assert!(question.contains("Allow GSD to run?"), "{question}");
        assert!(question.contains("everywhere. It may:"), "{question}");
        assert_eq!(
            question.contains("Runs a script"),
            runs_scripts,
            "{question}"
        );
    }
}

#[test]
fn an_extension_that_needs_consent_says_so_and_shows_its_grants() {
    let model = standing_in_a_project(standing(uze_application::ExtensionCondition::NeedsConsent));
    let screen = screen_of(&model);
    assert!(
        screen
            .lines()
            .any(|row| row.contains("view · sidebar") && row.contains("Needs consent")),
        "{screen}"
    );
    assert!(screen.contains("grants"), "{screen}");
    assert!(
        screen
            .lines()
            .any(|row| row.contains("read:checkout") && row.contains("reads the checkout's files")),
        "{screen}"
    );
    assert!(
        screen.contains("enter enable"),
        "Enter's hint is what it does: {screen}"
    );
}

/// Enable shows the grants in a dialog before anything is recorded, and
/// only its answer consents and enables.
#[test]
fn enabling_an_unconsented_extension_asks_with_its_grants_first() {
    let mut model =
        standing_in_a_project(standing(uze_application::ExtensionCondition::NeedsConsent));
    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(model.apply_key(enter), Intent::None, "nothing recorded yet");
    let screen = screen_of(&model);
    assert!(screen.contains("Allow GSD to run?"), "{screen}");
    assert!(screen.contains("gsd-band@market"), "{screen}");
    assert!(
        screen.contains("Runs a script everywhere"),
        "this screen answers for the machine: {screen}"
    );
    assert!(
        screen
            .lines()
            .any(|row| row.contains("read:checkout") && row.contains("reads the checkout's files")),
        "{screen}"
    );
    assert!(screen.contains("Allow and enable"), "{screen}");
    assert_eq!(model.apply_key(enter), here(true, true));
}

/// An extension that runs programs asks about them on a step of their own,
/// after its other grants, with each pinned path; nothing is recorded
/// until both are allowed.
#[test]
fn programs_are_asked_on_their_own_step_after_the_grants() {
    let mut standing = standing(uze_application::ExtensionCondition::NeedsConsent);
    standing.grants.push("exec:nvidia-smi".to_owned());
    standing.programs = vec![uze_application::ProgramPin {
        name: "nvidia-smi".to_owned(),
        path: Some(std::path::PathBuf::from("/usr/lib/wsl/lib/nvidia-smi")),
        unresolved: None,
        runs_anything: false,
        reads: vec!["/dev/dxg".to_owned()],
        packaged: false,
    }];
    standing.confined = Some(true);
    let mut model = standing_in_a_project(standing.clone());
    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(model.apply_key(enter), Intent::None);
    let grants = screen_of(&model);
    assert!(grants.contains("Allow GSD to run?"), "{grants}");
    assert!(
        !grants.contains("Allow these programs"),
        "programs wait for their step: {grants}"
    );
    assert_eq!(model.apply_key(enter), Intent::None, "nothing recorded yet");
    let programs = screen_of(&model);
    assert!(
        programs.contains("Allow these programs to run, confined?"),
        "{programs}"
    );
    assert!(
        programs.contains("nvidia-smi · /usr/lib/wsl/lib/nvidia-smi"),
        "{programs}"
    );
    assert!(programs.contains("it also reads /dev/dxg"), "{programs}");
    assert_eq!(model.apply_key(enter), here(true, true));

    standing.confined = Some(false);
    standing.grants = vec!["exec:nvidia-smi".to_owned()];
    let mut model = standing_in_a_project(standing);
    assert_eq!(model.apply_key(enter), Intent::None);
    let unconfined = screen_of(&model);
    assert!(
        unconfined.contains("Allow these programs to run as you?"),
        "{unconfined}"
    );
    assert!(
        unconfined.contains("This machine cannot confine programs."),
        "{unconfined}"
    );
    assert!(
        unconfined.contains("runs as you, with everything you can"),
        "{unconfined}"
    );
}

/// The dialog's Allow button is its Enter.
#[test]
fn clicking_allow_in_the_grants_dialog_is_pressing_enter() {
    let mut model =
        standing_in_a_project(standing(uze_application::ExtensionCondition::NeedsConsent));
    model.apply_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let (_, hits) = super::support::drawn_at(&model, 140, 40);
    let (rect, _) = *hits
        .iter()
        .find(|(_, hit)| *hit == Hit::Answer(true))
        .expect("the dialog's Allow is drawn");
    model.hits = hits;
    let intent = model.apply_mouse(
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        },
        Rect::new(0, 0, 140, 40),
    );
    assert_eq!(intent, here(true, true));
}

#[test]
fn a_held_extension_names_what_its_update_wants_and_asks_for_it() {
    let mut held = standing(uze_application::ExtensionCondition::Held);
    held.new_grants = vec!["clipboard".to_owned()];
    let mut model = standing_in_a_project(held);
    let screen = screen_of(&model);
    assert!(
        screen
            .lines()
            .any(|row| row.contains("view · sidebar") && row.contains("Held")),
        "{screen}"
    );
    assert!(screen.contains("clipboard, not allowed yet"), "{screen}");
    model.apply_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let screen = screen_of(&model);
    assert!(
        screen.contains("Allow what GSD's update wants?"),
        "{screen}"
    );
    assert!(
        screen
            .lines()
            .any(|row| row.contains("clipboard") && row.contains("copies what you choose")),
        "{screen}"
    );
}

/// Consented on this machine, an extension is enabled here without a
/// second question, and disabled here once it is.
#[test]
fn a_consented_extension_is_enabled_and_disabled_in_this_project_alone() {
    let mut model =
        standing_in_a_project(standing(uze_application::ExtensionCondition::NeedsEnabling));
    assert!(screen_of(&model).contains("Not enabled here"));
    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(model.apply_key(enter), here(false, true));

    let mut enabled = standing(uze_application::ExtensionCondition::Enabled);
    enabled.enabled_in = vec![
        std::path::PathBuf::from(PROJECT),
        std::path::PathBuf::from("/work/other"),
    ];
    enabled.updated_at = Some(1_792_972_800);
    let mut model = standing_in_a_project(enabled);
    let screen = screen_of(&model);
    assert!(screen.contains("Enabled here"), "{screen}");
    assert!(screen.contains("enabled in 1 other place"), "{screen}");
    assert!(screen.contains("2026-10-26, same grants"), "{screen}");
    assert_eq!(model.apply_key(enter), here(false, false));
}

/// A home directory is no checkout: the drawer says which part of the
/// extension needs one and why it is absent, and the rest is still
/// enabled from here.
#[test]
fn a_refused_checkout_is_why_a_part_is_absent_and_enable_still_answers() {
    let mut refused = standing(uze_application::ExtensionCondition::NeedsEnabling);
    refused.checkout_refused = Some("your home directory is not a checkout".to_owned());
    let mut model = standing_in_a_project(refused);
    let screen = screen_of(&model);
    assert!(screen.contains("needs a checkout"), "{screen}");
    assert!(
        screen.contains("absent here: your home directory is not"),
        "{screen}"
    );
    assert!(!screen.contains("Runs nothing here"), "{screen}");
    assert_eq!(
        model.apply_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
        here(false, true)
    );
}

/// One that reaches agents is enabled in the project in front alone,
/// even from this screen, and the question says so.
#[test]
fn enabling_one_that_reaches_agents_asks_for_this_project_alone() {
    let mut reaching = standing(uze_application::ExtensionCondition::NeedsConsent);
    reaching.reaches_agents = true;
    let mut model = standing_in_a_project(reaching);
    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(model.apply_key(enter), Intent::None);
    let screen = screen_of(&model);
    assert!(screen.contains("in acme only,"), "{screen}");
    assert!(screen.contains("since it reaches its"), "{screen}");
}

/// Seen with no agent in front (a shell alone in the space), an
/// extension that runs code is enabled nowhere, and its machine switch is
/// already on: Enable must say where it is enabled instead of answering
/// the click with nothing.
#[test]
fn enabling_with_no_agent_in_front_says_where_it_is_enabled() {
    let mut model =
        standing_in_a_project(standing(uze_application::ExtensionCondition::NeedsConsent));
    model.extension_project = None;
    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(model.apply_key(enter), Intent::None);
    assert!(
        !matches!(model.overlay, crate::ui::model::Overlay::Confirm { .. }),
        "no dialog for a place there is none of"
    );
    let screen = screen_of(&model);
    assert!(screen.contains("Open an agent, then enable"), "{screen}");
    assert!(
        screen
            .lines()
            .any(|row| row.contains("view · sidebar") && row.contains("Needs an agent")),
        "its card says what its drawer does: {screen}"
    );
    assert!(!screen.contains("Needs consent"), "{screen}");

    let button = |action| {
        offered_button(&model, action).unwrap_or_else(|| panic!("{action:?} is drawn: {screen}"))
    };
    let enable = button(uze_keys::Action::EnableExtension);
    let disable = button(uze_keys::Action::DisableExtension);
    assert!(enable.x < disable.x, "what is waited for leads");
    let intent = click(
        &mut model,
        &Hit::OfferedAction(uze_keys::Action::EnableExtension),
    );
    assert_eq!(intent, Intent::None);
    assert!(
        matches!(&model.status, crate::ui::model::Status::Success(why) if why.contains("where an agent stands")),
        "{:?}",
        model.status
    );
}

/// A consented extension's drawer lists its programs where they were
/// pinned, says whether they run confined, and offers to find a missing
/// one again; its button asks what its index row does.
#[test]
fn the_drawer_lists_pinned_programs_and_resolves_them_again_on_a_click() {
    let mut standing = standing(uze_application::ExtensionCondition::NeedsEnabling);
    standing.grants.push("exec:nvidia-smi".to_owned());
    standing.programs = vec![uze_application::ProgramPin {
        name: "nvidia-smi".to_owned(),
        path: None,
        unresolved: Some("`nvidia-smi` not found".to_owned()),
        runs_anything: false,
        reads: vec!["/dev/dxg".to_owned()],
        packaged: false,
    }];
    standing.confined = Some(true);
    let mut model = standing_in_a_project(standing);
    let screen = screen_of(&model);
    assert!(screen.contains("programs"), "{screen}");
    assert!(
        screen
            .lines()
            .any(|row| row.contains("nvidia-smi") && row.contains("`nvidia-smi` not found")),
        "{screen}"
    );
    assert!(screen.contains("reads /dev/dxg"), "{screen}");
    assert!(screen.contains("confined: reads the checkout"), "{screen}");
    assert!(screen.contains("Resolve again"), "{screen}");
    let (_, hits) = super::support::drawn_at(&model, 220, 44);
    let resolve = hits
        .iter()
        .find(|(_, hit)| *hit == Hit::OfferedAction(uze_keys::Action::ResolvePrograms))
        .map(|(rect, _)| *rect)
        .expect("Resolve again is a button");
    model.hits = hits;
    let clicked = model.apply_mouse(
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: resolve.x,
            row: resolve.y,
            modifiers: KeyModifiers::NONE,
        },
        Rect::new(0, 0, 220, 44),
    );
    let expected = Intent::ResolvePrograms {
        identity: declared(&[]).identity,
        name: "GSD".to_owned(),
    };
    assert_eq!(clicked, expected);
    assert_eq!(
        model.resolve_selected_programs(),
        expected,
        "the click is the action"
    );
}

fn with_preferences() -> TuiModel {
    let mut standing = standing(uze_application::ExtensionCondition::Enabled);
    standing.preferences = vec![
        uze_application::PreferenceRow {
            name: "fahrenheit".to_owned(),
            label: "Show °F".to_owned(),
            kind: "toggle",
            value: serde_json::json!(false),
            values: Vec::new(),
            default: serde_json::json!(false),
            min: None,
            max: None,
        },
        uze_application::PreferenceRow {
            name: "warn-at".to_owned(),
            label: "Warn at".to_owned(),
            kind: "number",
            value: serde_json::json!(70),
            values: Vec::new(),
            default: serde_json::json!(80),
            min: Some(40),
            max: Some(71),
        },
    ];
    standing_in_a_project(standing)
}

/// The focus example's two preferences, as its manifest declares them.
fn focus_preferences() -> TuiModel {
    let number = |name: &str, label: &str, value: i64, default: i64, max: i64| {
        uze_application::PreferenceRow {
            name: name.to_owned(),
            label: label.to_owned(),
            kind: "number",
            value: serde_json::json!(value),
            values: Vec::new(),
            default: serde_json::json!(default),
            min: Some(1),
            max: Some(max),
        }
    };
    let mut standing = standing(uze_application::ExtensionCondition::Enabled);
    standing.name = "Focus".to_owned();
    standing.preferences = vec![
        number("minutes", "Minutes in a session", 25, 25, 90),
        number("goal", "Sessions a day", 4, 4, 12),
    ];
    let mut model = standing_in_a_project(standing);
    model.marketplace_extensions[0].listing.name = "Focus".to_owned();
    model.edit_selected_preferences();
    model
}

fn set(name: &str, label: &str, value: serde_json::Value) -> Intent {
    Intent::SetPreference {
        owner: crate::ui::model::PreferenceOwner::Declared(declared(&[]).identity),
        name: name.to_owned(),
        label: label.to_owned(),
        value,
    }
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

/// The option drawn chosen, in the accent, on the row labelled `label`.
fn chosen_on(model: &TuiModel, label: &str) -> String {
    let (terminal, _) = super::support::drawn_at(model, 220, 44);
    let buffer = terminal.backend().buffer();
    let rows = super::support::buffer_rows(&terminal);
    let y = rows
        .iter()
        .position(|row| row.contains(label))
        .unwrap_or_else(|| panic!("{label} is drawn"));
    let accent = crate::ui::theme::color(uze_theme::Token::Accent);
    (0..buffer.area.width)
        .filter(|x| buffer[(*x, y as u16)].bg == accent)
        .map(|x| buffer[(x, y as u16)].symbol().to_owned())
        .collect::<String>()
        .trim()
        .to_owned()
}

fn click(model: &mut TuiModel, target: &Hit) -> Intent {
    let (_, hits) = super::support::drawn_at(model, 220, 44);
    let (rect, _) = *hits
        .iter()
        .find(|(_, hit)| hit == target)
        .unwrap_or_else(|| panic!("{target:?} is drawn as a target"));
    model.hits = hits;
    model.apply_mouse(
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        },
        Rect::new(0, 0, 220, 44),
    )
}

/// The drawer lists an extension's preferences as their controls; its
/// Preferences button puts the keys on them, Enter flips a toggle, and a
/// number is typed and set, all in the drawer.
#[test]
fn preferences_are_listed_and_set_from_the_keyboard() {
    let mut model = with_preferences();
    let screen = screen_of(&model);
    assert!(screen.contains("Preferences ─"), "a ruled group: {screen}");
    let row_with = |label: &str, value: &str| {
        screen
            .lines()
            .any(|row| row.contains(label) && row.contains(value))
    };
    assert!(row_with("Show °F", "off"), "{screen}");
    assert!(row_with("Warn at", " 70 "), "{screen}");
    assert!(screen.contains("Preferences"), "{screen}");
    assert_eq!(model.edit_selected_preferences(), Intent::None);
    assert!(
        model.preferences.is_some(),
        "the keys are on the preferences"
    );
    assert_eq!(model.overlay, crate::ui::model::Overlay::None, "no dialog");
    assert_eq!(chosen_on(&model, "Show °F"), "off");
    let enter = key(KeyCode::Enter);
    assert_eq!(
        model.apply_key(enter),
        set("fahrenheit", "Show °F", serde_json::json!(true))
    );
    assert_eq!(
        chosen_on(&model, "Show °F"),
        "on",
        "the row says what was set"
    );
    model.apply_key(key(KeyCode::Down));
    assert_eq!(model.apply_key(enter), Intent::None, "a number is typed");
    let typing = screen_of(&model);
    assert!(
        typing.contains("A number from 40 to 71 · default 80"),
        "the drawer says what the value may be: {typing}"
    );
    for _ in 0..2 {
        model.apply_key(key(KeyCode::Backspace));
    }
    model.apply_key(key(KeyCode::Char('5')));
    model.apply_key(key(KeyCode::Char('0')));
    assert_eq!(
        model.apply_key(enter),
        set("warn-at", "Warn at", serde_json::json!(50))
    );
}

/// The values stand in one column from the label column, as the form's
/// keys do, and under them the row the keys are on says its range and its
/// default.
#[test]
fn the_drawers_preferences_align_their_values_and_say_the_range_and_default() {
    let model = focus_preferences();
    let text = screen_of(&model);
    let rows: Vec<&str> = text.lines().collect();
    assert!(
        text.contains("A number from 1 to 90 · default 25"),
        "{text}"
    );
    let minutes = rows
        .iter()
        .find(|row| row.contains("Minutes in a session"))
        .expect("the minutes row");
    let goal = rows
        .iter()
        .find(|row| row.contains("Sessions a day"))
        .expect("the goal row");
    let column = |row: &str, glyph: char| row.chars().position(|ch| ch == glyph);
    let plus = crate::ui::theme::glyph(uze_theme::Symbol::StepIncrease)
        .chars()
        .next()
        .unwrap();
    assert!(column(minutes, plus).is_some(), "{minutes}");
    assert_eq!(column(minutes, plus), column(goal, plus), "{text}");
}

/// Moving between rows never moves what the drawer says under them, and
/// the detail follows the keyboard.
#[test]
fn moving_between_preferences_keeps_the_drawer_still() {
    let mut model = focus_preferences();
    let row_of = |text: &str, said: &str| text.lines().position(|row| row.contains(said));
    let before = screen_of(&model);
    model.apply_key(key(KeyCode::Down));
    let after = screen_of(&model);
    assert_eq!(
        row_of(&before, "Sessions a day"),
        row_of(&after, "Sessions a day")
    );
    assert_eq!(
        row_of(&before, "A number from 1 to 90"),
        row_of(&after, "A number from 1 to 12"),
        "the detail keeps its rows: {after}"
    );
    assert!(
        after.contains("A number from 1 to 12 · default 4"),
        "{after}"
    );
}

/// Right and left step a number by one and save it at once; at its bound
/// the step does nothing and saves nothing.
#[test]
fn the_arrows_step_a_number_within_its_bounds_and_save_it() {
    let mut model = focus_preferences();
    assert_eq!(
        model.apply_key(key(KeyCode::Right)),
        set("minutes", "Minutes in a session", serde_json::json!(26))
    );
    assert_eq!(
        model.apply_key(key(KeyCode::Left)),
        set("minutes", "Minutes in a session", serde_json::json!(25))
    );
    model.apply_key(key(KeyCode::Down));
    for _ in 4..12 {
        model.apply_key(key(KeyCode::Right));
    }
    assert_eq!(
        model.apply_key(key(KeyCode::Right)),
        Intent::None,
        "twelve is the most"
    );
    let text = screen_of(&model);
    assert!(text.contains(" 12 "), "{text}");
}

/// A click on a stepper's `+` is pressing → on its row, and on a row is
/// choosing it and nothing more.
#[test]
fn clicking_a_stepper_is_pressing_its_arrow() {
    let mut clicked = focus_preferences();
    let mut keyed = focus_preferences();
    assert_eq!(
        click(&mut clicked, &Hit::ExtensionPreferenceRow(1)),
        Intent::None,
        "a click on a row chooses it"
    );
    keyed.apply_key(key(KeyCode::Down));
    assert_eq!(clicked.preferences, keyed.preferences);
    assert_eq!(
        click(
            &mut clicked,
            &Hit::ExtensionPreferenceStep {
                index: 1,
                forward: true
            }
        ),
        keyed.apply_key(key(KeyCode::Right))
    );
    assert_eq!(
        click(
            &mut clicked,
            &Hit::ExtensionPreferenceStep {
                index: 0,
                forward: false
            }
        ),
        set("minutes", "Minutes in a session", serde_json::json!(24))
    );
    keyed.apply_key(key(KeyCode::Up));
    keyed.apply_key(key(KeyCode::Left));
    assert_eq!(clicked.preferences, keyed.preferences);
}

/// A preference's control answers a click straight from the drawer, the
/// keys then on its row; a click on a card gives them back to the cards.
#[test]
fn a_preference_is_set_from_the_drawer_without_opening_anything() {
    let mut model = focus_preferences();
    model.preferences = None;
    assert_eq!(
        click(
            &mut model,
            &Hit::ExtensionPreferenceStep {
                index: 1,
                forward: true
            }
        ),
        set("goal", "Sessions a day", serde_json::json!(5))
    );
    assert_eq!(model.overlay, crate::ui::model::Overlay::None);
    assert_eq!(
        model.preferences.as_ref().map(|editor| editor.selected),
        Some(1)
    );
    click(&mut model, &Hit::MarketCard(0));
    assert_eq!(model.preferences, None);
}

/// Preferences are the machine's: with no project in front, an extension
/// that is allowed still has them set from its drawer, and a click on its
/// value never reaches the screen's Enter, which would switch it off.
#[test]
fn a_preference_is_set_with_no_project_in_front() {
    let mut model = focus_preferences();
    model.preferences = None;
    model.extension_project = None;
    model.extension_standings[0].condition = uze_application::ExtensionCondition::Consented;
    assert_eq!(
        click(
            &mut model,
            &Hit::ExtensionPreferenceStep {
                index: 0,
                forward: true
            }
        ),
        set("minutes", "Minutes in a session", serde_json::json!(26))
    );
    model.preferences = None;
    assert_eq!(
        click(&mut model, &Hit::ExtensionPreferenceValue(1)),
        Intent::None,
        "a click on a number types it"
    );
    assert!(
        matches!(&model.preferences, Some(editor) if editor.typing.is_some()),
        "the value is being typed"
    );
}

/// A refresh that puts another extension under the selection takes the
/// keys off the preferences being set: they never write into one the
/// drawer no longer shows.
#[test]
fn a_refresh_that_moves_the_selection_puts_the_preferences_away() {
    let mut model = focus_preferences();
    let mut other = declared(&[]);
    other.identity.id = "gpu-meter".to_owned();
    other.listing.name = "GPU".to_owned();
    let mut standing = model.extension_standings[0].clone();
    standing.id = "gpu-meter".to_owned();
    model.refreshed(crate::ui::model::RefreshData {
        read_for: model.context(),
        marketplace_extensions: vec![other],
        extension_standings: vec![standing],
        extension_project: model.extension_project.clone(),
        ..Default::default()
    });
    assert_eq!(model.preferences, None);
    assert_eq!(model.apply_key(key(KeyCode::Right)), Intent::None);
}

/// A drawer button answers a click while a value is being typed: the
/// typing is put away and the button does what it does, as it would with
/// nothing typed.
#[test]
fn a_drawer_button_acts_while_a_preference_is_typed() {
    let mut typing = focus_preferences();
    typing.apply_key(key(KeyCode::Enter));
    assert!(matches!(&typing.preferences, Some(editor) if editor.typing.is_some()));
    let mut resting = focus_preferences();
    resting.preferences = None;
    let disable = Hit::OfferedAction(uze_keys::Action::DisableExtension);
    assert_eq!(click(&mut typing, &disable), click(&mut resting, &disable));
    assert_eq!(typing.preferences, None);
}

fn twenty_preferences() -> TuiModel {
    let mut model = focus_preferences();
    let row = model.extension_standings[0].preferences[0].clone();
    model.extension_standings[0].needs_checkout = Vec::new();
    model.extension_standings[0].preferences = (0..20)
        .map(|at| uze_application::PreferenceRow {
            name: format!("p{at}"),
            label: format!("Setting {at:02}"),
            ..row.clone()
        })
        .collect();
    model.preferences = None;
    model
}

/// A click on a stepper the drawer shows does not move the drawer under
/// the pointer: a second click on the same spot steps the same row again.
#[test]
fn stepping_twice_on_the_same_spot_steps_the_same_preference() {
    let mut model = twenty_preferences();
    let plus = Hit::ExtensionPreferenceStep {
        index: 2,
        forward: true,
    };
    let (_, hits) = super::support::drawn_at(&model, 220, 44);
    let (rect, _) = *hits
        .iter()
        .find(|(_, hit)| *hit == plus)
        .expect("the row is in sight");
    click(&mut model, &plus);
    let (_, hits) = super::support::drawn_at(&model, 220, 44);
    let under = hits
        .iter()
        .find(|(at, _)| at.contains(ratatui::layout::Position::new(rect.x, rect.y)))
        .map(|(_, hit)| hit.clone());
    assert_eq!(under, Some(plus), "the same spot is the same step");
}

/// The row the keys are on says what it holds wherever it is in a long
/// list, the first as much as the last.
#[test]
fn the_detail_is_in_sight_for_every_row_of_a_long_list() {
    let mut model = twenty_preferences();
    model.edit_selected_preferences();
    for at in 0..20 {
        let screen = screen_of(&model);
        assert!(
            screen.contains(&format!("Setting {at:02}")),
            "row {at}: {screen}"
        );
        assert!(
            screen.contains("A number from 1 to 90"),
            "row {at}: {screen}"
        );
        model.apply_key(key(KeyCode::Down));
    }
}

/// More preferences than the drawer has rows: the drawer follows the keys,
/// so the row they are on and what it holds are on screen, and a click on
/// it lands on it.
#[test]
fn the_drawer_follows_the_keys_through_many_preferences() {
    let mut model = focus_preferences();
    let row = model.extension_standings[0].preferences[0].clone();
    let rows: Vec<_> = (0..20)
        .map(|at| uze_application::PreferenceRow {
            name: format!("p{at}"),
            label: format!("Setting {at:02}"),
            ..row.clone()
        })
        .collect();
    model.extension_standings[0].preferences = rows;
    model.preferences = None;
    model.edit_selected_preferences();
    for _ in 0..19 {
        model.apply_key(key(KeyCode::Down));
    }
    let screen = screen_of(&model);
    assert!(screen.contains("Setting 19"), "{screen}");
    assert!(screen.contains("A number from 1 to 90"), "{screen}");
    assert_eq!(
        click(
            &mut model,
            &Hit::ExtensionPreferenceStep {
                index: 19,
                forward: true
            }
        ),
        set("p19", "Setting 19", serde_json::json!(26))
    );
}

/// A long secret typed stays in its box: its dots are cut at the head, as
/// any typed value is, so the caret is still in sight.
#[test]
fn a_long_secret_stays_in_its_box() {
    let mut standing = standing(uze_application::ExtensionCondition::Enabled);
    standing.preferences = vec![uze_application::PreferenceRow {
        name: "token".to_owned(),
        label: "GitHub token".to_owned(),
        kind: "secret",
        value: serde_json::json!(false),
        values: Vec::new(),
        default: serde_json::Value::Null,
        min: None,
        max: None,
    }];
    let mut model = standing_in_a_project(standing);
    model.edit_selected_preferences();
    model.apply_key(key(KeyCode::Enter));
    for _ in 0..60 {
        model.apply_key(key(KeyCode::Char('x')));
    }
    let dot = crate::ui::theme::glyph(uze_theme::Symbol::CursorMasked);
    let caret = crate::ui::theme::glyph(uze_theme::Symbol::CursorText);
    let screen = screen_of(&model);
    let row = screen
        .lines()
        .find(|row| row.contains("GitHub token"))
        .expect("the secret's row");
    assert!(row.contains(caret.as_str()), "the caret is in sight: {row}");
    assert!(row.matches(dot.as_str()).count() < 30, "{row}");
}

fn with_a_choice(values: &[&str]) -> TuiModel {
    let mut standing = standing(uze_application::ExtensionCondition::Enabled);
    standing.preferences = vec![uze_application::PreferenceRow {
        name: "look".to_owned(),
        label: "Look".to_owned(),
        kind: "choice",
        value: serde_json::json!(values[0]),
        values: values.iter().map(|value| (*value).to_owned()).collect(),
        default: serde_json::json!(values[0]),
        min: None,
        max: None,
    }];
    standing_in_a_project(standing)
}

/// A choice of a few short values stands side by side, and a click on one
/// sets that one.
#[test]
fn clicking_a_choices_option_sets_that_value() {
    let mut model = with_a_choice(&["dark", "light", "auto"]);
    assert_eq!(
        click(
            &mut model,
            &Hit::ExtensionPreferenceChoice {
                index: 0,
                option: 2
            }
        ),
        set("look", "Look", serde_json::json!("auto"))
    );
    assert_eq!(chosen_on(&model, "Look"), "auto");
}

/// A choice too wide to stand side by side is its value in a box, and a
/// click on it is Enter on the row: the next value.
#[test]
fn a_choice_that_does_not_fit_is_a_box_that_moves_on() {
    let mut model = with_a_choice(&[
        "a rather long first value",
        "a rather long second value",
        "a third",
    ]);
    let (_, hits) = super::support::drawn_at(&model, 220, 44);
    assert!(
        !hits
            .iter()
            .any(|(_, hit)| matches!(hit, Hit::ExtensionPreferenceChoice { .. })),
        "no option stands on its own"
    );
    assert_eq!(
        click(&mut model, &Hit::ExtensionPreferenceValue(0)),
        set(
            "look",
            "Look",
            serde_json::json!("a rather long second value")
        )
    );
}

/// An action the preferences do not answer (a drawer button) gives the
/// keys back to the cards and is then what it is on the screen.
#[test]
fn an_action_the_preferences_do_not_answer_is_the_screens() {
    let mut editing = focus_preferences();
    let mut resting = focus_preferences();
    resting.preferences = None;
    let disable = Hit::OfferedAction(uze_keys::Action::DisableExtension);
    assert_eq!(click(&mut editing, &disable), click(&mut resting, &disable));
    assert_eq!(editing.preferences, None);
}

/// The drawer offers Preferences wherever it draws them: with no project
/// in front, an allowed extension's button is there, and pressing it puts
/// the keys on them.
#[test]
fn preferences_are_offered_wherever_they_are_drawn() {
    let mut model = focus_preferences();
    model.preferences = None;
    model.extension_project = None;
    model.extension_standings[0].condition = uze_application::ExtensionCondition::Consented;
    let selected = model.selected_extension().unwrap();
    assert!(
        model
            .extension_offers(selected)
            .iter()
            .any(|offer| offer.action == uze_keys::Action::EditPreferences && offer.is_available()),
        "Preferences is offered"
    );
    model.act(uze_keys::Action::EditPreferences);
    assert!(model.preferences.is_some());
}

/// A refresh that keeps the same extension under the selection leaves the
/// keys on its preferences, where they were.
#[test]
fn a_refresh_that_keeps_the_selection_keeps_the_preferences() {
    let mut model = focus_preferences();
    model.apply_key(key(KeyCode::Down));
    model.refreshed(crate::ui::model::RefreshData {
        read_for: model.context(),
        marketplace_extensions: model.marketplace_extensions.clone(),
        extension_standings: model.extension_standings.clone(),
        extension_project: model.extension_project.clone(),
        ..Default::default()
    });
    assert_eq!(
        model.preferences.as_ref().map(|editor| editor.selected),
        Some(1)
    );
}

/// A click on the box being typed into keeps what was typed: the typing
/// goes on where it was.
#[test]
fn a_click_on_the_box_being_typed_keeps_the_typing() {
    let mut model = focus_preferences();
    model.apply_key(key(KeyCode::Enter));
    model.apply_key(key(KeyCode::Backspace));
    model.apply_key(key(KeyCode::Char('9')));
    let typed = model
        .preferences
        .as_ref()
        .and_then(|editor| editor.typing.clone());
    assert_eq!(
        click(&mut model, &Hit::ExtensionPreferenceValue(0)),
        Intent::None
    );
    assert_eq!(
        model
            .preferences
            .as_ref()
            .and_then(|editor| editor.typing.clone()),
        typed
    );
}

/// The drawer draws no Preferences button: the preferences are their own
/// controls in its body, a click away, and the action stays in the index.
#[test]
fn the_drawer_offers_no_preferences_button() {
    let mut model = focus_preferences();
    model.preferences = None;
    assert!(offered_button(&model, uze_keys::Action::EditPreferences).is_none());
    let selected = model.selected_extension().unwrap();
    assert!(
        model
            .extension_offers(selected)
            .iter()
            .any(|offer| offer.action == uze_keys::Action::EditPreferences && offer.is_available()),
        "the action index still reaches them"
    );
    model.edit_selected_preferences();
    assert!(offered_button(&model, uze_keys::Action::EditPreferences).is_none());
}

/// What an extension may reach is read before what is set: its grants
/// stand above its preferences.
#[test]
fn the_drawer_says_the_grants_before_the_preferences() {
    let screen = screen_of(&focus_preferences());
    let row_of = |said: &str| screen.lines().position(|row| row.contains(said));
    assert!(row_of("grants") < row_of("Preferences ─"), "{screen}");
}

/// A body longer than the drawer scrolls under the wheel, with a
/// scrollbar beside it, and the wheel never moves the keys.
#[test]
fn the_wheel_scrolls_an_overflowing_drawer() {
    use crossterm::event::{MouseEvent, MouseEventKind};
    let mut model = twenty_preferences();
    let (_, hits) = super::support::drawn_at(&model, 220, 44);
    let (body, _) = *hits
        .iter()
        .find(|(_, hit)| *hit == Hit::DrawerBody)
        .expect("the body answers the wheel");
    model.hits = hits;
    let before = screen_of(&model);
    assert!(
        !before.contains("Setting 19"),
        "the end is out of sight: {before}"
    );
    for _ in 0..20 {
        model.apply_mouse(
            MouseEvent {
                kind: MouseEventKind::ScrollDown,
                column: body.x + 1,
                row: body.y + 1,
                modifiers: KeyModifiers::NONE,
            },
            Rect::new(0, 0, 220, 44),
        );
    }
    let after = screen_of(&model);
    assert!(after.contains("Setting 19"), "{after}");
    assert_eq!(
        model.preferences, None,
        "the wheel leaves the keys where they are"
    );
}

/// Every key the footer names while the keys are on the preferences is a
/// target doing what the key does: enter types the number, esc gives the
/// keys back to the cards.
#[test]
fn clicking_a_preferences_footer_hint_is_pressing_its_key() {
    let mut clicked = focus_preferences();
    let mut keyed = focus_preferences();
    assert_eq!(
        click(
            &mut clicked,
            &Hit::OfferedAction(uze_keys::Action::Activate)
        ),
        keyed.apply_key(key(KeyCode::Enter))
    );
    assert_eq!(clicked.preferences, keyed.preferences);
    assert!(
        matches!(&clicked.preferences, Some(editor) if editor.typing.is_some()),
        "enter on a number types it"
    );
    let mut clicked = focus_preferences();
    let mut keyed = focus_preferences();
    click(&mut clicked, &Hit::OfferedAction(uze_keys::Action::Dismiss));
    keyed.apply_key(key(KeyCode::Esc));
    assert_eq!(clicked.preferences, None);
    assert_eq!(clicked.preferences, keyed.preferences);
}

/// The footer's keys stand where they are drawn: each target's rect holds
/// the word the key is named by.
#[test]
fn the_preferences_footer_hints_are_drawn_where_they_answer() {
    let model = focus_preferences();
    let (terminal, hits) = super::support::drawn_at(&model, 220, 44);
    let buffer = terminal.backend().buffer();
    let said = |rect: Rect| -> String {
        (rect.x..rect.right())
            .map(|x| buffer[(x, rect.y)].symbol().to_owned())
            .collect()
    };
    for (action, word) in [
        (uze_keys::Action::Activate, "enter type"),
        (uze_keys::Action::Dismiss, "esc back"),
    ] {
        let (rect, _) = hits
            .iter()
            .find(|(_, hit)| *hit == Hit::OfferedAction(action))
            .unwrap_or_else(|| panic!("{word} is a target"));
        assert_eq!(said(*rect), word);
    }
}

/// A secret is typed into a field that draws a dot per character, starts
/// empty however it was set, and is then said only to be set.
#[test]
fn a_secret_is_typed_masked_and_never_shown_again() {
    let mut standing = standing(uze_application::ExtensionCondition::Enabled);
    standing.preferences = vec![uze_application::PreferenceRow {
        name: "token".to_owned(),
        label: "GitHub token".to_owned(),
        kind: "secret",
        value: serde_json::json!(true),
        values: Vec::new(),
        default: serde_json::Value::Null,
        min: None,
        max: None,
    }];
    let mut model = standing_in_a_project(standing);
    assert!(
        screen_of(&model)
            .lines()
            .any(|row| row.contains("GitHub token") && row.contains("set"))
    );
    model.edit_selected_preferences();
    let editor = screen_of(&model);
    assert!(editor.contains("GitHub token"), "{editor}");
    let said_set = |screen: &str| {
        screen
            .lines()
            .any(|row| row.contains("GitHub token") && row.trim_end().ends_with("set"))
    };
    assert!(said_set(&editor), "{editor}");
    assert!(
        editor.contains("A secret, kept in"),
        "the detail says where it is kept: {editor}"
    );
    let enter = key(KeyCode::Enter);
    assert_eq!(model.apply_key(enter), Intent::None, "a secret is typed");
    for ch in "ghp_abc".chars() {
        model.apply_key(key(KeyCode::Char(ch)));
    }
    let typing = screen_of(&model);
    assert!(!typing.contains("ghp_abc"), "{typing}");
    assert!(typing.contains("•••••••"), "{typing}");
    assert!(typing.contains("A secret, kept in"), "{typing}");
    assert_eq!(
        model.apply_key(enter),
        set("token", "GitHub token", serde_json::json!("ghp_abc"))
    );
    let after = screen_of(&model);
    assert!(said_set(&after), "{after}");
    assert!(!after.contains("ghp_abc"), "{after}");
}

/// A toggle is `off` and `on` side by side, as a settings form draws it:
/// a click on the one not chosen sets it, on the one chosen sets nothing.
#[test]
fn clicking_a_toggles_option_chooses_it() {
    let mut model = with_preferences();
    model.edit_selected_preferences();
    let on = Hit::ExtensionPreferenceChoice {
        index: 0,
        option: 1,
    };
    assert_eq!(
        click(&mut model, &on),
        set("fahrenheit", "Show °F", serde_json::json!(true))
    );
    assert_eq!(chosen_on(&model, "Show °F"), "on");
    assert_eq!(click(&mut model, &on), Intent::None);
}

/// Two extensions drawing a row in the workspace sidebar's header, the
/// one found second selected: `gpu-meter` sorts before `gsd-band`.
fn two_status_rows() -> TuiModel {
    let mut first = declared(&[]);
    first.listing.surfaces = vec![surface(uze_application::ExtensionSlot::Status, "Load")];
    let mut second = declared(&[]);
    second.identity.id = "gpu-meter".to_owned();
    second.listing.name = "GPU".to_owned();
    second.listing.surfaces = vec![surface(uze_application::ExtensionSlot::Status, "GPU")];
    let mut model = listing_a_declared_extension(&[]);
    model.marketplace_extensions = vec![first, second];
    model.remembered.market.list.selected = model.extensions.len();
    model
}

fn offered_button(model: &TuiModel, action: uze_keys::Action) -> Option<Rect> {
    let (_, hits) = super::support::drawn_at(model, 220, 44);
    hits.iter()
        .find(|(_, hit)| *hit == Hit::OfferedAction(action))
        .map(|(rect, _)| *rect)
}

/// Move up and Move down order the rows the workspace draws in its
/// sidebar's header; a click on either is the action, and the order is
/// what the layout keeps.
#[test]
fn moving_a_status_row_orders_the_sidebars_header_and_a_click_is_the_action() {
    let mut model = two_status_rows();
    let screen = screen_of(&model);
    assert!(screen.contains("Load · sidebar header row"), "{screen}");
    let selected = model.selected_extension().expect("a selection").id();
    assert_eq!(selected, "gsd-band@market");
    assert!(
        offered_button(&model, uze_keys::Action::MoveItemDown).is_none(),
        "already the last"
    );
    let up = offered_button(&model, uze_keys::Action::MoveItemUp).expect("Move up is a button");
    let (_, hits) = super::support::drawn_at(&model, 220, 44);
    model.hits = hits;
    let clicked = model.apply_mouse(
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: up.x,
            row: up.y,
            modifiers: KeyModifiers::NONE,
        },
        Rect::new(0, 0, 220, 44),
    );
    assert_eq!(clicked, Intent::None);
    let moved = vec!["gsd-band@market".to_owned(), "gpu-meter@market".to_owned()];
    assert_eq!(model.status_order, moved);
    assert_eq!(model.management_layout().status_order, moved, "kept");
    assert!(
        offered_button(&model, uze_keys::Action::MoveItemUp).is_none(),
        "now the first"
    );

    model.move_selected_status(false);
    assert_eq!(
        model.status_order,
        vec!["gpu-meter@market".to_owned(), "gsd-band@market".to_owned(),],
        "Move down, as the key would"
    );
}

/// Allowing an extension that lays a band over each agent says what that
/// costs, beside its grants.
#[test]
fn consenting_to_a_band_says_the_rows_it_takes_over_each_agent() {
    let mut standing = standing(uze_application::ExtensionCondition::NeedsConsent);
    standing.band_rows = Some(3);
    let mut model = standing_in_a_project(standing);
    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(model.apply_key(enter), Intent::None);
    let screen = screen_of(&model);
    assert!(screen.contains("Allow GSD to run?"), "{screen}");
    assert!(
        screen.contains("draws 3 rows over each agent's pane"),
        "{screen}"
    );
}

#[test]
fn a_reopened_marketplace_still_lists_the_extensions() {
    let layout = uze_application::ManagementLayout::default();
    let mut first = TuiModel::recall(None, &layout);
    first.refreshed(crate::ui::model::RefreshData {
        read_for: first.context(),
        marketplace_extensions: vec![declared(&[])],
        ..Default::default()
    });
    let again = TuiModel::recall(Some(first.remember()), &layout);
    assert_eq!(
        again.marketplace_extensions.len(),
        1,
        "a reopening inside the resolution's life asks nothing again, so it keeps what it read"
    );
}

/// What a click on why an extension is withheld asks for: the screen opens
/// on that extension, now when the list holds it, or as soon as one does.
#[test]
fn revealing_an_extension_selects_it_now_or_once_the_list_holds_it() {
    let mut model = two_status_rows();
    let gpu = model.marketplace_extensions[1].identity.to_string();
    model.remembered.market.list.selected = 0;
    model.reveal(Kind::Extensions, &gpu);
    assert_eq!(
        model.selected_extension().expect("a selection").id(),
        "gpu-meter@market"
    );

    let held = std::mem::take(&mut model.marketplace_extensions);
    model.remembered.market.list.selected = 0;
    model.reveal(Kind::Extensions, &gpu);
    assert!(model.revealing.is_some(), "waits for a list that holds it");
    model.marketplace_extensions = held;
    model.reveal_pending();
    assert_eq!(
        model.selected_extension().expect("a selection").id(),
        "gpu-meter@market"
    );
}

/// The Marketplace on the review, its preference read as on.
fn on_the_reviews_preferences() -> TuiModel {
    let review = uze_extensions::review::CATALOG;
    let mut model = the_extensions();
    let declared = review.preferences();
    model.builtin_preferences.insert(
        review.id.to_owned(),
        vec![uze_application::PreferenceRow {
            name: declared[0].name.clone(),
            label: declared[0].label.clone(),
            kind: "toggle",
            value: serde_json::json!(true),
            values: Vec::new(),
            default: serde_json::json!(true),
            min: None,
            max: None,
        }],
    );
    model
}

/// A click on a built-in's toggle is what Enter on it is.
#[test]
fn clicking_a_builtins_toggle_is_pressing_enter_on_it() {
    let mut clicked = on_the_reviews_preferences();
    let mut keyed = on_the_reviews_preferences();
    keyed.edit_selected_preferences();
    let off = Hit::ExtensionPreferenceChoice {
        index: 0,
        option: 0,
    };
    assert_eq!(
        click(&mut clicked, &off),
        keyed.apply_key(key(KeyCode::Enter))
    );
    assert_eq!(clicked.preferences, keyed.preferences);
}

/// A built-in's preferences are listed and set in its drawer the way a
/// declared extension's are, and saved under its own id.
#[test]
fn a_builtins_preferences_are_set_in_its_drawer() {
    let review = uze_extensions::review::CATALOG;
    let mut model = on_the_reviews_preferences();
    assert_eq!(
        model.selected_extension().map(|entry| entry.id()),
        Some(review.id.to_owned())
    );
    let declared = review.preferences();
    let label = declared[0].label.clone();
    let screen = screen_of(&model);
    assert!(
        screen
            .lines()
            .any(|row| row.contains(&label) && row.contains("on")),
        "{screen}"
    );
    assert!(
        model
            .selected_offers()
            .iter()
            .any(|offer| offer.action == uze_keys::Action::EditPreferences)
    );
    model.edit_selected_preferences();
    assert_eq!(
        model.apply_key(key(KeyCode::Enter)),
        Intent::SetPreference {
            owner: crate::ui::model::PreferenceOwner::Builtin(review.id),
            name: declared[0].name.clone(),
            label,
            value: serde_json::json!(false),
        }
    );
}

/// The drawer lights the places an extension takes, names what it still
/// needs with the command that brings it, and its card says the project in
/// front recommends it, installed or not.
#[test]
fn an_extension_to_install_says_its_places_its_gap_and_who_recommends_it() {
    let mut model = listing_a_declared_extension(&[]);
    let extension = &mut model.marketplace_extensions[0];
    extension.installed = false;
    extension.linked = false;
    extension.unmet = vec!["std@cardinal".to_owned()];
    let identity = extension.identity.clone();
    model.extension_project = Some(std::path::PathBuf::from(PROJECT));
    assert!(!screen_of(&model).contains("Recommended"));
    model.recommended.extensions = vec![identity.clone()];
    let screen = screen_of(&model);
    assert!(screen.contains("Recommended"), "{screen}");
    assert!(screen.contains("view · sidebar"), "{screen}");
    assert!(screen.contains("This project recommends it"), "{screen}");
    assert_eq!(
        click(
            &mut model,
            &Hit::TypeInShell("uze add std@cardinal".to_owned())
        ),
        Intent::TypeInShell("uze add std@cardinal".to_owned()),
        "uze never installs what an extension needs by itself"
    );
    assert_eq!(
        model.apply_key(key(KeyCode::Enter)),
        Intent::Extension(
            crate::ui::worker::ExtensionVerb::Install {
                recommended_by: model.extension_project.clone()
            },
            identity
        )
    );
}

/// Removing an extension is asked about, and one that ships inside uze is
/// never removed: its drawer says so and offers only the switch.
#[test]
fn an_extension_is_removed_after_a_question_and_a_built_in_never() {
    let mut model = standing_in_a_project(standing(uze_application::ExtensionCondition::Enabled));
    let identity = declared(&[]).identity;
    assert_eq!(
        model.act(uze_keys::Action::RemovePlugin),
        Intent::None,
        "asked first"
    );
    assert_eq!(
        click(&mut model, &Hit::Answer(true)),
        Intent::Extension(crate::ui::worker::ExtensionVerb::Remove, identity)
    );
    model.select_card(0);
    assert!(offered_button(&model, uze_keys::Action::RemovePlugin).is_none());
    assert!(screen_of(&model).contains("never removed"));
}

/// Every button of a drawer stands whole inside it, one under another where
/// a row holds no more.
#[test]
fn a_narrow_drawer_cuts_none_of_its_buttons() {
    let mut reaching = standing(uze_application::ExtensionCondition::NeedsEnabling);
    reaching.grants.push("exec:nvidia-smi".to_owned());
    let mut waiting = standing_in_a_project(reaching);
    waiting.extension_project = None;

    for (name, model) in [("waiting", waiting), ("a status row", two_status_rows())] {
        let selected = model.selected_extension().expect("a selection");
        let mut offered: Vec<_> = model
            .extension_offers(selected)
            .into_iter()
            .filter(|offer| offer.is_shown() && offer.action != uze_keys::Action::EditPreferences)
            .map(|offer| offer.action)
            .collect();
        offered.sort_by_key(|action| action.destructive());
        for (width, height) in [(220, 44), (84, 26), (66, 26)] {
            let (terminal, hits) = super::support::drawn_at(&model, width, height);
            let rows = super::support::buffer_rows(&terminal);
            let screen = rows.join("\n");
            let drawn: Vec<_> = hits
                .iter()
                .filter_map(|(rect, hit)| match hit {
                    Hit::OfferedAction(action) if offered.contains(action) => {
                        Some((*action, *rect))
                    }
                    _ => None,
                })
                .collect();
            let actions: Vec<_> = drawn.iter().map(|(action, _)| *action).collect();
            assert_eq!(actions, offered, "{name} at {width}x{height}: {screen}");
            for (action, rect) in drawn {
                let said: String = rows[usize::from(rect.y)]
                    .chars()
                    .skip(usize::from(rect.x))
                    .take(usize::from(rect.width))
                    .collect();
                assert_eq!(said.trim(), action.label(), "{name} at {width}: {screen}");
            }
        }
    }
}

#[test]
fn a_card_says_where_an_extension_stands_in_full_on_a_narrow_screen() {
    for (condition, everywhere, said) in [
        (
            uze_application::ExtensionCondition::NeedsEnabling,
            false,
            "Needs an agent",
        ),
        (
            uze_application::ExtensionCondition::Enabled,
            true,
            "Enabled everywhere",
        ),
    ] {
        let mut stands = standing(condition);
        stands.enabled_everywhere = everywhere;
        let mut model = standing_in_a_project(stands);
        model.extension_project = None;
        let (terminal, hits) = super::support::drawn_at(&model, 84, 26);
        let rows = super::support::buffer_rows(&terminal);
        let card = hits
            .iter()
            .find(|(_, hit)| *hit == Hit::MarketCard(model.remembered.market.list.selected))
            .map(|(rect, _)| *rect)
            .expect("its card is drawn");
        let drawn: Vec<String> = rows[usize::from(card.y)..usize::from(card.bottom())]
            .iter()
            .map(|row| {
                row.chars()
                    .skip(usize::from(card.x))
                    .take(usize::from(card.width))
                    .collect()
            })
            .collect();
        assert!(
            drawn.iter().any(|row| row.trim_end().ends_with(said)),
            "{said}: {}",
            rows.join("\n")
        );
    }
}
