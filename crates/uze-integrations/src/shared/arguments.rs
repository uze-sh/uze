//! The directories a command line names, for a harness that loads its
//! configuration from them as from the one it is started in.

use std::{ffi::OsString, path::PathBuf};

/// A flag whose value is a directory, in every spelling its harness takes.
pub(crate) struct DirectoryFlag {
    /// Spellings whose value is the next word, or follows an `=`.
    pub names: &'static [&'static str],
    /// A short one whose value may also follow with nothing between.
    pub attached: Option<&'static str>,
    /// Whether every word up to the next flag is a value of it.
    pub takes_many: bool,
}

impl DirectoryFlag {
    /// Each value of it in `arguments`, wherever it is, a subcommand's
    /// included. The words after a literal `--` are no flag's.
    pub(crate) fn values(&self, arguments: &[OsString]) -> Vec<PathBuf> {
        let mut values = Vec::new();
        let mut words = arguments.iter().take_while(|word| *word != "--").peekable();
        while let Some(word) = words.next() {
            if self.names.iter().any(|name| word == name) {
                values.extend(words.next().map(PathBuf::from));
                while self.takes_many
                    && let Some(value) = words.next_if(|word| !is_flag(word))
                {
                    values.push(value.into());
                }
            } else if let Some(value) = word.to_str().and_then(|word| self.value_within(word)) {
                values.push(value.into());
            }
        }
        values
    }

    fn value_within<'a>(&self, word: &'a str) -> Option<&'a str> {
        self.names
            .iter()
            .find_map(|name| word.strip_prefix(name)?.strip_prefix('='))
            .or_else(|| word.strip_prefix(self.attached?))
    }
}

/// Each word that is no flag and each value after a flag's `=`, for a harness
/// that takes a directory as a word: a flag's value and a message are among
/// them, and name no directory of a dots.
pub(crate) fn words(arguments: &[OsString]) -> Vec<PathBuf> {
    arguments
        .iter()
        .filter_map(|word| {
            if !is_flag(word) {
                return Some(word.into());
            }
            let (_, value) = word.to_str()?.split_once('=')?;
            Some(value.into())
        })
        .collect()
}

fn is_flag(word: &OsString) -> bool {
    word.as_encoded_bytes().starts_with(b"-")
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLAG: DirectoryFlag = DirectoryFlag {
        names: &["--cd", "-C"],
        attached: Some("-C"),
        takes_many: false,
    };

    fn arguments(line: &str) -> Vec<OsString> {
        line.split_whitespace().map(OsString::from).collect()
    }

    fn named(flag: &DirectoryFlag, line: &str) -> Vec<String> {
        flag.values(&arguments(line))
            .iter()
            .map(|path| path.display().to_string())
            .collect()
    }

    #[test]
    fn a_value_is_read_in_every_spelling() {
        for line in ["--cd a", "--cd=a", "-C a", "-C=a", "-Ca", "exec --cd a go"] {
            assert_eq!(named(&FLAG, line), ["a"], "{line}");
        }
        for line in ["", "a", "--cdx a", "--cd", "-- --cd a", "-c a"] {
            assert!(named(&FLAG, line).is_empty(), "{line}");
        }
        assert_eq!(named(&FLAG, "--cd a -C b"), ["a", "b"]);
    }

    #[test]
    fn a_flag_that_takes_many_ends_at_the_next_one() {
        let many = DirectoryFlag {
            names: &["--add-dir"],
            attached: None,
            takes_many: true,
        };
        assert_eq!(
            named(&many, "--add-dir a b --print c --add-dir=d e"),
            ["a", "b", "d"]
        );
    }

    #[test]
    fn every_word_that_is_no_flag_may_be_the_directory() {
        let found = words(&arguments("--session s dir --auto --dir=other"));
        assert_eq!(found, ["s", "dir", "other"].map(PathBuf::from));
    }
}
