//! What removing UZE's home would lose of the dots in it.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::Serialize;
use uze_core::{UzeError, home::UzeHome};
use uze_dots::{Name, Solution};

/// Something of a dots that is nowhere else.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DotsToLose {
    pub dots: String,
    pub path: PathBuf,
    pub uncommitted: bool,
    pub unpushed: usize,
    /// What Git was told to ignore there, so it says nothing of it.
    pub ignored: Vec<PathBuf>,
    /// Why what it holds cannot be told.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unknown: Option<String>,
}

/// What a person said may be lost with the home.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MayLose {
    Nothing,
    /// The ignored files the plan named to them, and nothing more.
    Ignored,
    Everything,
}

impl DotsToLose {
    fn new(dots: String, path: PathBuf) -> Self {
        Self {
            dots,
            path,
            uncommitted: false,
            unpushed: 0,
            ignored: Vec::new(),
            unknown: None,
        }
    }

    /// Whether it is work, and not only what Git ignores.
    fn is_work(&self) -> bool {
        self.uncommitted || self.unpushed > 0 || self.unknown.is_some()
    }

    fn is_within(&self, shown: &[Self]) -> bool {
        self.ignored.iter().all(|file| {
            shown
                .iter()
                .any(|known| known.path == self.path && known.ignored.contains(file))
        })
    }

    /// What of it would be lost, in a few words each.
    pub fn said(&self) -> Vec<String> {
        let mut said = Vec::new();
        said.extend(self.unknown.clone());
        if self.uncommitted {
            said.push("changes not committed".to_owned());
        }
        match self.unpushed {
            0 => {}
            1 => said.push("1 commit not pushed".to_owned()),
            many => said.push(format!("{many} commits not pushed")),
        }
        said.extend(self.ignored.iter().map(|file| {
            let file = file.strip_prefix(&self.path).unwrap_or(file);
            format!(
                "{}, which Git ignores",
                uze_core::authored::inert_line(&file.display().to_string())
            )
        }));
        said
    }
}

/// Everything in the directory of the dots that would be lost with it. A
/// link loses only the link, an empty entry is nothing, and what is no dots,
/// or cannot be asked, is said to be unknown: nothing goes unseen.
pub(in crate::application) fn dots_to_lose(home: &UzeHome) -> Vec<DotsToLose> {
    let directory = home.dots_dir();
    if directory.is_symlink() {
        return Vec::new();
    }
    let unreadable = |error: io::Error| {
        vec![DotsToLose {
            unknown: Some(error.to_string()),
            ..DotsToLose::new("dots".to_owned(), directory.clone())
        }]
    };
    let entries = match fs::read_dir(&directory) {
        Ok(entries) => entries.collect::<io::Result<Vec<_>>>(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => return unreadable(error),
    };
    let mut entries = match entries {
        Ok(entries) => entries,
        Err(error) => return unreadable(error),
    };
    entries.sort_by_key(fs::DirEntry::file_name);
    entries
        .into_iter()
        .filter(|entry| !entry.path().is_symlink() && !holds_nothing(&entry.path()))
        .filter_map(|entry| {
            let named = entry.file_name().to_string_lossy().into_owned();
            let held = match named.parse::<Name>() {
                Ok(name) if entry.path().is_dir() => Solution::new(&directory, name)
                    .unshared(home.root())
                    .map_err(|error| error.to_string()),
                _ => Err(no_dots(&named)),
            };
            let mut lost = DotsToLose::new(named, entry.path());
            match held {
                Ok(unshared) => {
                    lost.uncommitted = unshared.uncommitted;
                    lost.unpushed = unshared.unpushed;
                    lost.ignored = unshared.ignored;
                }
                Err(unknown) => lost.unknown = Some(unknown),
            }
            (lost.is_work() || !lost.ignored.is_empty()).then_some(lost)
        })
        .collect()
}

/// Whether nobody would miss `entry`: it is empty, but for the note a file
/// manager leaves in the directories it opens.
fn holds_nothing(entry: &Path) -> bool {
    let left_by_a_file_manager =
        |path: &Path| path.file_name().is_some_and(|name| name == ".DS_Store") && path.is_file();
    if entry.is_dir() {
        return fs::read_dir(entry).is_ok_and(|mut held| {
            held.all(|held| held.is_ok_and(|held| left_by_a_file_manager(&held.path())))
        });
    }
    left_by_a_file_manager(entry) || fs::metadata(entry).is_ok_and(|entry| entry.len() == 0)
}

fn no_dots(entry: &str) -> String {
    match Solution::half_made(entry) {
        Some(name) => format!(
            "it was left half-made; `uze dots add` or `uze dots init`, whichever was making \
             `{name}`, clears it when run again"
        ),
        None => "it is no dots, and uze does not know what it holds".to_owned(),
    }
}

/// Refuses to lose `losing` beyond what the person said may be: `shown` is
/// what the plan they read named.
pub(in crate::application) fn refuse_to_lose(
    losing: &[DotsToLose],
    shown: &[DotsToLose],
    may_lose: MayLose,
) -> uze_core::Result<()> {
    let kept: Vec<String> = losing
        .iter()
        .filter(|lost| match may_lose {
            MayLose::Everything => false,
            MayLose::Ignored => lost.is_work() || !lost.is_within(shown),
            MayLose::Nothing => true,
        })
        .map(|lost| {
            format!(
                "  {}: {}",
                uze_core::authored::inert_line(&lost.dots),
                lost.said().join(", ")
            )
        })
        .collect();
    if kept.is_empty() {
        return Ok(());
    }
    Err(UzeError::UninstallRefused {
        reason: format!(
            "nothing was removed: these dots hold what nobody else has:\n{}\n\
             commit and push it, or remove it all the same",
            kept.join("\n")
        ),
        next: "uze uninstall --purge --force".to_owned(),
    })
}
