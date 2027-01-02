use std::path::Path;

use uze_testkit::temp::TempDir;

use super::{
    Found, SpecAnswer, SpecOutcome, SpecPlace, SpecView, Subject,
    catalog::Unit,
    dialect::{Dialect, GSD, OPENSPEC, Role, SHIPPED, SPEC_KIT, SUPERPOWERS},
    handle_command, handle_mouse, read_with, text, view,
};
use crate::{
    ArtifactRoot, ArtifactSource,
    shared::DiskHost,
    view::{Command, Content, NavigatorRow, Size, ViewHit},
};

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

fn units(answer: &SpecAnswer) -> &[Unit] {
    match &answer.found {
        Found::Units { units, .. } => units,
        Found::NoLayout => panic!("expected a layout"),
    }
}

fn names(units: &[Unit], subject: Subject) -> Vec<&str> {
    units
        .iter()
        .filter(|unit| unit.subject == subject)
        .map(|unit| unit.name.as_str())
        .collect()
}

fn openspec_checkout(label: &str) -> TempDir {
    let dir = TempDir::new(label);
    let root = dir.path();
    write(root, "openspec/config.yaml", "schema: spec-driven\n");
    write(
        root,
        "openspec/changes/b-change/tasks.md",
        "- [x] one\n- [ ] two\n",
    );
    write(
        root,
        "openspec/changes/b-change/proposal.md",
        "## Why\n\nBecause.\n",
    );
    write(root, "openspec/changes/b-change/design.md", "## Context\n");
    write(
        root,
        "openspec/changes/b-change/specs/spec-surface/spec.md",
        "## ADDED Requirements\n",
    );
    write(root, "openspec/changes/b-change/notes.md", "scratch\n");
    write(root, "openspec/changes/a-done/tasks.md", "- [x] one\n");
    write(root, "openspec/changes/a-done/proposal.md", "## Why\n");
    write(root, "openspec/changes/c-open/tasks.md", "- [ ] one\n");
    write(
        root,
        "openspec/specs/architect-surface/spec.md",
        "# architect\n",
    );
    write(
        root,
        "openspec/changes/archive/2026-09-01-old/proposal.md",
        "old\n",
    );
    write(
        root,
        "openspec/changes/archive/2026-09-20-newer/proposal.md",
        "newer\n",
    );
    dir
}

fn space() -> Size {
    Size {
        width: 80,
        height: 20,
    }
}

// --- reading ------------------------------------------------------------

#[test]
fn an_openspec_checkout_lists_its_changes_specs_and_archive() {
    let dir = openspec_checkout("spec-reads-openspec");
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    );
    let units = units(&answer);

    assert_eq!(
        names(units, Subject::Changes),
        ["a-done", "b-change", "c-open"]
    );
    assert_eq!(names(units, Subject::Specs), ["architect-surface"]);
    assert_eq!(
        names(units, Subject::Archive),
        ["2026-09-20-newer", "2026-09-01-old"],
        "the archive is newest first, and `archive` is not a change"
    );
    assert_eq!(
        answer.subjects,
        [Subject::Changes, Subject::Specs],
        "what was put away is a band of the changes, not a tab"
    );
}

#[test]
fn a_nested_capability_is_one_spec_named_by_its_path() {
    let dir = TempDir::new("spec-nested-capabilities");
    write(dir.path(), "openspec/specs/billing/spec.md", "# billing\n");
    write(
        dir.path(),
        "openspec/specs/identity/user-auth/spec.md",
        "# user auth\n",
    );
    write(
        dir.path(),
        "openspec/specs/identity/session-expiry/spec.md",
        "# expiry\n",
    );
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    );

    assert_eq!(
        names(units(&answer), Subject::Specs),
        ["billing", "identity/session-expiry", "identity/user-auth"],
        "`identity` holds no spec of its own, so it is no unit"
    );
    let expiry = units(&answer)
        .iter()
        .find(|unit| unit.name == "identity/session-expiry")
        .unwrap();
    assert_eq!(expiry.relative, "openspec/specs/identity/session-expiry");
    assert_eq!(expiry.artifacts.len(), 1);
}

#[test]
fn a_changes_artifacts_come_in_role_order_with_unnamed_files_last() {
    let dir = openspec_checkout("spec-role-order");
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    );
    let change = units(&answer)
        .iter()
        .find(|unit| unit.name == "b-change")
        .unwrap();

    let listed: Vec<(Role, &str)> = change
        .artifacts
        .iter()
        .map(|artifact| (artifact.role, artifact.name.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            (Role::Why, "proposal"),
            (Role::How, "design"),
            (Role::Steps, "tasks"),
            (Role::Contract, "spec-surface"),
            (Role::Other, "notes"),
        ]
    );
}

#[test]
fn progress_is_counted_for_changes_in_flight_only() {
    let dir = openspec_checkout("spec-progress");
    write(
        dir.path(),
        "openspec/changes/archive/2026-09-01-old/tasks.md",
        "- [x] a\n",
    );
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    );
    let progress = |name: &str| {
        units(&answer)
            .iter()
            .find(|unit| unit.name == name)
            .unwrap()
            .progress
            .map(|progress| (progress.done, progress.total))
    };

    assert_eq!(progress("b-change"), Some((1, 2)));
    assert_eq!(progress("a-done"), Some((1, 1)));
    assert_eq!(progress("2026-09-01-old"), None);
}

#[test]
fn a_schema_that_names_none_of_the_files_still_lists_every_document() {
    let dir = TempDir::new("spec-custom-schema");
    write(dir.path(), "openspec/changes/x/brief.md", "a\n");
    write(dir.path(), "openspec/changes/x/plan.md", "b\n");
    write(
        dir.path(),
        "openspec/changes/x/.openspec.yaml",
        "schema: other\n",
    );
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    );
    let change = &units(&answer)[0];

    assert_eq!(change.name, "x");
    assert!(
        change
            .artifacts
            .iter()
            .all(|artifact| artifact.role == Role::Other)
    );
    assert_eq!(change.artifacts.len(), 2, "only Markdown is a document");
}

#[test]
fn a_checkout_with_no_marker_has_no_layout() {
    let dir = TempDir::new("spec-no-layout");
    write(dir.path(), "README.md", "hello\n");

    assert_eq!(
        read_with(
            &DiskHost,
            dir.path(),
            None,
            &[OPENSPEC],
            &ArtifactSource::Undeclared
        )
        .found,
        Found::NoLayout
    );
}

/// A Spec Kit project as its own scripts and templates lay it out
/// (github/spec-kit `c00dc05`, 2026-09-25): `.specify/` from `init`,
/// `specs/NNN-name/` from `specify`, the companions `plan` writes beside
/// the plan, and task lines in the tasks template's shape.
fn spec_kit_checkout(label: &str) -> TempDir {
    let dir = TempDir::new(label);
    let root = dir.path();
    write(
        root,
        ".specify/memory/constitution.md",
        "# Project Constitution\n",
    );
    let feature = "specs/001-user-auth";
    write(
        root,
        &format!("{feature}/spec.md"),
        "# Feature Specification: User auth\n\n## User Scenarios & Testing\n",
    );
    write(
        root,
        &format!("{feature}/plan.md"),
        "# Implementation Plan: User auth\n",
    );
    write(root, &format!("{feature}/research.md"), "# Research\n");
    write(root, &format!("{feature}/data-model.md"), "# Data Model\n");
    write(root, &format!("{feature}/quickstart.md"), "# Quickstart\n");
    write(
        root,
        &format!("{feature}/contracts/auth-api.md"),
        "# Auth API\n",
    );
    write(
        root,
        &format!("{feature}/checklists/requirements.md"),
        "- [x] CHK001 No implementation details\n- [ ] CHK002 Requirements are testable\n",
    );
    write(
        root,
        &format!("{feature}/tasks.md"),
        "## Phase 1: Setup\n\n- [x] T001 Create project structure per implementation plan\n\
         - [x] T002 [P] Configure linting and formatting tools\n\n\
         ## Phase 3: User Story 1\n\n- [ ] T003 [P] [US1] Create User model in src/models/user.py\n",
    );
    write(
        root,
        "specs/002-refunds/tasks.md",
        "- [x] T001 Setup\n- [X] T002 Build\n",
    );
    write(
        root,
        &format!("{feature}/contracts/openapi.yaml"),
        "openapi: 3.1.0\npaths: {}\n",
    );
    write(
        root,
        "specs/002-refunds/spec.md",
        "# Feature Specification: Refunds\n",
    );
    dir
}

#[test]
fn a_spec_kit_checkout_lists_its_features_and_its_constitution() {
    let dir = spec_kit_checkout("spec-kit-detect");
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC, SPEC_KIT],
        &ArtifactSource::Undeclared,
    );

    let Found::Units { dialects, .. } = &answer.found else {
        panic!("expected Spec Kit to be detected");
    };
    assert_eq!(dialects, &["Spec Kit"]);
    assert_eq!(
        answer.subjects,
        [Subject::Changes, Subject::Specs],
        "Spec Kit archives nothing"
    );
    assert_eq!(
        names(units(&answer), Subject::Changes),
        ["001-user-auth", "002-refunds"]
    );
    assert_eq!(names(units(&answer), Subject::Specs), ["constitution"]);
    let constitution = units(&answer)
        .iter()
        .find(|unit| unit.subject == Subject::Specs)
        .unwrap();
    assert_eq!(constitution.relative, ".specify/memory/constitution.md");
    assert_eq!(
        constitution
            .artifacts
            .iter()
            .map(|artifact| (artifact.role, artifact.name.as_str()))
            .collect::<Vec<_>>(),
        [(Role::Contract, "constitution")]
    );
}

#[test]
fn a_unit_that_is_one_file_is_headed_by_where_it_lives() {
    let dir = spec_kit_checkout("spec-kit-constitution");
    let state = opened_at(
        read_with(
            &DiskHost,
            dir.path(),
            None,
            &[SPEC_KIT],
            &ArtifactSource::Undeclared,
        ),
        SpecPlace {
            subject: Subject::Specs,
            unit: "constitution".to_owned(),
            artifact: Some("constitution.md".to_owned()),
        },
    );
    let Content::Lines { heading, .. } = view(&state, space()).content else {
        panic!("expected the constitution on show");
    };
    assert_eq!(heading, ".specify/memory/constitution.md");
}

#[test]
fn a_contract_that_is_not_markdown_is_listed_and_shown_as_its_source() {
    let dir = spec_kit_checkout("spec-kit-openapi");
    let state = opened_at(
        read_with(
            &DiskHost,
            dir.path(),
            None,
            &[SPEC_KIT],
            &ArtifactSource::Undeclared,
        ),
        SpecPlace {
            subject: Subject::Changes,
            unit: "001-user-auth".to_owned(),
            artifact: Some("contracts/openapi.yaml".to_owned()),
        },
    );
    let Content::Lines { heading, lines, .. } = view(&state, space()).content else {
        panic!("expected the contract on show");
    };
    assert_eq!(heading, "001-user-auth/contracts/openapi.yaml");
    assert_eq!(
        lines[0].number, "1",
        "Preview has nothing to render in YAML, so it shows the source"
    );
}

#[test]
fn a_spec_kit_feature_reads_spec_then_plan_and_its_companions_then_tasks() {
    let dir = spec_kit_checkout("spec-kit-roles");
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        &[SPEC_KIT],
        &ArtifactSource::Undeclared,
    );
    let feature = &units(&answer)[0];

    let listed: Vec<(Role, &str)> = feature
        .artifacts
        .iter()
        .map(|artifact| (artifact.role, artifact.name.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            (Role::Why, "spec"),
            (Role::How, "plan"),
            (Role::How, "research"),
            (Role::How, "data-model"),
            (Role::How, "quickstart"),
            (Role::Steps, "tasks"),
            (Role::Other, "checklists/requirements"),
            (Role::Other, "contracts/auth-api"),
            (Role::Other, "contracts/openapi.yaml"),
        ]
    );
    assert_eq!(
        feature
            .progress
            .map(|progress| (progress.done, progress.total)),
        Some((2, 3)),
        "counted from tasks.md, never from a checklist"
    );
}

#[test]
fn a_finished_feature_is_done_where_nothing_is_archived_and_done_opens_folded() {
    let dir = spec_kit_checkout("spec-kit-bands");
    let state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[SPEC_KIT],
        &ArtifactSource::Undeclared,
    ));

    assert_eq!(
        row_names(&state),
        ["# in progress (1)", "  001-user-auth", "", "# done (1)"]
    );
}

#[test]
fn done_stays_open_when_it_is_where_the_viewer_lands() {
    let dir = TempDir::new("spec-kit-only-done");
    write(dir.path(), ".specify/memory/constitution.md", "# c\n");
    write(dir.path(), "specs/001-a/tasks.md", "- [x] T001 a\n");
    let state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[SPEC_KIT],
        &ArtifactSource::Undeclared,
    ));

    assert_eq!(row_names(&state), ["# done (1)", "  001-a"]);
}

#[test]
fn nothing_in_flight_points_nowhere_when_there_is_nowhere_to_point() {
    let dir = TempDir::new("spec-kit-nothing-in-flight");
    write(dir.path(), ".specify/memory/constitution.md", "# c\n");
    let state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[SPEC_KIT],
        &ArtifactSource::Undeclared,
    ));
    let Content::Message { text, hint, .. } = view(&state, space()).content else {
        panic!("expected a message");
    };
    assert_eq!(text, "Nothing in flight");
    assert_eq!(
        hint, None,
        "Spec Kit archives nothing, so no finished change is anywhere else"
    );
}

#[test]
fn a_checkout_with_two_tools_names_each_units_tool_and_only_then() {
    let dir = openspec_checkout("spec-two-tools");
    let feature = "specs/001-user-auth";
    write(dir.path(), ".specify/memory/constitution.md", "# c\n");
    write(dir.path(), &format!("{feature}/spec.md"), "# s\n");
    let details = |dialects: &[Dialect]| -> Vec<(String, String)> {
        let state = opened(read_with(
            &DiskHost,
            dir.path(),
            None,
            dialects,
            &ArtifactSource::Undeclared,
        ));
        view(&state, space())
            .navigator
            .expect("a navigator")
            .rows
            .into_iter()
            .filter_map(|row| match row {
                NavigatorRow::Item { name, detail, .. } => Some((name, detail)),
                _ => None,
            })
            .collect()
    };

    let mixed = details(&[OPENSPEC, SPEC_KIT]);
    assert!(mixed.contains(&("b-change".to_owned(), "OpenSpec".to_owned())));
    assert!(mixed.contains(&("001-user-auth".to_owned(), "Spec Kit".to_owned())));
    assert!(
        details(&[OPENSPEC])
            .iter()
            .all(|(_, detail)| detail.is_empty()),
        "one tool alone is never named"
    );
}

// --- the surface --------------------------------------------------------

fn opened(answer: SpecAnswer) -> SpecView {
    let mut state = SpecView::opening("~/project".to_owned());
    state.absorb(answer);
    state
}

/// Before its checkout was read there is no subject to move between.
#[test]
fn the_keys_between_subjects_do_nothing_before_any_was_read() {
    for command in [Command::FocusPrevious, Command::FocusNext] {
        let mut state = SpecView::opening("~/project".to_owned());
        let before = view(&state, space());
        handle_command(&mut state, command, space());
        assert_eq!(view(&state, space()), before, "{command:?}");
    }
}

fn opened_at(answer: SpecAnswer, place: SpecPlace) -> SpecView {
    let mut state = SpecView::opening("~/project".to_owned()).resuming(place);
    state.absorb(answer);
    state
}

fn row_names(state: &SpecView) -> Vec<String> {
    let navigator = view(state, space()).navigator.expect("a navigator");
    navigator
        .rows
        .iter()
        .map(|row| match row {
            NavigatorRow::Band { name, count, .. } => format!("# {name} ({count})"),
            NavigatorRow::Gap => String::new(),
            NavigatorRow::Group { name, .. } => format!("# {name}"),
            NavigatorRow::Item { name, depth, .. } => format!("{}{name}", "  ".repeat(*depth)),
            NavigatorRow::Found { .. } | NavigatorRow::Match { .. } => {
                unreachable!("spec searches nothing")
            }
        })
        .collect()
}

#[test]
fn changes_are_banded_by_where_they_stand() {
    let dir = openspec_checkout("spec-bands");
    let state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    ));

    assert_eq!(
        row_names(&state),
        [
            "# in progress (2)",
            "  b-change",
            "  c-open",
            "",
            "# ready to archive (1)",
            "  a-done",
            "",
            "# archived (2)",
        ]
    );
}

#[test]
fn the_change_this_checkout_touched_comes_first_opened_on_its_first_document() {
    let repository = uze_testkit::git::Repository::new("spec-own-change");
    let root = repository.root().to_path_buf();
    repository.commit_file("openspec/changes/a/proposal.md", "## Why\n");
    repository.commit_file("openspec/changes/b/proposal.md", "## Why\n\nMine.\n");
    write(&root, "openspec/changes/b/tasks.md", "- [ ] one\n");
    let state = opened(read_with(
        &DiskHost,
        &root,
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    ));

    assert_eq!(
        row_names(&state),
        [
            "# this checkout (1)",
            "  b",
            "    proposal",
            "    tasks",
            "",
            "# in progress (1)",
            "  a",
        ]
    );
    let Content::Lines { heading, .. } = view(&state, space()).content else {
        panic!("expected the proposal on show");
    };
    assert_eq!(heading, "b/proposal.md");
}

#[test]
fn with_nothing_of_its_own_the_first_change_is_selected_and_shown() {
    let dir = openspec_checkout("spec-first-change");
    let state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    ));
    let Content::Lines { heading, .. } = view(&state, space()).content else {
        panic!("expected a document on show");
    };
    assert_eq!(heading, "b-change/proposal.md");
}

#[test]
fn activating_a_document_hands_it_to_the_code_surface() {
    let dir = openspec_checkout("spec-activate");
    let mut state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    ));

    assert_eq!(
        handle_command(&mut state, Command::Activate, space()),
        SpecOutcome::Stay,
        "on a change, activating opens it"
    );
    handle_command(&mut state, Command::SelectNext, space());
    let SpecOutcome::OpenPath { target, .. } =
        handle_command(&mut state, Command::Activate, space())
    else {
        panic!("a document opens in the code surface");
    };
    assert!(target.ends_with("openspec/changes/b-change/proposal.md"));
}

/// The id of the band a navigator draws under `label`.
fn band_id(state: &SpecView, label: &str) -> usize {
    view(state, space())
        .navigator
        .expect("a navigator")
        .rows
        .iter()
        .find_map(|row| match row {
            NavigatorRow::Band { id, name, .. } if name == label => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no {label} band"))
}

/// What a tool put away is a change that ended: the last band of the
/// changes, folded, newest first once it is opened, and never a tab of
/// its own.
#[test]
fn archived_changes_are_the_last_band_newest_first() {
    let dir = openspec_checkout("spec-archive");
    let mut state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    ));
    let rows = row_names(&state);
    assert_eq!(rows.last().map(String::as_str), Some("# archived (2)"));
    assert!(
        !rows.iter().any(|row| row.contains("newer")),
        "folded at first"
    );

    let archived = band_id(&state, "archived");
    handle_mouse(&mut state, Some(ViewHit::ToggleGroup(archived)), space());
    let rows = row_names(&state);
    let band = rows.iter().position(|row| row == "# archived (2)").unwrap();
    assert_eq!(rows[band + 1..], ["  2026-09-20-newer", "  2026-09-01-old"]);
}

#[test]
fn a_band_folds_from_its_heading() {
    let dir = openspec_checkout("spec-fold");
    let mut state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    ));
    handle_mouse(&mut state, Some(ViewHit::ToggleGroup(4)), space());

    assert_eq!(
        row_names(&state),
        [
            "# in progress (2)",
            "  b-change",
            "  c-open",
            "",
            "# ready to archive (1)",
            "",
            "# archived (2)",
        ],
        "folded, a band still says how many it holds"
    );
}

/// With nothing in flight, what was put away is still the changes' to
/// show: the surface opens on it rather than on an empty list.
#[test]
fn nothing_in_flight_opens_on_what_was_put_away() {
    let dir = TempDir::new("spec-nothing-in-flight");
    write(dir.path(), "openspec/specs/x/spec.md", "# x\n");
    write(
        dir.path(),
        "openspec/changes/archive/2026-01-01-x/proposal.md",
        "x\n",
    );
    let state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    ));
    assert_eq!(row_names(&state), ["# archived (1)", "  2026-01-01-x"]);
}

#[test]
fn no_layout_lists_every_tool_it_reads_in_columns() {
    let dir = TempDir::new("spec-no-layout-view");
    let state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    ));
    let shown = view(&state, space());

    assert!(shown.navigator.is_none());
    let Content::Message { text, hint, .. } = shown.content else {
        panic!("expected a message");
    };
    assert_eq!(text, "No specs found");
    let hint = hint.unwrap();
    let tools: Vec<&str> = hint.lines().skip(2).collect();
    assert_eq!(
        tools,
        [
            "OpenSpec      openspec/        ",
            "Spec Kit      .specify/        ",
            "Superpowers   docs/superpowers/",
            "GSD           .planning/       ",
        ],
        "one line per shipped tool, whatever the checkout was read for"
    );
    assert!(
        tools.iter().all(|tool| tool.len() == tools[0].len()),
        "padded to one width, so centred lines stay a column"
    );
}

#[test]
fn a_place_is_restored_by_name_and_an_archived_one_is_not() {
    let dir = openspec_checkout("spec-place");
    let mut state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    ));
    handle_command(&mut state, Command::Expand, space());
    handle_command(&mut state, Command::SelectNext, space());
    handle_command(&mut state, Command::SelectNext, space());
    let place = state.place().unwrap();

    let back = {
        let mut back = SpecView::opening("~/project".to_owned()).resuming(place.clone());
        back.absorb(read_with(
            &DiskHost,
            dir.path(),
            None,
            &[OPENSPEC],
            &ArtifactSource::Undeclared,
        ));
        back
    };
    let Content::Lines { heading, .. } = view(&back, space()).content else {
        panic!("expected a document");
    };
    assert_eq!(heading, "b-change/design.md");

    std::fs::rename(
        dir.join("openspec/changes/b-change"),
        dir.join("openspec/changes/archive/2026-09-27-b-change"),
    )
    .unwrap();
    let mut gone = SpecView::opening("~/project".to_owned()).resuming(place);
    gone.absorb(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    ));
    let Content::Lines { heading, .. } = view(&gone, space()).content else {
        panic!("expected a document");
    };
    assert_eq!(
        heading, "c-open/tasks.md",
        "starts over, on the first change"
    );
}

#[test]
fn the_source_mode_shows_the_markup_numbered() {
    let dir = openspec_checkout("spec-source");
    let mut state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    ));
    handle_command(&mut state, Command::TogglePreview, space());
    let Content::Lines { lines, total, .. } = view(&state, space()).content else {
        panic!("expected lines");
    };
    assert_eq!(total, 3);
    assert_eq!(lines[0].number, "1");
    let text: String = lines[0]
        .spans
        .iter()
        .map(|span| span.text.as_str())
        .collect();
    assert_eq!(text, "## Why");
}

#[test]
fn each_subject_is_marked_by_what_it_holds() {
    let dir = openspec_checkout("spec-subject-icons");
    let state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    ));
    let icons: Vec<crate::view::RowIcon> = view(&state, space())
        .subjects
        .into_iter()
        .map(|subject| subject.icon)
        .collect();

    assert_eq!(
        icons,
        [
            crate::view::RowIcon::InFlight,
            crate::view::RowIcon::Contract,
        ]
    );
}

// --- Superpowers and GSD ---------------------------------------------------

/// A Superpowers project as its skills lay it out (obra/superpowers
/// `8ca22db`, 5.1.3): `brainstorming` saves
/// `docs/superpowers/specs/YYYY-MM-DD-<topic>-design.md`, `writing-plans`
/// saves `docs/superpowers/plans/YYYY-MM-DD-<feature>.md` with each step a
/// checkbox under a `### Task N` heading and its code in a fence.
fn superpowers_checkout(label: &str) -> TempDir {
    let dir = TempDir::new(label);
    let root = dir.path();
    let plan = |steps: &str| {
        format!(
            "# Share Links Implementation Plan\n\n> **For agentic workers:** REQUIRED SUB-SKILL: \
             Use superpowers:subagent-driven-development. Steps use checkbox (`- [ ]`) syntax \
             for tracking.\n\n**Goal:** A collection opens read-only from a link.\n\n---\n\n\
             ### Task 1: Publish\n\n**Files:**\n- Create: `src/publish.ts`\n\n\
             - [x] **Step 1: Write the failing test**\n\n```ts\n// - [ ] not a step\n```\n\n{steps}"
        )
    };
    write(
        root,
        "docs/superpowers/plans/2026-09-29-share-links.md",
        &plan("- [x] **Step 2: Run it to make sure it fails**\n- [ ] **Step 3: Implement**\n"),
    );
    write(
        root,
        "docs/superpowers/plans/2026-09-15-offline-sync.md",
        &plan("- [x] **Step 2: Run it to make sure it fails**\n- [x] **Step 3: Implement**\n"),
    );
    write(
        root,
        "docs/superpowers/specs/2026-09-28-share-links-design.md",
        "# Share Links Design\n\n## Approach\n",
    );
    write(
        root,
        "docs/superpowers/specs/2026-09-14-offline-sync-design.md",
        "# Offline Sync Design\n\n## Approach\n",
    );
    dir
}

/// A GSD project as its templates lay it out (gsd-build/get-shit-done
/// `bdcaab2`): the project documents at the root of `.planning/`, every
/// file in `phases/XX-name/` prefixed with the phase number, plans as
/// `{phase}-{plan}-PLAN.md` of `<task>` blocks with the `SUMMARY.md` the
/// executor writes beside each, `quick/YYMMDD-xxx-slug/` for ad-hoc work,
/// and `complete-milestone`'s copies and moved phases in `milestones/`.
fn gsd_checkout(label: &str) -> TempDir {
    let dir = TempDir::new(label);
    let root = dir.path();
    let plan = "---\nphase: 03-sync-engine\nplan: 01\ntype: execute\nwave: 1\n---\n\n\
                <objective>\nChange log.\n</objective>\n\n<tasks>\n<task type=\"auto\">\n  \
                <name>Task 1: Record every write</name>\n</task>\n</tasks>\n";
    let summary = "---\nphase: 03-sync-engine\nplan: 01\n---\n\n# Phase 3 Plan 1: Summary\n";
    write(
        root,
        ".planning/config.json",
        "{\"mode\": \"interactive\"}\n",
    );
    write(
        root,
        ".planning/PROJECT.md",
        "# Linkshelf\n\n## Core Value\n",
    );
    write(
        root,
        ".planning/REQUIREMENTS.md",
        "# Requirements: Linkshelf\n\n- [ ] **SYNC-01**: Offline saves sync\n",
    );
    write(
        root,
        ".planning/ROADMAP.md",
        "# Roadmap: Linkshelf\n\n- [x] **Phase 2: Import**\n- [ ] **Phase 3: Sync Engine**\n",
    );
    write(root, ".planning/STATE.md", "# Project State\n");
    write(
        root,
        ".planning/research/SUMMARY.md",
        "# Research Summary\n",
    );
    let phase = ".planning/phases/03-sync-engine";
    write(
        root,
        &format!("{phase}/03-CONTEXT.md"),
        "# Phase 3: Sync Engine - Context\n",
    );
    write(
        root,
        &format!("{phase}/03-RESEARCH.md"),
        "# Phase 3: Sync Engine - Research\n",
    );
    write(root, &format!("{phase}/03-01-PLAN.md"), plan);
    write(root, &format!("{phase}/03-01-SUMMARY.md"), summary);
    write(root, &format!("{phase}/03-02-PLAN.md"), plan);
    let phase = ".planning/phases/02-import";
    write(root, &format!("{phase}/02-01-PLAN.md"), plan);
    write(root, &format!("{phase}/02-01-SUMMARY.md"), summary);
    write(
        root,
        &format!("{phase}/02-VERIFICATION.md"),
        "---\nstatus: passed\n---\n",
    );
    write(
        root,
        &format!("{phase}/02-UAT.md"),
        "---\nstatus: complete\n---\n",
    );
    let phase = ".planning/phases/04-sharing";
    write(
        root,
        &format!("{phase}/04-SPEC.md"),
        "# Phase 4: Sharing - Specification\n",
    );
    write(
        root,
        &format!("{phase}/04-CONTEXT.md"),
        "# Phase 4: Sharing - Context\n",
    );
    write(
        root,
        &format!("{phase}/04-UI-SPEC.md"),
        "# Phase 4 - UI Design Contract\n",
    );
    write(
        root,
        &format!("{phase}/04-DISCUSSION-LOG.md"),
        "# Discussion Log\n",
    );
    let quick = ".planning/quick/260928-k3p-fix-favicon-cache";
    write(root, &format!("{quick}/260928-k3p-PLAN.md"), plan);
    write(root, &format!("{quick}/260928-k3p-SUMMARY.md"), summary);
    write(
        root,
        ".planning/milestones/v1.0-ROADMAP.md",
        "# Milestone v1.0: MVP\n",
    );
    write(
        root,
        ".planning/milestones/v1.0-REQUIREMENTS.md",
        "# Requirements Archive\n",
    );
    let archived = ".planning/milestones/v1.0-phases/01-foundation";
    write(
        root,
        &format!("{archived}/01-CONTEXT.md"),
        "# Phase 1 - Context\n",
    );
    write(root, &format!("{archived}/01-01-PLAN.md"), plan);
    write(root, &format!("{archived}/01-01-SUMMARY.md"), summary);
    write(root, &format!("{archived}/01-02-PLAN.md"), plan);
    dir
}

fn listed(unit: &Unit) -> Vec<(Role, &str)> {
    unit.artifacts
        .iter()
        .map(|artifact| (artifact.role, artifact.name.as_str()))
        .collect()
}

fn unit<'a>(answer: &'a SpecAnswer, subject: Subject, name: &str) -> &'a Unit {
    units(answer)
        .iter()
        .find(|unit| unit.subject == subject && unit.name == name)
        .unwrap_or_else(|| panic!("no {name} among {subject:?}"))
}

fn done_of(unit: &Unit) -> Option<(usize, usize)> {
    unit.progress
        .map(|progress| (progress.done, progress.total))
}

#[test]
fn a_superpowers_checkout_lists_each_plan_as_a_change_and_each_design_as_a_spec() {
    let dir = superpowers_checkout("spec-superpowers");
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        SHIPPED,
        &ArtifactSource::Undeclared,
    );

    let Found::Units { dialects, .. } = &answer.found else {
        panic!("expected Superpowers to be detected");
    };
    assert_eq!(dialects, &["Superpowers"]);
    assert_eq!(answer.subjects, [Subject::Changes, Subject::Specs]);
    assert_eq!(
        names(units(&answer), Subject::Changes),
        ["2026-09-29-share-links", "2026-09-15-offline-sync"],
        "dated, so newest first"
    );
    assert_eq!(
        names(units(&answer), Subject::Specs),
        [
            "2026-09-28-share-links-design",
            "2026-09-14-offline-sync-design"
        ]
    );

    let plan = unit(&answer, Subject::Changes, "2026-09-29-share-links");
    assert_eq!(
        plan.relative,
        "docs/superpowers/plans/2026-09-29-share-links.md"
    );
    assert_eq!(listed(plan), [(Role::Steps, "2026-09-29-share-links")]);
    assert_eq!(
        done_of(plan),
        Some((2, 3)),
        "the steps' checkboxes, never the one in a fenced example"
    );
    let finished = unit(&answer, Subject::Changes, "2026-09-15-offline-sync");
    assert_eq!(done_of(finished), Some((3, 3)));

    let design = unit(&answer, Subject::Specs, "2026-09-28-share-links-design");
    assert_eq!(
        listed(design),
        [(Role::How, "2026-09-28-share-links-design")]
    );
}

#[test]
fn a_finished_superpowers_plan_is_done_where_it_was_written() {
    let dir = superpowers_checkout("spec-superpowers-bands");
    let state = opened(read_with(
        &DiskHost,
        dir.path(),
        None,
        SHIPPED,
        &ArtifactSource::Undeclared,
    ));
    assert_eq!(
        row_names(&state),
        [
            "# in progress (1)",
            "  2026-09-29-share-links",
            "",
            "# done (1)",
        ],
        "Superpowers puts nothing away, so a finished plan is done, folded"
    );
}

#[test]
fn a_gsd_checkout_lists_phases_and_quick_tasks_the_project_documents_and_milestones() {
    let dir = gsd_checkout("spec-gsd");
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        SHIPPED,
        &ArtifactSource::Undeclared,
    );

    let Found::Units { dialects, .. } = &answer.found else {
        panic!("expected GSD to be detected");
    };
    assert_eq!(dialects, &["GSD"]);
    assert_eq!(
        answer.subjects,
        [Subject::Changes, Subject::Specs],
        "what was put away is a band of the changes, not a tab"
    );
    assert_eq!(
        names(units(&answer), Subject::Changes),
        [
            "02-import",
            "03-sync-engine",
            "04-sharing",
            "260928-k3p-fix-favicon-cache"
        ]
    );
    assert_eq!(
        names(units(&answer), Subject::Specs),
        ["PROJECT", "REQUIREMENTS", "ROADMAP", "STATE"],
        "config.json and research/ are the tool's, not documents of intent"
    );
    assert_eq!(
        names(units(&answer), Subject::Archive),
        ["v1.0-phases", "v1.0-ROADMAP", "v1.0-REQUIREMENTS"]
    );
}

#[test]
fn a_gsd_phase_reads_its_intent_then_research_then_plans_then_what_happened() {
    let dir = gsd_checkout("spec-gsd-roles");
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        SHIPPED,
        &ArtifactSource::Undeclared,
    );

    assert_eq!(
        listed(unit(&answer, Subject::Changes, "03-sync-engine")),
        [
            (Role::Why, "03-CONTEXT"),
            (Role::How, "03-RESEARCH"),
            (Role::Steps, "03-01-PLAN"),
            (Role::Steps, "03-02-PLAN"),
            (Role::Other, "03-01-SUMMARY"),
        ]
    );
    assert_eq!(
        listed(unit(&answer, Subject::Changes, "04-sharing")),
        [
            (Role::Why, "04-SPEC"),
            (Role::Why, "04-CONTEXT"),
            (Role::How, "04-UI-SPEC"),
            (Role::Other, "04-DISCUSSION-LOG"),
        ],
        "the UI contract ends in SPEC.md and is still a how"
    );
    assert_eq!(
        listed(unit(&answer, Subject::Archive, "v1.0-phases"))[..3],
        [
            (Role::Why, "01-foundation/01-CONTEXT"),
            (Role::Steps, "01-foundation/01-01-PLAN"),
            (Role::Steps, "01-foundation/01-02-PLAN"),
        ]
    );
    assert_eq!(
        listed(unit(&answer, Subject::Specs, "REQUIREMENTS")),
        [(Role::Contract, "REQUIREMENTS")]
    );
}

#[test]
fn a_gsd_plan_is_done_once_its_summary_is_written() {
    let dir = gsd_checkout("spec-gsd-progress");
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        SHIPPED,
        &ArtifactSource::Undeclared,
    );

    assert_eq!(
        done_of(unit(&answer, Subject::Changes, "03-sync-engine")),
        Some((1, 2))
    );
    assert_eq!(
        done_of(unit(&answer, Subject::Changes, "02-import")),
        Some((1, 1))
    );
    assert_eq!(
        done_of(unit(
            &answer,
            Subject::Changes,
            "260928-k3p-fix-favicon-cache"
        )),
        Some((1, 1))
    );
    assert_eq!(
        done_of(unit(&answer, Subject::Changes, "04-sharing")),
        None,
        "a phase not yet planned has no steps to count"
    );
}

#[test]
fn a_checkout_is_read_by_every_tool_whose_marker_it_holds() {
    let dir = gsd_checkout("spec-gsd-and-superpowers");
    write(
        dir.path(),
        "docs/superpowers/plans/2026-09-29-share-links.md",
        "- [ ] one\n",
    );
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        &[GSD, SUPERPOWERS],
        &ArtifactSource::Undeclared,
    );
    let Found::Units { dialects, .. } = &answer.found else {
        panic!("expected both to be detected");
    };
    assert_eq!(dialects, &["GSD", "Superpowers"]);
}

#[test]
fn the_change_on_show_is_named_only_while_a_change_is_on_show() {
    let dir = openspec_checkout("spec-change-on-show");
    let state = opened_at(
        read_with(
            &DiskHost,
            dir.path(),
            None,
            &[OPENSPEC],
            &ArtifactSource::Undeclared,
        ),
        SpecPlace::change("c-open"),
    );
    assert_eq!(state.change_on_show().as_deref(), Some("c-open"));

    let state = opened_at(
        read_with(
            &DiskHost,
            dir.path(),
            None,
            &[OPENSPEC],
            &ArtifactSource::Undeclared,
        ),
        SpecPlace {
            subject: Subject::Archive,
            unit: "2026-09-01-old".to_owned(),
            artifact: None,
        },
    );
    assert_eq!(
        state.change_on_show(),
        None,
        "an archived change is not in flight"
    );
}

// --- decisions ----------------------------------------------------------

const NYGARD: &str = "# Keep one lock\n\nStatus: Accepted\n\n## Context\n\nx\n\n## Decision\n\ny\n";

fn declared(root: &Path, places: &[&str]) -> ArtifactSource {
    ArtifactSource::Directories {
        roots: places
            .iter()
            .map(|place| ArtifactRoot {
                path: root.join(place),
                declared: (*place).to_owned(),
            })
            .collect(),
        project: root.to_path_buf(),
    }
}

/// Decisions are no tool's, so a checkout with no tool at all still has
/// them, found by their shape wherever the project declared its places.
#[test]
fn decisions_are_found_by_their_shape_in_the_declared_places() {
    let dir = TempDir::new("spec-decisions");
    let root = dir.path();
    write(
        root,
        "docs/adr/001-keep-one-lock.md",
        "# 1. Keep one lock\n\nDate: 2026-01-02\n\n## Status\n\n\
         Superceded by [2. Split the lock](002-split-the-lock.md)\n\n## Context\n\nx\n",
    );
    write(
        root,
        "docs/adr/002-split-the-lock.md",
        "# 2. Split the lock\n\nDate: 2026-02-03\n\n## Status\n\nAccepted\n\n\
         Supercedes [1. Keep one lock](001-keep-one-lock.md)\n\n## Context\n\nz\n",
    );
    write(root, "docs/adr/README.md", "# Decisions\n\nAn index.\n");
    write(root, "docs/guide.md", "# Guide\n\nHow to.\n");

    let answer = read_with(&DiskHost, root, None, SHIPPED, &declared(root, &["docs"]));
    assert_eq!(answer.subjects, vec![Subject::Decisions]);
    assert_eq!(
        names(units(&answer), Subject::Decisions),
        vec!["001 Keep one lock", "002 Split the lock"],
        "a guide and an index are passed over"
    );

    let replaced = unit(&answer, Subject::Decisions, "001 Keep one lock")
        .standing
        .clone()
        .unwrap();
    assert!(replaced.superseded, "a later record took its place");
    assert_eq!(replaced.status.as_deref(), Some("superseded"));
    assert_eq!(replaced.notes, vec!["Superseded by 002 Split the lock"]);
    let replacing = unit(&answer, Subject::Decisions, "002 Split the lock")
        .standing
        .clone()
        .unwrap();
    assert_eq!(
        replacing.notes,
        vec!["Supersedes 001 Keep one lock"],
        "adr-tools' own `Supercedes` link is the same pair, said once"
    );
}

#[test]
fn nothing_declared_offers_no_decisions_even_where_they_exist() {
    let dir = TempDir::new("spec-decisions-undeclared");
    write(dir.path(), "docs/adr/001-keep-one-lock.md", NYGARD);
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        SHIPPED,
        &ArtifactSource::Undeclared,
    );
    assert_eq!(answer.found, Found::NoLayout);
}

#[test]
fn a_change_carrying_its_decision_lists_it_after_the_design() {
    let dir = TempDir::new("spec-decisions-in-a-change");
    let root = dir.path();
    write(root, "openspec/changes/x/proposal.md", "## Why\n");
    write(root, "openspec/changes/x/design.md", "## Context\n");
    write(root, "openspec/changes/x/tasks.md", "- [ ] one\n");
    write(root, "openspec/changes/x/adr/017-lock.md", NYGARD);

    let answer = read_with(
        &DiskHost,
        root,
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    );
    assert_eq!(
        listed(unit(&answer, Subject::Changes, "x")),
        vec![
            (Role::Why, "proposal"),
            (Role::How, "design"),
            (Role::Decision, "Keep one lock"),
            (Role::Steps, "tasks"),
        ]
    );
}

#[test]
fn a_decisions_relations_are_said_above_it_and_its_status_beside_it() {
    let dir = TempDir::new("spec-decisions-shown");
    let root = dir.path();
    write(root, "docs/adr/001-keep-one-lock.md", NYGARD);
    write(
        root,
        "docs/adr/002-split-the-lock.md",
        "# Split the lock\n\nStatus: Proposed, see [001](001-keep-one-lock.md)\n\n\
         ## Decision\n\nz\n",
    );
    let mut state = opened(read_with(
        &DiskHost,
        root,
        None,
        SHIPPED,
        &declared(root, &["docs"]),
    ));
    let rendered = view(&state, space());
    let Some(navigator) = rendered.navigator else {
        panic!("decisions are listed");
    };
    let markers: Vec<String> = navigator
        .rows
        .iter()
        .filter_map(|row| match row {
            NavigatorRow::Item { marker, .. } => Some(marker.text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        markers,
        vec!["accepted", "proposed"],
        "a link says nothing about which record replaced which"
    );

    handle_command(&mut state, Command::SelectNext, space());
    let shown = text(&state, 0..200).join("\n");
    assert!(shown.contains("Related to 001 Keep one lock"), "{shown}");
}

fn decisions_in(root: &Path) -> SpecAnswer {
    read_with(&DiskHost, root, None, SHIPPED, &declared(root, &["docs"]))
}

fn standing_of(answer: &SpecAnswer, name: &str) -> super::decision::Standing {
    unit(answer, Subject::Decisions, name)
        .standing
        .clone()
        .unwrap_or_else(|| panic!("{name} has a standing"))
}

/// One record superseding another, which links back to it, is a pair
/// said once as the supersession it is.
#[test]
fn a_supersession_and_a_link_back_between_two_records_is_said_once() {
    let dir = TempDir::new("spec-decisions-pair");
    let root = dir.path();
    write(
        root,
        "docs/adr/0001-one.md",
        "# One\n\nStatus: Accepted, see [two](0002-two.md)\n",
    );
    write(
        root,
        "docs/adr/0002-two.md",
        "# Two\n\n- Status: accepted\n- Supersedes: [one](0001-one.md)\n",
    );
    let answer = decisions_in(root);

    let one = standing_of(&answer, "0001 One");
    assert!(one.superseded);
    assert_eq!(one.notes, ["Superseded by 0002 Two"]);
    assert_eq!(
        standing_of(&answer, "0002 Two").notes,
        ["Supersedes 0001 One"]
    );
}

/// `ADR-0002` is the record numbered 2, and no other.
#[test]
fn a_record_named_by_number_is_the_one_with_that_number() {
    let dir = TempDir::new("spec-decisions-number");
    let root = dir.path();
    write(root, "docs/adr/0001-one.md", "# One\n\nStatus: Accepted\n");
    write(root, "docs/adr/0002-two.md", "# Two\n\nStatus: Accepted\n");
    write(
        root,
        "docs/adr/0003-three.md",
        "# Three\n\n- Status: accepted\n- Supersedes: ADR-0002\n",
    );
    let answer = decisions_in(root);

    let two = standing_of(&answer, "0002 Two");
    assert!(two.superseded);
    assert_eq!(two.notes, ["Superseded by 0003 Three"]);
    assert!(standing_of(&answer, "0001 One").notes.is_empty());
    assert!(!standing_of(&answer, "0001 One").superseded);
}

/// A link names the file beside the record, else the one file of that
/// name anywhere in the places.
#[test]
fn a_link_names_the_record_beside_it_else_the_only_one_of_its_name() {
    let dir = TempDir::new("spec-decisions-resolve");
    let root = dir.path();
    write(
        root,
        "docs/adr/0001-one.md",
        "# One\n\nStatus: Superseded by [two](0002-two.md)\n",
    );
    write(root, "docs/adr/0002-two.md", "# Two\n\nStatus: Accepted\n");
    write(
        root,
        "docs/old/0002-two.md",
        "# Old two\n\nStatus: Accepted\n",
    );
    write(
        root,
        "docs/adr/0003-three.md",
        "# Three\n\nStatus: Superseded by [four](0004-four.md)\n",
    );
    write(
        root,
        "docs/decisions/0004-four.md",
        "# Four\n\nStatus: Accepted\n",
    );
    let answer = decisions_in(root);

    assert_eq!(
        standing_of(&answer, "0002 Two").notes,
        ["Supersedes 0001 One"]
    );
    assert!(standing_of(&answer, "0002 Old two").notes.is_empty());
    assert_eq!(
        standing_of(&answer, "0004 Four").notes,
        ["Supersedes 0003 Three"]
    );
}

/// Records are looked for a few levels under a declared place, and no
/// further.
#[test]
fn a_record_deeper_than_the_places_reach_is_not_read() {
    let dir = TempDir::new("spec-decisions-depth");
    let root = dir.path();
    write(root, "docs/a/b/c/d/e/0001-near.md", "# Near\n");
    write(root, "docs/a/b/c/d/e/f/0002-far.md", "# Far\n");
    assert_eq!(
        names(units(&decisions_in(root)), Subject::Decisions),
        ["0001 Near"]
    );
}

/// A directory of files lists its documents: not what is hidden, not a
/// picture, not a directory.
#[test]
fn a_directory_of_files_lists_only_its_documents() {
    let dir = superpowers_checkout("spec-superpowers-documents");
    let root = dir.path();
    write(root, "docs/superpowers/plans/.draft.md", "- [ ] hidden\n");
    write(root, "docs/superpowers/plans/diagram.png", "png");
    write(root, "docs/superpowers/plans/assets/x.md", "# x\n");
    let answer = read_with(&DiskHost, root, None, SHIPPED, &ArtifactSource::Undeclared);
    assert_eq!(
        names(units(&answer), Subject::Changes),
        ["2026-09-29-share-links", "2026-09-15-offline-sync"]
    );
}

fn openspec_layout(label: &str) -> TempDir {
    let dir = TempDir::new(label);
    write(dir.path(), "openspec/config.yaml", "schema: spec-driven\n");
    dir
}

/// A unit lists its documents as deep as a change's
/// `specs/<area>/<capability>/spec.md`, and nothing deeper or binary.
#[test]
fn a_unit_lists_its_documents_to_a_bounded_depth() {
    let dir = openspec_layout("spec-unit-depth");
    let root = dir.path();
    write(root, "openspec/changes/x/proposal.md", "## Why\n");
    write(root, "openspec/changes/x/diagram.png", "png");
    write(
        root,
        "openspec/changes/x/specs/area/cap/spec.md",
        "## ADDED\n",
    );
    write(
        root,
        "openspec/changes/x/specs/area/cap/deeper/spec.md",
        "## ADDED\n",
    );
    let answer = read_with(
        &DiskHost,
        root,
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    );
    let mut relatives: Vec<&str> = unit(&answer, Subject::Changes, "x")
        .artifacts
        .iter()
        .map(|artifact| artifact.relative.as_str())
        .collect();
    relatives.sort_unstable();
    assert_eq!(relatives, ["proposal.md", "specs/area/cap/spec.md"]);
}

/// A capability is found however it is nested, to a bounded depth.
#[test]
fn a_capability_nested_past_the_reach_is_not_a_spec() {
    let dir = openspec_layout("spec-capability-depth");
    let root = dir.path();
    write(root, "openspec/specs/a/b/c/d/spec.md", "## Purpose\n");
    write(root, "openspec/specs/a/b/c/d/e/spec.md", "## Purpose\n");
    let answer = read_with(
        &DiskHost,
        root,
        None,
        &[OPENSPEC],
        &ArtifactSource::Undeclared,
    );
    assert_eq!(names(units(&answer), Subject::Specs), ["a/b/c/d"]);
}

/// The records this repository keeps are what the reader is for: every one
/// under `docs/adr` reads as a decision, and a partial supersession leaves
/// the older record standing, named by the newer one.
#[test]
fn this_repositorys_own_decisions_are_read() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let answer = read_with(&DiskHost, &root, None, &[], &declared(&root, &["docs/adr"]));
    let decisions: Vec<&Unit> = units(&answer)
        .iter()
        .filter(|unit| unit.subject == Subject::Decisions)
        .collect();
    let records = std::fs::read_dir(root.join("docs/adr"))
        .unwrap()
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(char::is_numeric)
        })
        .count();
    assert_eq!(
        decisions.len(),
        records,
        "every numbered record is a decision"
    );
    let without: Vec<&str> = decisions
        .iter()
        .filter(|unit| {
            unit.standing
                .as_ref()
                .is_none_or(|standing| standing.status.as_deref() != Some("Accepted"))
        })
        .map(|unit| unit.name.as_str())
        .collect();
    assert!(
        without.is_empty(),
        "read without an accepted status: {without:?}"
    );

    let older = decisions
        .iter()
        .find(|unit| unit.name.starts_with("019 "))
        .and_then(|unit| unit.standing.clone())
        .unwrap();
    // 054 writes `Supersedes in part: [019](…)` on a line of its own: a
    // field this repository added, which no template defines, so the
    // reader leaves it to the text rather than guessing what it means.
    assert!(!older.superseded);
    assert!(older.notes.is_empty(), "{:?}", older.notes);
}

/// The surface never offers more than three tabs, whatever a checkout
/// carries: every shipped tool's marker at once, and decisions beside them.
#[test]
fn no_checkout_offers_more_than_three_subjects() {
    let dir = TempDir::new("spec-at-most-three");
    let root = dir.path();
    write(root, "openspec/changes/a/proposal.md", "## Why\n");
    write(root, "openspec/specs/x/spec.md", "# x\n");
    write(
        root,
        "openspec/changes/archive/2026-01-01-b/proposal.md",
        "x\n",
    );
    write(root, ".specify/memory/constitution.md", "# c\n");
    write(root, "specs/001-f/spec.md", "# f\n");
    write(root, "docs/superpowers/plans/2026-01-02-p.md", "- [ ] s\n");
    write(
        root,
        "docs/superpowers/specs/2026-01-02-d-design.md",
        "# d\n",
    );
    write(root, ".planning/PROJECT.md", "# p\n");
    write(root, ".planning/phases/01-a/01-01-PLAN.md", "# p\n");
    write(root, ".planning/milestones/v1/01-01-PLAN.md", "# p\n");
    write(root, "docs/adr/0001-keep-one-lock.md", NYGARD);

    let answer = read_with(
        &DiskHost,
        root,
        None,
        SHIPPED,
        &declared(root, &["docs/adr"]),
    );
    assert_eq!(
        answer.subjects,
        [Subject::Changes, Subject::Specs, Subject::Decisions]
    );
    assert!(
        Subject::ALL
            .iter()
            .filter(|s| **s != Subject::Archive)
            .count()
            <= 3
    );
}

mod hosted {
    use super::*;
    use crate::contract::{Checkout, Extension, Opaque, Outcome, SurfaceSlot};
    use crate::spec::{DOCUMENT, SUMMARY, SpecExtension};
    use crate::view::{ScrollDirection, ScrollTarget};

    fn checkout(root: &Path, target: Option<String>) -> Checkout {
        Checkout {
            root: root.to_path_buf(),
            display: root.display().to_string(),
            target,
            agent: None,
        }
    }

    fn run(extension: &mut SpecExtension) -> Vec<Opaque> {
        extension
            .jobs()
            .into_iter()
            .map(|job| (job.run)(&DiskHost))
            .collect()
    }

    /// A checkout on a branch of its own, with one change it touched.
    fn working() -> (uze_testkit::git::Repository, String) {
        let repository = uze_testkit::git::Repository::new("spec-hosted");
        let target = repository.branch();
        repository.commit_file("openspec/config.yaml", "schema: spec-driven\n");
        repository.git(&["checkout", "--quiet", "-b", "work"]);
        repository.commit_file("openspec/changes/mine/tasks.md", "- [x] a\n- [ ] b\n");
        (repository, target)
    }

    fn reading(extension: &SpecExtension) -> bool {
        format!("{:?}", extension.view(DOCUMENT, space())).contains("Reading the checkout")
    }

    #[test]
    fn reopening_draws_the_last_read_at_once_and_reads_again_beneath_it() {
        let (repository, target) = working();
        let mut extension = SpecExtension::default();
        let here = checkout(repository.root(), Some(target));
        extension.open(DOCUMENT, &here);
        assert!(
            reading(&extension),
            "a first opening has nothing to show yet"
        );
        for answer in run(&mut extension) {
            extension.absorb(answer);
        }
        assert!(!reading(&extension));
        extension.close(DOCUMENT);

        extension.open(DOCUMENT, &here);
        assert!(
            !reading(&extension),
            "the last read is drawn while the next one is out"
        );
        let answers = run(&mut extension);
        assert_eq!(answers.len(), 1, "and the checkout is read again");
        for answer in answers {
            extension.absorb(answer);
        }
        assert!(!reading(&extension));
    }

    #[test]
    fn a_fresh_read_keeps_the_viewer_where_they_were() {
        let (repository, target) = working();
        let mut extension = SpecExtension::default();
        let here = checkout(repository.root(), Some(target));
        extension.open(DOCUMENT, &here);
        for answer in run(&mut extension) {
            extension.absorb(answer);
        }
        extension.close(DOCUMENT);
        extension.open(DOCUMENT, &here);
        extension.command(DOCUMENT, Command::SelectNext, space(), None);
        let moved = extension.text(DOCUMENT, 0..40);
        for answer in run(&mut extension) {
            extension.absorb(answer);
        }
        assert_eq!(
            extension.text(DOCUMENT, 0..40),
            moved,
            "the read landing beneath the viewer does not move them"
        );
    }

    #[test]
    fn the_checkout_in_front_is_counted_once_while_it_stands() {
        let (repository, target) = working();
        let mut extension = SpecExtension::default();
        assert!(
            extension.jobs().is_empty(),
            "nothing in front, nothing counted"
        );
        extension.focus(Some(&checkout(repository.root(), Some(target.clone()))));
        let answers = run(&mut extension);
        assert_eq!(answers.len(), 1);
        assert!(extension.jobs().is_empty(), "one count at a time");
        for answer in answers {
            extension.absorb(answer);
        }
        let section = extension.section(SUMMARY, false).expect("counted");
        assert_eq!(section.caption.text, "1/2");
        assert!(extension.jobs().is_empty(), "fresh, not counted again");

        let elsewhere = TempDir::new("spec-hosted-elsewhere");
        extension.focus(Some(&checkout(elsewhere.path(), None)));
        assert_eq!(run(&mut extension).len(), 1, "another checkout is counted");
        extension.focus(None);
        assert!(
            extension.section(SUMMARY, false).is_none(),
            "and none in front"
        );
    }

    #[test]
    fn a_count_about_a_checkout_left_behind_is_dropped() {
        let (repository, target) = working();
        let mut extension = SpecExtension::default();
        extension.focus(Some(&checkout(repository.root(), Some(target))));
        let late = run(&mut extension);
        let elsewhere = TempDir::new("spec-hosted-left");
        extension.focus(Some(&checkout(elsewhere.path(), None)));
        for answer in late {
            extension.absorb(answer);
        }
        assert!(extension.section(SUMMARY, false).is_none());
        assert_eq!(
            run(&mut extension).len(),
            1,
            "the late answer released its count"
        );
    }

    #[test]
    fn a_summary_row_sends_the_document_to_its_change_over_the_last_place() {
        let (repository, target) = working();
        let at = checkout(repository.root(), Some(target));
        let mut extension = SpecExtension::default();
        extension.focus(Some(&at));
        for answer in run(&mut extension) {
            extension.absorb(answer);
        }
        assert_eq!(
            extension.hit(SUMMARY, ViewHit::SelectItem(0), space(), None),
            Outcome::Show(DOCUMENT.to_owned())
        );
        extension.open(DOCUMENT, &at);
        extension.resume(DOCUMENT, Opaque::new(SpecPlace::change("somewhere-else")));
        for answer in run(&mut extension) {
            extension.absorb(answer);
        }
        let on_show = extension
            .place(DOCUMENT)
            .and_then(|place| place.downcast::<SpecPlace>());
        assert_eq!(on_show, Some(SpecPlace::change("mine")));
        let section = extension.section(SUMMARY, false).expect("counted");
        assert_eq!(section.lit, [0], "the change on show is lit");
    }

    /// A return puts back what stood for the tab, never a change the
    /// summary pointed at earlier and nothing opened for.
    #[test]
    fn a_return_is_not_sent_where_the_summary_pointed_before() {
        let (repository, target) = working();
        let at = checkout(repository.root(), Some(target));
        let mut extension = SpecExtension::default();
        extension.focus(Some(&at));
        for answer in run(&mut extension) {
            extension.absorb(answer);
        }
        assert_eq!(
            extension.hit(SUMMARY, ViewHit::SelectItem(0), space(), None),
            Outcome::Show(DOCUMENT.to_owned())
        );

        extension.enter(DOCUMENT, crate::contract::Entry::Return);
        extension.open(DOCUMENT, &at);
        extension.resume(DOCUMENT, Opaque::new(SpecPlace::change("held")));
        let on_show = extension
            .place(DOCUMENT)
            .and_then(|place| place.downcast::<SpecPlace>());
        assert_eq!(on_show, Some(SpecPlace::change("held")));
    }

    #[test]
    fn the_extension_names_its_document_view_and_its_summary() {
        let extension = SpecExtension::default();
        assert_eq!(extension.identity(), "spec");
        let surfaces: Vec<(String, SurfaceSlot)> = extension
            .surfaces()
            .into_iter()
            .map(|surface| (surface.id, surface.slot))
            .collect();
        assert_eq!(
            surfaces,
            [
                (DOCUMENT.to_owned(), SurfaceSlot::View),
                (SUMMARY.to_owned(), SurfaceSlot::Section)
            ]
        );
    }

    fn first_line_shown(extension: &SpecExtension) -> usize {
        match extension.view(DOCUMENT, space()).map(|view| view.content) {
            Some(Content::Lines { first, .. }) => first,
            other => panic!("not lines: {other:?}"),
        }
    }

    /// The document view scrolls, jumps, copies and closes; the summary's
    /// surface does none of that to it.
    #[test]
    fn the_document_view_scrolls_copies_and_closes_on_its_own_surface() {
        let repository = uze_testkit::git::Repository::new("spec-hosted-long");
        let target = repository.branch();
        repository.commit_file("openspec/config.yaml", "schema: spec-driven\n");
        repository.git(&["checkout", "--quiet", "-b", "work"]);
        let proposal: String = (1..=60).map(|line| format!("line {line}\n\n")).collect();
        repository.commit_file("openspec/changes/mine/proposal.md", &proposal);
        let mut extension = SpecExtension::default();
        extension.open(DOCUMENT, &checkout(repository.root(), Some(target)));
        for answer in run(&mut extension) {
            extension.absorb(answer);
        }
        assert!(
            extension
                .text(DOCUMENT, 0..200)
                .iter()
                .any(|line| line == "line 1"),
            "what is copied is the document on show"
        );
        assert!(extension.text(SUMMARY, 0..200).is_empty());

        extension.scroll(
            DOCUMENT,
            ScrollTarget::Navigator,
            ScrollDirection::Down,
            space(),
        );
        assert_eq!(
            first_line_shown(&extension),
            0,
            "the list scrolled, not the page"
        );
        extension.scroll(
            DOCUMENT,
            ScrollTarget::Content,
            ScrollDirection::Down,
            space(),
        );
        assert!(first_line_shown(&extension) > 0, "the wheel moves the page");
        extension.scroll_to(DOCUMENT, 7, space());
        assert_eq!(first_line_shown(&extension), 7);

        extension.close(SUMMARY);
        assert!(extension.view(DOCUMENT, space()).is_some());
        extension.close(DOCUMENT);
        assert!(extension.view(DOCUMENT, space()).is_none());
    }
}

// --- the surface, on units laid out by hand ---------------------------------

const HAND_ROOT: &str = "/hand";

fn hand_artifact(unit: &str, relative: &str, role: Role, text: &str) -> super::catalog::Artifact {
    super::catalog::Artifact {
        path: Path::new(HAND_ROOT).join(unit).join(relative),
        relative: relative.to_owned(),
        role,
        name: relative.trim_end_matches(".md").to_owned(),
        rank: 0,
        text: Ok(text.to_owned()),
    }
}

fn hand_unit(
    subject: Subject,
    name: &str,
    own: bool,
    artifacts: Vec<super::catalog::Artifact>,
) -> Unit {
    Unit {
        subject,
        name: name.to_owned(),
        relative: name.to_owned(),
        dialect: "OpenSpec",
        archives: true,
        artifacts,
        progress: None,
        own,
        standing: None,
    }
}

fn hand_answer(units: Vec<Unit>) -> SpecAnswer {
    SpecAnswer {
        root: Path::new(HAND_ROOT).to_path_buf(),
        branch: String::new(),
        theme: crate::shared::highlight::FALLBACK_SYNTAX_THEME.to_owned(),
        found: Found::Units {
            dialects: vec!["OpenSpec"],
            units,
        },
        subjects: vec![Subject::Changes, Subject::Specs],
    }
}

/// Two changes in flight, each with two documents, and two specs, the
/// second of them this checkout's own.
fn by_hand() -> SpecView {
    let change = |name: &str| {
        hand_unit(
            Subject::Changes,
            name,
            false,
            vec![
                hand_artifact(name, "proposal.md", Role::Why, "## Why\n"),
                hand_artifact(name, "notes.md", Role::Other, "notes\n"),
            ],
        )
    };
    let spec = |name: &str, own: bool| {
        hand_unit(
            Subject::Specs,
            name,
            own,
            vec![hand_artifact(name, "spec.md", Role::Contract, "# spec\n")],
        )
    };
    opened(hand_answer(vec![
        change("first"),
        change("second"),
        spec("theirs", false),
        spec("mine", true),
    ]))
}

fn selected_names(state: &SpecView) -> Vec<String> {
    let navigator = view(state, space()).navigator.expect("a navigator");
    let names: Vec<String> = navigator
        .rows
        .iter()
        .filter_map(|row| match row {
            NavigatorRow::Item { name, selected, .. } if *selected => Some(name.clone()),
            _ => None,
        })
        .collect();
    let anchored = navigator.anchor.map(|id| match &navigator.rows[id] {
        NavigatorRow::Item { name, .. } => name.clone(),
        other => panic!("anchored on {other:?}"),
    });
    assert_eq!(
        anchored.as_ref(),
        names.first(),
        "the anchor is the selection"
    );
    names
}

fn row_detail(state: &SpecView, wanted: &str) -> (String, String) {
    view(state, space())
        .navigator
        .expect("a navigator")
        .rows
        .iter()
        .find_map(|row| match row {
            NavigatorRow::Item {
                name,
                detail,
                marker,
                ..
            } if name == wanted => Some((detail.clone(), marker.text.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no row {wanted}"))
}

/// The arrows walk the units and their open documents; the navigator
/// lights the one selected and no other.
#[test]
fn the_arrows_walk_the_list_and_only_the_selected_row_is_lit() {
    let mut state = by_hand();
    assert_eq!(selected_names(&state), ["first"]);
    handle_command(&mut state, Command::SelectNext, space());
    assert_eq!(selected_names(&state), ["second"]);
    handle_command(&mut state, Command::SelectPrevious, space());
    assert_eq!(selected_names(&state), ["first"]);
    handle_command(&mut state, Command::Expand, space());
    handle_command(&mut state, Command::Expand, space());
    assert_eq!(
        selected_names(&state),
        ["proposal"],
        "an open unit's expand steps into its first document"
    );
    handle_command(&mut state, Command::SelectNext, space());
    assert_eq!(selected_names(&state), ["notes"]);
    handle_command(&mut state, Command::Collapse, space());
    assert_eq!(selected_names(&state), ["first"], "back on its unit");
    assert!(
        !row_names(&state).iter().any(|row| row.contains("notes")),
        "and the unit closed"
    );
}

/// A document's role is named beside it where its name does not say it.
#[test]
fn a_document_whose_name_does_not_say_its_role_is_marked_with_it() {
    let mut state = by_hand();
    handle_command(&mut state, Command::Expand, space());
    assert_eq!(row_detail(&state, "notes").1, "other");
    handle_command(&mut state, Command::FocusNext, space());
    handle_command(&mut state, Command::Expand, space());
    assert_eq!(row_detail(&state, "spec").1, "contract");
}

/// A change in flight carries how far along its steps are.
#[test]
fn a_change_in_flight_is_marked_with_its_progress() {
    let mut first = hand_unit(Subject::Changes, "first", false, Vec::new());
    first.progress = Some(super::progress::Progress { done: 1, total: 2 });
    let state = opened(hand_answer(vec![first]));
    assert_eq!(row_detail(&state, "first").1, "1/2");
}

/// Outside the changes, which say it with a band, this checkout's own
/// units come first and say they are its own.
#[test]
fn outside_the_changes_this_checkouts_own_units_come_first_and_say_so() {
    let mut state = by_hand();
    assert_eq!(row_detail(&state, "first").0, "");
    handle_command(&mut state, Command::FocusNext, space());
    assert_eq!(row_names(&state), ["mine", "theirs"], "no bands");
    assert_eq!(row_detail(&state, "mine").0, "this checkout");
    assert_eq!(row_detail(&state, "theirs").0, "");
}

#[test]
fn a_change_this_checkout_touched_says_so_with_its_band_alone() {
    let mut mine = hand_unit(
        Subject::Changes,
        "mine",
        true,
        vec![hand_artifact("mine", "proposal.md", Role::Why, "x\n")],
    );
    mine.progress = None;
    let state = opened(hand_answer(vec![mine]));
    assert_eq!(row_detail(&state, "mine").0, "");
}

/// Tab steps through the subjects and comes round to the first; the
/// subject on show is the one lit, and a click on another goes there.
#[test]
fn tab_steps_through_the_subjects_round_their_end() {
    let mut state = by_hand();
    let active = |state: &SpecView| -> Vec<String> {
        view(state, space())
            .subjects
            .into_iter()
            .filter(|subject| subject.active)
            .map(|subject| subject.label)
            .collect()
    };
    assert_eq!(active(&state), ["Changes"]);
    handle_command(&mut state, Command::FocusNext, space());
    assert_eq!(active(&state), ["Specs"]);
    assert_eq!(
        selected_names(&state),
        ["mine"],
        "on the subject's first unit"
    );
    handle_command(&mut state, Command::FocusNext, space());
    assert_eq!(active(&state), ["Changes"]);
    handle_command(&mut state, Command::FocusPrevious, space());
    assert_eq!(active(&state), ["Specs"], "and back round it");
    handle_command(&mut state, Command::FocusPrevious, space());
    assert_eq!(active(&state), ["Changes"]);
    handle_mouse(&mut state, Some(ViewHit::SelectSubject(1)), space());
    assert_eq!(active(&state), ["Specs"]);
    handle_mouse(&mut state, Some(ViewHit::SelectSubject(1)), space());
    assert_eq!(
        selected_names(&state),
        ["mine"],
        "a click on the subject on show keeps the selection"
    );
}

/// A unit with no documents says so rather than asking for a pick, and
/// landing on this checkout's own such unit selects the unit itself.
#[test]
fn a_unit_with_no_documents_says_it_holds_none() {
    let state = opened(hand_answer(vec![
        hand_unit(Subject::Changes, "empty", true, Vec::new()),
        hand_unit(
            Subject::Changes,
            "full",
            false,
            vec![hand_artifact("full", "proposal.md", Role::Why, "x\n")],
        ),
    ]));
    assert_eq!(selected_names(&state), ["empty"]);
    let Content::Message { text, .. } = view(&state, space()).content else {
        panic!("a message");
    };
    assert_eq!(text, "This unit holds no documents");
}

/// The footer offers the surface's keys and the modes say which way the
/// document is shown; a click on a mode shows it that way.
#[test]
fn the_modes_say_how_the_document_is_shown_and_a_click_switches_them() {
    let mut state = by_hand();
    let drawn = view(&state, space());
    assert!(drawn.footer.contains(&Command::Close), "{:?}", drawn.footer);
    let active = |state: &SpecView| -> Vec<(String, bool)> {
        view(state, space())
            .modes
            .into_iter()
            .map(|mode| (mode.label, mode.active))
            .collect()
    };
    assert_eq!(
        active(&state),
        [("Preview".to_owned(), true), ("Source".to_owned(), false)]
    );
    handle_mouse(&mut state, Some(ViewHit::SelectMode(1)), space());
    assert_eq!(
        active(&state),
        [("Preview".to_owned(), false), ("Source".to_owned(), true)]
    );
    let Content::Lines { lines, .. } = view(&state, space()).content else {
        panic!("lines");
    };
    assert_eq!(lines[0].number, "1", "the source is numbered");
}

#[test]
fn esc_and_the_close_button_close_the_surface() {
    let mut state = by_hand();
    assert_eq!(
        handle_command(&mut state, Command::Close, space()),
        SpecOutcome::Close
    );
    assert_eq!(
        handle_mouse(&mut state, Some(ViewHit::Close), space()),
        SpecOutcome::Close
    );
}

/// A click on a unit selects it and opens it; a click on a document
/// selects that document.
#[test]
fn a_click_on_a_unit_selects_and_opens_it() {
    let mut state = by_hand();
    handle_mouse(&mut state, Some(ViewHit::SelectItem(2)), space());
    assert_eq!(selected_names(&state), ["second"]);
    assert!(
        row_names(&state).contains(&"    notes".to_owned()),
        "opened"
    );
    handle_mouse(&mut state, Some(ViewHit::SelectItem(4)), space());
    assert_eq!(selected_names(&state), ["notes"]);
}

/// Twenty numbered lines, shown as their source.
fn long_source() -> SpecView {
    let text: String = (1..=20).map(|line| format!("line {line}\n")).collect();
    let mut state = opened(hand_answer(vec![hand_unit(
        Subject::Changes,
        "long",
        false,
        vec![hand_artifact("long", "notes.txt", Role::Other, &text)],
    )]));
    handle_command(&mut state, Command::TogglePreview, space());
    state
}

fn first_shown(state: &SpecView, space: Size) -> usize {
    match view(state, space).content {
        Content::Lines { first, .. } => first,
        other => panic!("not lines: {other:?}"),
    }
}

/// Paging moves by the space's height but a line, the wheel by three, a
/// point on the scrollbar to its line; none goes past the last line.
#[test]
fn paging_the_wheel_and_the_scrollbar_move_within_the_document() {
    let mut state = long_source();
    let small = Size {
        width: 80,
        height: 6,
    };
    handle_command(&mut state, Command::ScrollPageDown, small);
    assert_eq!(first_shown(&state, small), 5);
    handle_command(&mut state, Command::ScrollPageUp, small);
    assert_eq!(first_shown(&state, small), 0);
    super::handle_scroll(&mut state, crate::view::ScrollDirection::Down);
    assert_eq!(first_shown(&state, small), 3);
    super::handle_scroll(&mut state, crate::view::ScrollDirection::Up);
    assert_eq!(first_shown(&state, small), 0);
    super::scroll_to(&mut state, 7);
    assert_eq!(first_shown(&state, small), 7);
    super::scroll_to(&mut state, 500);
    assert_eq!(state.scroll, 19, "the last line");
}

/// A rendered document's table is fitted to the width it is shown at,
/// and what is copied from it is what was shown.
#[test]
fn a_rendered_document_wraps_to_its_width_and_copies_as_shown() {
    let paragraph = format!(
        "| what | why |\n|---|---|\n| {} | x |\n",
        "word ".repeat(60)
    );
    let state = opened(hand_answer(vec![hand_unit(
        Subject::Changes,
        "wide",
        false,
        vec![hand_artifact("wide", "proposal.md", Role::Why, &paragraph)],
    )]));
    let narrow = Size {
        width: 40,
        height: 20,
    };
    let wide = Size {
        width: 400,
        height: 20,
    };
    let total = |space: Size| {
        let Content::Lines { total, .. } = view(&state, space).content else {
            panic!("lines");
        };
        total
    };
    let fitted = total(narrow);
    assert!(fitted > total(wide), "the table folds to the narrow width");
    let fitted = total(narrow);
    assert_eq!(text(&state, 0..usize::MAX).len(), fitted);
}

/// A subject is offered only where a tool that was read lists it.
#[test]
fn a_subject_is_offered_only_where_a_tool_read_lists_it() {
    let dir = openspec_checkout("spec-one-subject");
    let changes_only = Dialect {
        collections: &OPENSPEC.collections[..1],
        ..OPENSPEC
    };
    let answer = read_with(
        &DiskHost,
        dir.path(),
        None,
        &[changes_only],
        &ArtifactSource::Undeclared,
    );
    assert_eq!(answer.subjects, [Subject::Changes]);
}
