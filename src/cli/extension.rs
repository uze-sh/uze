//! `uze agent extension …`: scaffolding one, serving an editor, and its
//! check. The check binds an extension's fixtures to its views by the engine
//! the workspace draws with, and says as a warning every field a view names
//! that its fixture lacks and every icon the fixture names that there is
//! none of; with `--run`, each script runs in the engine first, so what it
//! answers is what the views are bound to and the tests draw.

use std::path::Path;

use uze_application::{CheckedExtension, ExtensionDiagnostic, ExtensionRunner};
use uze_contract::{Answer, Clean, SourceKind};
use uze_extensions::declared::{Gap, fixture_gaps};

use crate::*;

pub(crate) fn run(
    app: &UzeApplication,
    action: AgentExtensionAction,
) -> uze_application::Result<()> {
    match action {
        AgentExtensionAction::Create { id, market, format } => {
            let report = with_spinner(&format!("Scaffolding extension {id}..."), || {
                app.project().create_extension(&market, &id)
            })?;
            // The scaffolded test takes a snapshot; it is recorded now,
            // from the files just written, so the first check passes.
            let checked = app
                .extensions()
                .check(&report.root, &uze_application::ExtensionOverlay::new());
            uze::ui::extension_test::run_tests(app, &checked, true);
            emit(format, &report, |report| {
                format!(
                    "{}{}\n",
                    progress::change(
                        progress::Change::Added,
                        &report.name,
                        Some(&format!(
                            "{} · installable from {}",
                            report.root.display(),
                            report.market
                        )),
                    ),
                    progress::next_step(&format!(
                        "uze agent extension check {}",
                        report.root.display()
                    ))
                )
            });
        }
        AgentExtensionAction::Check {
            path,
            update_snapshots,
            run,
            checkout,
            format,
        } => check(
            app,
            &path,
            update_snapshots,
            run.then_some(checkout),
            format,
        )?,
        AgentExtensionAction::Lsp => super::lsp::serve(app)?,
    }
    Ok(())
}

/// The check's answer for a program.
#[derive(serde::Serialize)]
struct ExtensionCheckReport<'a> {
    #[serde(flatten)]
    extension: &'a CheckedExtension,
    /// What `--run` ran.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    runs: &'a [Rehearsal],
}

/// Checks the extension in `dir`, its scripts run first when `rehearse` is
/// given: against the checkout it names, or the one this is run in.
fn check(
    app: &UzeApplication,
    dir: &Path,
    update_snapshots: bool,
    rehearse: Option<Option<std::path::PathBuf>>,
    format: OutputFormat,
) -> uze_application::Result<()> {
    let mut extension = app
        .extensions()
        .check(dir, &uze_application::ExtensionOverlay::new());
    let runs = match rehearse {
        Some(checkout) => {
            let checkout = checkout.map_or_else(cwd, Ok)?;
            rehearse_scripts(app, &mut extension, &checkout)
        }
        None => Vec::new(),
    };
    bind_fixtures(&mut extension);
    let tested = uze::ui::extension_test::run_tests(app, &extension, update_snapshots);
    extension.errors.extend(tested.failures.iter().cloned());
    let report = ExtensionCheckReport {
        extension: &extension,
        runs: &runs,
    };
    emit(format, &report, |report| {
        render(report.extension, &tested, report.runs)
    });
    if !extension.is_clean() {
        return Err(uze_application::UzeError::LifecycleBlocked(format!(
            "check failed ({})",
            count(extension.errors.len(), "problem")
        )));
    }
    Ok(())
}

/// The locale a check binds lookups in: the one the workspace draws in
/// until it knows the operator's.
const LOCALE: &str = "en";

/// Binds each surface of `checked` to its source's fixture, under every
/// choice of its tabs, and adds a warning, placed in the view, for each
/// field the view reaches for that the fixture does not hold and each name
/// it gives an icon that none has, and for each form whose item it gives no
/// `id`. The one
/// analysis the check and the language server both add to what the
/// application found, so they say the same thing. Also warns of a header
/// whose row the data could leave empty.
pub(crate) fn bind_fixtures(checked: &mut CheckedExtension) {
    let Some(compiled) = checked.compiled.clone() else {
        return;
    };
    for (file, view) in &compiled.views {
        if let Some(span) = view.header_may_be_empty() {
            checked.warn_at(
                file,
                span.offset,
                "this header hides its title, and each of its nodes is drawn only at times: \
                 its row can stand empty"
                    .to_owned(),
            );
        }
    }
    for found in fixture_gaps(&compiled, &checked.fixtures, LOCALE) {
        let fixture = &found.fixture;
        let said = match &found.gap {
            Gap::Field(field) => format!("`{field}` is not in the fixture {fixture}"),
            Gap::Icon(name) => {
                format!("there is no icon `{name}`, which the fixture {fixture} names")
            }
            Gap::FormItemId => format!(
                "this form's item has no `id` in the fixture {fixture}: what is typed in it \
                 ends when any of the item changes"
            ),
            Gap::Link(why) => {
                format!("the fixture {fixture} gives no link here: {why}")
            }
            Gap::Page { action, why } => {
                checked.warnings.push(ExtensionDiagnostic::whole(
                    "extension.kdl",
                    format!("the fixture {fixture} gives `{action}` no page to open: {why}"),
                    None,
                ));
                continue;
            }
        };
        checked.warn_at(&found.view, found.span.offset, said);
    }
}

/// One script `--run` ran, and what came of it.
#[derive(Clone, Debug, serde::Serialize)]
struct Rehearsal {
    source: String,
    script: String,
    /// The checkout it was run against, as it was named.
    checkout: std::path::PathBuf,
    /// Whether it answered; a script that did not is also an error of its
    /// extension, said with why.
    answered: bool,
}

/// Runs every script source, and every program source where this machine
/// confines programs, of an extension that compiled against the
/// checkout `checkout` sits in, and takes what each answered as that
/// source's data in place of its fixture: what the views are bound to and
/// what a test draws unless it gives the source data of its own. A script
/// that fails, or that wants a checkout where there is none, is an error
/// of the extension, placed on its manifest; one that reads nothing
/// answers anywhere.
fn rehearse_scripts(
    app: &UzeApplication,
    extension: &mut CheckedExtension,
    checkout: &Path,
) -> Vec<Rehearsal> {
    let runner = ExtensionRunner::new();
    let mut rehearsals = Vec::new();
    let Some(compiled) = extension.compiled.clone() else {
        return rehearsals;
    };
    for source in &compiled.manifest.sources {
        let (script, program) = match &source.kind {
            SourceKind::Script(script) => (script.clone(), false),
            SourceKind::Run(program) => (program.program().to_owned(), true),
            SourceKind::Fixture(_)
            | SourceKind::Events(_)
            | SourceKind::Agents
            | SourceKind::Resident(_) => continue,
        };
        let script = &script;
        let Some(answer) = runner.rehearse(
            &app.extensions(),
            &extension.dir,
            &compiled.identity,
            &source.id,
            checkout,
        ) else {
            continue;
        };
        let failed = |why: String| {
            ExtensionDiagnostic::whole(
                script,
                format!("source `{}` did not answer: {why}", source.id),
                None,
            )
        };
        let answered = match answer {
            Answer::Answered { envelope, .. } => {
                let composed = source.output == uze_contract::Output::View;
                match composed
                    .then(|| {
                        uze_extensions::declared::validate_composed(
                            &envelope.data,
                            &compiled.manifest,
                        )
                    })
                    .transpose()
                {
                    Err(why) => {
                        extension
                            .errors
                            .push(failed(format!("its tree is refused: {why}")));
                        false
                    }
                    Ok(_) => {
                        extension.fixtures.insert(source.id.clone(), envelope.data);
                        true
                    }
                }
            }
            Answer::Failed { reason, .. } => {
                extension.errors.push(failed(reason));
                false
            }
            // A program a machine that confines none could not run is
            // not the extension's fault: its recorded answers stand in.
            Answer::Withheld { reason } if program => {
                extension.warnings.push(failed(reason));
                false
            }
            // Nor is where the check runs, for a program: it never ran,
            // and its recorded answers stand in as they do above.
            Answer::NotHere { reason } if program => {
                extension
                    .warnings
                    .push(failed(uze_application::needs_a_checkout(&reason)));
                false
            }
            // A script was asked to be run here, and nothing stands in
            // for its answer: passing would be a check that ran nothing.
            Answer::NotHere { reason } => {
                extension
                    .errors
                    .push(failed(uze_application::needs_a_checkout(&reason)));
                false
            }
            Answer::Withheld { reason } => {
                extension.errors.push(failed(reason));
                false
            }
        };
        rehearsals.push(Rehearsal {
            source: source.id.clone(),
            script: script.clone(),
            checkout: checkout.to_path_buf(),
            answered,
        });
    }
    rehearsals
}

fn render(
    extension: &CheckedExtension,
    tested: &uze::ui::extension_test::TestRun,
    runs: &[Rehearsal],
) -> String {
    // An extension's id is its directory's name and its diagnostics quote
    // its files: both are its author's, cleaned before a terminal.
    let id = Clean::label(&extension.id).into_string();
    let mut text = String::new();
    if extension.is_clean() {
        text.push_str(&format!(
            "{} extension {}\n",
            progress::success_icon(),
            progress::label(id)
        ));
    } else {
        text.push_str(&progress::report_section(&format!("extension {id}")));
    }
    for error in &extension.errors {
        let said = Clean::text(&error.to_string());
        text.push_str(&format!("{} {}\n", progress::error_icon(), said.as_str()));
    }
    for warning in &extension.warnings {
        let said = Clean::text(&warning.to_string());
        text.push_str(&format!("{} {}\n", progress::warning_icon(), said.as_str()));
    }
    for run in runs.iter().filter(|run| run.answered) {
        text.push_str(&format!(
            "{} {} answered `{}` {}\n",
            progress::success_icon(),
            Clean::label(&run.script).as_str(),
            Clean::label(&run.source).as_str(),
            progress::label(format!("in {}", progress::path(&run.checkout)))
        ));
    }
    for note in &tested.notes {
        let said = Clean::text(note);
        text.push_str(&format!("{}\n", progress::label(said.as_str())));
    }
    for written in &tested.written {
        text.push_str(&format!("{} wrote {written}\n", progress::success_icon()));
    }
    if tested.passed > 0 {
        text.push_str(&format!(
            "{} {} passed\n",
            progress::success_icon(),
            count(tested.passed, "test")
        ));
    }
    text
}
