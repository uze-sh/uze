//! Offering a project's extensions where it opens: the toast, the dialog
//! with the grants, and an answer that is remembered.

use super::WorkspaceHit;
use super::WorkspaceModel;
use super::support::*;
use crate::ui::orchestrator::{ExtensionOfferResolution, OfferStep};
use ratatui::layout::Rect;
use std::path::{Path, PathBuf};

use std::time::{Duration, Instant};
use uze_core::UzeHome;

/// Two fixture extensions installed from a marketplace, and a project that
/// recommends them.
struct World {
    root: PathBuf,
    home: UzeHome,
    project: PathBuf,
}

impl World {
    fn new(label: &str) -> Self {
        let root = uze_testkit::temp::scratch(label);
        let home = UzeHome::at(root.join("uze"));
        let market = root.join("market");
        uze_testkit::marketplace::stage_extensions(&market, "studio", &["gsd-band", "gsd-panel"]);
        let app = uze_application::UzeApplication::new(home.clone(), Vec::new());
        app.marketplace()
            .add(&market.display().to_string())
            .unwrap();
        for id in ["gsd-band@studio", "gsd-panel@studio"] {
            let identity = uze_application::ExtensionIdentity::parse(id).unwrap();
            app.extensions().install(&identity).unwrap();
        }
        let project = root.join("project");
        std::fs::create_dir_all(&project).unwrap();
        uze_testkit::git::isolated_git_in(&project, &["init", "-q"]);
        std::fs::write(
            project.join("agents.yaml"),
            format!(
                "workspace:\n  recommends: [gsd-band@studio, gsd-panel@studio]\n\
                 marketplaces:\n  studio:\n    path: {}\n",
                market.display()
            ),
        )
        .unwrap();
        let project = uze_platform::path::canonical(&project).unwrap();
        Self {
            root,
            home,
            project,
        }
    }

    fn app(&self) -> uze_application::UzeApplication {
        uze_application::UzeApplication::new(self.home.clone(), Vec::new())
    }

    /// What waits for the operator in the project, offer put away or not.
    /// (What the workspace reads where it opens also leaves out a checkout
    /// an extension may not read, as this one in the temporary directory
    /// is: `extensions::report`'s tests hold that half.)
    fn offers(&self) -> Vec<uze_application::ExtensionReport> {
        let app = self.app();
        let here = app.extensions().place_here(&self.project);
        app.extensions()
            .reports(here.as_ref())
            .into_iter()
            .filter(|report| report.condition.awaits_the_operator() && !report.offer_declined)
            .collect()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// What a project offers, two extensions.
pub(super) fn offered(label: &str) -> Vec<uze_application::ExtensionReport> {
    many(&World::new(label), &["gsd-band", "gsd-view"])
}

fn key(code: crossterm::event::KeyCode) -> crossterm::event::KeyEvent {
    crossterm::event::KeyEvent::new(code, crossterm::event::KeyModifiers::NONE)
}

fn band_state(world: &World, project: &Path) -> uze_application::ExtensionState {
    let identity = uze_application::ExtensionIdentity {
        marketplace: "studio".to_owned(),
        id: "gsd-band".to_owned(),
    };
    world.app().extensions().state(&identity, project).unwrap()
}

/// Several reports of the world's one offer, under other names: what a
/// project that recommends many extensions offers.
fn many(world: &World, names: &[&str]) -> Vec<uze_application::ExtensionReport> {
    let one = world.offers().remove(0);
    names
        .iter()
        .map(|name| uze_application::ExtensionReport {
            id: (*name).to_owned(),
            name: (*name).to_owned(),
            ..one.clone()
        })
        .collect()
}

/// The offer is said once a session, its toast opens the dialog, and the
/// dialog lists each extension with its marketplace and, for the marked one,
/// every grant it wants and what it lets it do.
#[test]
fn a_project_offers_its_extensions_once_with_their_grants() {
    let world = World::new("offer-ask");
    let offers = world.offers();
    assert_eq!(
        offers
            .iter()
            .map(|offer| offer.identity().to_string())
            .collect::<Vec<_>>(),
        ["gsd-band@studio"],
        "a fixtures-only extension waits for nothing"
    );
    let mut driven = driven(WorkspaceModel::default(), &world.home);
    driven
        .attach
        .model
        .extensions_offered(world.project.clone(), offers.clone());
    driven
        .attach
        .model
        .extensions_offered(world.project.clone(), offers);
    let stack = driven.attach.model.toast_stack();
    assert_eq!(stack.len(), 1, "said once: {stack:?}");
    assert!(
        format!("{stack:?}").contains("recommended extension"),
        "{stack:?}"
    );
    assert_eq!(
        driven.attach.model.toast_offer(0),
        Some(WorkspaceHit::ReviewExtensions)
    );

    driven.attach.model.review_extensions();
    let screen = frame_rows(&mut driven.attach.model).join("\n");
    assert!(screen.contains("Enable GSD in"), "{screen}");
    assert!(screen.contains("gsd-band@studio"), "attributed: {screen}");
    assert!(screen.contains("read:checkout"), "{screen}");
    assert!(screen.contains("reads the checkout's files"), "{screen}");
    assert!(screen.contains("Enable 1"), "{screen}");
    assert_eq!(where_field(&screen), "this project", "{screen}");
}

/// What the `where` field beside the answers holds: the button beside it
/// says "everywhere" too.
fn where_field(screen: &str) -> &str {
    let (_, field) = screen.split_once("where  ").expect("the field is drawn");
    field
        .trim_start_matches(|c: char| !c.is_alphanumeric())
        .split(|c: char| !(c.is_alphanumeric() || c == ' '))
        .next()
        .unwrap_or_default()
        .trim_end()
}

/// Closing the question is no answer: nothing is written, the next session
/// offers it all again, and this one does not.
#[test]
fn closing_the_offer_answers_nothing_for_good() {
    let world = World::new("offer-closed");
    type Close = fn(&mut Driven<'_>);
    let ways: [Close; 3] = [
        |driven| driven.press_key(key(crossterm::event::KeyCode::Esc)),
        |driven| driven.press(0, 0),
        |driven| {
            driven.press_key(key(crossterm::event::KeyCode::Tab));
            driven.press_key(key(crossterm::event::KeyCode::Enter));
        },
    ];
    for close in ways {
        let mut driven = driven(WorkspaceModel::default(), &world.home).on_a_roomy_terminal();
        let model = &mut driven.attach.model;
        model.extensions_offered(world.project.clone(), many(&world, &["alpha", "beta"]));
        model.review_extensions();
        model.extension_offer.as_mut().unwrap().toggle(0);
        driven.frame();
        let toasts = driven.attach.model.toast_stack().len();

        close(&mut driven);

        assert!(driven.attach.model.extension_offer.is_none(), "closed");
        assert!(!driven.attach.model.offers_waiting());
        assert_eq!(driven.attach.model.toast_stack().len(), toasts);
        driven
            .attach
            .model
            .extensions_offered(world.project.clone(), world.offers());
        assert!(
            !driven.attach.model.offers_waiting(),
            "asked once a session"
        );
    }
    assert!(!world.home.consent_path().exists(), "nothing was recorded");
    assert!(!world.offers().is_empty(), "the next session offers it");
}

/// A confirmed answer that leaves everything off allows nothing and is
/// remembered: no session offers it again.
#[test]
fn what_an_answer_leaves_off_is_not_offered_again() {
    let world = World::new("offer-put-away");
    let mut driven = driven(WorkspaceModel::default(), &world.home);
    driven
        .attach
        .model
        .extensions_offered(world.project.clone(), world.offers());
    driven.attach.model.review_extensions();
    let screen = frame_rows_at(&mut driven.attach.model, Rect::new(0, 0, 120, 40)).join("\n");
    assert!(
        screen.contains("not offered here again"),
        "said before it is so: {screen}"
    );
    driven.press_key(key(crossterm::event::KeyCode::Char(' ')));
    let screen = frame_rows_at(&mut driven.attach.model, Rect::new(0, 0, 120, 40)).join("\n");
    assert!(screen.contains("Leave all off"), "{screen}");
    driven.press_key(key(crossterm::event::KeyCode::Enter));
    assert!(driven.attach.model.extension_offer.is_none(), "closed");
    wait_for_toast(&mut driven, "recommendations put away");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !world.offers().is_empty() {
        assert!(Instant::now() < deadline, "still offered");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(matches!(
        band_state(&world, &world.project),
        uze_application::ExtensionState::NeedsConsent { .. }
    ));
}

/// One the machine lacks is installed by the answer, from the marketplace
/// the project declares, and then offered again to be enabled: nothing of
/// it ran or was allowed on the way.
#[test]
fn a_recommended_extension_is_installed_and_then_asked_about() {
    let world = World::new("offer-install");
    let app = world.app();
    app.marketplace().remove("studio").unwrap();
    let here = app.extensions().place_here(&world.project).unwrap();
    let offers = app.extensions().offers(&here);
    assert_eq!(offers.len(), 2, "both are missing: {offers:?}");
    let mut driven = driven(WorkspaceModel::default(), &world.home).on_a_roomy_terminal();
    driven
        .attach
        .model
        .extensions_offered(world.project.clone(), offers);
    driven.attach.model.review_extensions();
    let screen = frame_rows_at(&mut driven.attach.model, Rect::new(0, 0, 120, 40)).join("\n");
    assert!(screen.contains("Install these extensions?"), "{screen}");
    assert!(screen.contains("adds studio from"), "{screen}");
    assert!(screen.contains("Install 2"), "{screen}");
    assert!(
        screen.contains("not installed") && !screen.contains("grants"),
        "nothing is read of an extension before it is installed\n{screen}"
    );
    assert!(!screen.contains("where  "), "nothing to enable: {screen}");

    driven.press_key(key(crossterm::event::KeyCode::Enter));
    wait_for_toast(&mut driven, "2 extensions installed");
    assert!(matches!(
        band_state(&world, &world.project),
        uze_application::ExtensionState::NeedsConsent { .. }
    ));
    driven.attach.model.review_extensions();
    let screen = frame_rows_at(&mut driven.attach.model, Rect::new(0, 0, 120, 40)).join("\n");
    assert!(
        screen.contains("Enable GSD in"),
        "only the one that runs something is left to ask about: {screen}"
    );
}

/// The dialog's Enable is its Enter: a click consents and enables the
/// extension in this project, and says so.
#[test]
fn clicking_allow_consents_and_enables_the_extension_here() {
    let world = World::new("offer-allow");
    let mut driven = driven(WorkspaceModel::default(), &world.home).on_a_roomy_terminal();
    driven
        .attach
        .model
        .extensions_offered(world.project.clone(), world.offers());
    driven.attach.model.review_extensions();
    driven.frame();
    let (allow, _) = *driven
        .attach
        .model
        .hits
        .iter()
        .find(|(_, hit)| *hit == WorkspaceHit::ExtensionOfferAnswer(true))
        .expect("the dialog's Enable is drawn");
    driven.press(allow.x, allow.y);
    assert!(
        driven.attach.model.extension_offer.is_none(),
        "the click answered, at {allow:?}"
    );
    wait_for_toast(&mut driven, "extension enabled");
    assert_eq!(
        band_state(&world, &world.project),
        uze_application::ExtensionState::Enabled
    );
    assert!(world.offers().is_empty(), "nothing waits any more");
}

fn wait_for_toast(driven: &mut Driven<'_>, said: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !format!("{:?}", driven.attach.model.toast_stack()).contains(said) {
        assert!(
            Instant::now() < deadline,
            "{said}: {:?}",
            driven.attach.model.toast_stack()
        );
        std::thread::sleep(Duration::from_millis(10));
        driven.pump();
    }
}

/// Everywhere is the field beside the answers, moved with the arrows:
/// the extension then runs in a project it was never named in.
#[test]
fn enabling_everywhere_reaches_a_project_never_named() {
    let world = World::new("offer-everywhere");
    let other = world.root.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let mut driven = driven(WorkspaceModel::default(), &world.home).on_a_roomy_terminal();
    driven
        .attach
        .model
        .extensions_offered(world.project.clone(), world.offers());
    driven.attach.model.review_extensions();
    driven.press_key(key(crossterm::event::KeyCode::Right));
    let screen = frame_rows_at(&mut driven.attach.model, Rect::new(0, 0, 120, 40)).join("\n");
    assert_eq!(where_field(&screen), "everywhere", "{screen}");
    assert!(screen.contains("Enable 1 everywhere"), "{screen}");
    driven.press_key(key(crossterm::event::KeyCode::Enter));
    wait_for_toast(&mut driven, "everywhere");
    assert_eq!(
        band_state(&world, &other),
        uze_application::ExtensionState::Enabled
    );
}

/// The rows are chosen with space and answered once: only the chosen are
/// enabled, an update wanting more starts left off, and one toast says
/// what happened.
#[test]
fn several_extensions_are_chosen_in_one_list_and_answered_once() {
    let world = World::new("offer-several");
    let mut offers = many(&world, &["alpha", "beta", "gamma"]);
    offers[2].condition = uze_application::ExtensionCondition::Held;
    let mut model = WorkspaceModel::default();
    model.extensions_offered(world.project.clone(), offers);
    model.review_extensions();
    let open = model.extension_offer.as_ref().unwrap();
    assert_eq!(open.chosen, [true, true, false], "held starts off");
    let screen = frame_rows_at(&mut model, Rect::new(0, 0, 120, 40)).join("\n");
    assert!(
        screen.contains("3 extensions from 1 marketplace · 2 on"),
        "{screen}"
    );
    assert!(screen.contains("wants more"), "{screen}");

    let open = model.extension_offer.as_mut().unwrap();
    open.move_cursor(true);
    open.toggle(open.cursor);
    let answer = model.answer_extension_offer(true).expect("answered");
    assert_eq!(
        answer
            .taken
            .iter()
            .map(|offer| offer.name.as_str())
            .collect::<Vec<_>>(),
        ["alpha"]
    );
    assert!(model.extension_offer.is_none());

    model.absorb_extension_offer(ExtensionOfferResolution {
        project: world.project.clone(),
        enabled: vec!["alpha".to_owned(), "beta".to_owned()],
        ..Default::default()
    });
    let stack = format!("{:?}", model.toast_stack());
    assert!(stack.contains("2 extensions enabled"), "one toast: {stack}");
}

/// A click on a row only marks it; a click on its mark switches it, the
/// way a list of choices answers a pointer.
#[test]
fn a_click_on_a_row_marks_it_and_one_on_its_mark_switches_it() {
    let world = World::new("offer-click");
    let mut driven = driven(WorkspaceModel::default(), &world.home).on_a_roomy_terminal();
    driven
        .attach
        .model
        .extensions_offered(world.project.clone(), many(&world, &["alpha", "beta"]));
    driven.attach.model.review_extensions();
    driven.frame();
    let at = |driven: &Driven<'_>, wanted: WorkspaceHit| {
        driven
            .attach
            .model
            .hits
            .iter()
            .find(|(_, hit)| *hit == wanted)
            .map(|(rect, _)| *rect)
            .expect("drawn")
    };
    let row = at(&driven, WorkspaceHit::ExtensionOfferRow(1));
    driven.press(row.x + row.width - 2, row.y);
    let open = driven.attach.model.extension_offer.as_ref().unwrap();
    assert_eq!(open.cursor, 1, "marked");
    assert_eq!(open.chosen, [true, true], "nothing switched");

    driven.frame();
    let mark = at(&driven, WorkspaceHit::ExtensionOfferMark(0));
    driven.press(mark.x, mark.y);
    let open = driven.attach.model.extension_offer.as_ref().unwrap();
    assert_eq!(open.chosen, [false, true], "the mark switched its row");

    driven.frame();
    let all = at(&driven, WorkspaceHit::ExtensionOfferAll);
    driven.press(all.x, all.y);
    let open = driven.attach.model.extension_offer.as_ref().unwrap();
    assert_eq!(open.chosen, [true, true], "switch all, as `a` does");
}

/// The wheel scrolls the list and leaves the cursor where the keys put it.
#[test]
fn the_wheel_scrolls_the_list_and_not_the_cursor() {
    let world = World::new("offer-wheel");
    let names: Vec<String> = (0..30).map(|index| format!("ext-{index}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut driven = driven(WorkspaceModel::default(), &world.home).on_a_roomy_terminal();
    driven
        .attach
        .model
        .extensions_offered(world.project.clone(), many(&world, &names));
    driven.attach.model.review_extensions();
    driven.frame();
    driven.attach.extension_offer_wheel(true);
    driven.attach.extension_offer_wheel(true);
    let open = driven.attach.model.extension_offer.as_ref().unwrap();
    assert_eq!((open.first, open.cursor), (2, 0));
    let rows = frame_rows_at(&mut driven.attach.model, Rect::new(0, 0, 120, 40));
    let first = rows
        .iter()
        .find(|row| row.contains("@studio"))
        .expect("a row of the list");
    assert!(first.contains("ext-2 "), "scrolled past two: {rows:#?}");
}

/// A client an agent's pane started answers nothing for the operator:
/// allowing is refused, and says so.
#[test]
fn a_client_started_in_an_agents_pane_cannot_enable_an_extension() {
    let world = World::new("offer-agent");
    let mut driven = driven(WorkspaceModel::default(), &world.home);
    driven.attach.asker = uze_application::Asker::AgentPane;
    driven
        .attach
        .model
        .extensions_offered(world.project.clone(), world.offers());
    driven.attach.model.review_extensions();
    driven.press_key(key(crossterm::event::KeyCode::Enter));
    wait_for_toast(&mut driven, "extension failed");
    assert!(matches!(
        band_state(&world, &world.project),
        uze_application::ExtensionState::NeedsConsent { .. }
    ));
}

/// The programs of every row chosen are asked about on one step after the
/// list, and only allowing that step answers for them: cancelling it leaves
/// those rows off without a record and enables the rest, and its dismissing
/// key goes back to the list.
#[test]
fn an_offer_asks_about_programs_on_one_step_of_their_own() {
    let world = World::new("offer-programs");
    let mut offers = many(&world, &["gpu", "notes", "board"]);
    offers[0].grants.push("exec:nvidia-smi".to_owned());
    offers[0].programs = vec![uze_application::ProgramPin {
        name: "nvidia-smi".to_owned(),
        path: Some(PathBuf::from("/usr/lib/wsl/lib/nvidia-smi")),
        unresolved: None,
        runs_anything: false,
        reads: vec!["/dev/dxg".to_owned()],
        packaged: false,
    }];
    offers[0].confined = Some(true);
    let mut model = WorkspaceModel::default();
    model.extensions_offered(world.project.clone(), offers.clone());
    model.review_extensions();
    model.extension_offer.as_mut().unwrap().toggle(2);
    let list = frame_rows_at(&mut model, Rect::new(0, 0, 120, 40)).join("\n");
    assert!(list.contains("runs nvidia-smi"), "{list}");
    assert!(
        model.answer_extension_offer(true).is_none(),
        "programs wait"
    );
    let programs = frame_rows_at(&mut model, Rect::new(0, 0, 120, 40)).join("\n");
    assert!(
        programs.contains("Allow these programs to run, confined?"),
        "{programs}"
    );
    assert!(
        programs.contains("nvidia-smi · /usr/lib/wsl/lib/nvidia-smi"),
        "{programs}"
    );
    assert!(
        programs.contains("Cancel leaves these off and goes on with the rest."),
        "{programs}"
    );
    assert!(programs.contains("back"), "{programs}");
    model.dismiss_extension_offer();
    let open = model.extension_offer.as_ref().expect("still asked");
    assert_eq!(open.step, OfferStep::List);
    assert_eq!(open.chosen, [true, true, false], "and nothing unticked");
    assert!(model.answer_extension_offer(true).is_none());
    let answer = model.answer_extension_offer(false).expect("the rest");
    let names = |offers: &[uze_application::ExtensionReport]| {
        offers
            .iter()
            .map(|offer| offer.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&answer.taken), ["notes"]);
    assert_eq!(
        names(&answer.put_away),
        ["board"],
        "never the programs' own"
    );

    let mut model = WorkspaceModel::default();
    model.extensions_offered(world.project.clone(), offers);
    model.review_extensions();
    model.answer_extension_offer(true);
    assert_eq!(
        model
            .answer_extension_offer(true)
            .map(|answer| answer.taken.len()),
        Some(3),
        "allowing the programs answers for all"
    );
}

/// What a band costs is said beside the grants: every agent of the
/// project gives up its rows.
#[test]
fn an_offer_names_the_rows_a_band_takes_over_each_agent() {
    let world = World::new("offer-band");
    let mut offers = world.offers();
    offers[0].band_rows = Some(2);
    let mut driven = driven(WorkspaceModel::default(), &world.home);
    driven
        .attach
        .model
        .extensions_offered(world.project.clone(), offers);
    driven.attach.model.review_extensions();
    let screen = frame_rows(&mut driven.attach.model).join("\n");
    assert!(
        screen.contains("draws 2 rows over each agent's pane"),
        "{screen}"
    );
}

/// A row that asks for more than its detail holds says how many more, and
/// `i` shows them all in the list's place; esc comes back to the list
/// without answering.
#[test]
fn everything_a_row_asks_for_is_one_key_away_and_esc_comes_back() {
    let world = World::new("offer-whole");
    let mut offers = world.offers();
    offers[0].grants = [
        "read:checkout",
        "clipboard",
        "open-path",
        "store",
        "notify",
        "store:global",
        "resident",
    ]
    .map(str::to_owned)
    .to_vec();
    let mut driven = driven(WorkspaceModel::default(), &world.home).on_a_roomy_terminal();
    driven
        .attach
        .model
        .extensions_offered(world.project.clone(), offers);
    driven.attach.model.review_extensions();
    let list = frame_rows_at(&mut driven.attach.model, Rect::new(0, 0, 120, 40)).join("\n");
    assert!(list.contains("more · see all"), "{list}");
    driven.press_key(key(crossterm::event::KeyCode::Char('i')));
    let whole = frame_rows_at(&mut driven.attach.model, Rect::new(0, 0, 120, 40)).join("\n");
    assert!(whole.contains("all it asks for"), "{whole}");
    for _ in 0..4 {
        driven.press_key(key(crossterm::event::KeyCode::Down));
    }
    let scrolled = frame_rows_at(&mut driven.attach.model, Rect::new(0, 0, 120, 40)).join("\n");
    assert!(scrolled.contains("resident"), "scrolled to: {scrolled}");
    assert!(
        whole.contains("back"),
        "esc is named by what it does: {whole}"
    );
    driven.press_key(key(crossterm::event::KeyCode::Esc));
    assert_eq!(
        driven
            .attach
            .model
            .extension_offer
            .as_ref()
            .map(|open| open.step),
        Some(OfferStep::List),
        "back, not answered"
    );
}

/// On a terminal of the least size the dialog is drawn whole: the
/// answers are on screen.
#[test]
fn the_list_fits_a_small_terminal_with_its_answers() {
    let world = World::new("offer-small");
    let names: Vec<String> = (0..12).map(|index| format!("ext-{index}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut model = WorkspaceModel::default();
    model.extensions_offered(world.project.clone(), many(&world, &names));
    model.review_extensions();
    let screen = frame_rows(&mut model).join("\n");
    assert!(screen.contains("Cancel"), "{screen}");
    assert!(screen.contains("Enable 12"), "{screen}");
}

/// Under the least size it still asks: no word is cut at its border, and
/// the detail gives its rows up before the answers do.
#[test]
fn the_offer_keeps_its_answers_on_a_terminal_under_the_least_size() {
    let world = World::new("offer-under-least");
    let mut model = WorkspaceModel::default();
    model.extensions_offered(world.project.clone(), many(&world, &["one", "two"]));
    model.review_extensions();
    for width in 56..=68 {
        let screen = frame_rows_at(&mut model, Rect::new(0, 0, width, 22)).join("\n");
        for answer in ["Cancel", "Enable 2"] {
            assert!(screen.contains(answer), "{width}: {screen}");
        }
        let said: String = screen
            .split_whitespace()
            .filter(|word| *word != "│")
            .collect();
        assert!(
            said.contains("insidetheworkspace,inprojectonly.Whatyouranswerleavesoffisnotoffered"),
            "{width}: {screen}"
        );
    }
}

#[test]
fn the_offer_speaks_of_a_script_only_where_each_runs_one() {
    let world = World::new("offer-scripts");
    for (second_runs_one, said) in [(true, "Each runs a script"), (false, "Each works")] {
        let mut offers = many(&world, &["one", "two"]);
        offers[1].runs_scripts = second_runs_one;
        let mut model = WorkspaceModel::default();
        model.extensions_offered(world.project.clone(), offers);
        model.review_extensions();
        let screen = frame_rows(&mut model).join("\n");
        assert!(screen.contains(said), "{screen}");
    }
}

#[test]
fn the_review_is_reached_from_the_index_while_something_is_offered() {
    let world = World::new("orchestrator-offer-index");
    let mut model = agent_session_in(world.project.to_str().unwrap());
    let offers = world.offers();
    assert!(!offers.is_empty());
    assert!(!model.offers_waiting());
    model.extensions_offered(world.project.clone(), offers);
    assert!(model.offers_waiting(), "the index lists the review");
    model.review_extensions();
    assert!(model.extension_offer.is_some(), "and it opens the question");
}

/// One that reaches agents is never enabled everywhere: answered
/// "everywhere", it is enabled in the project alone, and the toast says so
/// of it by name, whether it was answered beside others or on its own.
#[test]
fn an_extension_kept_to_the_project_is_named_when_everywhere_was_answered() {
    let project = PathBuf::from("/work/acme");
    let said = |enabled: &[&str], kept_here: &[&str]| {
        let mut model = WorkspaceModel::default();
        let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        model.absorb_extension_offer(ExtensionOfferResolution {
            project: project.clone(),
            everywhere: true,
            enabled: names(enabled),
            kept_here: names(kept_here),
            ..Default::default()
        });
        frame_rows_at(&mut model, Rect::new(0, 0, 80, 24)).join("\n")
    };
    let both = said(&["Pulse"], &["Crew"]);
    assert!(both.contains("2 extensions enabled"), "{both}");
    assert!(both.contains("everywhere, Crew in acme alone"), "{both}");
    let alone = said(&[], &["Crew"]);
    assert!(alone.contains("extension enabled"), "{alone}");
    assert!(
        alone.contains("Crew · acme alone, as it reaches agents"),
        "{alone}"
    );
    assert!(!alone.contains("everywhere"), "it is not: {alone}");
}

/// On a narrow terminal the offer says less rather than cutting what it
/// says: the switch over its rows, where it enables and its border's keys
/// are each drawn whole or left out.
#[test]
fn a_narrow_offer_cuts_none_of_its_controls() {
    let world = World::new("offer-narrow");
    let mut model = WorkspaceModel::default();
    model.extensions_offered(world.project.clone(), many(&world, &["a", "b", "c"]));
    model.review_extensions();
    for everywhere in [false, true] {
        let open = model.extension_offer.as_mut().unwrap();
        open.everywhere = everywhere;
        let (place, confirm) = match everywhere {
            false => ("this project ›", "Enable 3"),
            true => ("everywhere ›", "Enable 3 everywhere"),
        };
        for (width, height) in (56..=104).flat_map(|width| [(width, 30), (width, 22)]) {
            let rows = frame_rows_at(&mut model, Rect::new(0, 0, width, height));
            let screen = rows.join("\n");
            for control in ["3 on · switch all", place, "Cancel", confirm] {
                assert!(
                    screen.contains(control),
                    "{control} at {width}x{height}: {screen}"
                );
            }
            let border = rows
                .iter()
                .find(|row| row.contains("enter enable"))
                .unwrap_or_else(|| panic!("{width}x{height}: {screen}"));
            let first = border
                .split(['└', '·'])
                .nth(1)
                .unwrap_or_default()
                .trim_start_matches('─')
                .trim();
            assert!(
                ["down move", "space switch", "right where"].contains(&first),
                "{first:?} at {width}x{height}: {screen}"
            );
        }
    }
}
