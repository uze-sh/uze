//! What a dots holds for a harness, and the person's yes to it.
//!
//! Started in the directory of a dots, a harness loads the configuration it
//! finds there: hooks, servers, plugins, permissions. It came with a
//! repository somebody else may have written, so no launch UZE makes there
//! starts before the person saw the files and agreed to them as they are.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use serde::Serialize;
use uze_core::{Result, home::UzeHome, integration::IntegrationPort};
use uze_dots::{Loaded, Solution};

use super::{Dots, clones_record, refused};

/// One file, and who would load it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CarriedFile {
    /// Where it is in the repository.
    pub file: String,
    pub harnesses: Vec<&'static str>,
}

/// The files of a dots that wait for a yes, with what the yes is for.
pub struct CarriedFiles {
    solution: Solution,
    found: BTreeMap<String, String>,
    pub files: Vec<CarriedFile>,
}

impl CarriedFiles {
    /// What a launch in `directory` has to have the person agree to first:
    /// nothing outside the directory of a dots, and nothing agreed to already.
    pub fn awaiting(
        home: &UzeHome,
        integrations: &[&dyn IntegrationPort],
        directory: &Path,
    ) -> Result<Option<Self>> {
        let Some(solution) = Solution::holding(&home.dots_dir(), directory).map_err(refused)?
        else {
            return Ok(None);
        };
        let found = solution
            .carried(directory, &loaded(integrations))
            .map_err(refused)?;
        let agreed = || -> Result<bool> {
            let clones = clones_record(home).read().map_err(refused)?;
            Ok(clones.agreed(solution.name(), &found))
        };
        if found.is_empty() || agreed()? {
            return Ok(None);
        }
        Ok(Some(Self {
            files: named(integrations, &found),
            solution,
            found,
        }))
    }

    pub fn dots(&self) -> &str {
        self.solution.name().as_str()
    }

    /// Keeps the person's yes, for the files as they were listed.
    pub fn agree(self, home: &UzeHome) -> Result<()> {
        clones_record(home)
            .agree(&self.solution, self.found)
            .map_err(refused)
    }
}

impl Dots<'_> {
    pub(super) fn carried_in(&self, solution: &Solution) -> Result<Vec<CarriedFile>> {
        let integrations: Vec<&dyn IntegrationPort> =
            self.0.integrations.iter().map(AsRef::as_ref).collect();
        let found = solution
            .carried(solution.root(), &loaded(&integrations))
            .map_err(refused)?;
        Ok(named(&integrations, &found))
    }
}

fn loaded(integrations: &[&dyn IntegrationPort]) -> Loaded<'static> {
    let all = |of: fn(&dyn IntegrationPort) -> &'static [&'static str]| -> BTreeSet<_> {
        integrations
            .iter()
            .flat_map(|integration| of(*integration))
            .copied()
            .collect()
    };
    Loaded {
        here: all(|integration| integration.configuration_in_a_directory()),
        below: all(|integration| integration.configuration_below_a_directory()),
    }
}

fn named(
    integrations: &[&dyn IntegrationPort],
    found: &BTreeMap<String, String>,
) -> Vec<CarriedFile> {
    found
        .keys()
        .map(|file| CarriedFile {
            file: file.clone(),
            harnesses: integrations
                .iter()
                .filter(|integration| {
                    integration
                        .configuration_in_a_directory()
                        .iter()
                        .any(|read| is_at(file, read))
                })
                .map(|integration| integration.display_name())
                .collect(),
        })
        .collect()
}

/// Whether `file` is `read` of some directory, or is under it.
fn is_at(file: &str, read: &str) -> bool {
    format!("/{file}/").contains(&format!("/{read}/"))
}
