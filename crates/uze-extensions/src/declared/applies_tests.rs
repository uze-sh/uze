//! `applies-when`: a surface that is for some checkouts only is neither
//! offered nor drawn elsewhere, and a source that is not is never asked.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::json;
use uze_contract::{Identity, NodeName};

use super::source_tests::{Answering, answered, checkout};
use super::tests::{SECTION, SOURCE, VIEW, compiled_view, extension, n};
use super::*;

/// A host whose checkouts hold exactly `paths`, each as `root/relative`,
/// answering every source with `{ "count": 1 }`.
struct Marked {
    answering: Answering,
    paths: RefCell<BTreeSet<PathBuf>>,
    listed: RefCell<Vec<PathBuf>>,
    /// Whether the directories it is asked about are checkouts.
    checkouts: Cell<bool>,
}

impl Marked {
    fn with(paths: &[&str]) -> Self {
        Self {
            answering: Answering::with(answered(json!({ "count": 1 }))),
            paths: RefCell::new(paths.iter().map(PathBuf::from).collect()),
            listed: RefCell::new(Vec::new()),
            checkouts: Cell::new(true),
        }
    }
}

impl crate::Host for Marked {
    fn git(&self, root: &Path, args: &[&str], answers: &[i32]) -> Result<String, String> {
        self.answering.git(root, args, answers)
    }
    fn repository_root(&self, path: &Path) -> Result<PathBuf, String> {
        self.answering.repository_root(path)
    }
    fn read_file(&self, path: &Path) -> Result<String, crate::Unreadable> {
        self.answering.read_file(path)
    }
    fn list_dir(&self, path: &Path) -> Result<Vec<crate::DirEntry>, String> {
        self.listed.borrow_mut().push(path.to_path_buf());
        Ok(self
            .paths
            .borrow()
            .iter()
            .filter(|held| held.parent() == Some(path))
            .map(|held| crate::DirEntry {
                directory: false,
                name: held.file_name().unwrap().to_string_lossy().into_owned(),
            })
            .collect())
    }
    fn write_file(&self, root: &Path, path: &Path, contents: &str) -> Result<(), String> {
        self.answering.write_file(root, path, contents)
    }
    fn delete_file(&self, root: &Path, path: &Path) -> Result<(), String> {
        self.answering.delete_file(root, path)
    }
    fn restore_to_head(&self, root: &Path, paths: &[PathBuf]) -> Result<(), String> {
        self.answering.restore_to_head(root, paths)
    }
    fn syntax_theme(&self) -> String {
        String::new()
    }
    fn answer(&self, question: Question) -> Answer {
        self.answering.answer(question)
    }
    fn has_checkout(&self, _asking: &Identity, _directory: &Path) -> bool {
        self.checkouts.get()
    }
}

/// The board's section for `.planning` checkouts only, its source for
/// those holding `.planning/STATE.md`.
fn marked(surface: Option<&str>, source: Option<&str>) -> DeclaredExtension {
    let view = compiled_view(
        vec![n(NodeName::Text).arg("{count}").item()],
        Vec::new(),
        Vec::new(),
    );
    let mut compiled = extension(view);
    for decl in &mut compiled.manifest.surfaces {
        decl.applies_when = surface.map(str::to_owned);
    }
    compiled.manifest.sources[0].applies_when = source.map(str::to_owned);
    DeclaredExtension::new(compiled, "en")
}

fn ask(engine: &mut DeclaredExtension, host: &Marked) -> usize {
    let jobs = engine.jobs();
    let count = jobs.len();
    for job in jobs {
        let answer = (job.run)(host);
        engine.absorb(answer);
    }
    count
}

fn questions(host: &Marked) -> Vec<String> {
    host.answering
        .asked
        .borrow()
        .iter()
        .map(|question| question.declaration.clone())
        .collect()
}

#[test]
fn a_surface_applies_only_once_its_checkout_is_known_to_hold_the_path() {
    let mut engine = marked(Some(".planning"), None);
    engine.focus(Some(&checkout("/work/a")));
    assert!(!engine.applies(SECTION), "unknown is not applying");
    assert!(engine.section(SECTION, false).is_none());

    let host = Marked::with(&["/work/a/.planning"]);
    ask(&mut engine, &host);
    assert!(engine.applies(SECTION));
    assert!(engine.section(SECTION, false).is_some());

    // Another checkout in front, without it: the section goes.
    engine.focus(Some(&checkout("/work/b")));
    ask(&mut engine, &host);
    assert!(!engine.applies(SECTION));
    assert!(engine.section(SECTION, false).is_none());
}

#[test]
fn a_surface_naming_no_path_always_applies() {
    let mut engine = marked(None, None);
    engine.focus(Some(&checkout("/work/a")));
    assert!(engine.applies(SECTION) && engine.applies(VIEW));
}

#[test]
fn a_source_that_does_not_apply_is_never_asked_and_says_why() {
    let mut engine = marked(None, Some(".planning/STATE.md"));
    engine.focus(Some(&checkout("/work/b")));
    let host = Marked::with(&["/work/a/.planning/STATE.md"]);
    ask(&mut engine, &host);
    ask(&mut engine, &host);
    assert!(questions(&host).is_empty(), "{:?}", questions(&host));
    assert_eq!(
        engine.not_here(SOURCE).as_deref(),
        Some("Not for this checkout: it has no .planning/STATE.md")
    );
    assert_eq!(engine.withheld(SOURCE), None, "nobody has to answer for it");
    assert!(engine.section(SECTION, false).is_none());
    assert_eq!(
        host.listed.borrow().as_slice(),
        &[PathBuf::from("/work/b/.planning")],
        "the parent is listed once, nothing of the file is read"
    );

    engine.focus(Some(&checkout("/work/a")));
    ask(&mut engine, &host);
    ask(&mut engine, &host);
    assert_eq!(questions(&host), vec![SOURCE.to_owned()]);
    assert_eq!(engine.not_here(SOURCE), None);
    ask(&mut engine, &host);
    assert_eq!(
        questions(&host),
        vec![SOURCE.to_owned()],
        "answered, it is not asked again"
    );
}

#[test]
fn a_path_that_appears_later_is_seen_once_the_recheck_passes() {
    let mut engine = marked(Some(".planning"), None);
    engine.focus(Some(&checkout("/work/a")));
    let start = Instant::now();
    let pass = |engine: &mut DeclaredExtension, now| {
        engine.pass(&Pass {
            now,
            visible: &[],
            happened: &[],
        });
    };
    pass(&mut engine, start);
    let host = Marked::with(&[]);
    ask(&mut engine, &host);
    assert!(!engine.applies(SECTION));

    host.paths
        .borrow_mut()
        .insert(PathBuf::from("/work/a/.planning"));
    pass(&mut engine, start + Duration::from_secs(1));
    assert_eq!(
        ask(&mut engine, &host),
        0,
        "asked again only after the recheck"
    );
    pass(&mut engine, start + APPLIES_RECHECK);
    ask(&mut engine, &host);
    assert!(engine.applies(SECTION));
}

#[test]
fn the_host_answers_a_path_that_climbs_out_with_nothing() {
    let host = Marked::with(&["/work/secret"]);
    assert!(!crate::Host::checkout_has(
        &host,
        &extension(compiled_view(Vec::new(), Vec::new(), Vec::new())).identity,
        Path::new("/work/a"),
        Path::new("../secret")
    ));
    assert!(host.listed.borrow().is_empty());
}

#[test]
fn a_drawer_that_does_not_apply_is_not_drawn_and_an_open_view_still_is() {
    let mut engine = marked(Some(".planning"), None);
    engine.compiled.manifest.surfaces[1].slot = uze_contract::Slot::Drawer;
    engine.set_data(SOURCE, Ok(json!({ "count": 1 })));
    engine.focus(Some(&checkout("/work/a")));
    assert!(!engine.applies(SECTION));
    assert!(engine.view(SECTION, super::tests::SPACE).is_none());
    assert!(engine.view(VIEW, super::tests::SPACE).is_some());
}

#[test]
fn a_surface_drawn_for_a_test_takes_every_path_as_held() {
    let mut engine = marked(Some(".planning"), None);
    engine.focus(Some(&checkout("/work/a")));
    assert!(!engine.applies(SECTION));
    engine.assume_every_path_there();
    assert!(engine.applies(SECTION));
}

#[test]
fn an_open_view_applies_by_the_checkout_it_was_opened_on() {
    let mut engine = marked(Some(".planning"), None);
    engine.open(VIEW, &checkout("/work/a"));
    engine.focus(Some(&checkout("/work/b")));
    let host = Marked::with(&["/work/a/.planning"]);
    ask(&mut engine, &host);
    assert!(engine.applies(VIEW), "opened on a checkout holding it");
    assert!(!engine.applies(SECTION), "the one in front does not");
}

const NO_CHECKOUT: &str = "/work/notes is not inside a Git checkout";

fn outside() -> Marked {
    let mut host = Marked::with(&[]);
    host.answering.answer = uze_contract::Answer::not_here(NO_CHECKOUT);
    host.checkouts.set(false);
    host
}

/// A source asked where there is no checkout is absent there: its section
/// is not drawn, nothing is withheld, and no frame asks it again.
#[test]
fn a_source_that_needs_a_checkout_is_absent_where_there_is_none() {
    let mut engine = marked(None, None);
    let notes = checkout("/work/notes");
    engine.focus(Some(&notes));
    let host = outside();
    ask(&mut engine, &host);
    assert_eq!(engine.not_here(SOURCE).as_deref(), Some(NO_CHECKOUT));
    assert_eq!(engine.withheld(SOURCE), None);
    assert!(engine.section(SECTION, false).is_none());
    assert!(!engine.applies(SECTION));
    for _ in 0..3 {
        ask(&mut engine, &host);
    }
    assert_eq!(questions(&host).len(), 1);
}

/// What it answered in a checkout stands beside it: each directory in
/// front shows its own, and coming back asks nothing twice in a row.
#[test]
fn being_absent_in_one_directory_says_nothing_of_another() {
    let mut engine = marked(None, None);
    let (work, notes) = (checkout("/work/a"), checkout("/work/notes"));
    let (inside, outside) = (Marked::with(&[]), outside());
    engine.focus(Some(&notes));
    ask(&mut engine, &outside);
    engine.focus(Some(&work));
    ask(&mut engine, &inside);
    assert!(engine.section(SECTION, false).is_some());

    engine.focus(Some(&notes));
    assert!(engine.section(SECTION, false).is_none(), "at once");
    ask(&mut engine, &outside);
    assert_eq!(questions(&outside).len(), 1, "remembered there");
}

/// An open view says why in its data's place, quietly: it stands because
/// the operator opened it.
#[test]
fn an_open_view_says_why_its_source_does_not_apply() {
    let mut engine = marked(None, None);
    engine.open(VIEW, &checkout("/work/notes"));
    ask(&mut engine, &outside());
    let view = engine.view(VIEW, super::tests::SPACE).unwrap();
    let crate::view::Content::Tree { root, .. } = view.content else {
        panic!("a tree");
    };
    assert_eq!(
        root.kind,
        crate::view::NodeKind::Notice {
            text: NO_CHECKOUT.to_owned(),
            role: crate::view::Role::Muted,
        }
    );
    assert_eq!(
        engine.trace(VIEW).unwrap().data,
        DataState::NotHere(NO_CHECKOUT.to_owned())
    );
}

/// The folder having a checkout now is noticed, and asked about once.
#[test]
fn a_folder_that_becomes_a_repository_is_asked_again() {
    let mut engine = marked(None, None);
    let start = Instant::now();
    let pass = |engine: &mut DeclaredExtension, now| {
        engine.pass(&Pass {
            now,
            visible: &[SECTION.to_owned()],
            happened: &[],
        });
    };
    pass(&mut engine, start);
    engine.focus(Some(&checkout("/work/notes")));
    let host = outside();
    ask(&mut engine, &host);
    ask(&mut engine, &host);
    host.checkouts.set(true);
    pass(&mut engine, start + APPLIES_RECHECK);
    ask(&mut engine, &host);
    ask(&mut engine, &host);
    assert_eq!(questions(&host).len(), 2);
    pass(&mut engine, start + APPLIES_RECHECK * 3);
    ask(&mut engine, &host);
    ask(&mut engine, &host);
    assert_eq!(questions(&host).len(), 2, "once, however long it stands");
}

/// Where an `applies-when` is not for a checkout the extension may read,
/// nothing is listed and the surface does not apply.
#[test]
fn a_path_outside_a_checkout_is_never_looked_for() {
    let mut engine = marked(Some(".planning"), None);
    engine.focus(Some(&checkout("/work/notes")));
    let host = Marked::with(&["/work/notes/.planning"]);
    host.checkouts.set(false);
    ask(&mut engine, &host);
    assert!(!engine.applies(SECTION));
    assert!(host.listed.borrow().is_empty());
}

/// A band's rows were taken from the agent's pane: that its source does
/// not apply blanks it, and it still applies.
#[test]
fn a_band_whose_source_does_not_apply_keeps_its_rows_and_draws_nothing() {
    for slot in [
        uze_contract::Slot::Band,
        uze_contract::Slot::Status,
        uze_contract::Slot::Drawer,
    ] {
        let mut engine = marked(None, None);
        engine.compiled.manifest.surfaces[1].slot = slot;
        engine.focus(Some(&checkout("/work/notes")));
        ask(&mut engine, &outside());
        assert!(
            engine.view(SECTION, super::tests::SPACE).is_none(),
            "{slot:?}"
        );
        assert_eq!(
            engine.applies(SECTION),
            slot == uze_contract::Slot::Band,
            "{slot:?}"
        );
    }
}

/// A band is for the checkouts its source is for: where the path the
/// source names is missing, or not looked for yet, it takes no rows.
#[test]
fn a_band_applies_only_where_the_path_its_source_names_is() {
    let mut engine = marked(None, Some(".planning"));
    engine.compiled.manifest.surfaces[1].slot = uze_contract::Slot::Band;
    let host = Marked::with(&["/work/a/.planning"]);
    engine.focus(Some(&checkout("/work/a")));
    assert!(!engine.applies(SECTION), "unknown is not applying");
    // The view of the same source, open on another checkout, does not
    // answer for the band.
    engine.open(VIEW, &checkout("/work/b"));
    ask(&mut engine, &host);
    assert!(engine.applies(SECTION));
    engine.focus(Some(&checkout("/work/c")));
    ask(&mut engine, &host);
    assert!(!engine.applies(SECTION));
}

/// What the operator allows it changing asks again, wherever it stands.
#[test]
fn reconsidering_asks_again_where_it_was_absent() {
    let mut engine = marked(None, None);
    engine.focus(Some(&checkout("/work/notes")));
    let host = outside();
    ask(&mut engine, &host);
    engine.reconsider();
    assert_eq!(engine.not_here(SOURCE), None);
    ask(&mut engine, &host);
    assert_eq!(questions(&host).len(), 2);
}
