//! The dots of this machine: making one, bringing one somebody shared, and
//! what the root verbs do in the directory of one.
//!
//! `uze-dots` says what a dots is and where its projects are. What it takes
//! to have one here (cloning, installing, asking a person) is this module's.

use std::path::{Path, PathBuf};

use serde::Serialize;
use uze_core::{
    Result, UzeError,
    home::UzeHome,
    manifest::{DeclaredMarketplace, ProjectManifest},
    naming::NameCollisionAuthority,
    project_root,
    store::UzeStore,
    trust::TrustAuthority,
};
use uze_dots::{ClonesRecord, Declaration, Dots, DotsError, MainClone, Name, Remote};

use super::{
    AddPluginReport, InstalledProject, RemoveProjectPluginReport, UzeApplication,
    marketplace::MarketplaceRequest,
    project_environment::{InstallProgress, SkippedPlugin},
};

mod carried;
mod leaving;
mod projects;
mod status;
#[cfg(test)]
mod tests;

pub use carried::{CarriedFile, CarriedFiles};
pub use leaving::{DotsToLose, MayLose};
pub(super) use leaving::{dots_to_lose, refuse_to_lose};
pub use projects::{ClonesAuthority, Moved, ProjectOutcome, ProjectPlaced};
pub use status::{DotsProject, DotsSummary, ProjectDots, ProjectPlace, UnsharedWork, follow};

/// The dots this machine has.
pub struct DotsService<'a>(pub(super) &'a UzeApplication);

impl UzeApplication {
    /// Making, bringing and keeping dots, and what each holds.
    pub fn dots(&self) -> DotsService<'_> {
        DotsService(self)
    }
}

/// The record of this machine's dots and their projects.
pub(crate) fn clones_record(home: &UzeHome) -> ClonesRecord {
    ClonesRecord::new(
        home.clones_path(),
        home.clones_lock_path(),
        home.dots_dir(),
        UzeStore::new(home.clone()),
    )
}

/// What the crate refused, as the error every command answers with.
fn refused(error: DotsError) -> UzeError {
    let next = match &error {
        DotsError::Core(_) => None,
        DotsError::NameTaken { .. } => Some("uze dots add <git> --name <another>".to_owned()),
        DotsError::NoFolder { .. } => Some("uze dots project add <directory>".to_owned()),
        DotsError::UndeclarableRemote { remote, .. } => {
            Some(format!("git remote set-url {remote} <address>"))
        }
        DotsError::CloneHeld { .. } | DotsError::ProjectDeclared { .. } => {
            Some("uze dots list".to_owned())
        }
        _ => None,
    };
    match error {
        DotsError::Core(error) => error,
        error => UzeError::Dots {
            reason: error.to_string(),
            next,
        },
    }
}

/// A project of a dots, and whether this is what declared it.
#[derive(Clone, Debug, Serialize)]
pub struct ProjectAdded {
    pub dots: String,
    pub path: PathBuf,
    pub declared: bool,
    pub project: ProjectPlaced,
}

/// A dots made, and the project that was declared in it.
#[derive(Clone, Debug, Serialize)]
pub struct DotsMade {
    pub dots: String,
    pub path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<ProjectPlaced>,
}

/// What it took for this machine to have what a dots declares.
#[derive(Clone, Debug, Serialize)]
pub struct DotsInstalled {
    pub dots: String,
    pub path: PathBuf,
    pub plugins: InstalledProject,
    pub projects: Vec<ProjectPlaced>,
    /// What a harness would load as its own configuration from the dots. Said
    /// where the dots is brought, and absent from an install after that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carried: Option<Vec<CarriedFile>>,
}

impl DotsInstalled {
    /// Whether something it declares is not here.
    pub fn is_incomplete(&self) -> bool {
        self.plugins.lacking() > 0
            || self
                .projects
                .iter()
                .any(|project| matches!(project.outcome, ProjectOutcome::Missing { .. }))
    }
}

impl DotsService<'_> {
    /// The dots whose own directory `directory` is in.
    pub(super) fn holding(&self, directory: &Path) -> Result<Option<Dots>> {
        if !directory.is_dir() {
            return Ok(None);
        }
        Dots::holding(&self.0.home.dots_dir(), directory).map_err(refused)
    }

    /// The name of the dots whose own directory `directory` is in, where the
    /// root verbs act on it and on no project.
    pub fn here(&self, directory: &Path) -> Result<Option<String>> {
        Ok(self.holding(directory)?.map(|dots| dots.name().to_string()))
    }

    /// Every dots of this machine, by name.
    pub fn names(&self) -> Result<Vec<String>> {
        Ok(Dots::all(&self.0.home.dots_dir())
            .map_err(refused)?
            .iter()
            .map(|dots| dots.name().to_string())
            .collect())
    }

    /// The dots a command run in `directory` is about: the one it is in, or
    /// the one its project belongs to.
    pub fn about(&self, directory: &Path) -> Result<Option<String>> {
        Ok(self
            .concerning(directory)?
            .map(|dots| dots.name().to_string()))
    }

    fn concerning(&self, directory: &Path) -> Result<Option<Dots>> {
        if let Some(dots) = self.holding(directory)? {
            return Ok(Some(dots));
        }
        let clones = self.record().read().map_err(refused)?;
        Ok(clones.belonging(directory).map(|belonging| belonging.dots))
    }

    /// What the dots that `directory` is in, or is a project of, declares.
    pub(super) fn declared_over(&self, directory: &Path) -> Result<Option<Declaration>> {
        self.concerning(directory)?
            .map(|dots| dots.read().map_err(refused))
            .transpose()
    }

    fn named(&self, name: &str) -> Result<Dots> {
        let known = Dots::all(&self.0.home.dots_dir()).map_err(refused)?;
        known
            .into_iter()
            .find(|dots| dots.name().as_str() == name)
            .ok_or_else(|| UzeError::Dots {
                reason: format!(
                    "this machine has no dots named `{}`",
                    uze_core::authored::inert_line(name)
                ),
                next: Some("uze dots list".to_owned()),
            })
    }

    fn record(&self) -> ClonesRecord {
        clones_record(&self.0.home)
    }

    fn lock(&self, name: &Name) -> PathBuf {
        self.0.home.dots_lock_path(name.as_str())
    }

    /// Makes a dots called `name`. Run in a project, the project is declared
    /// by its remote and its clone recorded where it is.
    #[tracing::instrument(name = "dots.init", skip_all, fields(name = %name), err)]
    pub fn init(&self, name: &str, directory: &Path) -> Result<DotsMade> {
        let dots = Dots::new(&self.0.home.dots_dir(), name.parse().map_err(refused)?);
        let found = self.project_to_declare(directory)?;
        let operation = dots.begin(&self.lock(dots.name())).map_err(refused)?;
        // Asked before anything is made: a record that does not read would
        // refuse the clones once the dots was there.
        match &found {
            Some((project, remote, clone)) => {
                self.record().admits(dots.name(), project, remote, clone)
            }
            None => self.record().read().map(drop),
        }
        .map_err(refused)?;
        operation.create().map_err(|error| match error {
            DotsError::NameTaken { .. } => UzeError::Dots {
                reason: error.to_string(),
                next: Some("uze dots init <another>".to_owned()),
            },
            error => refused(error),
        })?;
        let declared = found.map(|(project, remote, clone)| {
            operation.declare_project(&project, &remote)?;
            self.record().take(&dots, &project, &clone)?;
            Ok(ProjectPlaced {
                project: project.to_string(),
                remote: remote.as_str().to_owned(),
                outcome: ProjectOutcome::Used {
                    clone: clone.path().to_path_buf(),
                },
            })
        });
        let project = declared.transpose().map_err(|error| {
            // Made a moment ago, under the lock held here, and holding
            // nothing of anybody's.
            let _ = std::fs::remove_dir_all(dots.root());
            refused(error)
        })?;
        if project.is_none() {
            self.record().bring_in_step(&dots).map_err(refused)?;
        }
        Ok(DotsMade {
            dots: dots.name().to_string(),
            path: dots.root().to_path_buf(),
            project,
        })
    }

    /// The project `directory` is in, with what declares it; nothing outside
    /// every project.
    fn project_to_declare(&self, directory: &Path) -> Result<Option<(Name, Remote, MainClone)>> {
        let Some(clone) = MainClone::of(directory) else {
            return match project_root::resolve_project_root(directory)? {
                None => Ok(None),
                Some(project) => Err(UzeError::Dots {
                    reason: format!(
                        "{} is a project and no Git repository of its own, and a project is \
                         declared by its remote",
                        project.display()
                    ),
                    next: None,
                }),
            };
        };
        let remote = clone.remote().map_err(refused)?;
        let name = remote.name().map_err(refused)?;
        Ok(Some((name, remote, clone)))
    }

    /// Brings the dots at `address`, with what it declares: its plugins, and
    /// its projects cloned into `folder`.
    #[tracing::instrument(name = "dots.add", skip_all, err)]
    pub fn add(
        &self,
        address: &str,
        name: Option<&str>,
        folder: Option<&Path>,
        clones: &dyn ClonesAuthority,
        trust: &dyn TrustAuthority,
    ) -> Result<DotsInstalled> {
        self.0.begin_operation();
        let remote = Remote::parse(address).map_err(refused)?;
        let name = match name {
            Some(name) => name.parse(),
            None => remote.name(),
        }
        .map_err(refused)?;
        let folder = match folder {
            Some(folder) => folder.to_path_buf(),
            None => PathBuf::from(name.as_str()),
        };
        let folder = std::path::absolute(&folder).map_err(UzeError::read(&folder))?;
        let dots = Dots::new(&self.0.home.dots_dir(), name);
        self.outside_every_dots(&folder)?;
        let operation = dots.begin(&self.lock(dots.name())).map_err(refused)?;
        self.record().read().map_err(refused)?;
        operation
            .bring(|at| projects::clone_repository(&remote, at))
            .map_err(refused)?;
        let brought = self.bring_about(&dots, Some(folder), clones, trust)?;
        Ok(DotsInstalled {
            carried: Some(self.carried_in(&dots)?),
            ..brought
        })
    }

    /// Installs the plugins the dots `name` declares and this machine lacks,
    /// and clones the projects it has no clone of. Each failure is reported
    /// alone, and no clone that is there is changed.
    #[tracing::instrument(name = "dots.install", skip_all, fields(name = %name), err)]
    pub fn install(
        &self,
        name: &str,
        clones: &dyn ClonesAuthority,
        trust: &dyn TrustAuthority,
    ) -> Result<DotsInstalled> {
        self.0.begin_operation();
        let dots = self.named(name)?;
        let _operation = dots.begin(&self.lock(dots.name())).map_err(refused)?;
        self.bring_about(&dots, None, clones, trust)
    }

    fn bring_about(
        &self,
        dots: &Dots,
        folder: Option<PathBuf>,
        clones: &dyn ClonesAuthority,
        trust: &dyn TrustAuthority,
    ) -> Result<DotsInstalled> {
        self.record().bring_in_step(dots).map_err(refused)?;
        let declaration = dots.read().map_err(refused)?;
        Ok(DotsInstalled {
            dots: dots.name().to_string(),
            path: dots.root().to_path_buf(),
            plugins: self.install_plugins(dots, &declaration, trust),
            projects: self.place_projects(dots, &declaration, folder, clones)?,
            carried: None,
        })
    }

    /// One plugin at a time, so the one that cannot be had is the only one
    /// missing.
    fn install_plugins(
        &self,
        dots: &Dots,
        declaration: &Declaration,
        trust: &dyn TrustAuthority,
    ) -> InstalledProject {
        let project = self.0.project();
        let manifest = manifest_of(declaration);
        let mut progress = InstallProgress::default();
        for (plugin, marketplace) in manifest.declared_plugins() {
            let declared = &manifest.marketplaces[marketplace];
            let mut alone = ProjectManifest::default();
            alone.marketplaces.insert(
                marketplace.to_owned(),
                DeclaredMarketplace {
                    plugins: vec![plugin.to_owned()],
                    ..declared.clone()
                },
            );
            match project.install_declared(dots.root(), &alone, trust) {
                Ok(done) => progress.join(done),
                Err(error) => progress.skipped.push(SkippedPlugin::new(
                    plugin,
                    marketplace,
                    error.to_string(),
                )),
            }
        }
        InstalledProject {
            held_differently: project.held_differently(dots.root(), &manifest),
            ..project.installed(&manifest, progress)
        }
    }

    /// What `dots` declares, as the manifest the project verbs read.
    pub(super) fn manifest(&self, dots: &Dots) -> Result<ProjectManifest> {
        Ok(manifest_of(&dots.read().map_err(refused)?))
    }

    /// Installs a plugin on this machine and declares it in `dots`.
    pub(super) fn add_plugin(
        &self,
        dots: &Dots,
        plugin: &str,
        marketplace: &str,
        authority: &dyn TrustAuthority,
        name_authority: &dyn NameCollisionAuthority,
    ) -> Result<AddPluginReport> {
        let operation = dots.begin(&self.lock(dots.name())).map_err(refused)?;
        let declarable = || {
            let declaration = dots.read().map_err(refused)?;
            match declaration.marketplace_of(plugin) {
                Some(declared) if declared != marketplace => Err(UzeError::MarketplaceMismatch {
                    plugin: plugin.to_owned(),
                    expected: declared.to_owned(),
                    found: marketplace.to_owned(),
                }),
                _ => Ok(manifest_of(&declaration)),
            }
        };
        if !declarable()?.marketplaces.contains_key(marketplace) {
            self.reachable_by_the_team(marketplace)?;
        }
        let placed = self.0.project().install_to_declare(
            plugin,
            marketplace,
            false,
            &declarable,
            authority,
            name_authority,
        )?;
        let source = placed.request.as_ref().map_or_else(
            DeclaredMarketplace::default,
            MarketplaceRequest::declaration,
        );
        operation
            .declare_plugin(marketplace, &source, plugin)
            .map_err(refused)?;
        follow(&self.0.home, dots.root());
        Ok(AddPluginReport {
            declared: true,
            dots: Some(dots.name().to_string()),
            ..placed.report
        })
    }

    /// Refuses a marketplace the others could not reach by what would be
    /// written of it. One that is not registered is refused by the install.
    fn reachable_by_the_team(&self, marketplace: &str) -> Result<()> {
        let Some(registered) = uze_core::state::marketplace_get(&self.0.home, marketplace)? else {
            return Ok(());
        };
        let identity = MarketplaceRequest::declared(&registered.source)?
            .repository
            .identity;
        if Remote::parse(&identity).is_ok() {
            return Ok(());
        }
        Err(UzeError::Dots {
            reason: format!(
                "the marketplace `{marketplace}` is read from {identity}, a place only this \
                 machine has; publish it, and register it by its Git address"
            ),
            next: Some("uze market add <git>".to_owned()),
        })
    }

    /// Takes a plugin out of the `dots.yaml` of `dots`. The machine keeps it.
    pub(super) fn remove_plugin(
        &self,
        dots: &Dots,
        plugin: &str,
    ) -> Result<RemoveProjectPluginReport> {
        let operation = dots.begin(&self.lock(dots.name())).map_err(refused)?;
        let (name, asked) = plugin
            .split_once('@')
            .map_or((plugin, None), |(name, marketplace)| {
                (name, Some(marketplace))
            });
        let declaration = dots.read().map_err(refused)?;
        let Some(marketplace) = declaration
            .marketplace_of(name)
            .filter(|declared| asked.is_none_or(|asked| asked == *declared))
        else {
            self.0.marketplace().refuse_an_extension(plugin)?;
            return Ok(RemoveProjectPluginReport::NotDeclared {
                plugin: plugin.to_owned(),
            });
        };
        operation
            .undeclare_plugin(marketplace, name)
            .map_err(refused)?;
        follow(&self.0.home, dots.root());
        Ok(RemoveProjectPluginReport::Removed {
            plugin: plugin.to_owned(),
            rules: None,
            // The person's own plugins bring no rules into a dots.
            still_applies: None,
        })
    }
}

fn manifest_of(declaration: &Declaration) -> ProjectManifest {
    let mut manifest = ProjectManifest::default();
    manifest.marketplaces.clone_from(&declaration.marketplaces);
    manifest
}
