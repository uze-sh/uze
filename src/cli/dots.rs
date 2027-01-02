//! `uze dots`: making, bringing and listing the dots of this machine, and
//! what `uze install` and `uze status` say in the directory of one.

use crate::*;
use progress::Change;
use uze_application::application::{
    CarriedFile, ClonesAuthority, DeclaredPluginHealth, DeclaredPlugins, DotsInstalled, DotsMade,
    DotsProject, DotsSummary, Moved, ProjectAdded, ProjectOutcome, ProjectPlace, ProjectPlaced,
    UnsharedWork,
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
            let added = with_spinner("Adding the project...", || {
                app.dots().add_project(&name, &what, &here, &AskingAPerson)
            })?;
            emit(format, &added, render_project_added);
            Ok(())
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
    )
    .or_else(|| installed.plugins.not_in_catalogue())
    {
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

fn render_project_added(added: &ProjectAdded) -> String {
    let project = &added.project;
    let (lines, outcome) = match &project.outcome {
        ProjectOutcome::Kept { clone } => (
            String::new(),
            format!(
                "{} {} is in {} already {}",
                progress::success_icon(),
                project.project,
                added.dots,
                progress::label(format!("· cloned at {}", progress::path(clone)))
            ),
        ),
        _ if added.declared => (
            placed_line(project),
            format!(
                "1 project in {} {}",
                added.dots,
                progress::label("· dots.yaml is changed and not committed")
            ),
        ),
        _ => (
            placed_line(project),
            format!(
                "1 project here {}",
                progress::label(format!("· {} declared it already", added.dots))
            ),
        ),
    };
    progress::change_report("dots project add", &lines, &outcome)
}

/// A project and what became of its clone.
fn placed_line(placed: &ProjectPlaced) -> String {
    let (kind, detail) = match &placed.outcome {
        ProjectOutcome::Cloned { clone } => (
            Change::Added,
            format!("cloned at {}", progress::path(clone)),
        ),
        ProjectOutcome::Kept { clone } | ProjectOutcome::Used { clone } => (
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
    let lacking = installed.plugins.lacking();
    if lacking > 0 {
        outcome.push(format!(
            "{} not installed",
            progress::count(lacking, "plugin")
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
    let label = widest(
        all.iter()
            .flat_map(|dots| &dots.projects)
            .map(|one| &one.project),
    );
    all.iter()
        .map(|dots| {
            let mut text = progress::report_title(&dots.dots, Some(&progress::path(&dots.path)));
            text.push_str(&standing(dots));
            text.push_str(&project_rows(&dots.projects, false, label));
            text
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `uze status` in the directory of a dots.
pub(crate) fn render_dots_status(dots: &DotsSummary) -> String {
    let mut text = progress::report_title(&dots.dots, Some(&progress::path(&dots.path)));
    text.push_str(&standing(dots));
    let plugins = dots.plugins.iter().map(|one| &one.plugin);
    let label = widest(plugins.chain(dots.projects.iter().map(|one| &one.project)));
    if !dots.plugins.is_empty() {
        let declared = DeclaredPlugins::Present {
            plugins: dots.plugins.clone(),
        };
        text.push('\n');
        text.push_str(&progress::report_section("Plugins"));
        text.push_str(&render_declared_plugins(
            &declared,
            &dots.held_differently,
            label,
        ));
    }
    if !dots.projects.is_empty() {
        text.push('\n');
        text.push_str(&progress::report_section("Projects"));
        text.push_str(&project_rows(&dots.projects, true, label));
    }
    if let Some(rules) = dots.rules.as_ref().filter(|rules| rules.is_about_any()) {
        text.push('\n');
        text.push_str(&render_status_rules(rules, &Default::default(), &[], 0));
    }
    let lacks = dots.plugins.iter().any(DeclaredPluginHealth::is_missing)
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

/// How wide the first column is for every list of one report to share it.
fn widest<'a>(names: impl Iterator<Item = &'a String>) -> usize {
    names.map(|name| progress::width(name)).max().unwrap_or(0)
}

fn project_rows(projects: &[DotsProject], remotes: bool, label: usize) -> String {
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
    format!("{}\n", progress::aligned_rows_from(rows, label))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uze_application::application::InstalledProject;

    /// The report as it is read, without the line that names this build.
    fn read(report: &str) -> String {
        let text = progress::unpainted(report);
        match text.split_once('\n') {
            Some((head, rest)) if head.starts_with("uze ") => rest.to_owned(),
            _ => text,
        }
    }

    fn placed(project: &str, outcome: ProjectOutcome) -> ProjectPlaced {
        ProjectPlaced {
            project: project.to_owned(),
            remote: format!("git@h:acme/{project}.git"),
            outcome,
        }
    }

    fn at(project: &str) -> PathBuf {
        PathBuf::from(format!("/src/{project}"))
    }

    fn summary(dots: &str, projects: &[(&str, ProjectPlace)]) -> DotsSummary {
        DotsSummary {
            dots: dots.to_owned(),
            path: PathBuf::from(format!("/dots/{dots}")),
            problem: None,
            plugins: Vec::new(),
            held_differently: Vec::new(),
            projects: projects
                .iter()
                .map(|(project, place)| DotsProject {
                    project: (*project).to_owned(),
                    remote: format!("git@h:acme/{project}.git"),
                    place: place.clone(),
                })
                .collect(),
            rules: None,
            unshared: UnsharedWork::default(),
        }
    }

    #[test]
    fn a_dots_made_is_read_with_how_to_declare_its_first_project() {
        let mut made = DotsMade {
            dots: "acme".to_owned(),
            path: PathBuf::from("/dots/acme"),
            project: None,
        };
        assert_eq!(
            read(&render_made(&made)),
            "
+ acme   /dots/acme

1 dots made · not committed; share it with Git
→ uze dots project add <git or directory> --dots acme
"
        );
        made.project = Some(placed("back", ProjectOutcome::Used { clone: at("back") }));
        assert_eq!(
            read(&render_made(&made)),
            "
+ acme   /dots/acme
+ back   the clone at /src/back, as it was

1 dots made · not committed; share it with Git
"
        );
    }

    #[test]
    fn a_project_added_is_read_as_what_happened() {
        let read_as = |declared, outcome| {
            read(&render_project_added(&ProjectAdded {
                dots: "acme".to_owned(),
                path: PathBuf::from("/dots/acme"),
                declared,
                project: placed("back", outcome),
            }))
        };
        let clone = at("back");
        let cloned = ProjectOutcome::Cloned {
            clone: clone.clone(),
        };
        assert_eq!(
            read_as(true, cloned.clone()),
            "
+ back   cloned at /src/back

1 project in acme · dots.yaml is changed and not committed
"
        );
        assert_eq!(
            read_as(false, cloned),
            "
+ back   cloned at /src/back

1 project here · acme declared it already
"
        );
        assert_eq!(
            read_as(false, ProjectOutcome::Kept { clone }),
            "
✓ back is in acme already · cloned at /src/back
"
        );
    }

    #[test]
    fn what_a_dots_installed_is_read_with_what_is_missing() {
        let installed = DotsInstalled {
            dots: "acme".to_owned(),
            path: PathBuf::from("/dots/acme"),
            plugins: InstalledProject {
                plugins: vec!["flow".to_owned()],
                updated: Vec::new(),
                revisions: Default::default(),
                already_installed: 0,
                skipped: Vec::new(),
                held_differently: Vec::new(),
                unread_files: Vec::new(),
                reconciled: false,
                undelivered: Vec::new(),
                rules: Vec::new(),
            },
            projects: vec![
                placed("back", ProjectOutcome::Cloned { clone: at("back") }),
                placed("site", ProjectOutcome::Kept { clone: at("site") }),
                placed(
                    "api",
                    ProjectOutcome::Missing {
                        reason: "it could not be cloned".to_owned(),
                        next: Some("uze dots list".to_owned()),
                    },
                ),
            ],
            carried: Some(vec![CarriedFile {
                file: ".vendor/settings.json".to_owned(),
                harnesses: vec!["One", "Other"],
            }]),
        };
        assert_eq!(
            read(&render_installed("dots add", &installed)),
            "
+ acme   /dots/acme
+ flow
+ back   cloned at /src/back
× api   it could not be cloned

1 plugin installed, 1 project here, 1 project missing

Agent configuration in this dots
  .vendor/settings.json   One, Other
nothing of it ran, and in the workspace no agent starts there until you agree
→ uze dots list
"
        );
    }

    #[test]
    fn every_dots_is_listed_with_its_projects_in_one_column() {
        assert_eq!(
            read(&render_list(&[])),
            "\
no dots on this machine
→ uze dots init <name>
→ uze dots add <git>
"
        );
        let all = [
            summary(
                "acme",
                &[
                    ("back", ProjectPlace::Cloned { clone: at("back") }),
                    ("site", ProjectPlace::NotCloned),
                ],
            ),
            DotsSummary {
                unshared: UnsharedWork {
                    uncommitted: true,
                    unpushed: 2,
                    unknown: None,
                },
                ..summary(
                    "billing",
                    &[("invoices", ProjectPlace::Gone { clone: at("old") })],
                )
            },
        ];
        assert_eq!(
            read(&render_list(&all)),
            "\
acme  /dots/acme
✓ everything is pushed
  back       ✓ /src/back
  site       ! not cloned

billing  /dots/billing
! changes not committed, 2 commits not pushed
  invoices   ! no longer at /src/old
"
        );
    }

    /// An install brings no extension about, so none is asked for over one.
    #[test]
    fn the_status_of_a_dots_asks_for_no_install_over_an_extension() {
        let dots = DotsSummary {
            plugins: vec![DeclaredPluginHealth {
                plugin: "board".to_owned(),
                package: "board@market".to_owned(),
                installed: false,
                not_a_plugin: Some("the workspace installs it".to_owned()),
            }],
            ..summary("acme", &[])
        };

        let said = read(&render_dots_status(&dots));

        assert!(said.contains("not a plugin"), "{said}");
        assert!(!said.contains("uze install"), "{said}");
    }

    #[test]
    fn the_status_of_a_dots_has_its_plugins_and_projects_in_one_column() {
        let clone = at("other");
        let dots = DotsSummary {
            plugins: vec![DeclaredPluginHealth {
                plugin: "architecture".to_owned(),
                package: "architecture@market".to_owned(),
                installed: false,
                not_a_plugin: None,
            }],
            ..summary(
                "acme",
                &[
                    ("back", ProjectPlace::Cloned { clone: at("back") }),
                    ("site", ProjectPlace::OtherRepository { clone }),
                ],
            )
        };
        assert_eq!(
            read(&render_dots_status(&dots)),
            "\
acme  /dots/acme
✓ everything is pushed

Plugins
  architecture   ! not installed

Projects
  back           ✓ /src/back                          git@h:acme/back.git
  site           ! /src/other is another repository   git@h:acme/site.git

→ uze install
"
        );
    }
}
