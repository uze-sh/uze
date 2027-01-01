//! D28's budget for binding and memory, held over the gallery
//! (`extension-platform` D28): binding a compiled view to its data
//! under 1 ms per surface, and under 1 MiB held per loaded extension.
//!
//! Its own test target, so its clock measures the binder and not the
//! hundreds of sibling tests a lib-test binary runs beside it. D28
//! measured 0.03 ms for a prototype binder in a release build; these run
//! unoptimized on whatever machine, so each surface's cost is the fastest
//! of many builds, which a loaded machine cannot raise. Unoptimized, the
//! gallery's heaviest view (the showcase's `runs`, forty rows) binds in
//! about 0.6 ms on Linux. CI's Windows runners have slower cores, which a
//! fastest-of-many cannot hide: `snake`, 0.4 ms on Linux, took 1.1 ms
//! there. So an optimized build is held to the target itself and an
//! unoptimized one to twice it.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use uze_contract::{GivenData, Identity, SourceKind};
use uze_extensions::contract::Extension;
use uze_extensions::declared::DeclaredExtension;
use uze_extensions::view::Size;

/// D28's targets; binding's, doubled where the binder runs unoptimized.
const BINDING_TARGET: Duration = Duration::from_millis(if cfg!(debug_assertions) { 2 } else { 1 });
const MEMORY_TARGET: usize = 1024 * 1024;

/// Builds measured per surface.
const BUILDS: usize = 41;

/// Every extension the gallery ships, by its directory: the canonical
/// fixtures, and the official ones, whose showcase draws every component
/// there is.
fn gallery() -> Vec<PathBuf> {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found: Vec<PathBuf> = ["tests/_fixtures/canonical/extensions", "extensions"]
        .into_iter()
        .flat_map(|held| std::fs::read_dir(repository.join(held)).unwrap().flatten())
        .map(|entry| entry.path())
        .collect();
    found.sort();
    assert!(found.len() >= 10, "the gallery is found: {found:?}");
    found
}

/// The extension in `dir`, compiled, with every source fed what its own
/// fixture or its tests give it: the data its views are drawn from.
fn loaded(dir: &Path) -> DeclaredExtension {
    let id = dir.file_name().unwrap().to_string_lossy().into_owned();
    let identity = Identity {
        marketplace: "gallery".to_owned(),
        id,
    };
    let compiled = uze_core::capability::extension::compile(identity, dir)
        .unwrap_or_else(|diagnostics| panic!("{}: {diagnostics:?}", dir.display()));
    let read = |file: &str| -> Option<serde_json::Value> {
        serde_json::from_slice(&std::fs::read(dir.join(file)).ok()?).ok()
    };
    let mut data = std::collections::BTreeMap::new();
    for source in &compiled.manifest.sources {
        if let SourceKind::Fixture(file) = &source.kind
            && let Some(value) = read(file)
        {
            data.insert(source.id.clone(), value);
        }
    }
    for file in uze_core::capability::extension::test_files(dir) {
        let Ok(tests) =
            uze_core::capability::extension::compile_test(dir, &file, &Default::default())
        else {
            continue;
        };
        for given in tests.tests.iter().flat_map(|test| &test.world.given) {
            let value = match &given.data {
                GivenData::Json(value) => Some(value.clone()),
                GivenData::Fixture(file) => read(file),
            };
            if let Some(value) = value {
                data.entry(given.source.clone()).or_insert(value);
            }
        }
    }
    let mut engine = DeclaredExtension::new(compiled, "en");
    for (source, value) in data {
        engine.set_data(source, Ok(value));
    }
    engine
}

/// The fastest of [`BUILDS`] fresh binds of `surface`: the space moves by
/// a column each time, which is a new build of the same data. The fastest
/// states what the binder can do, which is what a regression changes; a
/// loaded machine only ever adds to it.
fn best_build(engine: &DeclaredExtension, surface: &str) -> Duration {
    let mut took = Vec::with_capacity(BUILDS);
    for build in 0..BUILDS {
        let space = Size {
            width: 100 + (build % 2) as u16,
            height: 30,
        };
        let before = engine.builds();
        let started = Instant::now();
        let _ = engine.view(surface, space);
        let elapsed = started.elapsed();
        if engine.builds() > before {
            took.push(elapsed);
        }
    }
    took.into_iter().min().unwrap_or_default()
}

#[test]
fn binding_a_gallery_view_costs_under_a_millisecond_per_surface() {
    let mut measured = Vec::new();
    for dir in gallery() {
        let engine = loaded(&dir);
        for surface in &engine.compiled().manifest.surfaces {
            // A section binds against no space of its own, so a build of
            // it cannot be made fresh by moving one; its view is measured
            // wherever another slot draws it.
            if engine.data(&surface.source).is_none() || surface.slot == uze_contract::Slot::Section
            {
                continue;
            }
            let best = best_build(&engine, &surface.id);
            measured.push((
                format!("{}/{}", dir.file_name().unwrap().display(), surface.id),
                best,
            ));
        }
    }
    assert!(
        measured.len() >= 10,
        "the gallery's views bind: {measured:?}"
    );
    let over: Vec<_> = measured
        .iter()
        .filter(|(_, best)| *best > BINDING_TARGET)
        .collect();
    assert!(over.is_empty(), "over {BINDING_TARGET:?}: {over:?}");
}

/// A head over as many items as fit a view, each bound from the data.
#[test]
fn binding_a_head_over_a_full_view_costs_what_the_same_view_does_without_one() {
    let root = uze_testkit::temp::scratch("budget-head");
    let bind = |name: &str, sticky: &str| {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("extension.kdl"),
            "protocol 1\nid \"full\"\nname \"Full\"\ndescription \"Full\"\nsurface \"full\" slot=\"drawer\" view=\"full.uze\" source=\"rows\"\nsource \"rows\" { fixture \"rows.json\"; }\n",
        )
        .unwrap();
        std::fs::write(dir.join("rows.json"), "[]").unwrap();
        std::fs::write(
            dir.join("full.uze"),
            format!("<view>\nText \"head\"{sticky}\nList each=\".\" gap=65535 {{ Text \"{{n}}\"; }}\n</view>\n"),
        )
        .unwrap();
        let identity = Identity {
            marketplace: "gallery".to_owned(),
            id: "full".to_owned(),
        };
        let compiled = uze_core::capability::extension::compile(identity, &dir)
            .unwrap_or_else(|diagnostics| panic!("{diagnostics:?}"));
        let mut engine = DeclaredExtension::new(compiled, "en");
        let rows = (0..1_990).map(|n| serde_json::json!({ "n": n })).collect();
        engine.set_data("rows".to_owned(), Ok(serde_json::Value::Array(rows)));
        best_build(&engine, "full")
    };
    let (kept, loose) = (bind("kept", " sticky=#true"), bind("loose", ""));
    assert!(kept > Duration::ZERO, "it was built");
    assert!(kept < loose * 2 + BINDING_TARGET, "{kept:?} over {loose:?}");
    let _ = std::fs::remove_dir_all(root);
}

/// A header with as many tabs as an author's data may hold, over a body
/// that fills what is left of the view.
#[test]
fn binding_a_header_of_many_tabs_keeps_to_the_budget_and_the_cap() {
    let root = uze_testkit::temp::scratch("budget-header");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("extension.kdl"),
        "protocol 1\nid \"full\"\nname \"Full\"\ndescription \"Full\"\nsurface \"full\" slot=\"drawer\" view=\"full.uze\" source=\"rows\"\nsource \"rows\" { fixture \"rows.json\"; }\n",
    )
    .unwrap();
    std::fs::write(root.join("rows.json"), "{}").unwrap();
    std::fs::write(
        root.join("full.uze"),
        "<view>\nheader { trailing { Tabs id=\"t\" { Tab each=\"tabs\" \"{.}\"; } } }\nText each=\"rows\" \"{.}\"\n</view>\n",
    )
    .unwrap();
    let identity = Identity {
        marketplace: "gallery".to_owned(),
        id: "full".to_owned(),
    };
    let compiled = uze_core::capability::extension::compile(identity, &root)
        .unwrap_or_else(|diagnostics| panic!("{diagnostics:?}"));
    let mut engine = DeclaredExtension::new(compiled, "en");
    let many = |count: usize| (0..count).map(|n| format!("n{n}")).collect::<Vec<_>>();
    let mut over = |rows: usize| {
        let data = serde_json::json!({ "tabs": many(500), "rows": many(rows) });
        engine.set_data("rows".to_owned(), Ok(data));
        let size = Size {
            width: 46,
            height: 30,
        };
        format!("{:?}", engine.view("full", size)).contains("Folded")
    };
    assert!(over(1_800), "its tabs count towards the view's nodes");
    assert!(!over(10));
    let best = best_build(&engine, "full");
    assert!(best > Duration::ZERO && best < BINDING_TARGET, "{best:?}");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_loaded_gallery_extension_holds_under_a_mebibyte() {
    for dir in gallery() {
        let engine = loaded(&dir);
        for surface in &engine.compiled().manifest.surfaces {
            let _ = engine.view(
                &surface.id,
                Size {
                    width: 120,
                    height: 40,
                },
            );
            let _ = engine.section(&surface.id, false);
        }
        let held = engine.approximate_bytes();
        assert!(
            held > 0 && held < MEMORY_TARGET,
            "{} holds {held} bytes",
            dir.display()
        );
    }
}

/// A link is a control like a button, and judging its address never comes to
/// more than binding it does, however many there are.
#[test]
fn binding_five_hundred_links_keeps_to_the_budget() {
    let root = uze_testkit::temp::scratch("budget-links");
    let bind = |name: &str, control: &str| {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("extension.kdl"),
            "protocol 1\nid \"full\"\nname \"Full\"\ndescription \"Full\"\nsurface \"full\" slot=\"drawer\" view=\"full.uze\" source=\"rows\"\nsource \"rows\" { fixture \"rows.json\"; }\nwants \"open-url:gitlab.com\"\naction \"next\" label=\"Next\" on=\"full\" { refresh \"rows\"; }\n",
        )
        .unwrap();
        std::fs::write(dir.join("rows.json"), "[]").unwrap();
        std::fs::write(
            dir.join("full.uze"),
            format!("<view>\nList each=\".\" {{ {control}; }}\n</view>\n"),
        )
        .unwrap();
        let identity = Identity {
            marketplace: "gallery".to_owned(),
            plugin: name.to_owned(),
            id: "full".to_owned(),
        };
        let compiled = uze_core::capability::extension::compile(identity, &dir)
            .unwrap_or_else(|diagnostics| panic!("{diagnostics:?}"));
        let mut engine = DeclaredExtension::new(compiled, "en");
        engine.allow_sites(engine.compiled().manifest.sites());
        let rows = (0..500)
            .map(|n| serde_json::json!({ "n": n, "url": format!("https://gitlab.com/a/b/{n}") }))
            .collect();
        engine.set_data("rows".to_owned(), Ok(serde_json::Value::Array(rows)));
        let best = best_build(&engine, "full");
        (best, engine.pages("full").len())
    };
    let (links, pages) = bind("links", r#"Text "{n}" href="{url}""#);
    let (buttons, none) = bind("buttons", r#"Button "{n}" action="next" item="{.}""#);
    assert_eq!((pages, none), (500, 0), "each is a link");
    assert!(
        links < buttons * 3 + BINDING_TARGET,
        "{links:?} over {buttons:?}"
    );
    let _ = std::fs::remove_dir_all(root);
}
