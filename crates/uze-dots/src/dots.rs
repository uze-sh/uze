//! A dots: a Git repository a team shares, in UZE's home.

use std::{
    fs::File,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

use uze_core::{UzeError, persistence::contained_destination};

use crate::{Declaration, DotsError, Name, Result};

pub(crate) const FILE_NAME: &str = "dots.yaml";

/// More than any team writes, and little enough to read before every launch.
const MAX_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Dots {
    name: Name,
    root: PathBuf,
}

impl Dots {
    /// The dots `name` among those in `shelf`, the directory `UzeHome`
    /// keeps them in. Nothing is read or made.
    pub fn new(shelf: &Path, name: Name) -> Self {
        Self {
            root: shelf.join(name.as_str()),
            name,
        }
    }

    /// One whose directory is already known.
    pub(crate) fn at(name: Name, root: PathBuf) -> Self {
        Self { name, root }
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

    /// What its `dots.yaml` declares now.
    pub fn read(&self) -> Result<Declaration> {
        self.declared_in(&self.text()?)
    }

    pub(crate) fn declared_in(&self, text: &str) -> Result<Declaration> {
        Declaration::parse(text, &self.file())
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
                    dots: self.root.clone(),
                },
                _ => UzeError::read(&path)(error).into(),
            });
        }
        let destination = match contained_destination(&self.root, &path) {
            Ok(destination) => destination,
            Err(UzeError::ProjectFileEscapes { .. }) => {
                return refused(
                    "it is a link that leads out of the repository; replace it with the file itself",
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
            return refused("it is larger than 256 KiB, which uze does not read");
        }
        String::from_utf8(bytes).or_else(|_| refused("it is not UTF-8 text; save it as UTF-8"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uze_testkit::temp::TempDir;

    fn dots(scratch: &TempDir) -> Dots {
        let dots = Dots::new(scratch.path(), "acme".parse().unwrap());
        std::fs::create_dir_all(dots.root()).unwrap();
        dots
    }

    #[test]
    fn a_dots_is_read_from_its_own_directory() {
        let scratch = TempDir::new("dots-read");
        let dots = dots(&scratch);
        std::fs::write(
            scratch.join("acme/dots.yaml"),
            "projects:\n  back:\n    git: git@h:t/back\n",
        )
        .unwrap();
        let read = dots.read().unwrap();
        assert!(read.projects.contains_key(&"back".parse().unwrap()));
    }

    #[test]
    fn a_directory_with_no_file_declares_no_dots() {
        let scratch = TempDir::new("dots-absent");
        let absent = Dots::new(scratch.path(), "nothing".parse().unwrap());
        for dots in [dots(&scratch), absent] {
            assert!(matches!(dots.read(), Err(DotsError::NoDeclaration { .. })));
        }
    }

    #[test]
    fn a_file_past_the_bound_or_that_is_no_text_is_refused() {
        let scratch = TempDir::new("dots-bounds");
        let dots = dots(&scratch);
        let mut text = vec![b'#'; MAX_BYTES];
        std::fs::write(dots.file(), &text).unwrap();
        assert!(dots.read().is_ok());
        text.push(b'#');
        std::fs::write(dots.file(), &text).unwrap();
        assert!(dots.read().unwrap_err().to_string().contains("256 KiB"));
        std::fs::write(dots.file(), b"projects: \xff\n").unwrap();
        assert!(dots.read().unwrap_err().to_string().contains("UTF-8"));
        std::fs::remove_file(dots.file()).unwrap();
        std::fs::create_dir(dots.file()).unwrap();
        assert!(dots.read().unwrap_err().to_string().contains("not a file"));
    }

    // A symbolic link, which Windows lets an ordinary account make only in developer mode.
    #[cfg(unix)]
    #[test]
    fn a_link_is_followed_only_inside_the_dots() {
        let scratch = TempDir::new("dots-link");
        let dots = dots(&scratch);
        std::fs::write(scratch.join("secret"), "token: s3cret\n").unwrap();
        std::os::unix::fs::symlink("../secret", dots.file()).unwrap();
        let message = dots.read().unwrap_err().to_string();
        assert!(message.contains("out of the repository"), "{message}");
        assert!(!message.contains("s3cret"), "{message}");

        std::fs::remove_file(dots.file()).unwrap();
        std::fs::write(dots.root().join("shared.yaml"), "projects:\n").unwrap();
        std::os::unix::fs::symlink("shared.yaml", dots.file()).unwrap();
        assert!(dots.read().is_ok());
    }
}
