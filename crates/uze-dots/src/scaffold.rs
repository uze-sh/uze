//! Making a dots where there was none.

use std::{
    fs,
    path::{Path, PathBuf},
};

use uze_core::{UzeError, persistence::write_atomic_within};

use crate::{Dots, DotsError, Name, Operation, Result};

/// Headings with nothing under them, which is where an edit lands.
const SCAFFOLD: &str = "\
# What this team shares across its projects. This is an ordinary Git
# repository: commit and push it for the others to have it.

# Where plugins come from, each by its Git address, and the ones everybody
# has.
marketplaces:

# The repositories the team works on, each by its Git address. Where one is
# cloned is kept on each machine, never here.
projects:
";

impl Operation<'_> {
    /// Makes the dots' repository with a `dots.yaml` that declares
    /// nothing yet. Nothing is committed, no remote is added, and a failure
    /// leaves nothing behind.
    pub fn create(&self) -> Result<()> {
        self.place(make_repository)
    }

    /// Makes the dots out of the repository `clone` puts at the path it is
    /// handed. An empty one is given a `dots.yaml` as [`create`](Self::create)
    /// would, and one that is no dots leaves nothing behind.
    pub fn bring(&self, clone: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
        self.place(|at| {
            clone(at)?;
            let arrived = Dots::at(self.dots().name().clone(), at.to_path_buf());
            match arrived.read() {
                Ok(_) => Ok(()),
                Err(DotsError::NoDeclaration { .. }) if has_no_commit(&arrived)? => {
                    write_scaffold(at)
                }
                Err(error) => Err(error),
            }
        })
    }

    /// Puts at the dots' root what `make` makes, at a path beside it: it
    /// is renamed once whole. No dots' name starts with a dot, and the
    /// lock is held, so one found there was cut off half-made.
    fn place(&self, make: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
        let dots = self.dots();
        let Some(shelf) = dots.root().parent() else {
            return Err(DotsError::NoDeclaration {
                dots: dots.root().to_path_buf(),
            });
        };
        fs::create_dir_all(shelf).map_err(UzeError::write(shelf))?;
        if let Some(taken) = Dots::taken(shelf, dots.name())? {
            return Err(DotsError::NameTaken {
                dots: dots.name().clone(),
                path: taken,
            });
        }
        let half_made = shelf.join(half_made_as(dots.name()));
        if half_made.exists() {
            fs::remove_dir_all(&half_made).map_err(UzeError::write(&half_made))?;
        }
        let made = make(&half_made).and_then(|()| {
            fs::rename(&half_made, dots.root())
                .map_err(|error| UzeError::write(dots.root())(error).into())
        });
        if made.is_err() {
            let _ = fs::remove_dir_all(&half_made);
        }
        made.map_err(|error| of_the_repository(error, &half_made))
    }
}

/// What the dots `name` is called in the directory of them until it is
/// whole.
fn half_made_as(name: &Name) -> String {
    format!(".{name}.new")
}

impl Dots {
    /// The dots `entry` was being made as when that was cut off. Making it
    /// again takes what is there away.
    pub fn half_made(entry: &str) -> Option<Name> {
        let name = entry.strip_prefix('.')?.strip_suffix(".new")?;
        name.parse().ok()
    }
}

fn has_no_commit(dots: &Dots) -> Result<bool> {
    let commit = dots.git(&["rev-list", "--all", "--max-count=1"])?;
    Ok(commit.trim().is_empty())
}

/// A refusal of what was being made, said without the path it was made at,
/// which is gone by the time it is read.
fn of_the_repository(refusal: DotsError, half_made: &Path) -> DotsError {
    match refusal {
        DotsError::Malformed { path, line, reason } => DotsError::Malformed {
            path: path
                .strip_prefix(half_made)
                .map(Path::to_path_buf)
                .unwrap_or(path),
            line,
            reason,
        },
        DotsError::NoDeclaration { .. } => DotsError::NoDeclaration {
            dots: PathBuf::from("the repository"),
        },
        other => other,
    }
}

fn make_repository(at: &Path) -> Result<()> {
    fs::create_dir(at).map_err(UzeError::write(at))?;
    uze_git::write(at, &["init", "-q", "-b", "main"])
        .map_err(|error| error.to_string())
        .and_then(|output| output.successful())
        .map_err(|reason| DotsError::Git {
            at: at.to_path_buf(),
            reason,
        })?;
    write_scaffold(at)
}

fn write_scaffold(root: &Path) -> Result<()> {
    let file = root.join(crate::dots::FILE_NAME);
    Ok(write_atomic_within(root, &file, SCAFFOLD.as_bytes())?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Name, Remote};
    use uze_core::manifest::DeclaredMarketplace;
    use uze_testkit::{
        git::{commit_everything_in, isolated_git_in},
        temp::TempDir,
    };

    fn dots(scratch: &TempDir, name: &str) -> Dots {
        Dots::new(&scratch.join("dots"), name.parse().unwrap())
    }

    fn create(scratch: &TempDir, name: &str) -> Result<()> {
        dots(scratch, name)
            .begin(&scratch.join("dots.lock"))?
            .create()
    }

    fn entries(directory: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_new_dots_is_a_repository_with_one_file_and_no_commit() {
        let scratch = TempDir::new("dots-create");
        create(&scratch, "acme").unwrap();
        let acme = dots(&scratch, "acme");
        assert_eq!(entries(acme.root()), [".git", "dots.yaml"]);
        assert_eq!(entries(&scratch.join("dots")), ["acme"]);
        let declaration = acme.read().unwrap();
        assert!(declaration.projects.is_empty() && declaration.marketplaces.is_empty());
        assert_eq!(acme.git(&["rev-list", "--all"]).unwrap(), "");
        assert_eq!(acme.git(&["remote"]).unwrap(), "");
    }

    #[test]
    fn what_is_declared_first_lands_under_its_heading() {
        let scratch = TempDir::new("dots-create-edit");
        create(&scratch, "acme").unwrap();
        let acme = dots(&scratch, "acme");
        let operation = acme.begin(&scratch.join("dots.lock")).unwrap();
        let back: Name = "back".parse().unwrap();
        operation
            .declare_project(&back, &Remote::parse("git@h:team/back").unwrap())
            .unwrap();
        operation
            .declare_plugin("uze", &DeclaredMarketplace::default(), "workspace")
            .unwrap();
        let text = fs::read_to_string(acme.file()).unwrap();
        let expected = SCAFFOLD
            .replace(
                "marketplaces:\n",
                "marketplaces:\n  uze:\n    plugins:\n      - workspace\n",
            )
            .replace(
                "projects:\n",
                "projects:\n  back:\n    git: git@h:team/back\n",
            );
        assert_eq!(text, expected);
    }

    #[test]
    fn a_name_taken_is_refused_and_what_is_there_stays() {
        let scratch = TempDir::new("dots-taken");
        create(&scratch, "acme").unwrap();
        fs::write(dots(&scratch, "acme").file(), "# mine\n").unwrap();
        for name in ["acme", "Acme"] {
            assert!(matches!(
                create(&scratch, name),
                Err(DotsError::NameTaken { .. })
            ));
        }
        assert_eq!(entries(&scratch.join("dots")), ["acme"]);
        let text = fs::read_to_string(dots(&scratch, "acme").file()).unwrap();
        assert_eq!(text, "# mine\n");
    }

    #[test]
    fn one_cut_off_half_made_does_not_stop_the_next() {
        let scratch = TempDir::new("dots-half-made");
        let half_made = scratch.join("dots/.acme.new");
        fs::create_dir_all(half_made.join(".git")).unwrap();
        create(&scratch, "acme").unwrap();
        assert_eq!(entries(&scratch.join("dots")), ["acme"]);
    }

    fn bring(scratch: &TempDir, repository: &Path) -> Result<()> {
        let source = repository.to_str().unwrap();
        dots(scratch, "acme")
            .begin(&scratch.join("dots.lock"))?
            .bring(|at| {
                isolated_git_in(
                    scratch.path(),
                    &["clone", "-q", source, at.to_str().unwrap()],
                );
                Ok(())
            })
    }

    #[test]
    fn a_repository_is_brought_whole_or_not_at_all() {
        let scratch = TempDir::new("dots-bring");
        let shared = scratch.join("shared");
        fs::create_dir_all(&shared).unwrap();
        isolated_git_in(&shared, &["init", "-q", "."]);
        isolated_git_in(&shared, &["commit", "-q", "--allow-empty", "-m", "x"]);
        let refused = bring(&scratch, &shared).unwrap_err().to_string();
        assert!(
            refused.starts_with("the repository has no dots.yaml"),
            "{refused}"
        );
        assert!(entries(&scratch.join("dots")).is_empty());

        fs::write(shared.join("dots.yaml"), "project:\n").unwrap();
        commit_everything_in(&shared);
        let refused = bring(&scratch, &shared).unwrap_err().to_string();
        assert!(refused.starts_with("dots.yaml:1: "), "{refused}");
        assert!(entries(&scratch.join("dots")).is_empty());

        let text = "projects:\n  back:\n    git: git@h:team/back\n";
        fs::write(shared.join("dots.yaml"), text).unwrap();
        commit_everything_in(&shared);
        bring(&scratch, &shared).unwrap();
        assert_eq!(entries(&scratch.join("dots")), ["acme"]);
        let acme = dots(&scratch, "acme");
        assert_eq!(fs::read_to_string(acme.file()).unwrap(), text);
        assert!(matches!(
            bring(&scratch, &shared),
            Err(DotsError::NameTaken { .. })
        ));
    }

    #[test]
    fn an_empty_repository_is_given_what_a_new_one_has() {
        let scratch = TempDir::new("dots-bring-empty");
        let shared = scratch.join("shared");
        fs::create_dir_all(&shared).unwrap();
        isolated_git_in(&shared, &["init", "-q", "."]);
        bring(&scratch, &shared).unwrap();
        let acme = dots(&scratch, "acme");
        assert_eq!(fs::read_to_string(acme.file()).unwrap(), SCAFFOLD);
    }
}
