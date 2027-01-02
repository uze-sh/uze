//! The plugin rows: their drawer, their resources, their updates and their removal.

use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use uze_application::application::{DoctorReport, MaintenanceReport, MarketplacePluginSummary};

use crate::ui::hit::Hit;
use crate::ui::management::render;
use crate::ui::model::{Confirmation, Focus, Overlay, Route, Status, TrustedRetry, TuiModel};
use crate::ui::theme::{self, Token};
use crate::ui::worker::{Intent, TrustGrant};

use super::support::*;

/// The drawer opens by default on whichever row is selected, and the
/// list itself lands from a background refresh — so the first selection
/// is never "navigated to", and nothing else would ask for its detail.
#[test]
fn an_open_drawer_asks_for_the_detail_it_is_missing_exactly_once() {
    let mut model = model_with_plugins(&["one", "two"]);
    let wanted = Intent::InspectPlugin("one".to_owned());
    assert_eq!(model.drawer_inspect_intent(), wanted, "nothing fetched yet");

    model.inspection_in_flight = Some(wanted.clone());
    assert_eq!(
        model.drawer_inspect_intent(),
        Intent::None,
        "the same fetch is not queued again while it runs"
    );

    model.apply_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    assert_eq!(
        model.drawer_inspect_intent(),
        Intent::InspectPlugin("two".to_owned()),
        "moving the selection wants the new row's detail even mid-flight"
    );

    model.route = Route::Overview;
    assert_eq!(
        model.drawer_inspect_intent(),
        Intent::None,
        "nor does another screen"
    );
}

#[test]
fn remove_confirmation_flow() {
    let mut model = model_with_plugins(&["one"]);
    model.apply_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(
        matches!(model.overlay, Overlay::Confirm { kind: Confirmation::RemovePlugin(ref id), .. } if id == "one")
    );
    // No letter answers a question: neither `y` nor `n` is heard.
    for letter in ['y', 'n'] {
        let intent = model.apply_key(KeyEvent::new(KeyCode::Char(letter), KeyModifiers::NONE));
        assert_eq!(intent, Intent::None);
        assert!(matches!(model.overlay, Overlay::Confirm { .. }), "{letter}");
    }
    let intent = model.apply_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(intent, Intent::None);
    assert_eq!(model.overlay, Overlay::None);
    assert_eq!(model.focus, Focus::Content);
}

#[test]
fn remove_confirmed_emits_remove_intent() {
    let mut model = model_with_plugins(&["one"]);
    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    model.apply_key(enter);
    let intent = model.apply_key(enter);
    assert_eq!(intent, Intent::Remove("one".to_owned()));
}

#[test]
fn update_only_offered_when_available() {
    let mut model = offering(Vec::new(), vec![marketplace_plugin("ai", "one", true)]);
    model.apply_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
    assert_eq!(
        model.overlay,
        Overlay::None,
        "no update available, no overlay"
    );
    assert!(
        matches!(&model.status, Status::Success(why) if why.contains("compared")),
        "the key says why: {:?}",
        model.status
    );
    model.offer_plugins(vec![outdated("ai", "one")]);
    model.apply_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
    assert!(
        matches!(model.overlay, Overlay::Confirm { kind: Confirmation::UpdatePlugin(ref id), .. } if id == "one@ai")
    );
}

#[test]
fn an_auto_updated_plugin_badges_until_the_marketplace_has_shown_it() {
    use crate::ui::model::{RefreshData, UPDATE_BADGE_TTL, UpdateBadge};

    let mut model = model_with_plugins(&["one"]);
    model.route = Route::Overview;
    model.refreshed(RefreshData {
        read_for: model.context(),
        auto_updated: vec!["one".to_owned()],
        ..RefreshData::default()
    });
    assert!(model.was_just_updated("one"));

    // Off the Marketplace the badge never starts its countdown — an
    // operator who has not looked at it yet has not been told anything.
    for _ in 0..3 {
        model.expire_update_badges();
    }
    assert!(
        model.remembered.update_badges[0].seen_at.is_none(),
        "the countdown starts on sight, not on the update"
    );
    assert!(model.was_just_updated("one"));

    model.route = Route::Marketplace;
    model.expire_update_badges();
    assert!(model.remembered.update_badges[0].seen_at.is_some());

    // Once seen, it comes down on its own.
    model.remembered.update_badges[0].seen_at = Some(std::time::Instant::now() - UPDATE_BADGE_TTL);
    model.expire_update_badges();
    assert!(
        !model.was_just_updated("one"),
        "the badge expires after its TTL"
    );

    // An ordinary refresh reports no auto-updates and must not re-raise
    // a badge that already had its moment.
    model.remembered.update_badges.push(UpdateBadge {
        plugin: "two".to_owned(),
        seen_at: None,
    });
    model.refreshed(RefreshData::default());
    assert!(
        model.was_just_updated("two"),
        "a live badge survives a plain refresh"
    );
    assert!(!model.was_just_updated("one"));
}

#[test]
fn trust_required_overlay_confirm_regrants_with_trust() {
    let mut model = TuiModel {
        overlay: Overlay::Confirm {
            kind: Confirmation::Trust {
                plugin: "acme".to_owned(),
                detail: "acme -> mcp-server".to_owned(),
                retry: TrustedRetry::Install {
                    name: "acme".to_owned(),
                    marketplace: "uze".to_owned(),
                },
            },
            focus: None,
        },
        ..TuiModel::default()
    };
    let intent = model.apply_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(
        intent,
        Intent::Install {
            name: "acme".to_owned(),
            marketplace: "uze".to_owned(),
            grant: TrustGrant::Granted,
        }
    );
    assert_eq!(model.overlay, Overlay::None);
}

/// The wheel moves the page, not the selection, and never mutates: the
/// keyboard's row and the detail it asked for stay where they were.
#[test]
fn the_wheel_scrolls_the_plugins_without_moving_or_mutating() {
    let mut model = model_with_plugins(&["one", "two", "three"]);
    let intent = model.apply_mouse(
        MouseEvent {
            kind: MouseEventKind::ScrollDown,
            column: 0,
            row: 0,
            modifiers: KeyModifiers::NONE,
        },
        Rect::new(0, 0, 100, 40),
    );
    assert_eq!(intent, Intent::None);
    assert_eq!(model.market().list.selected, 0);
    assert_eq!(model.market().list.scroll.get().first, 1);
    assert!(!model.selection_settling(std::time::Instant::now()));
}

#[test]
fn attachment_health_is_never_unknown_after_a_refresh() {
    use uze_application::application::{ManagedStateSummary, PackageManagedState};
    // Every refresh carries the full doctor with attachments (served by
    // the inspection cache), so the drawer's status line derives
    // real health from it instead of the masked "unknown" placeholder.
    let mut model = model_with_plugins(&["one"]);
    model.route = Route::Marketplace;
    model.remembered.doctor = Some(DoctorReport {
        program_confinement: Default::default(),
        extension_costs: None,
        uze_home: PathBuf::from("/home"),
        store: uze_application::application::StoreHealth::Ready,
        plugins: vec![plugin("one")],
        harnesses: Vec::new(),
        attachments: vec![PackageManagedState {
            hooks: Vec::new(),
            plugin: "one".to_owned(),
            state: ManagedStateSummary {
                matched: 2,
                missing: 0,
                drifted: 0,
                conflicts: 0,
                blocked: 0,
                ledger_error: None,
            },
        }],
        deliveries: Vec::new(),
        ledger_error: None,
        provisioning_state_error: None,
        leftovers: Default::default(),
        maintenance: MaintenanceReport::default(),
        git_found: true,
        shell_refusal: None,
        ssh_missing: false,
        machine_concerns: Vec::new(),
        health: Vec::new(),
        collection: None,
    });
    let (terminal, _hits) = drawn_at(&model, 100, 40);
    let rows = buffer_rows(&terminal);
    assert!(
        rows.iter().any(|row| row.to_lowercase().contains("ready")),
        "a refreshed report must render real health, got:\n{rows:#?}"
    );
    assert!(
        !rows.iter().any(|row| row.contains("unknown")),
        "attachment health must never read 'unknown' after a refresh"
    );
}

/// The drawer's buttons are the plugin's offers, clickable where the
/// plugin is described — and only what can run now.
#[test]
fn the_drawer_offers_what_can_be_done_as_buttons() {
    let mut model = offering(Vec::new(), vec![outdated("team", "kit")]);
    let (mut terminal, hits) = drawn_at(&model, 120, 40);
    model.hits = hits;
    let buttons: Vec<_> = model
        .hits
        .iter()
        .filter_map(|(rect, hit)| match hit {
            // The first-steps section shares the hit; its entries are not
            // this plugin's.
            Hit::OfferedAction(
                action @ (uze_keys::Action::InstallPlugin
                | uze_keys::Action::UpdatePlugin
                | uze_keys::Action::RemovePlugin),
            ) => Some((*rect, *action)),
            _ => None,
        })
        .collect();
    assert_eq!(
        buttons
            .iter()
            .map(|(_, action)| *action)
            .collect::<Vec<_>>(),
        [
            uze_keys::Action::UpdatePlugin,
            uze_keys::Action::RemovePlugin
        ],
        "what builds first, what destroys last, and nothing that cannot run"
    );
    assert!(
        buttons[0].0.y == buttons[1].0.y && buttons[0].0.x < buttons[1].0.x,
        "the update stands in the row of actions, not beside its note: {buttons:?}"
    );
    assert_eq!(
        model.market_activate_label().as_deref(),
        Some("update"),
        "and Enter takes the update rather than the removal"
    );

    // Soft at rest, the full hue under the pointer.
    let (remove, _) = buttons[1];
    let resting = terminal.backend().buffer()[(remove.x, remove.y)].bg;
    assert_ne!(
        theme::token_of(resting),
        Some(Token::StateDanger),
        "a resting button is not the full hue"
    );
    model.apply_mouse(
        MouseEvent {
            kind: MouseEventKind::Moved,
            column: remove.x,
            row: remove.y,
            modifiers: KeyModifiers::NONE,
        },
        Rect::new(0, 0, 120, 40),
    );
    assert_eq!(model.hovered_offer, Some(uze_keys::Action::RemovePlugin));
    let mut hits = Vec::new();
    terminal
        .draw(|frame| {
            render(frame, frame.area(), &model, false, &mut hits);
        })
        .unwrap();
    assert_eq!(
        theme::token_of(terminal.backend().buffer()[(remove.x, remove.y)].bg),
        Some(Token::StateDanger),
        "and the one under the pointer is"
    );

    let (update, _) = buttons[0];
    model.click(update.x, update.y);
    assert!(
        matches!(model.overlay, Overlay::Confirm { kind: Confirmation::UpdatePlugin(ref id), .. } if id.contains("kit")),
        "the button asks, the same way the menu entry does: {:?}",
        model.overlay
    );
}

fn resource(
    identity: &str,
    kind: uze_application::CapabilityKind,
    path: &str,
    text: &str,
) -> uze_application::application::PluginCapability {
    uze_application::application::PluginCapability {
        identity: identity.to_owned(),
        name: identity.to_owned(),
        kind,
        preview: uze_application::application::CapabilityPreview {
            path: path.to_owned(),
            text: text.to_owned(),
        },
    }
}

/// The panel's action stands a row apart from what is above it, so a long
/// preview scrolling in the body never runs into the button.
#[test]
fn the_panel_action_has_a_row_of_air_above_it() {
    let model = offering(
        Vec::new(),
        vec![MarketplacePluginSummary {
            description: Some("word ".repeat(400)),
            ..marketplace_plugin("team", "kit", false)
        }],
    );
    let (terminal, hits) = drawn_at(&model, 150, 30);
    let button = hits
        .iter()
        .find(|(_, hit)| *hit == Hit::OfferedAction(uze_keys::Action::InstallPlugin))
        .map(|(rect, _)| *rect)
        .expect("the panel offers to install");
    let above: String = buffer_rows(&terminal)[button.y as usize - 1]
        .chars()
        .skip(button.x as usize)
        .take(20)
        .collect();
    assert!(
        above.trim().is_empty(),
        "the row above the button: {above:?}"
    );
}

/// What the machine lacks for an installed plugin reads on its row and in
/// its panel, and the panel's line hands the command that installs it to
/// a shell rather than running it; a gap with no known installer says to
/// install it by hand and hands nothing over.
#[test]
fn a_missing_requirement_reads_on_the_plugin_and_hands_its_install_to_a_shell() {
    use uze_application::application::{RequirementLine, RequirementStatus};
    let gap = |executable: &str, install: Option<&str>, denies: &[&str]| RequirementLine {
        executable: executable.to_owned(),
        minimum: None,
        purpose: None,
        needed_by: vec!["hook `secret-guard`".to_owned()],
        denies_while_unmet: denies.iter().map(|hook| (*hook).to_owned()).collect(),
        status: RequirementStatus::Missing,
        install_command: install.map(str::to_owned),
    };
    let mut model = model_with_plugins(&["flow@uze"]);
    model.remembered.plugins[0].requirement_gaps = vec![
        gap(
            "python3",
            Some("sudo apt-get install -y python3"),
            &["secret-guard"],
        ),
        gap("uze-lab-tool", None, &[]),
    ];
    model.offer_plugins(vec![marketplace_plugin("uze", "flow", true)]);
    let (terminal, hits) = drawn_at(&model, 200, 40);
    model.hits = hits;
    let rows = buffer_rows(&terminal);

    assert!(
        rows.iter().any(|row| row.contains("Needs python3")),
        "the row's status names what is missing: {rows:#?}"
    );
    assert!(
        rows.iter()
            .any(|row| row.contains("python3 missing") && row.contains("`secret-guard` denies")),
        "the panel says what the gap costs: {rows:#?}"
    );
    assert!(
        rows.iter().any(|row| row.contains("uze-lab-tool missing"))
            && rows.iter().any(|row| row.contains("by hand")),
        "{rows:#?}"
    );
    let rect = model
        .hits
        .iter()
        .find(|(_, hit)| matches!(hit, Hit::TypeInShell(_)))
        .map(|(rect, _)| *rect)
        .expect("the gap with an installer is a target");
    assert_eq!(
        model.click(rect.x, rect.y),
        Intent::TypeInShell("sudo apt-get install -y python3".to_owned()),
    );
    assert!(
        model.hits.iter().all(|(_, hit)| match hit {
            Hit::TypeInShell(command) => command.contains("python3"),
            _ => true,
        }),
        "a gap installed by hand hands nothing over"
    );
}

/// `git` selected, with a skill and an MCP server to read.
fn git_to_read() -> TuiModel {
    use uze_application::CapabilityKind;
    let mut model = two_market_model();
    model.select_card(1);
    model.plugin_resources.insert(
        "git@ai".to_owned(),
        vec![
            resource(
                "term",
                CapabilityKind::Mcp,
                "mcp.json",
                "{\n  \"command\": \"npx\"\n}",
            ),
            resource(
                "commit",
                CapabilityKind::AgentSkill,
                "skills/commit/SKILL.md",
                "---\nname: commit\ndescription: Conventional commit messages.\n---\n\n# Commit\n\nWrite one from the staged diff.\n",
            ),
        ],
    );
    model
}

fn reading(model: &TuiModel) -> Option<&str> {
    model
        .resource_in_front()
        .map(|resource| resource.name.as_str())
}

/// The card counts what its plugin brings, leaving out what it has none
/// of, and the drawer lists it a kind at a time.
#[test]
fn a_plugins_card_counts_what_it_brings_and_its_drawer_lists_it() {
    let mut model = git_to_read();
    model.remembered.marketplace_plugins[1].brings.skills = 3;
    model.remembered.marketplace_plugins[1].brings.agents = 1;
    let (terminal, _) = drawn_at(&model, 200, 40);
    let screen = buffer_rows(&terminal).join("\n");
    assert!(screen.contains("3 skills · 1 agent"), "{screen}");
    assert!(!screen.contains("0 hook"), "{screen}");
    let row_of = |said: &str| screen.lines().position(|row| row.ends_with(said));
    let skills = row_of(" skills").expect("a kind's heading");
    assert!(
        row_of(" commit") == Some(skills + 1),
        "what it brings of that kind under it: {screen}"
    );
    assert!(Some(skills) < row_of(" term"), "{screen}");
}

/// Right walks from the card into what the plugin brings, skills before MCP
/// servers whatever order they arrived in; up and down go from one to the
/// next, and left comes back to the card.
#[test]
fn right_reads_what_a_plugin_brings_and_left_comes_back() {
    let mut model = git_to_read();
    model.act(uze_keys::Action::FocusContent);
    assert_eq!(reading(&model), Some("commit"));
    model.act(uze_keys::Action::SelectNext);
    assert_eq!(reading(&model), Some("term"));
    model.act(uze_keys::Action::SelectNext);
    assert_eq!(reading(&model), Some("term"), "the last is where it stops");
    model.act(uze_keys::Action::FocusSidebar);
    assert_eq!(reading(&model), None);
    assert_eq!(model.selected_id().as_deref(), Some("git@ai"));
}

/// A resource is read in the drawer: what it is, where it sits, its
/// frontmatter as a table and its body as Markdown. A click on its name
/// opens it, and the plugin's name over it goes back.
#[test]
fn a_resource_is_read_in_the_drawer_and_a_click_goes_back() {
    let mut model = git_to_read();
    let click = |model: &mut TuiModel, target: Hit| {
        let (_, hits) = drawn_at(model, 150, 30);
        let (rect, _) = *hits
            .iter()
            .find(|(_, hit)| *hit == target)
            .unwrap_or_else(|| panic!("{target:?} is a target"));
        model.hits = hits;
        model.click(rect.x + 1, rect.y);
    };
    click(&mut model, Hit::PluginResource(Some("commit".to_owned())));
    assert_eq!(reading(&model), Some("commit"));
    let (terminal, _) = drawn_at(&model, 150, 30);
    let screen = buffer_rows(&terminal).join("\n");
    for expected in [
        "skill · git",
        "skills/commit/SKILL.md",
        "│ description ",
        "Write one from the staged diff.",
    ] {
        assert!(screen.contains(expected), "{expected:?}: {screen}");
    }
    click(&mut model, Hit::PluginResource(None));
    assert_eq!(reading(&model), None);
}

/// A long resource scrolls to where its last row meets the drawer's foot
/// and no further, so the way back up costs no press spent past its end;
/// another is read from its top.
#[test]
fn a_long_resource_scrolls_to_its_end_and_another_starts_at_its_top() {
    let mut model = git_to_read();
    let long: String = (0..80).map(|n| format!("Line {n}.\n\n")).collect();
    model.plugin_resources.get_mut("git@ai").unwrap()[1]
        .preview
        .text = long;
    model.act(uze_keys::Action::FocusContent);
    let screen = |model: &TuiModel| buffer_rows(&drawn_at(model, 150, 30).0).join("\n");
    assert!(!screen(&model).contains("Line 79."));
    for _ in 0..40 {
        model.act(uze_keys::Action::ScrollPageDown);
        screen(&model);
    }
    assert!(screen(&model).contains("Line 79."));
    model.act(uze_keys::Action::ScrollPageUp);
    assert!(
        !screen(&model).contains("Line 79."),
        "one page back is a page back"
    );
    model.act(uze_keys::Action::SelectNext);
    assert!(screen(&model).contains("mcp.json"), "from its top");
}
