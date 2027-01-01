//! `uze dots`: making, bringing and listing the dots of this machine, and
//! what `uze install` and `uze status` say in the directory of one.

use crate::*;
use progress::Change;
use uze_application::application::{
    CarriedFile, ClonesAuthority, DeclaredPlugins, DotsInstalled, DotsMade, DotsProject,
    DotsSummary, Moved, ProjectOutcome, ProjectPlace, ProjectPlaced, UnsharedWork,
};

pub(crate) fn run_dots(app: &UzeApplication, action: DotsAction) -> Result<()> {
    match action {
        DotsAction::Init { name, format } => {
            let made = app.dots().init(&name, &cwd()?)?;
            emit(format, &made, render_made);
            Ok(())
        }
        DotsAction::Add {
            git,
            folder,
            name,
            trust,
            format,
        } => {
            let authority = trust_authority(trust, DeclaredBy::Dots);
            let brought = with_spinner("Bringing the dots...", || {
                app.dots().add(
                    &git,
                    name.as_deref(),
                    folder.as_deref(),
                    &AskingAPerson,
                    authority.as_ref(),
                )
            })?;
            report_installed(app, "dots add", &brought, format)
        }
        DotsAction::List { format } => {
            let all = app.dots().list()?;
            emit(format, &all, |all| render_list(all));
            Ok(())
        }
        DotsAction::Project {
            action: DotsProjectAction::Add { what, dots, format },
        } => {
            let here = cwd()?;
            let name = match dots {
                Some(name) => name,
                None => app
                    .dots()
                    .about(&here)?
                    .map_or_else(|| no_dots_named(app, &what), Ok)?,
            };
            let made = with_spinner("Adding the project...", || {
                app.dots().add_project(&name, &what, &here, &AskingAPerson)
            })?;
            emit(format, &made, render_project_added);
            match &made.project {
                Some(ProjectPlaced {
                    outcome: ProjectOutcome::Missing { reason, next },
                    ..
                }) => Err(uze_application::UzeError::Dots {
                    reason: reason.clone(),
                    next: next.clone(),
                }),
                _ => Ok(()),
            }
        }
    }
}

/// A usage error: which dots was meant is not guessed, even with one only.
fn no_dots_named(app: &UzeApplication, what: &str) -> Result<String> {
    let names = app.dots().names()?;
    let (reason, next) = match names.first() {
        None => (
            "this machine has no dots to declare it in".to_owned(),
            "uze dots init <name>".to_owned(),
        ),
        Some(first) => (
            format!(
                "no dots here, so name one with `--dots`: {}",
                names.join(", ")
            ),
            format!(
                "uze dots project add {} --dots {first}",
                uze_application::inert_line(&uze_platform::redact::redact(what))
            ),
        ),
    };
    progress::error(&reason, Some(&next));
    std::process::exit(2);
}

/// `uze install` in the directory of the dots `name`.
pub(crate) fn install_dots(
    app: &UzeApplication,
    name: &str,
    trust: bool,
    format: OutputFormat,
) -> Result<()> {
    let authority = trust_authority(trust, DeclaredBy::Dots);
    let installed = with_spinner("Installing what this dots declares...", || {
        app.dots().install(name, &AskingAPerson, authority.as_ref())
    })?;
    report_installed(app, "install", &installed, format)
}

fn report_installed(
    app: &UzeApplication,
    verb: &str,
    installed: &DotsInstalled,
    format: OutputFormat,
) -> Result<()> {
    emit(format, installed, |installed| {
        render_installed(verb, installed)
    });
    if matches!(format, OutputFormat::Text) {
        follow_up_on_installed(app, &installed.plugins);
    }
    if let Some(failure) = undelivered_failure(
        installed
            .plugins
            .undelivered
            .iter()
            .map(|(package, delivery)| (package.as_str(), delivery)),
    ) {
        return Err(failure);
    }
    if installed.is_incomplete() {
        EXIT_CODE.store(1, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(())
}

/// The person at the terminal, who knows where their clones are. Nobody
/// when this process has none, and then nothing is guessed.
struct AskingAPerson;

impl AskingAPerson {
    fn directory(question: &str) -> Option<PathBuf> {
        let typed = prompt::ask(question).filter(|typed| !typed.is_empty())?;
        if typed.starts_with('~') {
            return Some(uze_platform::home::expand(&typed));
        }
        std::path::absolute(typed).ok()
    }
}

impl ClonesAuthority for AskingAPerson {
    fn folder(&self, project: &str) -> Option<PathBuf> {
        if !prompt::interactive() {
            return None;
        }
        progress::uninterrupted(|| Self::directory(&format!("Folder to clone {project} in")))
    }

    fn moved(&self, project: &str, was: &Path) -> Moved {
        if !prompt::interactive() {
            return Moved::Unsaid;
        }
        let answers = [
            ("It moved", "say where it is now"),
            ("Clone it again", "what was there is gone"),
            ("Leave it", "nothing changes"),
        ]
        .map(|(label, hint)| prompt::Choice {
            label: label.to_owned(),
            hint: hint.to_owned(),
            selected: false,
        });
        progress::uninterrupted(|| {
            let question = format!("{project} is not at {} any more", progress::path(was));
            match prompt::select(&question, &answers) {
                Some(0) => Self::directory(&format!("Where is {project} now"))
                    .map_or(Moved::Unsaid, Moved::To),
                Some(1) => Moved::CloneAgain,
                _ => Moved::Unsaid,
            }
        })
    }

    fn second_clone(&self, project: &str, clone: &Path, holder: &str) -> Option<PathBuf> {
        if !prompt::interactive() {
            return None;
        }
        progress::uninterrupted(|| {
            let question = format!(
                "{} belongs to {holder}. Clone {project} again for this dots?",
                progress::path(clone)
            );
            (prompt::confirm(&question, true) == Some(true))
                .then(|| Self::directory(&format!("Folder to clone {project} in")))?
        })
    }
}

fn render_made(made: &DotsMade) -> String {
    let mut lines = progress::change(Change::Added, &made.dots, Some(&progress::path(&made.path)));
    if let Some(project) = &made.project {
        lines.push_str(&placed_line(project));
    }
    let mut text = progress::change_report(
        "dots init",
        &lines,
        &format!(
            "1 dots made {}",
            progress::label("· not committed; share it with Git")
        ),
    );
    if made.project.is_none() {
        text.push_str(&format!(
            "{}\n",
            progress::next_step(&format!(
                "uze dots project add <git or directory> --dots {}",
                made.dots
            ))
        ));
    }
    text
}

fn render_project_added(made: &DotsMade) -> String {
    let lines = made.project.as_ref().map(placed_line).unwrap_or_default();
    let outcome = match &made.project {
        Some(ProjectPlaced {
            outcome: ProjectOutcome::Missing { .. },
            ..
        }) => format!("declared in {}, and not cloned", made.dots),
        _ => format!(
            "1 project in {} {}",
            made.dots,
            progress::label("· dots.yaml is changed and not committed")
        ),
    };
    progress::change_report("dots project add", &lines, &outcome)
}

/// A project and what became of its clone.
fn placed_line(placed: &ProjectPlaced) -> String {
    let (kind, detail) = match &placed.outcome {
        ProjectOutcome::Kept { clone } => (Change::Added, progress::path(clone)),
        ProjectOutcome::Cloned { clone } => (
            Change::Added,
            format!("cloned at {}", progress::path(clone)),
        ),
        ProjectOutcome::Used { clone } => (
            Change::Added,
            format!("the clone at {}, as it was", progress::path(clone)),
        ),
        ProjectOutcome::Missing { reason, .. } => (Change::Failed, reason.clone()),
    };
    progress::change(kind, &placed.project, Some(&detail))
}

fn render_installed(verb: &str, installed: &DotsInstalled) -> String {
    let mut lines = String::new();
    if installed.carried.is_some() {
        lines.push_str(&progress::change(
            Change::Added,
            &installed.dots,
            Some(&progress::path(&installed.path)),
        ));
    }
    lines.push_str(&installed_plugins(&installed.plugins));
    let mut next = Vec::new();
    let (mut placed, mut missing) = (0, 0);
    for project in &installed.projects {
        match &project.outcome {
            ProjectOutcome::Kept { .. } => continue,
            ProjectOutcome::Missing { next: step, .. } => {
                missing += 1;
                next.extend(step.clone());
            }
            ProjectOutcome::Cloned { .. } | ProjectOutcome::Used { .. } => placed += 1,
        }
        lines.push_str(&placed_line(project));
    }
    let mut outcome = Vec::new();
    let plugins = installed_outcome(&installed.plugins);
    if let Some(plugins) = &plugins {
        outcome.push(plugins.clone());
    }
    if placed > 0 {
        outcome.push(format!("{} here", progress::count(placed, "project")));
    }
    if missing > 0 {
        outcome.push(format!("{} missing", progress::count(missing, "project")));
    }
    if !installed.plugins.skipped.is_empty() {
        outcome.push(format!(
            "{} not installed",
            progress::count(installed.plugins.skipped.len(), "plugin")
        ));
    }
    if outcome.is_empty() {
        outcome.push(format!("{} up to date", progress::success_icon()));
    }
    let mut text = progress::change_report(verb, &lines, &outcome.join(", "));
    if let Some(carried) = &installed.carried {
        text.push('\n');
        text.push_str(&render_carried(carried));
    }
    next.dedup();
    for step in next {
        text.push_str(&format!("{}\n", progress::next_step(&step)));
    }
    text
}

/// What a harness loads as its own configuration from the dots' directory.
fn render_carried(files: &[CarriedFile]) -> String {
    if files.is_empty() {
        return format!(
            "{}\n",
            progress::label("no agent configuration of its own in this dots")
        );
    }
    format!(
        "{}{}\n{}\n",
        progress::report_section("Agent configuration in this dots"),
        carried_rows(files),
        progress::label(
            "nothing of it ran, and in the workspace no agent starts there until you agree"
        )
    )
}

/// Each file with the harnesses that load it.
pub(crate) fn carried_rows(files: &[CarriedFile]) -> String {
    progress::aligned_rows(
        files
            .iter()
            .map(|carried| {
                vec![
                    uze_application::inert_line(&carried.file).into_owned(),
                    progress::label(carried.harnesses.join(", ")),
                ]
            })
            .collect(),
    )
}

fn render_list(all: &[DotsSummary]) -> String {
    if all.is_empty() {
        return format!(
            "no dots on this machine\n{}\n{}\n",
            progress::next_step("uze dots init <name>"),
            progress::next_step("uze dots add <git>")
        );
    }
    all.iter()
        .map(|dots| {
            let mut text = progress::report_title(&dots.dots, Some(&progress::path(&dots.path)));
            text.push_str(&standing(dots));
            text.push_str(&project_rows(&dots.projects, false));
            text
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `uze status` in the directory of a dots.
pub(crate) fn render_dots_status(dots: &DotsSummary) -> String {
    let mut text = progress::report_title(&dots.dots, Some(&progress::path(&dots.path)));
    text.push_str(&standing(dots));
    if !dots.plugins.is_empty() {
        let declared = DeclaredPlugins::Present {
            plugins: dots.plugins.clone(),
        };
        text.push('\n');
        text.push_str(&progress::report_section("Plugins"));
        text.push_str(&render_declared_plugins(
            &declared,
            &dots.held_differently,
            0,
        ));
    }
    if !dots.projects.is_empty() {
        text.push('\n');
        text.push_str(&progress::report_section("Projects"));
        text.push_str(&project_rows(&dots.projects, true));
    }
    let lacks = dots.plugins.iter().any(|plugin| !plugin.installed)
        || dots
            .projects
            .iter()
            .any(|project| !matches!(project.place, ProjectPlace::Cloned { .. }));
    if dots.problem.is_none() && lacks {
        text.push_str(&format!("\n{}\n", progress::next_step("uze install")));
    }
    text
}

/// What is wrong with a dots, and what of it nobody else has.
fn standing(dots: &DotsSummary) -> String {
    let attention = |what: &str| {
        format!(
            "{} {}\n",
            progress::warning_icon(),
            progress::warning_text(uze_application::inert(what))
        )
    };
    let mut text = dots.problem.as_deref().map(attention).unwrap_or_default();
    let UnsharedWork {
        uncommitted,
        unpushed,
        unknown,
    } = &dots.unshared;
    if let Some(why) = unknown {
        text.push_str(&attention(why));
    }
    let mut kept_here = Vec::new();
    if *uncommitted {
        kept_here.push("changes not committed".to_owned());
    }
    if *unpushed > 0 {
        kept_here.push(format!(
            "{} not pushed",
            progress::count(*unpushed, "commit")
        ));
    }
    if !kept_here.is_empty() {
        text.push_str(&attention(&kept_here.join(", ")));
    }
    if text.is_empty() {
        text = format!(
            "{} {}\n",
            progress::success_icon(),
            progress::label("everything is pushed")
        );
    }
    text
}

fn project_rows(projects: &[DotsProject], remotes: bool) -> String {
    let rows = projects
        .iter()
        .map(|project| {
            let attention =
                |what: String| format!("{} {}", progress::warning_icon(), progress::label(what));
            let place = match &project.place {
                ProjectPlace::Cloned { clone } => format!(
                    "{} {}",
                    progress::success_icon(),
                    progress::label(progress::path(clone))
                ),
                ProjectPlace::Gone { clone } => {
                    attention(format!("no longer at {}", progress::path(clone)))
                }
                ProjectPlace::OtherRepository { clone } => {
                    attention(format!("{} is another repository", progress::path(clone)))
                }
                ProjectPlace::NotCloned => attention("not cloned".to_owned()),
            };
            let mut row = vec![project.project.clone(), place];
            if remotes {
                row.push(progress::label(&project.remote));
            }
            row
        })
        .collect::<Vec<_>>();
    if rows.is_empty() {
        return String::new();
    }
    format!("{}\n", progress::aligned_rows(rows))
}
