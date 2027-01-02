//! TUI — background worker threads: every product operation runs here
//! against a short-lived application facade, then reports back over the
//! channel so the render loop never blocks.

use std::{
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc::Sender,
    thread,
    time::{Duration, Instant},
};

use uze_application::{
    Result, UzeApplication, UzeError, UzeHome,
    application::{
        ContextPlan, ContextReconciliationReport, InstallReport, MarketplaceRemovalReport,
        ProjectContextStatus, RemovePluginReport, UpdatePluginReport,
    },
};

use super::model::{
    Confirmation, MutationTicket, Overlay, RefreshData, Status, TrustedRetry, TuiModel,
};
use super::orchestrator::answered_or;
use super::tui_application;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TrustGrant {
    Ask,
    Granted,
}

/// What is done to an extension as a whole, whatever it asks to run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ExtensionVerb {
    /// From the marketplace the project at `recommended_by` declares, when
    /// one recommends it.
    Install {
        recommended_by: Option<PathBuf>,
    },
    Update,
    Remove,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Intent {
    None,
    Quit,
    /// Closes the modal — the same action that opened it, or the close
    /// mark on its title.
    CloseModal,
    /// Write the operator's keyboard to `keys.json`. The keymap is already
    /// in force when this is sent — the screen swapped it between frames,
    /// which is what lets a rebinding be felt immediately. This is only
    /// the part that has to survive the process.
    PersistKeymap,
    /// Draw in this theme from now on, here and in the CLI.
    SelectTheme(String),
    /// Draw every mark from this glyph set from now on. Independent of the
    /// theme in both directions — neither call reads the other's half.
    SelectGlyphSet(String),
    /// Ring the bell for these finished agent turns from now on, in the
    /// running workspace as much as on the next launch.
    SelectChime(uze_application::Chime),
    /// Offer this extension in the workspace, or stop offering it — in the
    /// running workspace as much as on the next launch.
    SwitchExtension {
        id: String,
        name: String,
        enabled: bool,
    },
    /// Consent to a declared extension, enable it in a project, or disable
    /// it there: the operator's answer in the Marketplace.
    ExtensionHere(super::model::ExtensionHere),
    /// Set one preference of an extension, built-in or declared.
    SetPreference {
        owner: crate::ui::model::PreferenceOwner,
        name: String,
        label: String,
        value: serde_json::Value,
    },
    /// Pin a declared extension's programs again, where they are now.
    ResolvePrograms {
        identity: uze_application::ExtensionIdentity,
        name: String,
    },
    /// Read the themes and the glyph sets the Settings screen chooses
    /// from. Sent on arriving there rather than per frame, so the list
    /// cannot change under the cursor between two frames.
    LoadSettings,
    Refresh,
    InspectPlugin(String),
    InspectMarketplacePlugin {
        name: String,
        marketplace: String,
    },
    Remove(String),
    Update(String, TrustGrant),
    Install {
        name: String,
        marketplace: String,
        grant: TrustGrant,
    },
    Setup(String),
    Extension(ExtensionVerb, uze_application::ExtensionIdentity),
    AddMarketplace(String),
    /// Read again what a marketplace offers.
    FetchMarketplace(String),
    /// Take a marketplace off the machine, and everything it delivered.
    RemoveMarketplace(String),
    /// Hand a URL to the reader's own browser (the plugin drawer's Source
    /// card). Not a product operation — nothing is read or written — but
    /// it spawns a process, which is not something the render thread
    /// should be doing.
    OpenLink(String),
    /// Type `command` into a new shell of the workspace, not run: what
    /// installs a requirement the machine lacks, which UZE never runs
    /// itself. The workspace answers it, so it never reaches a worker.
    TypeInShell(String),
    /// Read the notes of this release for the modal already open on it —
    /// off the render thread, since reading them may reach the network.
    ReadReleaseNotes(String),
    /// Collect what every harness carries, for the Overview: the last
    /// snapshot first, then the machine itself unless that one still
    /// stands or `force` says to look again. Stops when `cancel` is set.
    CollectMachineOverview {
        id: u64,
        cancel: super::machine::Cancel,
        force: bool,
    },
    ContextAnalyze(PathBuf),
    ContextApply(PathBuf),
    /// Install what the detected consumer workspace declares, through
    /// the exact same Application use case `uze install` invokes.
    InstallProjectEnvironment(PathBuf),
}

impl Intent {
    /// The name a trace shows for this intent.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Quit => "quit",
            Self::CloseModal => "close_modal",
            Self::PersistKeymap => "persist_keymap",
            Self::SelectGlyphSet(_) => "select_glyph_set",
            Self::SelectChime(_) => "select_chime",
            Self::SwitchExtension { .. } => "switch_extension",
            Self::ExtensionHere(_) => "extension_here",
            Self::ResolvePrograms { .. } => "resolve_programs",
            Self::SetPreference { .. } => "set_preference",
            Self::LoadSettings => "load_settings",
            Self::SelectTheme(_) => "select_theme",
            Self::Refresh => "refresh",
            Self::InspectPlugin(_) => "inspect_plugin",
            Self::InspectMarketplacePlugin { .. } => "inspect_marketplace_plugin",
            Self::Remove(_) => "remove",
            Self::Update(..) => "update",
            Self::Install { .. } => "install",
            Self::Setup(_) => "setup",
            Self::Extension(..) => "extension",
            Self::AddMarketplace(_) => "add_marketplace",
            Self::FetchMarketplace(_) => "fetch_marketplace",
            Self::RemoveMarketplace(_) => "remove_marketplace",
            Self::OpenLink(_) => "open_link",
            Self::TypeInShell(_) => "type_in_shell",
            Self::ReadReleaseNotes(_) => "read_release_notes",
            Self::CollectMachineOverview { .. } => "collect_machine_overview",
            Self::ContextAnalyze(_) => "context_analyze",
            Self::ContextApply(_) => "context_apply",
            Self::InstallProjectEnvironment(_) => "install_project_environment",
        }
    }
}

pub(crate) enum WorkerResult {
    Refreshed(std::result::Result<RefreshData, String>),
    /// A background pass that brought packages up to date, arriving after
    /// the screen already drew. Its own message because it reaches the
    /// network: chained ahead of the refresh, it would gate every screen on
    /// the slowest remote.
    AutoUpdated {
        applied: Vec<String>,
        data: std::result::Result<RefreshData, String>,
    },
    /// Each inspection carries the question it answers: the selection may
    /// have moved on by the time it lands, and an answer about a row the
    /// operator left is neither drawn nor reported.
    PluginInspected(
        Intent,
        std::result::Result<uze_application::application::PluginInspection, String>,
    ),
    MarketplaceInspected(
        Intent,
        std::result::Result<uze_application::application::MarketplacePluginDetail, String>,
    ),
    Mutated(
        MutationTicket,
        std::result::Result<(String, RefreshData), String>,
    ),
    TrustRequired {
        ticket: MutationTicket,
        plugin: String,
        detail: String,
        retry: TrustedRetry,
    },
    ContextAnalyzed(std::result::Result<(ProjectContextStatus, ContextPlan), String>),
    ContextApplied(
        MutationTicket,
        std::result::Result<(String, ContextReconciliationReport), String>,
    ),
    ReleaseNotesRead(String, Option<crate::self_update::ReleaseNotes>),
    /// One step of an Overview collection, by the collection's id.
    MachineOverview {
        id: u64,
        overview: Option<uze_application::machine_overview::MachineOverview>,
        collected_at: Option<std::time::SystemTime>,
        done: bool,
    },
    /// A link handed to a browser, and the opener that took it.
    LinkOpened {
        url: String,
        opener: Option<String>,
    },
}

pub(crate) fn dispatch(
    intent: Intent,
    home: &UzeHome,
    sender: &Sender<WorkerResult>,
    model: &mut TuiModel,
) {
    // Nothing is the commonest intent by a wide margin — it is what a tick
    // that resolved to no action answers — and it has nothing to dispatch,
    // clears no status and is worth no span: one around it is a record
    // that nothing happened, thousands of times an hour.
    if intent == Intent::None {
        return;
    }
    model.status_expires_at = None;
    // The key or click's span: every worker it starts captures this as its
    // parent, so a refresh's spans belong to the press that asked for it.
    let _span = tracing::info_span!("tui.intent", intent = intent.name()).entered();
    match intent {
        Intent::None | Intent::Quit | Intent::CloseModal | Intent::TypeInShell(_) => {}
        Intent::SelectTheme(id) => match select_theme(home, &id) {
            Ok(()) => {
                model.status = Status::Success(format!("Drawing in {id}"));
                load_settings(home, model);
            }
            Err(error) => model.status = Status::Error(error),
        },
        Intent::SelectGlyphSet(id) => match select_glyph_set(home, &id) {
            Ok(()) => {
                model.status = Status::Success(format!("Drawing with the {id} glyphs"));
                load_settings(home, model);
            }
            Err(error) => model.status = Status::Error(error),
        },
        Intent::SelectChime(chime) => match select_chime(home, chime) {
            Ok(()) => {
                model.status = Status::Success(crate::ui::chime::outcome(chime).to_owned());
                model.settings_chime = chime;
            }
            Err(error) => model.status = Status::Error(error),
        },
        Intent::SwitchExtension { id, name, enabled } => {
            match switch_extension(home, &id, enabled) {
                Ok(()) => {
                    model.status =
                        Status::Success(crate::ui::extension_switch::outcome(&name, enabled));
                    model.disabled_extensions = crate::ui::extension_switch::disabled();
                }
                Err(error) => model.status = Status::Error(error),
            }
        }
        Intent::ExtensionHere(here) => {
            if here.switch_on {
                let id = here.identity.to_string();
                if let Err(error) = switch_extension(home, &id, true) {
                    model.status = Status::Error(error);
                    return;
                }
                model.disabled_extensions = crate::ui::extension_switch::disabled();
            }
            let doing = if here.enable {
                format!("Enabling {}…", here.name)
            } else {
                format!("Disabling {}…", here.name)
            };
            spawn_mutation(Mutation::asked(model, doing, home, sender), move |app| {
                extension_here(app, &here)
            });
        }
        Intent::SetPreference {
            owner,
            name,
            label,
            value,
        } => {
            spawn_mutation(
                Mutation::asked(model, format!("Setting {label}…"), home, sender),
                move |app| {
                    match &owner {
                        crate::ui::model::PreferenceOwner::Declared(identity) => {
                            app.extensions().set_preference(identity, &name, value)?;
                        }
                        crate::ui::model::PreferenceOwner::Builtin(id) => {
                            let declared = builtin_declarations(id);
                            app.extensions()
                                .set_builtin_preference(id, &declared, &name, value)?;
                        }
                    }
                    // The workspace reads the preferences again once it
                    // looks again, and draws what reads them.
                    crate::ui::extension_switch::installed_changed();
                    Ok(format!("{label} is set"))
                },
            );
        }
        Intent::ResolvePrograms { identity, name } => {
            spawn_mutation(
                Mutation::asked(model, format!("Finding {name}'s programs…"), home, sender),
                move |app| resolve_programs(app, &identity, &name),
            );
        }
        Intent::LoadSettings => load_settings(home, model),
        Intent::PersistKeymap => persist_keymap(home, model),
        Intent::Refresh => {
            if model.maintenance_in_flight {
                return;
            }
            model.status = Status::Working("Refreshing environment…".to_owned());
            model.maintenance_in_flight = true;
            spawn_refresh(home.clone(), sender.clone(), model.context());
        }
        Intent::InspectPlugin(id) => inspect_plugin(id, home, sender, model),
        Intent::InspectMarketplacePlugin { name, marketplace } => {
            inspect_marketplace_plugin(name, marketplace, home, sender, model)
        }
        Intent::ReadReleaseNotes(version) => read_release_notes(version, home, sender),
        Intent::CollectMachineOverview { id, cancel, force } => {
            collect_machine_overview(id, cancel, force, home, sender)
        }
        Intent::OpenLink(url) => {
            let sender = sender.clone();
            open_link(url, move |url, opener| {
                let _ = sender.send(WorkerResult::LinkOpened { url, opener });
            });
        }
        Intent::Remove(id) => {
            spawn_mutation(
                Mutation::asked(model, format!("Removing {id}…"), home, sender),
                move |app| app.plugins().remove(&id).map(remove_message),
            );
        }
        Intent::Update(id, grant) => {
            let retry_id = id.clone();
            spawn_trust_sensitive(
                Mutation::asked(model, format!("Updating {id}…"), home, sender),
                grant,
                id.clone(),
                move |app, authority| app.plugins().update(&id, authority).map(update_message),
                TrustedRetry::Update(retry_id),
            );
        }
        Intent::Install {
            name,
            marketplace,
            grant,
        } => install(name, marketplace, grant, home, sender, model),
        Intent::Setup(harness) => set_up(harness, home, sender, model),
        Intent::AddMarketplace(source) => add_marketplace(source, home, sender, model),
        Intent::Extension(verb, identity) => {
            let doing = match verb {
                ExtensionVerb::Install { .. } => "Installing",
                ExtensionVerb::Update => "Updating",
                ExtensionVerb::Remove => "Removing",
            };
            spawn_mutation(
                Mutation::asked(model, format!("{doing} {identity}…"), home, sender),
                move |app| {
                    let extensions = app.extensions();
                    let done = match verb {
                        ExtensionVerb::Install { recommended_by } => match recommended_by {
                            Some(project) => extensions.install_recommended(&identity, &project),
                            None => extensions.install(&identity),
                        }
                        .map(|()| "Installed"),
                        ExtensionVerb::Update => extensions.update(&identity).map(|()| "Updated"),
                        ExtensionVerb::Remove => extensions.remove(&identity).map(|()| "Removed"),
                    }?;
                    // The workspace lists its extensions again once it
                    // looks again.
                    crate::ui::extension_switch::installed_changed();
                    Ok(format!("{done} {identity}"))
                },
            );
        }
        Intent::FetchMarketplace(name) => {
            spawn_mutation(
                Mutation::asked(model, format!("Fetching {name}…"), home, sender),
                move |app| {
                    app.marketplace().fetch(&name)?;
                    Ok(format!("Read what {name} offers now"))
                },
            );
        }
        Intent::RemoveMarketplace(name) => {
            spawn_mutation(
                Mutation::asked(model, format!("Removing marketplace {name}…"), home, sender),
                move |app| {
                    app.marketplace()
                        .remove(&name)
                        .map(marketplace_removal_message)
                },
            );
        }
        Intent::ContextAnalyze(root) => analyze_context(root, home, sender, model),
        Intent::InstallProjectEnvironment(root) => {
            install_project_environment(root, home, sender, model)
        }
        Intent::ContextApply(root) => apply_context(root, home, sender, model),
    }
}

fn persist_keymap(home: &UzeHome, model: &mut TuiModel) {
    let path = home.keymap_path();
    model.status = match keymap_to_save(&path) {
        Ok(file) => match write_keymap(&path, &file) {
            Ok(()) => Status::Success("Keyboard saved".to_owned()),
            Err(error) => Status::Error(format!("{}: {error}", path.display())),
        },
        Err(reason) => Status::Error(reason),
    };
}

/// What saving the keymap in force should write over `path`, or why
/// nothing may be: a file this build could not apply is still the
/// operator's text, and the keymap in force is then the built-in one, so
/// saving it would replace their file with a single rebind.
fn keymap_to_save(path: &std::path::Path) -> std::result::Result<uze_keys::KeymapFile, String> {
    let active = uze_keys::active();
    let written = match uze_keys::load::read(path) {
        Ok(Some(written)) => written,
        Ok(None) => return Ok(uze_keys::difference_from_default(&active)),
        Err(error) => return Err(format!("{}: {error}; fix it before saving", path.display())),
    };
    if uze_keys::load::resolve(&written).is_err() {
        return Err(format!(
            "{} has entries this build cannot apply; fix it before saving",
            path.display()
        ));
    }
    Ok(uze_keys::saved_over(&written, &active))
}

fn write_keymap(path: &std::path::Path, file: &uze_keys::KeymapFile) -> std::io::Result<()> {
    if file.is_empty() {
        // An operator who put everything back leaves no file
        // behind: the default is not a thing to be written down.
        return match std::fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let contents = serde_json::to_string_pretty(file).map_err(std::io::Error::other)?;
    uze_application::write_atomic_preserving(path, (contents + "\n").as_bytes())
        .map_err(std::io::Error::other)
}

fn inspect_plugin(id: String, home: &UzeHome, sender: &Sender<WorkerResult>, model: &mut TuiModel) {
    let asked = Intent::InspectPlugin(id.clone());
    model.inspection_in_flight = Some(asked.clone());
    let (home, sender) = (home.clone(), sender.clone());
    let parent = tracing::Span::current();
    thread::spawn(move || {
        let _span = tracing::info_span!(parent: &parent, "tui.worker").entered();
        let result = answered_or(
            || {
                tui_application(home)
                    .and_then(|app| app.plugins().inspect(&id))
                    .map_err(|error| error.to_string())
            },
            Err(format!("Inspecting {id} failed")),
        );
        let _ = sender.send(WorkerResult::PluginInspected(asked, result));
    });
}

fn inspect_marketplace_plugin(
    name: String,
    marketplace: String,
    home: &UzeHome,
    sender: &Sender<WorkerResult>,
    model: &mut TuiModel,
) {
    let asked = Intent::InspectMarketplacePlugin {
        name: name.clone(),
        marketplace: marketplace.clone(),
    };
    model.inspection_in_flight = Some(asked.clone());
    let (home, sender) = (home.clone(), sender.clone());
    let parent = tracing::Span::current();
    thread::spawn(move || {
        let _span = tracing::info_span!(parent: &parent, "tui.worker").entered();
        let result = answered_or(
            || {
                tui_application(home)
                    .and_then(|app| app.marketplace().inspect_plugin(&marketplace, &name))
                    .map_err(|error| error.to_string())
            },
            Err(format!("Inspecting {name} failed")),
        );
        let _ = sender.send(WorkerResult::MarketplaceInspected(asked, result));
    });
}

/// The Overview's collection: answers with the snapshot first so the
/// screen draws at once, then collects unless the snapshot still stands.
/// A panic answers "done" with nothing, so the screen never waits on it.
fn collect_machine_overview(
    id: u64,
    cancel: super::machine::Cancel,
    force: bool,
    home: &UzeHome,
    sender: &Sender<WorkerResult>,
) {
    let home = home.clone();
    let sender = sender.clone();
    let parent = tracing::Span::current();
    thread::spawn(move || {
        let _span = tracing::info_span!(parent: &parent, "tui.machine_overview").entered();
        let answer = |overview, collected_at, done| {
            let _ = sender.send(WorkerResult::MachineOverview {
                id,
                overview,
                collected_at,
                done,
            });
        };
        answered_or(
            || {
                let Ok(app) = tui_application(home.clone()) else {
                    return answer(None, None, true);
                };
                let snapshot = app.machine_overview_snapshot();
                let stands = snapshot.as_ref().is_some_and(|(_, at)| {
                    at.elapsed()
                        .is_ok_and(|age| age < super::machine::SYNC_EVERY)
                });
                if let Some((overview, at)) = snapshot {
                    answer(Some(overview), Some(at), stands && !force);
                }
                if stands && !force {
                    return;
                }
                let collected = app.collect_machine_overview(&cancel.0, |overview| {
                    answer(Some(overview.clone()), None, false)
                });
                answer(collected, Some(std::time::SystemTime::now()), true);
            },
            (),
        );
        let _ = sender.send(WorkerResult::MachineOverview {
            id,
            overview: None,
            collected_at: None,
            done: true,
        });
    });
}

fn read_release_notes(version: String, home: &UzeHome, sender: &Sender<WorkerResult>) {
    let (home, sender) = (home.clone(), sender.clone());
    let parent = tracing::Span::current();
    thread::spawn(move || {
        let _span = tracing::info_span!(parent: &parent, "tui.release_notes").entered();
        let notes = answered_or(|| crate::self_update::release_notes(&home, &version), None);
        let _ = sender.send(WorkerResult::ReleaseNotesRead(version, notes));
    });
}

fn set_up(harness: String, home: &UzeHome, sender: &Sender<WorkerResult>, model: &mut TuiModel) {
    spawn_mutation(
        Mutation::asked(model, format!("Setting up {harness}…"), home, sender),
        move |app| {
            app.setup(Some(&harness))
                .map(|results| {
                    results
                        .into_iter()
                        .find(|r| r.integration == harness)
                        .map_or_else(
                            || Ok(format!("{harness} setup attempted")),
                            |r| setup_outcome(&harness, &r),
                        )
                })
                .and_then(|outcome| outcome)
        },
    );
}

/// What one `uze setup` did, in one line: the version verified and the
/// action taken, or why a harness that is not ready is not, a failure as
/// the CLI reports it, so it is never shown in an outcome's colour.
fn setup_outcome(
    harness: &str,
    result: &uze_application::application::SetupResult,
) -> uze_application::Result<String> {
    if !result.configured {
        let reason = result
            .provisioning
            .reason
            .as_deref()
            .unwrap_or("executable was not verified");
        return Err(uze_application::UzeError::ProvisioningIncomplete(format!(
            "{harness}: {reason}"
        )));
    }
    // Where the executable sits off `PATH` is a terminal's concern: the
    // workspace launches a harness wherever setup found it.
    let action = match result.provisioning.action {
        uze_application::ProvisionAction::Install => "installed",
        uze_application::ProvisionAction::Update => "up to date",
        uze_application::ProvisionAction::None => "already set up",
    };
    let version = result.detection.version.as_deref().unwrap_or_default();
    Ok([harness, version, action]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" "))
}

fn add_marketplace(
    source: String,
    home: &UzeHome,
    sender: &Sender<WorkerResult>,
    model: &mut TuiModel,
) {
    spawn_mutation(
        Mutation::asked(
            model,
            format!("Adding marketplace from {source}…"),
            home,
            sender,
        ),
        move |app| {
            app.marketplace().register(&source).map(|registration| {
                let identity = &registration.identity;
                let reads = registration.reads();
                if registration.added {
                    format!("Added marketplace from {identity}. {reads}")
                } else {
                    format!("Marketplace from {identity} is already added. {reads}")
                }
            })
        },
    );
}

fn analyze_context(
    root: PathBuf,
    home: &UzeHome,
    sender: &Sender<WorkerResult>,
    model: &mut TuiModel,
) {
    model.status = Status::Working("Analyzing project context…".to_owned());
    let (home, sender) = (home.clone(), sender.clone());
    let parent = tracing::Span::current();
    thread::spawn(move || {
        let _span = tracing::info_span!(parent: &parent, "tui.worker").entered();
        let result = answered_or(
            || {
                tui_application(home)
                    .and_then(|app| {
                        let status = app.context().inspect(&root)?;
                        let plan = app.context().plan(&root)?;
                        Ok((status, plan))
                    })
                    .map_err(|error| error.to_string())
            },
            Err("Analyzing project context failed".to_owned()),
        );
        let _ = sender.send(WorkerResult::ContextAnalyzed(result));
    });
}

fn install_project_environment(
    root: PathBuf,
    home: &UzeHome,
    sender: &Sender<WorkerResult>,
    model: &mut TuiModel,
) {
    spawn_mutation(
        Mutation::asked(
            model,
            "Installing project environment…".to_owned(),
            home,
            sender,
        ),
        move |app| {
            // Same use case and same default (no trust flag) as the
            // CLI's `uze install`; the TUI adds no install logic.
            app.project()
                .install(&root, &uze_application::NoTrustAuthority)
                .and_then(|report| {
                    // Installed but not delivered everywhere is a failure
                    // to say, exactly as the CLI exits non-zero on it.
                    let missed: Vec<String> = report
                        .undelivered()
                        .map(|(plugin, delivery)| format!("{plugin} to {}", delivery.display_name))
                        .collect();
                    if missed.is_empty() {
                        report.not_in_catalogue().map_or(Ok(report), Err)
                    } else {
                        Err(uze_application::UzeError::DeliveryFailed(format!(
                            "installed, but not delivered: {}",
                            missed.join(", ")
                        )))
                    }
                })
                .map(|report| match report {
                    InstallReport::NoChanges => "Project environment already up to date".to_owned(),
                    InstallReport::NoProject => "No project here; nothing was declared".to_owned(),
                    InstallReport::Installed(done) => {
                        match (done.plugins.len() + done.updated.len(), done.reconciled) {
                            (0, true) => "Project context reconciled".to_owned(),
                            (0, false) => {
                                "Every declared plugin it could install is here".to_owned()
                            }
                            (count, _) => format!(
                                "Installed {count} plugin{}",
                                if count == 1 { "" } else { "s" }
                            ),
                        }
                    }
                })
        },
    );
}

fn apply_context(
    root: PathBuf,
    home: &UzeHome,
    sender: &Sender<WorkerResult>,
    model: &mut TuiModel,
) {
    let ticket = model.mutation_asked("Applying context reconciliation…".to_owned());
    let (home, sender) = (home.clone(), sender.clone());
    let parent = tracing::Span::current();
    in_mutation_lane(move || {
        let _span = tracing::info_span!(parent: &parent, "tui.worker").entered();
        let result = answered_or(
            || {
                tui_application(home)
                    .and_then(|app| app.context().reconcile(&root))
                    .map(|report| ("Context reconciled".to_owned(), report))
                    .map_err(|error| error.to_string())
            },
            Err("Applying context reconciliation failed".to_owned()),
        );
        let _ = sender.send(WorkerResult::ContextApplied(ticket, result));
    });
}

fn install(
    name: String,
    marketplace: String,
    grant: TrustGrant,
    home: &UzeHome,
    sender: &Sender<WorkerResult>,
    model: &mut TuiModel,
) {
    let retry_name = name.clone();
    let retry_marketplace = marketplace.clone();
    let spec = format!("{name}@{marketplace}");
    spawn_trust_sensitive(
        Mutation::asked(model, format!("Installing {name}…"), home, sender),
        grant,
        name,
        move |app, authority| {
            app.marketplace()
                .install_plugin(&spec, authority)
                .and_then(|report| {
                    let missed: Vec<&str> = report
                        .undelivered()
                        .map(|delivery| delivery.display_name.as_str())
                        .collect();
                    if missed.is_empty() {
                        return Ok(format!("Installed {}", report.plugin.id));
                    }
                    Err(uze_application::UzeError::DeliveryFailed(format!(
                        "{} installed, but not delivered to {}",
                        report.plugin.id,
                        missed.join(", ")
                    )))
                })
        },
        TrustedRetry::Install {
            name: retry_name,
            marketplace: retry_marketplace,
        },
    );
}

/// What the screens are about: the directory the machine is read for, and
/// where the agent they were opened over stands.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Context {
    pub(crate) root: PathBuf,
    /// Its own directory, since two agents of one place may stand in
    /// different checkouts. `None` over no agent, where there is no place
    /// to enable an extension in.
    pub(crate) agent_at: Option<PathBuf>,
}

pub(crate) fn spawn_refresh(home: UzeHome, sender: Sender<WorkerResult>, context: Context) {
    let parent = tracing::Span::current();
    thread::spawn(move || {
        let _span = tracing::info_span!(parent: &parent, "tui.refresh").entered();
        let result = answered_refresh(home, &context);
        let _ = sender.send(WorkerResult::Refreshed(result));
    });
}

/// The one-time startup path, run in the background so the terminal takes
/// over instantly instead of sitting blank while default plugins are
/// seeded. Before this moved here, `main` ran `ensure_default_plugins`
/// synchronously — several harness-detection subprocess spawns — *before*
/// the alternate screen was even entered, so the terminal appeared frozen
/// for that whole stretch.
///
/// Started once per session by [`super::management::ManagementMemory::warming`],
/// at launch rather than on the first opening of the management modal:
/// bootstrap and refresh share one worker, so the one answer it composes
/// is normally waiting by the time that screen is asked for. Every
/// subsequent refresh (`Intent::Refresh`) goes through `spawn_refresh` and
/// is coalesced while a worker is in flight.
pub(crate) fn spawn_startup(home: UzeHome, sender: Sender<WorkerResult>, context: Context) {
    let parent = tracing::Span::current();
    thread::spawn(move || {
        let _span = tracing::info_span!(parent: &parent, "tui.startup").entered();
        answered_or(
            || {
                if let Ok(app) = tui_application(home.clone()) {
                    let _ = app.ensure_default_plugins();
                }
            },
            (),
        );
        // The screen's own data goes first and on its own. Bringing
        // packages up to date reaches a remote, and chaining it ahead of
        // this made every screen wait on the slowest one — which is the
        // opposite of what a background pass is for.
        let refreshed = answered_refresh(home.clone(), &context);
        let _ = sender.send(WorkerResult::Refreshed(refreshed));

        // Opening uze is the explicit, interactive act the CLI's read-only
        // dispatch path deliberately isn't, so this is where a pending
        // update gets applied instead of only reported. Anything it cannot
        // settle alone — a revision asking to execute something new,
        // managed state it refuses to disturb — stays reported, and the
        // `u` action with its trust dialog is still the way through.
        let applied: Vec<String> = answered_or(
            || {
                let Ok(app) = tui_application(home.clone()) else {
                    return Vec::new();
                };
                let outcomes = app.plugins().catch_up();
                let applied = outcomes
                    .iter()
                    .filter(|outcome| outcome.applied)
                    .map(|outcome| outcome.plugin.clone())
                    .collect();
                super::plugin_updates::tell(outcomes);
                applied
            },
            Vec::new(),
        );
        if applied.is_empty() {
            return;
        }
        // Only when something actually moved: a second refresh nothing
        // asked for is a screen that flickers for no reason.
        let data = answered_refresh(home, &context);
        let _ = sender.send(WorkerResult::AutoUpdated { applied, data });
    });
}

/// A refresh that always answers: a worker that panicked without sending
/// leaves its screen's spinner up and every later refresh coalesced behind
/// it for the rest of the session.
fn answered_refresh(home: UzeHome, context: &Context) -> std::result::Result<RefreshData, String> {
    let revision = super::extension_switch::installed_revision();
    answered_or(
        || {
            load_refresh_data(home, context)
                .map(|data| RefreshData {
                    installed_revision: revision,
                    ..data
                })
                .map_err(|error| error.to_string())
        },
        Err("Refreshing failed".to_owned()),
    )
}

/// What the built-in `id` declares it lets the operator set.
fn builtin_declarations(id: &str) -> Vec<uze_contract::PreferenceDecl> {
    uze_extensions::registry::ExtensionRegistry::builtin()
        .get(id)
        .map(|builtin| builtin.preferences())
        .unwrap_or_default()
}

fn load_refresh_data(home: UzeHome, context: &Context) -> Result<RefreshData> {
    let app = tui_application(home)?;
    let snapshot = app.machine_snapshot(&context.root)?;
    let here = context
        .agent_at
        .as_deref()
        .and_then(|directory| app.extensions().place_here(directory));
    let mut plugins = snapshot.plugins;
    // Official plugins always lead the list — a stable sort keeps every
    // other ordering (whatever `list_plugins` returns) untouched within
    // each of the two groups.
    plugins.sort_by_key(|plugin| !plugin.source.starts_with("embedded:"));
    let recommended = here
        .as_ref()
        .map(|here| app.extensions().recommended(&here.root))
        .unwrap_or_default();
    Ok(RefreshData {
        read_for: context.clone(),
        installed_revision: 0,
        plugins,
        doctor: Some(snapshot.doctor),
        marketplace_plugins: snapshot.marketplace_plugins,
        marketplaces: snapshot.marketplaces,
        marketplace_extensions: app.extensions().summaries(&recommended.extensions)?,
        extension_standings: app.extensions().reports(here.as_ref()),
        recommended,
        extension_project: here.map(|here| here.root),
        builtin_preferences: uze_extensions::registry::ExtensionRegistry::builtin()
            .all()
            .iter()
            .map(|builtin| {
                let rows = app
                    .extensions()
                    .builtin_preference_rows(builtin.id, &builtin.preferences());
                (builtin.id.to_owned(), rows)
            })
            .filter(|(_, rows)| !rows.is_empty())
            .collect(),
        context_status: snapshot.context_status,
        workspace: snapshot.workspace,
        // Only `spawn_startup` ever fills this in; an ordinary refresh
        // reports no auto-updates rather than re-raising old badges.
        auto_updated: Vec::new(),
    })
}

/// Runs `job` after every mutation already asked of this process.
///
/// UZE's mutation lock admits one writer and refuses a second rather than
/// queueing it, which is right between two processes and wrong inside this
/// one: a person who sets up two harnesses in a row asked for both. So the
/// client's own mutations take turns on one thread, and the lock is left to
/// say what it is for, another process writing.
fn in_mutation_lane(job: impl FnOnce() + Send + 'static) {
    type Job = Box<dyn FnOnce() + Send>;
    static LANE: std::sync::OnceLock<Sender<Job>> = std::sync::OnceLock::new();
    let lane = LANE.get_or_init(|| {
        let (sender, jobs) = std::sync::mpsc::channel::<Job>();
        // A job that panics answers nothing, but must not take the lane
        // with it: every mutation after it would wait forever.
        thread::spawn(move || {
            for job in jobs {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
            }
        });
        sender
    });
    let _ = lane.send(Box::new(job));
}

/// A mutation asked for and the reach its work needs: what it answers
/// with goes back on `sender`, under its `ticket`.
struct Mutation {
    ticket: MutationTicket,
    home: UzeHome,
    sender: Sender<WorkerResult>,
    context: Context,
}

impl Mutation {
    /// Asks for a mutation doing `doing`: the line says so at once, and
    /// the ticket it is answered under is made here, with it.
    fn asked(
        model: &mut TuiModel,
        doing: String,
        home: &UzeHome,
        sender: &Sender<WorkerResult>,
    ) -> Self {
        Self {
            ticket: model.mutation_asked(doing),
            home: home.clone(),
            sender: sender.clone(),
            context: model.context(),
        }
    }
}

fn spawn_mutation(
    Mutation {
        ticket,
        home,
        sender,
        context,
    }: Mutation,
    operation: impl FnOnce(&UzeApplication) -> Result<String> + Send + 'static,
) {
    let parent = tracing::Span::current();
    in_mutation_lane(move || {
        let _span = tracing::info_span!(parent: &parent, "tui.mutation").entered();
        let result = answered_or(
            || {
                tui_application(home.clone())
                    .and_then(|app| {
                        let message = operation(&app)?;
                        // Read after the operation, which may itself have
                        // moved the revision: unstamped, what it changed
                        // reads as older than the screen and is dropped.
                        let revision = super::extension_switch::installed_revision();
                        let data = load_refresh_data(home, &context)?;
                        Ok((
                            message,
                            RefreshData {
                                installed_revision: revision,
                                ..data
                            },
                        ))
                    })
                    .map_err(|error| error.to_string())
            },
            Err("The operation failed".to_owned()),
        );
        let _ = sender.send(WorkerResult::Mutated(ticket, result));
    });
}

/// Like `spawn_mutation`, but the operation is one that can cross the trust
/// boundary. With `TrustGrant::Ask` it runs non-interactively
/// (`NoTrustAuthority`) and, on `TRUST_REQUIRED`, surfaces a dialog rather
/// than failing silently or granting on the operator's behalf.
/// `TrustGrant::Granted` is only ever reached by that dialog's own explicit
/// confirmation re-dispatching the same action.
fn spawn_trust_sensitive(
    Mutation {
        ticket,
        home,
        sender,
        context,
    }: Mutation,
    grant: TrustGrant,
    package_hint: String,
    operation: impl FnOnce(&UzeApplication, &dyn uze_application::TrustAuthority) -> Result<String>
    + Send
    + 'static,
    retry: TrustedRetry,
) {
    let parent = tracing::Span::current();
    in_mutation_lane(move || {
        let _span = tracing::info_span!(parent: &parent, "tui.trust_sensitive").entered();
        let outcome = answered_or(
            || {
                Some(tui_application(home.clone()).and_then(|app| match grant {
                    TrustGrant::Ask => operation(&app, &uze_application::NoTrustAuthority),
                    TrustGrant::Granted => operation(&app, &uze_application::AlwaysTrust),
                }))
            },
            None,
        );
        let Some(outcome) = outcome else {
            let _ = sender.send(WorkerResult::Mutated(
                ticket,
                Err("The operation failed".to_owned()),
            ));
            return;
        };
        match outcome {
            Ok(message) => {
                let _ = sender.send(WorkerResult::Mutated(
                    ticket,
                    answered_refresh(home, &context).map(|data| (message, data)),
                ));
            }
            Err(UzeError::TrustRequired { package, detail }) => {
                let _ = sender.send(WorkerResult::TrustRequired {
                    ticket,
                    plugin: if package.is_empty() {
                        package_hint
                    } else {
                        package
                    },
                    detail,
                    retry,
                });
            }
            Err(error) => {
                let _ = sender.send(WorkerResult::Mutated(ticket, Err(error.to_string())));
            }
        }
    });
}

/// Answers whether anything arrived.
pub(crate) fn drain_worker_results(
    model: &mut TuiModel,
    receiver: &std::sync::mpsc::Receiver<WorkerResult>,
) -> bool {
    let mut arrived = false;
    while let Ok(result) = receiver.try_recv() {
        arrived = true;
        match result {
            WorkerResult::MachineOverview {
                id,
                overview,
                collected_at,
                done,
            } => {
                model
                    .remembered
                    .machine
                    .absorb(id, overview, collected_at, done);
            }
            WorkerResult::ReleaseNotesRead(version, notes) => {
                if let Overlay::ReleaseNotes(modal) = &mut model.overlay {
                    modal.absorb(&version, notes);
                }
            }
            WorkerResult::LinkOpened { url, opener } => {
                model.status = match opener {
                    // Present tense on purpose: the opener took the
                    // address, which is all that can be known without
                    // waiting on it.
                    Some(opener) => Status::Success(format!("Opening {url} via {opener}")),
                    // The address is already on screen beside the glyph
                    // that was clicked, so a failure here costs the reader
                    // a copy-paste, not the link.
                    None => Status::Error(format!("No browser to open {url} with")),
                };
            }
            // A pass that moved something, arriving after the screen drew.
            // Carried into the same `refreshed` path so the rows and the
            // badge come from one answer rather than two.
            WorkerResult::AutoUpdated { applied, data } => match data {
                // Announced by the workspace, which is in front whether or
                // not this modal is (`plugin_updates`); here it is the
                // badge on the plugin's row.
                Ok(data) => model.refreshed(RefreshData {
                    auto_updated: applied,
                    ..data
                }),
                // The update happened; only re-reading the machine failed.
                // Saying so is better than a silent screen that is now one
                // refresh behind what is on disk.
                Err(error) => {
                    model.status =
                        Status::Error(format!("Updated, but could not refresh: {error}"));
                    model.status_expires_at = Some(Instant::now() + Duration::from_secs(5));
                }
            },
            WorkerResult::Refreshed(Ok(data)) => {
                let repaired = data
                    .doctor
                    .as_ref()
                    .map(|doctor| doctor.maintenance.repaired_count())
                    .unwrap_or_default();
                // The answer about this opening is still to come when this
                // one is about another place.
                model.maintenance_in_flight &= data.read_for != model.context();
                model.refreshed(data);
                if repaired > 0 {
                    model.status = Status::Success(format!(
                        "Synchronized {repaired} attachment{}",
                        if repaired == 1 { "" } else { "s" }
                    ));
                }
            }
            // The operator moved on before this landed. Were it absorbed, it
            // would displace the detail of the row they are on and have the
            // per-frame check ask for that one again; were it a failure, it
            // would report an error about a row nobody is looking at.
            WorkerResult::PluginInspected(asked, _)
            | WorkerResult::MarketplaceInspected(asked, _)
                if model.plugin_inspect_intent() != asked =>
            {
                if model.inspection_in_flight.as_ref() == Some(&asked) {
                    model.inspection_in_flight = None;
                }
            }
            WorkerResult::PluginInspected(_, Ok(inspection)) => {
                model.plugin_resources.insert(
                    inspection.plugin.id.clone(),
                    inspection.capabilities.clone(),
                );
                model.plugin_detail = Some(inspection);
                model.inspection_in_flight = None;
            }
            WorkerResult::MarketplaceInspected(_, Ok(detail)) => {
                model.plugin_resources.insert(
                    model.marketplace_plugin_id(&detail.summary),
                    detail.capabilities.clone(),
                );
                model.marketplace_detail = Some(detail);
                model.inspection_in_flight = None;
            }
            WorkerResult::Mutated(ticket, Ok((message, data))) => {
                crate::ui::extension_switch::installed_changed();
                model.refreshed(data);
                // What was inspected before the change describes a plugin
                // that no longer stands as it did; the drawer asks again.
                model.plugin_detail = None;
                model.marketplace_detail = None;
                model.inspection_in_flight = None;
                model.mutation_answered(ticket, Status::Success(message));
            }
            WorkerResult::TrustRequired {
                ticket,
                plugin,
                detail,
                retry,
            } => {
                model.overlay = Overlay::Confirm {
                    kind: Confirmation::Trust {
                        plugin,
                        detail,
                        retry,
                    },
                    focus: None,
                };
                model.mutation_answered(ticket, Status::Idle);
            }
            WorkerResult::ContextAnalyzed(Ok((status, plan))) => {
                model.remembered.context_status = Some(status);
                model.remembered.context_plan = Some(plan);
                model.status = Status::Idle;
            }
            WorkerResult::ContextApplied(ticket, Ok((message, report))) => {
                model.mutation_answered(ticket, context_applied(message, &report));
            }
            WorkerResult::Refreshed(Err(error)) => {
                model.maintenance_in_flight = false;
                model.status = Status::Error(error);
            }
            // A failed inspection stays failed until the selection moves:
            // clearing the in-flight marker here would have the per-frame
            // check retry it forever, error after error.
            //
            // Not said over work in flight: an install or a removal changes
            // the very thing a read of it was asking about, so a read that
            // failed meanwhile is that work's consequence, not a fault — and
            // the line it would take is the one saying the work is running.
            WorkerResult::PluginInspected(_, Err(error))
            | WorkerResult::MarketplaceInspected(_, Err(error)) => {
                if !matches!(model.status, Status::Working(_)) {
                    model.status = Status::Error(error);
                }
            }
            WorkerResult::Mutated(ticket, Err(error))
            | WorkerResult::ContextApplied(ticket, Err(error)) => {
                model.mutation_answered(ticket, Status::Error(error));
            }
            WorkerResult::ContextAnalyzed(Err(error)) => model.status = Status::Error(error),
        }
    }
    arrived
}

/// How a reconciliation went: a region an earlier release wrote that it
/// left in place is named, since the pass still finishing would otherwise
/// read as everything having been taken out.
fn context_applied(message: String, report: &ContextReconciliationReport) -> Status {
    let problems: Vec<String> = report
        .leftover_regions
        .iter()
        .flat_map(|regions| {
            regions
                .kept
                .iter()
                .map(|(region, reason)| format!("{region} not removed: {reason}"))
                .chain(
                    regions
                        .bridges
                        .iter()
                        .filter_map(|bridge| match &bridge.fate {
                            uze_application::application::BridgeFate::Kept(reason) => Some(
                                format!("{} bridge not removed: {reason}", bridge.file.display()),
                            ),
                            _ => None,
                        }),
                )
        })
        .collect();
    if problems.is_empty() {
        Status::Success(message)
    } else {
        Status::Error(format!("{message} except {}", problems.join(" · ")))
    }
}

fn remove_message(report: RemovePluginReport) -> String {
    match report {
        RemovePluginReport::Removed { plugin, .. } => format!("Removed {plugin}"),
        RemovePluginReport::AlreadyAbsent { plugin } => {
            format!("No UZE state remains for {plugin}")
        }
        RemovePluginReport::Blocked { report, .. } => {
            format!(
                "{} changed outside UZE; managed state was preserved{}",
                report.package_id,
                what_blocked(&report)
            )
        }
    }
}

/// A marketplace that could not be emptied stays registered, so the
/// message says which case this was rather than claiming it is gone.
fn marketplace_removal_message(report: MarketplaceRemovalReport) -> String {
    if report.record_removed {
        return format!("Removed marketplace {}", report.marketplace);
    }
    let blocked = report
        .blocked
        .iter()
        .map(|package| package.package.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{} is still registered: {blocked} changed outside UZE and was left in place",
        report.marketplace
    )
}

fn update_message(report: UpdatePluginReport) -> String {
    match report {
        UpdatePluginReport::Updated { plugin, .. } => format!("Updated {}", plugin.id),
        UpdatePluginReport::Blocked { report, .. } => {
            format!(
                "{} update blocked; managed state was preserved{}",
                report.package_id,
                what_blocked(&report)
            )
        }
    }
}

/// The first receipt that stood in the way, and why: "blocked" alone
/// leaves the operator nothing to act on.
fn what_blocked(report: &uze_application::ReconciliationReport) -> String {
    if let Some(error) = &report.ledger_error {
        return format!(": {error}");
    }
    report
        .receipts
        .iter()
        .find(|receipt| {
            !matches!(
                receipt.inspection.state,
                uze_application::AttachmentState::Matched
                    | uze_application::AttachmentState::Missing
            )
        })
        .map(|receipt| {
            format!(
                ": {} ({})",
                receipt.inspection.reason, receipt.receipt.integration
            )
        })
        .unwrap_or_default()
}

/// Hands `url` to the reader's browser on a thread of its own, and tells
/// `answered` which opener took it. Finding one spawns processes, which
/// the thread drawing the frame never waits on.
pub(crate) fn open_link(
    url: String,
    answered: impl FnOnce(String, Option<String>) + Send + 'static,
) {
    let parent = tracing::Span::current();
    let open = opener_of(&url);
    thread::spawn(move || {
        let _span = tracing::info_span!(parent: &parent, "tui.open_url").entered();
        let opener = answered_or(|| open(&url), None);
        answered(url, opener);
    });
}

/// What opens `url`, and answers with the name of what took it.
type Opener = fn(&str) -> Option<String>;

#[cfg(not(test))]
fn opener_of(_url: &str) -> Opener {
    open_in_browser
}

/// Under test a link is written down by the thread that asked for it, and
/// nothing on the machine opens.
#[cfg(test)]
fn opener_of(url: &str) -> Opener {
    opened::ask(url);
    |url| is_web_address(url).then(|| "a test".to_owned())
}

/// The links a test asked to open.
#[cfg(test)]
pub(crate) mod opened {
    use std::cell::RefCell;

    thread_local! {
        static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    pub(super) fn ask(url: &str) {
        ASKED.with_borrow_mut(|asked| asked.push(url.to_owned()));
    }

    /// Every one this thread asked for since it was last read.
    pub(crate) fn taken() -> Vec<String> {
        ASKED.take()
    }
}

/// Hands `url` to whatever this machine opens links with, and answers with
/// the name of the opener that accepted it.
///
/// Ordered by how directly each one speaks for the user: `$BROWSER` is
/// what they set themselves, `xdg-open` is what the desktop answers with,
/// `sensible-browser` is Debian's fallback, and `explorer.exe` answers on
/// WSL — where `xdg-open` is installed as somebody else's dependency,
/// accepts the address and exits 4 without opening a thing.
///
/// `wslview` is deliberately absent: it is the tool that case calls for,
/// but its project (`wslutilities/wslu`) was archived in March 2025, and
/// it only shells out to the Windows interop this list now reaches
/// directly. Anyone still running it names it in `$BROWSER`, which is
/// honoured ahead of everything here.
///
/// Every stream is closed: the alternate screen belongs to ratatui, and a
/// browser's startup chatter written into it lands in the middle of the
/// frame.
fn open_in_browser(url: &str) -> Option<String> {
    // A marketplace author writes the homepage, and an opener handed a
    // `file:` path or a custom scheme would launch whatever the desktop
    // associates with it.
    if !is_web_address(url) {
        return None;
    }
    if cfg!(test) {
        panic!("a test reached the machine's own browser with {url}: links go through `open_link`");
    }
    // `$BROWSER` is a colon-separated list, and an entry may carry the URL
    // in a `%s` placeholder rather than as a trailing argument.
    let configured = std::env::var("BROWSER").unwrap_or_default();
    let preferred: Vec<&str> = configured.split(':').filter(|e| !e.is_empty()).collect();
    // `open` first, and only on macOS: it is the one opener there, and the
    // three below are all absent — so every link the workspace offered on a
    // Mac died as "no browser to open it with" unless the operator had set
    // `$BROWSER`. Written when Linux was the only reader, and found by
    // asking a second platform.
    let native = uze_platform::desktop::URL_OPENERS;
    let openers: Vec<&str> = preferred
        .into_iter()
        .chain(native.iter().copied())
        .collect();
    for (index, opener) in openers.iter().enumerate() {
        let last = index + 1 == openers.len();
        let mut words = opener.split_whitespace();
        let Some(program) = words.next() else {
            continue;
        };
        let mut command = Command::new(program);
        let mut placed = false;
        for word in words {
            command.arg(word.replace("%s", url));
            placed |= word.contains("%s");
        }
        if !placed {
            command.arg(url);
        }
        let spawned = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = spawned else {
            continue;
        };
        // A launcher hands the URL over and exits at once, so its status is
        // the one way to tell `xdg-open` declining under WSL from it
        // succeeding. The last opener is taken at its word whatever it
        // exits with: `explorer.exe` exits 1 after opening the page.
        match launcher_declined(&mut child) {
            Some(true) if !last => continue,
            Some(_) => {}
            // Still running: a browser started in the foreground. Reap it
            // off-thread rather than leave a zombie for as long as the TUI
            // runs.
            None => {
                thread::spawn(move || {
                    let _ = child.wait();
                });
            }
        }
        return Some(program.to_owned());
    }
    None
}

/// Whether a launcher exited without success, or `None` while it is still
/// running after the moment a launcher takes to hand an address over.
fn launcher_declined(child: &mut std::process::Child) -> Option<bool> {
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(status)) => return Some(!status.success()),
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(_) => return Some(true),
        }
    }
    None
}

fn is_web_address(url: &str) -> bool {
    ["http://", "https://"].iter().any(|scheme| {
        url.get(..scheme.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(scheme))
    })
}

/// Puts a theme in force and records it, so the next frame — and the next
/// `uze` command — are drawn in it. No session, pane or agent is touched:
/// changing what UZE looks like is not an event in the work it is hosting.
/// Records the glyph set and puts the re-resolved stack in force.
///
/// Resolved against whichever theme is active — including none, which
/// resolves the default — because the set is a layer beneath the theme
/// rather than a theme of its own.
fn select_glyph_set(home: &UzeHome, id: &str) -> std::result::Result<(), String> {
    let application = tui_application(home.clone()).map_err(|error| error.to_string())?;
    application
        .themes()
        .select_glyphs(id)
        .map_err(|error| error.to_string())?;
    crate::theme::redraw_active(&application, home).map_err(|error| error.to_string())
}

/// What a theme card shows of a palette: the accent it leads with, then
/// the four states that carry meaning, then the brightest text. Six is what
/// a card has room for, and these six are the ones a theme is actually
/// judged on — a row of surfaces would be six shades of the same near-black.
const SWATCHES: &[uze_theme::Token] = &[
    uze_theme::Token::Accent,
    uze_theme::Token::StateSuccess,
    uze_theme::Token::StateWarning,
    uze_theme::Token::StateDanger,
    uze_theme::Token::StateInfo,
    uze_theme::Token::TextBright,
];

/// Reads both lists the Settings screen chooses from.
///
/// Cheap enough to read on this thread rather than a worker, for the same
/// reason the theme picker reads its own: a JSON read and a directory
/// listing, which is exactly the work `uze config theme list` is budgeted for.
fn load_settings(home: &UzeHome, model: &mut TuiModel) {
    model.settings_read = true;
    let Ok(application) = tui_application(home.clone()) else {
        return;
    };
    // The settings file is shared by every group here, so one that does
    // not parse fails all three reads the same way: said once, by name,
    // rather than showing a screen with nothing chosen and no reason.
    if let Err(error) = application.themes().active() {
        model.status = Status::Error(error.to_string());
    }
    if let Ok(themes) = application.themes().list(uze_theme::builtin_names()) {
        // Resolved here rather than per frame: each one is a file read, and
        // a screen that re-read the whole themes directory every tick would
        // be paying a directory walk to draw six coloured cells.
        model.settings_palettes = themes
            .iter()
            .filter_map(|theme| {
                let loaded = crate::theme::resolve(&application, home, &theme.id).ok()?;
                let colours = SWATCHES
                    .iter()
                    .map(|token| loaded.theme.color(*token))
                    .collect();
                Some((theme.id.clone(), colours))
            })
            .collect();
        model.settings_themes = themes;
    }
    model.settings_adaptive =
        crate::theme::adaptive_half(&application, uze_application::Background::Light)
            .and_then(|light| {
                crate::theme::adaptive_half(&application, uze_application::Background::Dark)
                    .map(|dark| (light, dark))
            })
            .ok();
    if let Ok(sets) = application.themes().glyph_sets(uze_theme::glyph_sets()) {
        model.settings_glyph_sets = sets;
    }
    if let Ok(chime) = application.notifications().agent_finished() {
        model.settings_chime = chime;
    }
    model.settle_settings_selection();
}

/// Records the choice and puts it in force in this process — the
/// workspace under the modal reads it at the next finished turn.
fn select_chime(home: &UzeHome, chime: uze_application::Chime) -> std::result::Result<(), String> {
    tui_application(home.clone())
        .and_then(|app| app.notifications().set_agent_finished(chime))
        .map_err(|error| error.to_string())?;
    crate::ui::chime::set(chime);
    if chime != uze_application::Chime::Silent {
        crate::ui::chime::preview();
    }
    Ok(())
}

/// Records the choice and puts it in force in this process — the
/// workspace under the modal drops or restores the extension on its next
/// frame.
fn switch_extension(home: &UzeHome, id: &str, enabled: bool) -> std::result::Result<(), String> {
    tui_application(home.clone())
        .and_then(|app| app.extensions().set_enabled(id, enabled))
        .map_err(|error| error.to_string())?;
    crate::ui::extension_switch::set(id, enabled);
    Ok(())
}

/// The operator's answer about a declared extension, made from this
/// client, which only the operator's keyboard reaches: for the machine, as
/// every switch here is, except that one reaching agents is enabled in the
/// place in front alone.
fn extension_here(app: &UzeApplication, here: &super::model::ExtensionHere) -> Result<String> {
    let extensions = app.extensions();
    let asker = crate::asker::asker();
    if here.consent {
        extensions.consent(
            &here.identity,
            here.shown.as_deref().unwrap_or_default(),
            asker,
        )?;
    }
    let project = here.project.file_name().map_or_else(
        || here.project.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let message = if here.enable {
        if extensions
            .enable_everywhere(&here.identity, &here.project, asker)?
            .everywhere
        {
            format!("{} is enabled everywhere", here.name)
        } else {
            format!("{} is enabled in {project}; it reaches agents", here.name)
        }
    } else {
        extensions.disable_everywhere(&here.identity, &here.project)?;
        format!("{} is disabled everywhere", here.name)
    };
    // The workspace asks its sources again once it looks again.
    crate::ui::extension_switch::installed_changed();
    Ok(message)
}

/// Pins a declared extension's programs where they are found now, and
/// says what was found and what still is not.
fn resolve_programs(
    app: &UzeApplication,
    identity: &uze_application::ExtensionIdentity,
    name: &str,
) -> Result<String> {
    let pins = app
        .extensions()
        .resolve_again(identity, crate::asker::asker())?;
    crate::ui::extension_switch::installed_changed();
    let missing: Vec<&str> = pins
        .iter()
        .filter(|pin| pin.path.is_none() && !pin.packaged)
        .map(|pin| pin.name.as_str())
        .collect();
    Ok(if missing.is_empty() {
        format!("{name}'s programs are found")
    } else {
        format!("{name} still misses {}", missing.join(", "))
    })
}

fn select_theme(home: &UzeHome, id: &str) -> std::result::Result<(), String> {
    let application = tui_application(home.clone()).map_err(|error| error.to_string())?;
    crate::theme::select(&application, home, id)
        .map(drop)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, sync::mpsc};

    use uze_application::application::{
        DoctorReport, MaintenanceOutcome, MaintenanceReport, StoreHealth,
    };

    use super::*;

    /// A keymap file this build could not apply leaves the built-in one in
    /// force, and saving that would replace the operator's whole file with
    /// a single rebind.
    #[test]
    fn a_keymap_file_that_did_not_load_is_never_saved_over() {
        let scratch = uze_testkit::temp::TempDir::new("keymap-save");
        let path = scratch.join("keys.json");
        let theirs = r#"{"bindings":{"workspace":{"close-tab":["not a chord"]}}}"#;
        std::fs::write(&path, theirs).unwrap();

        assert!(keymap_to_save(&path).is_err());

        std::fs::write(&path, "{ not json").unwrap();
        assert!(keymap_to_save(&path).is_err());
    }

    /// A mutation that panics still answers: the screen showed a working
    /// status when it was dispatched, and only an answer takes it down.
    #[test]
    fn a_mutation_that_panicked_answers_with_a_failure() {
        let home = UzeHome::at(uze_testkit::temp::scratch("worker-panic"));
        let (sender, receiver) = mpsc::channel();

        let mutation = Mutation::asked(
            &mut TuiModel::default(),
            "Failing…".to_owned(),
            &home,
            &sender,
        );
        let ticket = mutation.ticket;
        spawn_mutation(mutation, |_| panic!("the operation panicked"));

        let answer = receiver
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("the worker answered");
        assert!(
            matches!(&answer, WorkerResult::Mutated(answered, Err(error))
                if *answered == ticket && error == "The operation failed"),
            "a panic is a failure the screen can say"
        );
    }

    /// What a mutation changed reaches the screen even when the plugins
    /// moved since it opened: the Marketplace showed an extension
    /// as needing consent after it was allowed, until reopened.
    #[test]
    fn a_mutations_own_refresh_is_never_stale() {
        let home = UzeHome::at(uze_testkit::temp::scratch("worker-revision"));
        let (sender, receiver) = mpsc::channel();
        let mut model = TuiModel::default();
        crate::ui::extension_switch::installed_changed();
        model.remembered.installed_revision = crate::ui::extension_switch::installed_revision();

        spawn_mutation(
            Mutation::asked(&mut model, "Allowing…".to_owned(), &home, &sender),
            |_| {
                crate::ui::extension_switch::installed_changed();
                Ok("allowed".to_owned())
            },
        );

        let answer = receiver
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("the worker answered");
        let WorkerResult::Mutated(_, Ok((_, data))) = answer else {
            panic!("the mutation succeeded");
        };
        assert!(
            data.installed_revision >= model.remembered.installed_revision,
            "a refresh read after the change is not older than the screen"
        );
    }

    /// Two mutations asked back to back both run, the second only once the
    /// first is done: the process's own writes never meet at the lock.
    #[test]
    fn mutations_asked_together_run_one_after_the_other() {
        let home = UzeHome::at(uze_testkit::temp::scratch("worker-lane"));
        let (sender, receiver) = mpsc::channel();
        let (first_may_end, first_waits) = mpsc::channel::<()>();
        let running = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let overlapped = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let operation = |release: Option<mpsc::Receiver<()>>| {
            let (running, overlapped) = (running.clone(), overlapped.clone());
            move |_: &UzeApplication| {
                use std::sync::atomic::Ordering;
                if running.fetch_add(1, Ordering::SeqCst) > 0 {
                    overlapped.store(true, Ordering::SeqCst);
                }
                if let Some(release) = release {
                    let _ = release.recv_timeout(std::time::Duration::from_secs(30));
                }
                running.fetch_sub(1, Ordering::SeqCst);
                Ok("done".to_owned())
            }
        };

        let mut model = TuiModel::default();
        spawn_mutation(
            Mutation::asked(&mut model, "First…".to_owned(), &home, &sender),
            operation(Some(first_waits)),
        );
        spawn_mutation(
            Mutation::asked(&mut model, "Second…".to_owned(), &home, &sender),
            operation(None),
        );
        first_may_end.send(()).unwrap();

        for _ in 0..2 {
            let answer = receiver
                .recv_timeout(std::time::Duration::from_secs(30))
                .expect("both answered");
            assert!(matches!(answer, WorkerResult::Mutated(_, Ok(_))));
        }
        assert!(!overlapped.load(std::sync::atomic::Ordering::SeqCst));
    }

    /// The line says what runs and how many wait, and each answer as it
    /// comes, with the work still to run beside it.
    #[test]
    fn the_status_line_follows_mutations_through_the_queue() {
        let mut model = TuiModel::default();
        let codex = model.mutation_asked("Setting up codex…".to_owned());
        let opencode = model.mutation_asked("Setting up opencode…".to_owned());
        assert_eq!(
            model.status,
            Status::Working("Setting up codex… · 1 queued".to_owned())
        );

        model.mutation_answered(codex, Status::Success("codex 0.160.0 installed".to_owned()));
        assert_eq!(
            model.status,
            Status::Working("codex 0.160.0 installed · Setting up opencode…".to_owned())
        );

        model.mutation_answered(
            opencode,
            Status::Success("opencode v2.0.22 installed".to_owned()),
        );
        assert_eq!(
            model.status,
            Status::Success("opencode v2.0.22 installed".to_owned())
        );
    }

    /// An answer takes down the mutation it answers, whatever arrived
    /// before it: one that never answers leaves its own label, and no other.
    #[test]
    fn an_answer_is_paired_with_its_own_question() {
        let mut model = TuiModel::default();
        let _unanswered = model.mutation_asked("Removing flow…".to_owned());
        let install = model.mutation_asked("Installing gsd…".to_owned());

        model.mutation_answered(install, Status::Success("Installed gsd".to_owned()));
        assert_eq!(
            model.status,
            Status::Working("Installed gsd · Removing flow…".to_owned()),
            "the line still names the mutation that has not answered"
        );
    }

    fn refreshed_with_repair(read_for: Context) -> RefreshData {
        RefreshData {
            read_for,
            doctor: Some(DoctorReport {
                program_confinement: Default::default(),
                extension_costs: None,
                uze_home: PathBuf::from("/home/uze"),
                store: StoreHealth::Ready,
                plugins: Vec::new(),
                harnesses: Vec::new(),
                attachments: Vec::new(),
                deliveries: Vec::new(),
                ledger_error: None,
                provisioning_state_error: None,
                leftovers: Default::default(),
                maintenance: MaintenanceReport {
                    outcomes: vec![MaintenanceOutcome::Repaired {
                        plugin: "fixture@local".to_owned(),
                        integration: "fixture".to_owned(),
                        receipt: "fixture:skill".to_owned(),
                    }],
                    collected: Vec::new(),
                },
                git_found: true,
                shell_refusal: None,
                ssh_missing: false,
                machine_concerns: Vec::new(),
                health: Vec::new(),
                collection: None,
            }),
            ..RefreshData::default()
        }
    }

    #[test]
    fn repaired_maintenance_is_a_success_notification_not_a_problem() {
        let (sender, receiver) = mpsc::channel();
        let mut model = TuiModel {
            maintenance_in_flight: true,
            ..TuiModel::default()
        };
        sender
            .send(WorkerResult::Refreshed(Ok(refreshed_with_repair(
                model.context(),
            ))))
            .unwrap();

        drain_worker_results(&mut model, &receiver);

        assert!(!model.maintenance_in_flight);
        assert_eq!(
            model.status,
            Status::Success("Synchronized 1 attachment".to_owned())
        );
    }

    fn drained(results: Vec<WorkerResult>, mut model: TuiModel) -> TuiModel {
        let (sender, receiver) = mpsc::channel();
        for result in results {
            sender.send(result).unwrap();
        }
        drain_worker_results(&mut model, &receiver);
        model
    }

    fn reconciled(kept: Vec<(String, String)>) -> ContextReconciliationReport {
        ContextReconciliationReport {
            agents_md: PathBuf::from("AGENTS.md"),
            leftover_regions: Some(uze_application::application::RetiredRegionsStatus {
                file: PathBuf::from("AGENTS.md"),
                removed: Vec::new(),
                kept,
                bridges: vec![uze_application::application::RetiredBridge {
                    file: PathBuf::from("CLAUDE.md"),
                    fate: uze_application::application::BridgeFate::File,
                }],
            }),
        }
    }

    fn after_applying_context(report: ContextReconciliationReport) -> Status {
        let mut model = TuiModel::default();
        let ticket = model.mutation_asked("Applying context reconciliation…".to_owned());
        drained(
            vec![WorkerResult::ContextApplied(
                ticket,
                Ok(("Context reconciled".to_owned(), report)),
            )],
            model,
        )
        .status
    }

    #[test]
    fn a_reconciliation_that_removed_everything_says_so() {
        assert_eq!(
            after_applying_context(reconciled(Vec::new())),
            Status::Success("Context reconciled".to_owned())
        );
    }

    /// The pass finishing is not the same as every old region going: the
    /// ones it left in place are named.
    #[test]
    fn a_reconciliation_that_left_regions_behind_names_them() {
        let status = after_applying_context(reconciled(vec![(
            "project:worktree-policy/0123abcd".to_owned(),
            "it was edited by hand, so it is left as it is".to_owned(),
        )]));
        assert_eq!(
            status,
            Status::Error(
                "Context reconciled except project:worktree-policy/0123abcd not removed: \
                 it was edited by hand, so it is left as it is"
                    .to_owned()
            )
        );
    }

    /// Clearing the marker on failure would have the per-frame check ask
    /// again at once, and again after that: a failed inspection stays
    /// failed until the selection moves.
    #[test]
    fn a_failed_inspection_keeps_its_marker_so_it_is_not_retried_every_frame() {
        let inspecting = Intent::InspectPlugin("one".to_owned());
        let model = drained(
            vec![WorkerResult::PluginInspected(
                inspecting.clone(),
                Err("unreadable".to_owned()),
            )],
            TuiModel {
                inspection_in_flight: Some(inspecting.clone()),
                ..browsing(&["one", "two"])
            },
        );

        assert_eq!(model.inspection_in_flight, Some(inspecting));
        assert_eq!(model.status, Status::Error("unreadable".to_owned()));
    }

    /// An answer about a row the operator already left is neither drawn
    /// nor reported, and does not release the inspection now running for
    /// the row they are on.
    #[test]
    fn an_answer_for_a_row_left_behind_is_dropped() {
        let current = Intent::InspectPlugin("two".to_owned());
        let mut moved_on = browsing(&["one", "two"]);
        moved_on.select_card(1);
        moved_on.inspection_in_flight = Some(current.clone());
        moved_on.status = Status::Working("Inspecting two…".to_owned());

        let model = drained(
            vec![WorkerResult::PluginInspected(
                Intent::InspectPlugin("one".to_owned()),
                Err("index.lock exists".to_owned()),
            )],
            moved_on,
        );

        assert_eq!(model.inspection_in_flight, Some(current));
        assert_eq!(model.status, Status::Working("Inspecting two…".to_owned()));
    }

    /// Reading the row the pointer lands on says nothing on the status
    /// line: it is not work anybody asked for, and the line may already be
    /// saying that an install is running — which a read finishing, or one
    /// failing because the install changed what it read, must not erase.
    #[test]
    fn an_inspection_leaves_the_status_line_to_the_work_in_flight() {
        let installing = Status::Working("Installing two…".to_owned());
        let mut model = browsing(&["one", "two"]);
        model.status = installing.clone();
        let asked = model.plugin_inspect_intent();
        let Intent::InspectPlugin(id) = asked.clone() else {
            panic!("an installed row is inspected as installed: {asked:?}");
        };
        model.inspection_in_flight = Some(asked.clone());

        let model = drained(
            vec![WorkerResult::PluginInspected(
                asked,
                Err(format!("unknown UZE package `{id}`")),
            )],
            model,
        );

        assert_eq!(model.status, installing);
    }

    fn browsing(ids: &[&str]) -> TuiModel {
        let mut model = TuiModel {
            focus: crate::ui::model::Focus::Content,
            route: crate::ui::model::Route::Marketplace,
            ..TuiModel::default()
        };
        model.remembered.plugins = ids
            .iter()
            .map(|id| uze_application::application::PluginSummary {
                id: (*id).to_owned(),
                active_name: (*id).to_owned(),
                source: "embedded:example".to_owned(),
                store_path: PathBuf::from("/store/example"),
                commit: None,
                capability_count: 1,
                freshness: uze_application::application::Freshness::not_checked(),
                installed_at_unix: None,
                undelivered: Vec::new(),
                requirement_gaps: Vec::new(),
            })
            .collect();
        model.offer_plugins(Vec::new());
        model
    }

    #[test]
    fn a_failed_refresh_releases_maintenance_and_says_why() {
        let model = drained(
            vec![WorkerResult::Refreshed(Err("store unreadable".to_owned()))],
            TuiModel {
                maintenance_in_flight: true,
                ..TuiModel::default()
            },
        );

        assert!(!model.maintenance_in_flight, "a later refresh may run");
        assert_eq!(model.status, Status::Error("store unreadable".to_owned()));
    }

    /// An auto-update is the workspace's to announce, in a toast in front
    /// whether or not this modal is open; the modal's status line says
    /// what it alone knows, and a plugin updated is its row's badge.
    #[test]
    fn updated_plugins_are_not_announced_twice() {
        let model = drained(
            vec![WorkerResult::AutoUpdated {
                applied: vec!["a@m".to_owned()],
                data: Ok(RefreshData::default()),
            }],
            TuiModel::default(),
        );

        assert!(
            !matches!(&model.status, Status::Success(text) if text.contains("Updated")),
            "{:?}",
            model.status
        );
    }

    #[test]
    fn a_refusal_for_trust_asks_before_retrying() {
        let model = drained(
            vec![WorkerResult::TrustRequired {
                ticket: TuiModel::default().mutation_asked("Updating flow…".to_owned()),
                plugin: "flow@market".to_owned(),
                detail: "runs hooks".to_owned(),
                retry: TrustedRetry::Update("flow@market".to_owned()),
            }],
            TuiModel::default(),
        );

        assert!(matches!(
            model.overlay,
            Overlay::Confirm {
                kind: Confirmation::Trust { ref plugin, .. },
                focus: None,
            } if plugin == "flow@market"
        ));
        assert_eq!(model.status, Status::Idle);
    }

    #[test]
    fn refresh_is_coalesced_while_maintenance_is_in_flight() {
        let (sender, receiver) = mpsc::channel();
        let home = UzeHome::at(uze_testkit::temp::scratch("worker-coalesce"));
        let mut model = TuiModel {
            maintenance_in_flight: true,
            ..TuiModel::default()
        };

        dispatch(Intent::Refresh, &home, &sender, &mut model);

        assert!(receiver.try_recv().is_err());
        assert!(model.maintenance_in_flight);
        assert_eq!(model.status, Status::Idle);
    }

    #[test]
    fn only_a_web_address_is_handed_to_an_opener() {
        assert!(is_web_address("https://example.com"));
        assert!(is_web_address("HTTP://example.com"));
        for refused in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "vscode://open",
            "/usr/bin/xterm",
            "http:/",
            "",
        ] {
            assert!(!is_web_address(refused), "{refused}");
            assert_eq!(open_in_browser(refused), None, "{refused}");
        }
    }

    #[test]
    #[should_panic(expected = "a test reached the machine's own browser")]
    fn no_test_opens_the_machines_own_browser() {
        open_in_browser("https://example.com");
    }

    /// Opening a link spawns processes, so the press answers when the
    /// opener does rather than holding the frame until then.
    #[test]
    fn a_link_is_opened_off_the_thread_that_pressed_it() {
        let (sender, receiver) = mpsc::channel();
        let home = UzeHome::at(uze_testkit::temp::scratch("worker-open-link"));
        let mut model = TuiModel::default();

        dispatch(
            Intent::OpenLink("file:///etc/passwd".to_owned()),
            &home,
            &sender,
            &mut model,
        );
        assert_eq!(model.status, Status::Idle, "nothing waited on the opener");

        let answer = receiver
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap();
        let (replay, replayed) = mpsc::channel();
        replay.send(answer).unwrap();
        assert!(drain_worker_results(&mut model, &replayed));
        assert_eq!(
            model.status,
            Status::Error("No browser to open file:///etc/passwd with".to_owned())
        );
    }

    fn setup_result(
        provisioning: uze_application::ProvisioningResult,
    ) -> uze_application::application::SetupResult {
        uze_application::application::SetupResult {
            integration: "example".to_owned(),
            detection: provisioning.detection.clone(),
            configured: provisioning.status == uze_application::ProvisionStatus::Verified,
            provisioning,
            runtime_shim: None,
            attach_error: None,
            shim_error: None,
            rules: None,
        }
    }

    #[test]
    fn a_setup_outcome_says_what_was_done_in_one_short_line() {
        let verified = uze_application::ProvisioningResult::verified(
            uze_application::ProvisionAction::Install,
            "official-test-route",
            uze_application::HarnessDetection {
                present: true,
                version: Some("v1.2.3".to_owned()),
            },
        )
        .found_outside_path(Some(PathBuf::from("/home/u/.example/bin/example")));
        assert_eq!(
            setup_outcome("example", &setup_result(verified)).unwrap(),
            "example v1.2.3 installed"
        );

        let blocked = uze_application::ProvisioningResult::blocked(
            "install it by following https://example.invalid/install",
        );
        assert_eq!(
            setup_outcome("example", &setup_result(blocked))
                .unwrap_err()
                .to_string(),
            "setup incomplete: example: install it by following https://example.invalid/install"
        );
    }
}
