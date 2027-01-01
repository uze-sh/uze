//! A solution: a Git repository a team shares, in UZE's home.

use std::{
    fs::File,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

use uze_core::{UzeError, digest, persistence::contained_destination};

use crate::{Declaration, DotsError, Name, Result};

const FILE_NAME: &str = "dots.yaml";

/// More than any team writes, and little enough to read before every launch.
const MAX_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Solution {
    name: Name,
    root: PathBuf,
}

/// `dots.yaml` as it was when it was read, with the digest of those bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub declaration: Declaration,
    pub(crate) digest: String,
}

impl Solution {
    /// The solution `name` among those in `dots`, the directory `UzeHome`
    /// keeps them in. Nothing is read or made.
    pub fn new(dots: &Path, name: Name) -> Self {
        Self {
            root: dots.join(name.as_str()),
            name,
        }
    }

    pub fn name(&self) -> &Name {
        &self.name
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn file(&self) -> PathBuf {
        self.root.join(FILE_NAME)
    }

    pub fn read(&self) -> Result<Snapshot> {
        self.snapshot_of(&self.text()?)
    }

    pub(crate) fn snapshot_of(&self, text: &str) -> Result<Snapshot> {
        Ok(Snapshot {
            declaration: Declaration::parse(text, &self.file())?,
            digest: digest_of(text),
        })
    }

    /// The file's text. It arrived with a repository, so a link out of it, a
    /// device and a file with no end are refused before they are read.
    pub(crate) fn text(&self) -> Result<String> {
        let path = self.file();
        let refused = |reason: &str| {
            Err(DotsError::Malformed {
                path: path.clone(),
                line: None,
                reason: reason.to_owned(),
            })
        };
        if let Err(error) = std::fs::symlink_metadata(&path) {
            return Err(match error.kind() {
                ErrorKind::NotFound | ErrorKind::NotADirectory => DotsError::NoDeclaration {
                    solution: self.root.clone(),
                },
                _ => UzeError::read(&path)(error).into(),
            });
        }
        let destination = match contained_destination(&self.root, &path) {
            Ok(destination) => destination,
            Err(UzeError::ProjectFileEscapes { .. }) => {
                return refused(
                    "it is a link that leads out of the solution; replace it with the file itself",
                );
            }
            Err(error) => return Err(error.into()),
        };
        if !destination.is_file() {
            return refused("it is not a file");
        }
        let mut bytes = Vec::new();
        File::open(&destination)
            .and_then(|file| file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
            .map_err(UzeError::read(&path))?;
        if bytes.len() > MAX_BYTES {
            return refused("it is larger than 256 KiB, which UZE does not read");
        }
        String::from_utf8(bytes).or_else(|_| refused("it is not UTF-8 text; save it as UTF-8"))
    }
}

pub(crate) fn digest_of(text: &str) -> String {
    digest::sha256(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uze_testkit::temp::TempDir;

    fn solution(scratch: &TempDir) -> Solution {
        let solution = Solution::new(scratch.path(), "acme".parse().unwrap());
        std::fs::create_dir_all(solution.root()).unwrap();
        solution
    }

    #[test]
    fn a_solution_is_read_from_its_own_directory() {
        let scratch = TempDir::new("dots-read");
        let solution = solution(&scratch);
        std::fs::write(
            scratch.join("acme/dots.yaml"),
            "projects:\n  back:\n    git: git@h:t/back\n",
        )
        .unwrap();
        let read = solution.read().unwrap();
        assert!(
            read.declaration
                .projects
                .contains_key(&"back".parse().unwrap())
        );
        assert!(read.digest.starts_with("sha256:"));
    }

    #[test]
    fn a_directory_with_no_file_declares_no_solution() {
        let scratch = TempDir::new("dots-absent");
        let absent = Solution::new(scratch.path(), "nothing".parse().unwrap());
        for solution in [solution(&scratch), absent] {
            assert!(matches!(
                solution.read(),
                Err(DotsError::NoDeclaration { .. })
            ));
        }
    }

    #[test]
    fn a_file_past_the_bound_or_that_is_no_text_is_refused() {
        let scratch = TempDir::new("dots-bounds");
        let solution = solution(&scratch);
        let mut text = vec![b'#'; MAX_BYTES];
        std::fs::write(solution.file(), &text).unwrap();
        assert!(solution.read().is_ok());
        text.push(b'#');
        std::fs::write(solution.file(), &text).unwrap();
        assert!(solution.read().unwrap_err().to_string().contains("256 KiB"));
        std::fs::write(solution.file(), b"projects: \xff\n").unwrap();
        assert!(solution.read().unwrap_err().to_string().contains("UTF-8"));
        std::fs::remove_file(solution.file()).unwrap();
        std::fs::create_dir(solution.file()).unwrap();
        assert!(
            solution
                .read()
                .unwrap_err()
                .to_string()
                .contains("not a file")
        );
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn a_link_is_followed_only_inside_the_solution() {
        let scratch = TempDir::new("dots-link");
        let solution = solution(&scratch);
        std::fs::write(scratch.join("secret"), "token: s3cret\n").unwrap();
        std::os::unix::fs::symlink("../secret", solution.file()).unwrap();
        let message = solution.read().unwrap_err().to_string();
        assert!(message.contains("out of the solution"), "{message}");
        assert!(!message.contains("s3cret"), "{message}");

        std::fs::remove_file(solution.file()).unwrap();
        std::fs::write(solution.root().join("shared.yaml"), "projects:\n").unwrap();
        std::os::unix::fs::symlink("shared.yaml", solution.file()).unwrap();
        assert!(solution.read().is_ok());
    }
}
