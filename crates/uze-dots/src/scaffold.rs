//! Making a solution where there was none.

use std::{fs, path::Path};

use uze_core::{UzeError, persistence::write_atomic_within};

use crate::{DotsError, Operation, Result, Solution};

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
    /// Makes the solution's repository with a `dots.yaml` that declares
    /// nothing yet. Nothing is committed, no remote is added, and a failure
    /// leaves nothing behind.
    pub fn create(&self) -> Result<()> {
        let solution = self.solution();
        let Some(dots) = solution.root().parent() else {
            return Err(DotsError::NoDeclaration {
                solution: solution.root().to_path_buf(),
            });
        };
        fs::create_dir_all(dots).map_err(UzeError::write(dots))?;
        if let Some(taken) = Solution::taken(dots, solution.name())? {
            return Err(DotsError::NameTaken {
                solution: solution.name().clone(),
                path: taken,
            });
        }
        // Made beside it and renamed. No solution's name starts with a dot,
        // and the lock is held, so one found here was cut off half-made.
        let half_made = dots.join(format!(".{}.new", solution.name()));
        if half_made.exists() {
            fs::remove_dir_all(&half_made).map_err(UzeError::write(&half_made))?;
        }
        let made = make_repository(&half_made).and_then(|()| {
            fs::rename(&half_made, solution.root())
                .map_err(|error| UzeError::write(solution.root())(error).into())
        });
        if made.is_err() {
            let _ = fs::remove_dir_all(&half_made);
        }
        made
    }

    /// Gives a repository somebody made and left empty the `dots.yaml` of a
    /// new solution, and answers whether it did. One with commits and no
    /// `dots.yaml` is no solution.
    pub fn prepare(&self) -> Result<bool> {
        let solution = self.solution();
        match solution.read() {
            Ok(_) => return Ok(false),
            Err(DotsError::NoDeclaration { .. }) => {}
            Err(error) => return Err(error),
        }
        let commit = solution.git(&["rev-list", "--all", "--max-count=1"])?;
        if !commit.trim().is_empty() {
            return Err(DotsError::NoDeclaration {
                solution: solution.root().to_path_buf(),
            });
        }
        write_scaffold(solution.root())?;
        Ok(true)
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
    let file = root.join(crate::solution::FILE_NAME);
    Ok(write_atomic_within(root, &file, SCAFFOLD.as_bytes())?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Name, Remote};
    use uze_core::manifest::DeclaredMarketplace;
    use uze_testkit::{git::isolated_git_in, temp::TempDir};

    fn solution(scratch: &TempDir, name: &str) -> Solution {
        Solution::new(&scratch.join("dots"), name.parse().unwrap())
    }

    fn create(scratch: &TempDir, name: &str) -> Result<()> {
        solution(scratch, name)
            .begin(&scratch.join("solution.lock"))?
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
    fn a_new_solution_is_a_repository_with_one_file_and_no_commit() {
        let scratch = TempDir::new("dots-create");
        create(&scratch, "acme").unwrap();
        let acme = solution(&scratch, "acme");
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
        let acme = solution(&scratch, "acme");
        let operation = acme.begin(&scratch.join("solution.lock")).unwrap();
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
        fs::write(solution(&scratch, "acme").file(), "# mine\n").unwrap();
        for name in ["acme", "Acme"] {
            assert!(matches!(
                create(&scratch, name),
                Err(DotsError::NameTaken { .. })
            ));
        }
        assert_eq!(entries(&scratch.join("dots")), ["acme"]);
        let text = fs::read_to_string(solution(&scratch, "acme").file()).unwrap();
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

    #[test]
    fn only_an_empty_repository_is_prepared() {
        let scratch = TempDir::new("dots-prepare");
        let acme = solution(&scratch, "acme");
        fs::create_dir_all(acme.root()).unwrap();
        let prepare = || {
            acme.begin(&scratch.join("solution.lock"))
                .unwrap()
                .prepare()
        };
        assert!(matches!(prepare(), Err(DotsError::NotARepository { .. })));
        isolated_git_in(acme.root(), &["init", "-q", "."]);
        assert!(prepare().unwrap());
        assert!(!prepare().unwrap());

        fs::remove_file(acme.file()).unwrap();
        isolated_git_in(acme.root(), &["commit", "-q", "--allow-empty", "-m", "x"]);
        assert!(matches!(prepare(), Err(DotsError::NoDeclaration { .. })));
        assert!(!acme.file().exists());
    }
}
