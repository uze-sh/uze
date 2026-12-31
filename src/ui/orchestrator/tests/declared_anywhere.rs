//! One extension with a part that needs a checkout and a part that does
//! not, drawn for an agent in a plain folder and for one in a checkout
//! (`extension-anywhere`): what is on the bar, what the Extensions screen
//! says of it, and what an action wanting the checkout answers.

use super::WorkspaceModel;
use super::modal::manage_chord;
use super::support::*;
use crate::ui::orchestrator::declared::place::RELOOK;
use ratatui::layout::Rect;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use uze_application::{Asker, ExtensionIdentity, UzeApplication, UzeHome};
use uze_testkit::temp::TempDir;

const MANIFEST: &str = r#"
protocol 1
id "pulse"
name "Pulse"
description "Turns counted on this machine, and the plan beside the code"

wants "store" "read:checkout"

surface "turns" slot="bar" view="turns.uze" source="turns" opens="board"
surface "plan" slot="bar" view="plan.uze" source="plan"
surface "strip" slot="band" rows=1 place="top" view="strip.uze" source="plan"
surface "next" slot="status" view="next.uze" source="plan"
surface "sheet" slot="drawer" side="bottom" view="sheet.uze" source="plan" title="Sheet"
surface "board" slot="view" view="board.uze" source="turns" title="Pulse"

source "turns" {
    script "turns.uze"
}

source "plan" {
    script "plan.uze"
}

action "sync" label="Sync the plan" on="board" key="ctrl-s" {
    call "copy_plan"
}
"#;

const TURNS: &str = r#"<view>
Text "turns {count}"
</view>

<script>
fn answer(input, context) {
    #{ data: #{ count: store().count ?? 7 } }
}
</script>
"#;

const PLAN: &str = r#"<view>
Text "plan {name}"
</view>

<script>
fn answer(input, context) {
    let name = read_checkout("PLAN.md");
    name.trim();
    #{ data: #{ name: name } }
}
</script>
"#;

const STRIP: &str = r#"<view>
Text "strip {name}"
</view>
"#;

const NEXT: &str = r#"<view>
Text "next {name}"
</view>
"#;

const SHEET: &str = r#"<view>
Text "sheet {name}"
</view>
"#;

const BOARD: &str = r#"<view>
Stack gap=1 {
    Text "{count} turns on this machine"
    Button "sync" action="sync"
}
</view>

<script>
fn copy_plan(input, context) {
    read_checkout("PLAN.md");
    #{ data: (), refresh: ["plan"] }
}
</script>
"#;

/// The extension installed, allowed and enabled everywhere, with a plain
/// folder and a checkout to stand an agent in.
struct World {
    _root: TempDir,
    home: UzeHome,
    folder: PathBuf,
    checkout: PathBuf,
}

impl World {
    fn new(label: &str) -> Self {
        let root = TempDir::outside_the_temporary_directory(label);
        let path = uze_platform::path::canonical(root.path()).unwrap();
        let home = UzeHome::at(path.join("uze"));
        let market = path.join("market");
        let plugin = market.join("plugins/pulse");
        let extension = plugin.join("extensions/pulse");
        std::fs::create_dir_all(&extension).unwrap();
        for (file, text) in [
            ("extension.kdl", MANIFEST),
            ("turns.uze", TURNS),
            ("plan.uze", PLAN),
            ("strip.uze", STRIP),
            ("next.uze", NEXT),
            ("sheet.uze", SHEET),
            ("board.uze", BOARD),
        ] {
            std::fs::write(extension.join(file), text).unwrap();
        }
        std::fs::write(
            plugin.join("plugin.json"),
            r#"{ "name": "pulse", "version": "1.0.0", "description": "Pulse." }"#,
        )
        .unwrap();
        let manifest = serde_json::json!({
            "name": "studio",
            "plugins": [{ "name": "pulse", "source": "./plugins/pulse", "description": "Pulse." }],
        });
        uze_testkit::marketplace::stage(
            &path.join("staged"),
            &manifest.to_string(),
            &[("pulse".to_owned(), plugin)],
        );
        let app = UzeApplication::new(home.clone(), Vec::new());
        app.marketplace()
            .add(&path.join("staged").display().to_string())
            .unwrap();
        app.marketplace()
            .install_plugin("pulse@studio", &uze_application::AlwaysTrust)
            .unwrap();
        let folder = path.join("notes");
        std::fs::create_dir_all(&folder).unwrap();
        let checkout = path.join("acme");
        std::fs::create_dir_all(&checkout).unwrap();
        uze_testkit::git::isolated_git_in(&checkout, &["init", "-q"]);
        std::fs::write(checkout.join("PLAN.md"), "auth\n").unwrap();
        let identity = ExtensionIdentity {
            marketplace: "studio".to_owned(),
            plugin: "pulse".to_owned(),
            id: "pulse".to_owned(),
        };
        let extensions = app.extensions();
        extensions
            .consent(
                &identity,
                &extensions.digest(&identity).unwrap(),
                Asker::Operator,
            )
            .unwrap();
        extensions
            .enable_everywhere(&identity, &folder, Asker::Operator)
            .unwrap();
        Self {
            _root: root,
            home,
            folder,
            checkout,
        }
    }

    fn standing_in(&self, directory: &std::path::Path) -> WorkspaceModel {
        agent_session_in(&directory.display().to_string())
    }
}

/// The rows drawn once the loop has nothing more to answer `until`; the
/// last ones when the wait runs out, for the assertion to show.
fn rows_until(driven: &mut Driven<'_>, until: impl Fn(&[String]) -> bool) -> Vec<String> {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        driven.pump();
        let rows = frame_rows_at(&mut driven.attach.model, driven.area);
        if until(&rows) || Instant::now() > deadline {
            return rows;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn wait_until(driven: &mut Driven<'_>, until: impl Fn(&Driven<'_>) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !until(driven) {
        assert!(Instant::now() < deadline, "it never came");
        driven.pump();
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn shown(rows: &[String], wanted: &str) -> bool {
    rows.iter().any(|row| row.contains(wanted))
}

/// Whether the engine has been told the plan does not apply here.
fn plan_is_absent(driven: &Driven<'_>) -> bool {
    driven
        .attach
        .model
        .remembered
        .declared
        .engines
        .values()
        .filter_map(|engine| engine.declared())
        .any(|engine| engine.not_here("plan").is_some())
}

/// Opens the drawer `sheet`, as its door in the bar does.
fn open_the_sheet(driven: &mut Driven<'_>) {
    let slot = driven
        .attach
        .model
        .remembered
        .declared
        .slots
        .iter()
        .find(|slot| slot.surface.id == "sheet")
        .expect("hosted")
        .id;
    driven.attach.model.toggle_drawer(slot, driven.area);
}

/// The pane of the agent in front, as the next frame lays it out.
fn pane_of(driven: &Driven<'_>) -> Rect {
    let model = &driven.attach.model;
    super::compute_layout(driven.area, model.sidebar_width, model.reserved()).pane
}

const WIDE: Rect = Rect::new(0, 0, 120, 40);
const NARROW: Rect = Rect::new(0, 0, 80, 24);

/// What needs the plan: a bar item, a band, a status row and a drawer.
const OF_THE_PLAN: [&str; 4] = ["plan auth", "strip auth", "next auth", "sheet auth"];

#[test]
fn outside_a_checkout_the_part_that_needs_one_is_absent_and_the_rest_is_drawn() {
    let world = World::new("anywhere-outside");
    let mut driven = driven(world.standing_in(&world.folder), &world.home);
    driven.area = WIDE;
    rows_until(&mut driven, |rows| shown(rows, "turns 7"));
    let sized = pane_of(&driven);
    wait_until(&mut driven, plan_is_absent);
    assert_eq!(pane_of(&driven), sized, "the band keeps the rows it took");
    open_the_sheet(&mut driven);
    for area in [WIDE, NARROW] {
        driven.area = area;
        let rows = frame_rows_at(&mut driven.attach.model, area);
        assert!(shown(&rows, "turns 7"), "{rows:#?}");
        for absent in ["plan", "strip", "next", "sheet"] {
            assert!(!shown(&rows, absent), "{absent}: {rows:#?}");
        }
        assert!(
            !shown(
                &rows,
                &crate::ui::theme::glyph(uze_theme::Symbol::IconWarning)
            ),
            "no warning chip is drawn: {rows:#?}"
        );
    }
    assert!(
        driven.attach.model.needing_attention().is_empty(),
        "an absent part is no warning"
    );
    driven.settle();
}

#[test]
fn inside_a_checkout_every_part_is_drawn() {
    let world = World::new("anywhere-inside");
    let mut driven = driven(world.standing_in(&world.checkout), &world.home);
    driven.area = WIDE;
    rows_until(&mut driven, |rows| shown(rows, "plan auth"));
    open_the_sheet(&mut driven);
    for area in [WIDE, NARROW] {
        driven.area = area;
        let rows = frame_rows_at(&mut driven.attach.model, area);
        for wanted in std::iter::once("turns 7").chain(OF_THE_PLAN) {
            assert!(shown(&rows, wanted), "{wanted}: {rows:#?}");
        }
    }
    driven.settle();
}

/// A folder that becomes a repository gets what needs a checkout without
/// its agent moving, and one that stops being one loses it.
#[test]
fn a_folder_that_becomes_a_checkout_or_stops_being_one_is_seen() {
    use uze_application::NotACheckout;
    let world = World::new("anywhere-becomes");
    let mut model = world.standing_in(&world.folder);
    host_something(&world.home, &mut model);
    let mut now = Instant::now();
    let mut look = |model: &mut WorkspaceModel| {
        now += RELOOK;
        let due = model.directories_to_place(now);
        assert_eq!(due, std::slice::from_ref(&world.folder), "looked at again");
        assert!(model.directories_to_place(now).is_empty(), "once at a time");
        look_at(&world.home, model, due, now);
        model.no_checkout_for(&owner(), &world.folder)
    };
    assert_eq!(
        look(&mut model),
        Some(NotACheckout::OutsideGit(world.folder.clone()))
    );
    uze_testkit::git::isolated_git_in(&world.folder, &["init", "-q"]);
    assert_eq!(look(&mut model), None);
    assert_eq!(look(&mut model), None);
    std::fs::remove_dir_all(world.folder.join(".git")).unwrap();
    assert_eq!(
        look(&mut model),
        Some(NotACheckout::OutsideGit(world.folder.clone()))
    );

    // An `agents.yaml` above makes it part of that project, and gone,
    // gives it back.
    let above = world.folder.parent().unwrap().to_path_buf();
    let about = model.checkout_at(world.folder.clone());
    let asks = |model: &mut WorkspaceModel| {
        let engine = model.remembered.declared.engines.get_mut(&owner()).unwrap();
        engine.focus(Some(&about));
        engine.jobs().len()
    };
    assert!(asks(&mut model) > 0);
    assert_eq!(asks(&mut model), 0, "each is out");
    look(&mut model);
    assert_eq!(asks(&mut model), 0, "nothing moved");
    std::fs::write(above.join("agents.yaml"), "plugins: {}\n").unwrap();
    look(&mut model);
    assert_eq!(model.found_place(&world.folder), Some(above.as_path()));
    assert!(
        asks(&mut model) > 0,
        "the other place has a store of its own"
    );
    std::fs::remove_file(above.join("agents.yaml")).unwrap();
    look(&mut model);
    assert_eq!(
        model.found_place(&world.folder),
        Some(world.folder.as_path())
    );
}

/// Where the agent's directory is gone nothing of an extension is drawn,
/// enabled everywhere or not, and it is back once the directory is.
#[test]
fn nothing_of_an_extension_is_drawn_where_the_directory_is_gone() {
    use uze_application::NotACheckout;
    let world = World::new("anywhere-gone");
    let mut model = world.standing_in(&world.folder);
    host_something(&world.home, &mut model);
    let mut now = Instant::now();
    let mut look = |model: &mut WorkspaceModel| {
        now += RELOOK;
        let due = model.directories_to_place(now);
        look_at(&world.home, model, due, now);
    };
    // The record read, and the agent's own tab in front, as the loop has
    // them.
    let identity = owner().declared().unwrap().clone();
    let hosted = &mut model.remembered.declared.extensions;
    hosted.get_mut(&identity).unwrap().record = Some(Some(uze_application::ExtensionConsent {
        enabled_everywhere: true,
        ..Default::default()
    }));
    model.agent_tab_in_front = model.selected_tab();
    look(&mut model);
    assert_eq!(model.reserved().bands.len(), 1);
    assert!(!model.bar_doors().is_empty());
    std::fs::remove_dir_all(&world.folder).unwrap();
    look(&mut model);
    assert_eq!(model.place_of_directory(&world.folder), None);
    assert_eq!(model.found_place(&world.folder), None);
    assert!(model.reserved().bands.is_empty());
    assert!(model.bar_doors().is_empty());
    assert_eq!(
        model.no_checkout_for(&owner(), &world.folder),
        Some(NotACheckout::Gone(world.folder.clone()))
    );
    std::fs::create_dir_all(&world.folder).unwrap();
    look(&mut model);
    assert_eq!(model.reserved().bands.len(), 1);
}

/// What a view is about is still looked at after its agent moved, open or
/// put away.
#[test]
fn the_directory_of_an_open_view_stays_known_after_its_agent_leaves_it() {
    let world = World::new("anywhere-open");
    let mut driven = driven(world.standing_in(&world.checkout), &world.home);
    driven.area = WIDE;
    rows_until(&mut driven, |rows| shown(rows, "plan auth"));
    wait_until(&mut driven, |driven| {
        let model = &driven.attach.model;
        model.no_checkout_for(&owner(), &world.checkout).is_none()
    });
    let model = &mut driven.attach.model;
    let view = model.declared_views().next().expect("the view").id;
    super::open_surface(model, view);
    let moved_to = world.folder.clone();
    model.projects.clear();
    model.projects.insert(moved_to.clone(), moved_to.clone());
    first_tab_mut(model).pane.cwd = moved_to;
    let later = Instant::now() + RELOOK;
    assert!(
        model.directories_to_place(later).contains(&world.checkout),
        "the view is still about it"
    );
    assert_eq!(model.no_checkout_for(&owner(), &world.checkout), None);

    model.suspend_surface();
    assert_eq!(model.open_slot, None);
    assert_eq!(model.remembered.declared.standing.len(), 1, "put away");
    model.remembered.declared.agent_places = Default::default();
    for engine in model.remembered.declared.engines.values_mut() {
        engine.focus(None);
    }
    assert!(
        model.directories_to_place(later).contains(&world.checkout),
        "and so is one put away"
    );
    driven.settle();
}

/// A look that failed says nothing of the directory: what was known
/// stands, what was not stays unknown, and it is looked at again.
#[test]
fn a_look_that_failed_answers_nothing_and_is_made_again() {
    use uze_application::NotACheckout;
    let world = World::new("anywhere-failed");
    let mut model = world.standing_in(&world.checkout);
    host_something(&world.home, &mut model);
    let now = Instant::now();
    let unread = |model: &mut WorkspaceModel, now| {
        assert_eq!(
            model.directories_to_place(now),
            std::slice::from_ref(&world.checkout)
        );
        model.absorb_extension_place(
            super::ExtensionPlaceRead {
                directory: world.checkout.clone(),
                found: super::PlaceFound::Unread,
            },
            now,
        );
    };
    unread(&mut model, now);
    assert_eq!(
        model.no_checkout_for(&owner(), &world.checkout),
        Some(NotACheckout::NotLookedAtYet(world.checkout.clone()))
    );
    assert!(
        model.directories_to_place(now).is_empty(),
        "not on every pass"
    );
    let due = model.directories_to_place(now + RELOOK);
    look_at(&world.home, &mut model, due, now + RELOOK);
    assert_eq!(model.no_checkout_for(&owner(), &world.checkout), None);
    unread(&mut model, now + RELOOK * 2);
    assert_eq!(model.no_checkout_for(&owner(), &world.checkout), None);

    // Every directory asked about is answered, whatever stopped the look.
    let not_a_home = world.folder.join("file");
    std::fs::write(&not_a_home, "").unwrap();
    let (sender, looks) = std::sync::mpsc::channel();
    let asked = vec![world.checkout.clone(), world.folder.join("gone")];
    super::spawn_extension_places(&UzeHome::at(&not_a_home), asked.clone(), sender);
    let answered: Vec<PathBuf> = looks.into_iter().map(|look| look.directory).collect();
    assert_eq!(answered, asked);
}

/// What is laid out goes by the session's own project until the place is
/// found; what an extension may be told waits for it.
#[test]
fn an_agents_place_is_a_guess_for_the_frame_and_never_for_a_grant() {
    let world = World::new("anywhere-place");
    let around = world.folder.parent().unwrap().join("somebody");
    let below = around.join("notes");
    std::fs::create_dir_all(&below).unwrap();
    uze_testkit::git::isolated_git_in(&around, &["init", "-q"]);
    let mut environment = uze_testkit::env::scope();
    environment.home(&around);
    let mut model = world.standing_in(&below);
    host_something(&world.home, &mut model);
    // The session files a folder under the repository around it.
    model.projects.insert(below.clone(), around.clone());
    let mut driven = driven(model, &world.home);
    driven.area = WIDE;
    assert_eq!(
        driven.attach.model.place_of_directory(&below),
        Some(around.clone())
    );
    assert_eq!(driven.attach.model.found_place(&below), None);
    // The look answers on the channel the loop drains, and is waited for
    // there: nothing is polled.
    let due = driven.attach.model.directories_to_place(Instant::now());
    assert_eq!(due, std::slice::from_ref(&below));
    let (sender, looks) = std::sync::mpsc::channel();
    super::spawn_extension_places(&world.home, due, sender);
    let look = looks.recv().expect("the look answers");
    let places = &driven.attach.channels.extension_places;
    places.sender.send(look).unwrap();
    driven.pump();
    let model = &driven.attach.model;
    assert_eq!(model.found_place(&below), Some(below.as_path()));
    assert_eq!(model.place_of_directory(&below), Some(below.clone()));
    drop(environment);
    driven.settle();
}

#[test]
fn the_extensions_screen_names_what_needs_a_checkout_and_why_there_is_none() {
    let world = World::new("anywhere-screen");
    let mut driven = driven(world.standing_in(&world.folder), &world.home);
    driven.area = Rect::new(0, 0, 160, 48);
    driven.pump();
    driven.press_key(key_event(manage_chord()));
    let modal = driven.attach.model.manage.as_mut().expect("the modal");
    modal.route = crate::ui::model::Route::Extensions;
    let folder = world.folder.clone();
    wait_until(&mut driven, |driven| {
        let modal = driven.attach.model.manage.as_ref().expect("the modal");
        modal.extension_project.as_ref() == Some(&folder)
    });
    let modal = driven.attach.model.manage.as_mut().expect("the modal");
    let last = modal.extension_entries().len().saturating_sub(1);
    modal.remembered.extension_screen.selected = last;
    let rows = rows_until(&mut driven, |rows| shown(rows, "absent here"));
    for wanted in [
        "Pulse",
        "needs a checkout",
        "read:checkout",
        "absent here",
        "Enabled everywhere",
    ] {
        assert!(shown(&rows, wanted), "{wanted}: {rows:#?}");
    }
    assert!(!shown(&rows, "Runs nothing here"), "{rows:#?}");
    let said = rows.iter().filter(|row| row.contains("absent here"));
    assert_eq!(said.count(), 1, "said once: {rows:#?}");

    driven.area = Rect::new(0, 0, 80, 40);
    let rows = frame_rows_at(&mut driven.attach.model, driven.area);
    for wanted in ["Pulse", "Enabled everywhere"] {
        assert!(shown(&rows, wanted), "{wanted}: {rows:#?}");
    }
    driven.settle();
}

#[test]
fn an_action_that_needs_a_checkout_says_why_it_failed_outside_one() {
    let world = World::new("anywhere-action");
    let mut driven = driven(world.standing_in(&world.folder), &world.home);
    driven.area = WIDE;
    rows_until(&mut driven, |rows| shown(rows, "turns 7"));
    let slot = driven
        .attach
        .model
        .declared_views()
        .next()
        .expect("the view")
        .id;
    super::open_surface(&mut driven.attach.model, slot);
    let rows = rows_until(&mut driven, |rows| {
        shown(rows, "7 turns on this machine") && shown(rows, "sync")
    });
    assert!(shown(&rows, "7 turns on this machine"), "{rows:#?}");
    driven.press_key(crossterm::event::KeyEvent::new(
        crossterm::event::KeyCode::Char('s'),
        crossterm::event::KeyModifiers::CONTROL,
    ));
    rows_until(&mut driven, |rows| shown(rows, "Sync the plan failed"));
    for area in [WIDE, NARROW] {
        let rows = frame_rows_at(&mut driven.attach.model, area);
        for said in ["Sync the plan failed", "this folder is not a Git checkout"] {
            assert!(shown(&rows, said), "{said}: {rows:#?}");
        }
    }
    driven.settle();
}

fn owner() -> super::Owner {
    super::Owner::Declared(ExtensionIdentity {
        marketplace: "studio".to_owned(),
        plugin: "pulse".to_owned(),
        id: "pulse".to_owned(),
    })
}

/// Hosts the installed extension at once, without which no place is looked
/// for.
fn host_something(home: &UzeHome, model: &mut WorkspaceModel) {
    let app = UzeApplication::new(home.clone(), Vec::new());
    let installed = app.extensions().installed();
    let loaded = installed
        .iter()
        .map(|installed| super::LoadedExtension {
            installed: installed.clone(),
            stamp: 1,
            compiled: app.extensions().compile(installed),
            data: Default::default(),
        })
        .collect();
    model.absorb_extension_answer(super::ExtensionAnswer {
        preferences: Default::default(),
        discovery: true,
        discovered: Some(installed),
        recompiled: Vec::new(),
        records: Default::default(),
        loaded,
    });
}

/// Makes the looks `due` as the loop does, and takes each answer.
fn look_at(home: &UzeHome, model: &mut WorkspaceModel, due: Vec<PathBuf>, now: Instant) {
    let (sender, looks) = std::sync::mpsc::channel();
    super::spawn_extension_places(home, due, sender);
    for look in looks {
        model.absorb_extension_place(look, now);
    }
}
