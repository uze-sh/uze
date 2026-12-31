//! One extension with a part that needs a checkout and a part that does
//! not, drawn for an agent in a plain folder and for one in a checkout
//! (`extension-anywhere`): what is on the bar, what the Extensions screen
//! says of it, and what an action wanting the checkout answers.

use super::WorkspaceModel;
use super::modal::manage_chord;
use super::support::*;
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

/// Printed for whoever reads the run with `--nocapture`: what is drawn is
/// looked at, not only searched.
fn print(title: &str, rows: &[String]) {
    println!("== {title}");
    for row in rows {
        println!("{}", row.trim_end());
    }
}

#[test]
fn outside_a_checkout_the_part_that_needs_one_is_absent_and_the_rest_is_drawn() {
    let world = World::new("anywhere-outside");
    let mut driven = driven(world.standing_in(&world.folder), &world.home).on_a_roomy_terminal();
    rows_until(&mut driven, |rows| shown(rows, "turns 7"));
    let deadline = Instant::now() + Duration::from_secs(60);
    while !plan_is_absent(&driven) && Instant::now() < deadline {
        driven.pump();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(plan_is_absent(&driven), "the plan was asked, and is absent");
    let rows = frame_rows_at(&mut driven.attach.model, driven.area);
    print("(a) outside a checkout, 120 columns", &rows);
    assert!(shown(&rows, "turns 7"), "{rows:#?}");
    assert!(!shown(&rows, "plan"), "{rows:#?}");
    assert!(
        driven.attach.model.needing_attention().is_empty(),
        "an absent part is no warning"
    );
    assert!(
        !shown(
            &rows,
            &crate::ui::theme::glyph(uze_theme::Symbol::IconWarning)
        ),
        "no warning chip is drawn: {rows:#?}"
    );

    driven.area = Rect::new(0, 0, 80, 24);
    let rows = frame_rows_at(&mut driven.attach.model, driven.area);
    print("(a) outside a checkout, 80 columns", &rows);
    assert!(shown(&rows, "turns 7"), "{rows:#?}");
    driven.settle();
}

/// What an extension may be told waits for the place to be found; what is
/// laid out goes by the session's own project until then. A folder with no
/// checkout is looked at again, since it may become one.
#[test]
fn an_agents_place_is_a_guess_for_the_frame_and_never_for_a_grant() {
    let world = World::new("anywhere-place");
    let mut driven = driven(world.standing_in(&world.folder), &world.home).on_a_roomy_terminal();
    rows_until(&mut driven, |rows| shown(rows, "turns 7"));
    let model = &mut driven.attach.model;
    let now = Instant::now();
    // Answered by hand: the look the loop started may still be out.
    model.absorb_extension_place(
        super::ExtensionPlaceRead {
            directory: world.folder.clone(),
            place: Some(uze_application::ExtensionPlace {
                root: world.folder.clone(),
                no_checkout: Some("not inside a Git checkout".to_owned()),
            }),
        },
        now,
    );
    assert_eq!(
        model.found_place(&world.folder),
        Some(world.folder.as_path())
    );
    assert!(model.directories_to_place(now).is_empty(), "just looked at");
    let later = now + crate::ui::orchestrator::declared::place::RELOOK;
    assert_eq!(
        model.directories_to_place(later),
        vec![world.folder.clone()]
    );

    // A folder the session files under the repository around it.
    let around = PathBuf::from("/home/somebody");
    let below = around.join("notes");
    model.projects.insert(below.clone(), around.clone());
    assert_eq!(model.place_of_directory(&below), Some(around));
    assert_eq!(model.found_place(&below), None, "told nothing yet");
    model.absorb_extension_place(
        super::ExtensionPlaceRead {
            directory: below.clone(),
            place: Some(uze_application::ExtensionPlace {
                root: below.clone(),
                no_checkout: Some("your home directory is not a checkout".to_owned()),
            }),
        },
        now,
    );
    assert_eq!(model.place_of_directory(&below), Some(below.clone()));
    assert_eq!(model.found_place(&below), Some(below.as_path()));
    driven.settle();
}

#[test]
fn inside_a_checkout_both_parts_are_drawn() {
    let world = World::new("anywhere-inside");
    let mut driven = driven(world.standing_in(&world.checkout), &world.home).on_a_roomy_terminal();
    let rows = rows_until(&mut driven, |rows| {
        shown(rows, "turns 7") && shown(rows, "plan auth")
    });
    print("(b) inside a checkout, 120 columns", &rows);
    assert!(shown(&rows, "turns 7"), "{rows:#?}");
    assert!(shown(&rows, "plan auth"), "{rows:#?}");

    driven.area = Rect::new(0, 0, 80, 24);
    let rows = frame_rows_at(&mut driven.attach.model, driven.area);
    print("(b) inside a checkout, 80 columns", &rows);
    assert!(shown(&rows, "turns 7"), "{rows:#?}");
    assert!(shown(&rows, "plan auth"), "{rows:#?}");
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
    let selected = |driven: &mut Driven<'_>| {
        let modal = driven.attach.model.manage.as_mut().expect("the modal");
        let last = modal.extension_entries().len().saturating_sub(1);
        modal.remembered.extension_screen.selected = last;
        modal.extension_project == Some(folder.clone())
    };
    let deadline = Instant::now() + Duration::from_secs(60);
    while !selected(&mut driven) && Instant::now() < deadline {
        driven.pump();
        std::thread::sleep(Duration::from_millis(10));
    }
    let rows = rows_until(&mut driven, |rows| shown(rows, "absent here"));
    print(
        "(c) the Extensions screen outside a checkout, 160 columns",
        &rows,
    );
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

    driven.area = Rect::new(0, 0, 80, 40);
    let rows = frame_rows_at(&mut driven.attach.model, driven.area);
    print("(c) the Extensions screen, 80 columns", &rows);
    driven.settle();
}

#[test]
fn an_action_that_needs_a_checkout_says_why_it_failed_outside_one() {
    let world = World::new("anywhere-action");
    let mut driven = driven(world.standing_in(&world.folder), &world.home).on_a_roomy_terminal();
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
    let rows = rows_until(&mut driven, |rows| shown(rows, "Sync the plan failed"));
    print("(d) an action outside a checkout, 120 columns", &rows);
    assert!(shown(&rows, "Sync the plan failed"), "{rows:#?}");
    assert!(shown(&rows, "needs a checkout"), "{rows:#?}");

    driven.area = Rect::new(0, 0, 80, 24);
    let rows = frame_rows_at(&mut driven.attach.model, driven.area);
    print("(d) an action outside a checkout, 80 columns", &rows);
    assert!(shown(&rows, "Sync the plan failed"), "{rows:#?}");
    driven.settle();
}
