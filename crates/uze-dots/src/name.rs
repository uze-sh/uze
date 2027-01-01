//! The name of a solution or of a project in one.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::{DotsError, shown};

const MAX_LENGTH: usize = 100;

/// A name that is one directory on every platform: it comes from a file
/// somebody else may have written, and a directory is made from it.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(try_from = "String")]
pub struct Name(String);

impl Name {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether a filesystem that ignores case holds both as one directory.
    pub(crate) fn same_directory(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

impl FromStr for Name {
    type Err = DotsError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let refused = |why: &str| {
            Err(DotsError::InvalidName(format!(
                "`{}` cannot be a name: {why}",
                shown(value)
            )))
        };
        if value.is_empty() || value.len() > MAX_LENGTH {
            return refused("it has 1 to 100 characters");
        }
        if !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        {
            return refused(
                "it is one directory name, of letters without accents, digits, `-`, `_` and `.`",
            );
        }
        if value.starts_with(['.', '-']) || value.ends_with('.') {
            return refused("it starts with a letter, a digit or `_`, and does not end with `.`");
        }
        if is_a_device_on_windows(value) {
            return refused("Windows keeps it for a device");
        }
        Ok(Self(value.to_owned()))
    }
}

impl TryFrom<String> for Name {
    type Error = DotsError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl fmt::Display for Name {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Refused on every platform: the file that holds the name is shared.
fn is_a_device_on_windows(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|device| {
            stem.strip_prefix(device)
                .is_some_and(|port| port.len() == 1 && port.as_bytes()[0].is_ascii_digit())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_directory_on_every_platform() {
        for accepted in [
            "acme", "back", "next.js", "My_App-2", "_x", "console", "com",
        ] {
            assert_eq!(accepted.parse::<Name>().unwrap().as_str(), accepted);
        }
        for refused in [
            "",
            ".",
            "..",
            "../back",
            "a/b",
            "a\\b",
            ".hidden",
            "-rf",
            "back.",
            "a b",
            "c:x",
            "serviço",
            "a\nb",
            "nul",
            "COM1",
            "lpt9.txt",
            &"a".repeat(MAX_LENGTH + 1),
        ] {
            assert!(refused.parse::<Name>().is_err(), "{refused:?} was accepted");
        }
        assert!("a".repeat(MAX_LENGTH).parse::<Name>().is_ok());
    }

    #[test]
    fn a_refused_name_is_shown_without_acting_on_the_terminal() {
        let reason = "x\u{1b}[2Jy".parse::<Name>().unwrap_err().to_string();
        assert!(!reason.contains('\u{1b}'), "{reason}");
        assert!(reason.contains("\\u{1b}"), "{reason}");
    }
}
