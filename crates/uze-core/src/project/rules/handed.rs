//! The rules a checkout is handed beside its own: those of the dots it
//! belongs to, and those of plugins, each read where it is kept and named by
//! its absolute path. Which dots and which plugins is the caller's to
//! say; this module reads what they come to, as the rules engine does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{NotARuleFile, ProjectRules, RULES_DIR, Rule, is_rule_file, read_rule};
use crate::store::PackageId;

/// What is handed over beside a checkout's own rules.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Handed {
    /// The name and directory of the dots whose rules reach the
    /// checkout; none in a checkout of the dots itself, where they are
    /// its own.
    pub dots: Option<(String, PathBuf)>,
    /// The folder each plugin's rules are in.
    pub plugins: BTreeMap<PackageId, PathBuf>,
    /// What holds the checkout when more than one thing does, each as it is
    /// said to a person. Nothing is handed over then.
    pub held_by: Vec<String>,
}

/// The rules [`Handed`] comes to.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HandedRules {
    /// Who each rule is from, a dots' name or a plugin's identity, in
    /// the order they are handed over.
    pub from: Vec<(String, Vec<Rule>)>,
    /// The plugins left out because the checkout holds their rules as
    /// copies, which are its own.
    pub copied: Vec<PackageId>,
    pub not_rules: Vec<NotARuleFile>,
}

impl Handed {
    /// Reads the rules, for the checkout whose own are `own`. A folder that
    /// is gone holds none.
    pub fn read(&self, own: &ProjectRules) -> HandedRules {
        let mut found = HandedRules::default();
        let take = |from: &str, folder: &Path, found: &mut HandedRules| {
            let rules = rules_in(folder, &mut found.not_rules);
            if !rules.is_empty() {
                found.from.push((from.to_owned(), rules));
            }
        };
        if let Some((name, root)) = &self.dots {
            take(name, &root.join(RULES_DIR), &mut found);
        }
        for (id, folder) in &self.plugins {
            if own.holds_copies_of(id) {
                found.copied.push(id.clone());
                continue;
            }
            take(id.as_str(), folder, &mut found);
        }
        found
    }
}

impl ProjectRules {
    fn holds_copies_of(&self, plugin: &PackageId) -> bool {
        let folder = format!("{RULES_DIR}/{}/", plugin.as_str());
        self.rules
            .iter()
            .map(|rule| &rule.path)
            .chain(self.not_rules.iter().map(|file| &file.path))
            .any(|path| path.starts_with(&folder))
    }
}

fn rules_in(folder: &Path, not_rules: &mut Vec<NotARuleFile>) -> Vec<Rule> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_rule_file(path))
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|file| {
            read_rule(file, file.to_str()?)
                .map_err(|reason| not_rules.push(reason))
                .ok()
        })
        .collect()
}
