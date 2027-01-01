//! What `dots.yaml` declares, checked as it is read.
//!
//! A closed set of sections (ADR-063): a key nothing reads is refused
//! by name, so nobody declares something that changes nothing. Nothing of
//! one machine is in it: no path, and no plugin of one project.

use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

use uze_core::{
    authored::control_character,
    manifest::{BUILT_IN_MARKETPLACE, BUNDLED_PLUGINS, DeclaredMarketplace},
    path::is_anchored,
    store::{PackageId, is_valid_package_name, name_rule},
};

use crate::{
    DotsError, MainClone, Name, Remote, Result,
    placed::{self, Node, Placed},
    shown,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Declaration {
    /// By name. Each but the one built into UZE has its Git URL, and none
    /// has a `path`.
    pub marketplaces: BTreeMap<String, DeclaredMarketplace>,
    pub projects: BTreeMap<Name, Remote>,
}

impl Declaration {
    /// `path` is named in a refusal, and not read.
    pub(crate) fn parse(text: &str, path: &Path) -> Result<Self> {
        let root = placed::read(text, path)?;
        Reader { text, path }.declaration(&root)
    }

    /// The project `clone` is a clone of, by any of its remotes.
    pub fn project_of(&self, clone: &MainClone) -> Option<(&Name, &Remote)> {
        self.projects
            .iter()
            .find(|(_, remote)| clone.is_of(remote).unwrap_or(false))
    }

    /// Whether it names `plugin`, under that plugin's marketplace.
    pub(crate) fn declares(&self, plugin: &PackageId) -> bool {
        self.marketplace_of(plugin.plugin_name()) == Some(plugin.marketplace())
    }

    /// The marketplace `plugin` is declared under.
    pub fn marketplace_of(&self, plugin: &str) -> Option<&str> {
        self.marketplaces
            .iter()
            .find(|(_, declared)| declared.plugins.iter().any(|held| held == plugin))
            .map(|(name, _)| name.as_str())
    }
}

struct Reader<'a> {
    text: &'a str,
    path: &'a Path,
}

/// One key of a table, with the dotted place it is named by.
struct Entry<'a> {
    place: String,
    key: &'a str,
    value: &'a Placed,
    line: usize,
}

impl<'a> Reader<'a> {
    fn declaration(&self, root: &'a Placed) -> Result<Declaration> {
        let mut declaration = Declaration::default();
        for section in self.entries(root, "")? {
            match section.key {
                "marketplaces" => {
                    for entry in self.entries(section.value, &section.place)? {
                        let declared = self.marketplace(&entry, &declaration)?;
                        declaration
                            .marketplaces
                            .insert(entry.key.to_owned(), declared);
                    }
                }
                "projects" => {
                    for entry in self.entries(section.value, &section.place)? {
                        let (name, remote) = self.project(&entry, &declaration)?;
                        declaration.projects.insert(name, remote);
                    }
                }
                key => {
                    return self.refuse(
                        section.line,
                        format!(
                            "`{}` is not a section of dots.yaml, which declares `marketplaces` \
                             and `projects`; correct or remove it, or update uze if a newer one \
                             wrote it",
                            shown(key)
                        ),
                    );
                }
            }
        }
        Ok(declaration)
    }

    fn marketplace(
        &self,
        entry: &Entry<'a>,
        declared: &Declaration,
    ) -> Result<DeclaredMarketplace> {
        if !is_valid_package_name(entry.key) {
            return self.refuse(
                entry.line,
                format!(
                    "`{}` cannot name a marketplace: {}",
                    shown(entry.key),
                    name_rule(entry.key)
                ),
            );
        }
        let built_in = entry.key == BUILT_IN_MARKETPLACE;
        let mut marketplace = DeclaredMarketplace::default();
        for key in self.entries(entry.value, &entry.place)? {
            match key.key {
                "git" | "ref" | "subdirectory" if built_in => {
                    return self.refuse(
                        key.line,
                        format!(
                            "`{}` is not declared: the marketplace `{BUILT_IN_MARKETPLACE}` is \
                             built into UZE, so list its `plugins` alone",
                            key.place
                        ),
                    );
                }
                "git" => {
                    marketplace.git = Some(self.remote(&key)?.as_str().to_owned());
                }
                "ref" => marketplace.r#ref = Some(self.reference(&key)?),
                "subdirectory" => marketplace.subdirectory = Some(self.subdirectory(&key)?),
                "plugins" => marketplace.plugins = self.plugins(&key, entry.key, declared)?,
                "path" => {
                    return self.refuse(
                        key.line,
                        format!(
                            "`{}` is a place on one machine; declare the marketplace by its \
                             `git` URL, and link a copy you work on with `uze market link`",
                            key.place
                        ),
                    );
                }
                _ => {
                    return self.refuse(
                        key.line,
                        format!(
                            "`{}` is not a key of a marketplace, which has `git`, `ref`, \
                             `subdirectory` and `plugins`; correct or remove it",
                            key.place
                        ),
                    );
                }
            }
        }
        if marketplace.git.is_none() && !built_in {
            return self.refuse(
                entry.line,
                format!("`{}` has no source; give it its `git` URL", entry.place),
            );
        }
        Ok(marketplace)
    }

    fn project(&self, entry: &Entry<'a>, declared: &Declaration) -> Result<(Name, Remote)> {
        let name: Name = match entry.key.parse() {
            Ok(name) => name,
            Err(error) => {
                return self.refuse(entry.line, format!("in `projects`, {error}"));
            }
        };
        let mut remote = None;
        for key in self.entries(entry.value, &entry.place)? {
            match key.key {
                "git" => remote = Some(self.remote(&key)?),
                "path" => {
                    return self.refuse(
                        key.line,
                        format!(
                            "`{}` is a place on one machine; remove it, since each machine keeps \
                             where its clone is",
                            key.place
                        ),
                    );
                }
                "plugins" => {
                    return self.refuse(
                        key.line,
                        format!(
                            "`{}` cannot be: a plugin is installed for the machine, not for one \
                             project; list it under its marketplace, in `marketplaces`",
                            key.place
                        ),
                    );
                }
                _ => {
                    return self.refuse(
                        key.line,
                        format!(
                            "`{}` is not a key of a project, which has `git`; correct or remove \
                             it, or update uze if a newer one wrote it",
                            key.place
                        ),
                    );
                }
            }
        }
        let Some(remote) = remote else {
            return self.refuse(
                entry.line,
                format!("`{}` has no remote; give it its `git` URL", entry.place),
            );
        };
        for (other, held) in &declared.projects {
            if name.same_directory(other) {
                return self.refuse(
                    entry.line,
                    format!(
                        "`{name}` and `{other}` are one directory where case is ignored; rename \
                         one"
                    ),
                );
            }
            if remote.same_repository(held) {
                return self.refuse(
                    entry.line,
                    format!(
                        "`{name}` and `{other}` are the same repository, and a clone is of one \
                         project; keep one"
                    ),
                );
            }
        }
        Ok((name, remote))
    }

    fn plugins(
        &self,
        key: &Entry<'a>,
        marketplace: &str,
        declared: &Declaration,
    ) -> Result<Vec<String>> {
        let items = match &key.value.value {
            Node::Empty => return Ok(Vec::new()),
            Node::List(items) => items,
            _ => return self.refuse(key.line, format!("`{}` must be a list", key.place)),
        };
        let mut plugins: Vec<String> = Vec::with_capacity(items.len());
        for item in items {
            let line = item.start.line();
            let Node::Text(plugin) = &item.value else {
                return self.refuse(
                    line,
                    format!("`{}` must list names; quote this one", key.place),
                );
            };
            let refused = if !is_valid_package_name(plugin) {
                format!("cannot name a plugin: {}", name_rule(plugin))
            } else if marketplace == BUILT_IN_MARKETPLACE
                && BUNDLED_PLUGINS.contains(&plugin.as_str())
            {
                "is bundled with UZE, and every machine has it; remove it".to_owned()
            } else if plugins.contains(plugin) {
                format!("is listed twice under `{marketplace}`; keep one")
            } else if let Some(other) = declared.marketplace_of(plugin) {
                format!("is listed under `{other}` and under `{marketplace}`; keep one")
            } else {
                plugins.push(plugin.clone());
                continue;
            };
            return self.refuse(line, format!("`{}` {refused}", shown(plugin)));
        }
        Ok(plugins)
    }

    fn remote(&self, key: &Entry<'a>) -> Result<Remote> {
        Remote::parse(self.text_of(key)?).or_else(|error| match error {
            DotsError::InvalidRemote(why) => {
                self.refuse(key.line, format!("`{}` is refused: {why}", key.place))
            }
            other => Err(other),
        })
    }

    fn reference(&self, key: &Entry<'a>) -> Result<String> {
        let reference = self.text_of(key)?;
        if reference.is_empty()
            || reference.starts_with('-')
            || reference.chars().any(char::is_whitespace)
            || control_character(reference, true).is_some()
        {
            return self.refuse(
                key.line,
                format!(
                    "`{}` names no branch, tag or commit: `{}`",
                    key.place,
                    shown(reference)
                ),
            );
        }
        Ok(reference.to_owned())
    }

    fn subdirectory(&self, key: &Entry<'a>) -> Result<PathBuf> {
        let written = self.text_of(key)?;
        let path = Path::new(written);
        let inside = !written.is_empty()
            && !written.contains(['\\', ':'])
            && control_character(written, true).is_none()
            && !is_anchored(path)
            && path
                .components()
                .all(|component| matches!(component, Component::Normal(_)));
        if !inside {
            return self.refuse(
                key.line,
                format!(
                    "`{}` must be a directory inside the marketplace's repository, such as \
                     `market`: `{}`",
                    key.place,
                    shown(written)
                ),
            );
        }
        Ok(path.to_path_buf())
    }

    fn text_of(&self, key: &Entry<'a>) -> Result<&'a str> {
        match &key.value.value {
            Node::Text(text) => Ok(text),
            Node::Unquoted => self.refuse(
                key.line,
                format!("`{}` must be text; put it in quotes", key.place),
            ),
            _ => self.refuse(key.line, format!("`{}` must be text", key.place)),
        }
    }

    /// The keys of the table at `place`. A key with nothing under it is a
    /// heading, and declares nothing.
    fn entries(&self, table: &'a Placed, place: &str) -> Result<Vec<Entry<'a>>> {
        let keys = match &table.value {
            Node::Empty => return Ok(Vec::new()),
            Node::Table(keys) => keys,
            _ => {
                let what = if place.is_empty() { "the file" } else { place };
                return self.refuse(
                    table.start.line(),
                    format!("`{what}` must be keys and values"),
                );
            }
        };
        Ok(keys
            .iter()
            .map(|(key, value)| Entry {
                place: match place {
                    "" => shown(key),
                    _ => format!("{place}.{}", shown(key)),
                },
                key,
                value,
                line: placed::line_of_key(self.text, table.start.index(), key, value),
            })
            .collect())
    }

    fn refuse<T>(&self, line: usize, reason: String) -> Result<T> {
        Err(DotsError::Malformed {
            path: self.path.to_path_buf(),
            line: Some(line),
            reason,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUTHORED: &str = "\
# What the team shares.
marketplaces:
  acme:
    git: https://git.example.com/team/market
    ref: v1.2
    subdirectory: market
    plugins: [openspec, web]
  uze:
    plugins:
      - workspace
projects:
  back:
    git: git@git.example.com:team/back.git
  next.js:
    git: https://git.example.com/team/next.js
";

    fn parsed(text: &str) -> Result<Declaration> {
        Declaration::parse(text, Path::new("/dots/acme/dots.yaml"))
    }

    /// The line a refusal names, and the whole of what it says.
    fn refusal(text: &str) -> (usize, String) {
        match parsed(text).unwrap_err() {
            error @ DotsError::Malformed {
                line: Some(line), ..
            } => (line, error.to_string()),
            other => panic!("no line in {other:?}"),
        }
    }

    #[test]
    fn marketplaces_and_projects_are_read() {
        let declaration = parsed(AUTHORED).unwrap();
        assert_eq!(
            declaration.marketplaces["acme"],
            DeclaredMarketplace {
                git: Some("https://git.example.com/team/market".to_owned()),
                path: None,
                r#ref: Some("v1.2".to_owned()),
                subdirectory: Some(PathBuf::from("market")),
                plugins: vec!["openspec".to_owned(), "web".to_owned()],
            }
        );
        assert_eq!(declaration.marketplaces["uze"].plugins, ["workspace"]);
        let projects: Vec<_> = declaration
            .projects
            .iter()
            .map(|(name, remote)| (name.as_str(), remote.as_str()))
            .collect();
        assert_eq!(
            projects,
            [
                ("back", "git@git.example.com:team/back.git"),
                ("next.js", "https://git.example.com/team/next.js"),
            ]
        );
    }

    #[test]
    fn a_file_that_declares_nothing_is_valid() {
        for text in [
            "",
            "# only a comment\n",
            "projects:\n",
            "marketplaces:\nprojects:\n  # back:\n",
        ] {
            assert_eq!(parsed(text).unwrap(), Declaration::default(), "{text:?}");
        }
    }

    #[test]
    fn a_byte_order_mark_an_editor_wrote_is_no_part_of_it() {
        assert_eq!(
            parsed(&format!("\u{feff}{AUTHORED}")).unwrap(),
            parsed(AUTHORED).unwrap()
        );
    }

    /// Each refusal names the file, the line of the key and what to do.
    #[test]
    fn what_the_file_may_not_say_is_refused_at_its_line() {
        for (text, line, says) in [
            (
                "marketplaces:\nproject:\n  back:\n",
                2,
                &["`project`", "`projects`"][..],
            ),
            ("workspace:\n  delivery: push\n", 1, &["`workspace`"]),
            (
                "projects:\n  back:\n    git: git@h:t/back\n    path: /home/me/back\n",
                4,
                &["`projects.back.path`", "each machine keeps"],
            ),
            (
                "projects:\n  back:\n    git: git@h:t/back\n\n    plugins:\n      - flow\n",
                5,
                &["`projects.back.plugins`", "`marketplaces`"],
            ),
            (
                "projects:\n  back:\n    git: git@h:t/back\n    target: develop\n",
                4,
                &["`projects.back.target`"],
            ),
            (
                "marketplaces:\n  acme:\n    path: /home/me/market\n",
                3,
                &["`marketplaces.acme.path`", "`uze market link`"],
            ),
            (
                "marketplaces:\n  acme:\n    git: https://h/m\n    version: 1\n",
                4,
                &["`marketplaces.acme.version`"],
            ),
            (
                "projects:\n  ../back:\n    git: git@h:t/back\n",
                2,
                &["`../back`"],
            ),
            (
                "projects:\n  front:\n    git: git@h:t/front\n  back:\n",
                4,
                &["`projects.back`", "`git`"],
            ),
            (
                "marketplaces:\n  acme:\n    plugins: [flow]\n",
                2,
                &["`marketplaces.acme`", "`git`"],
            ),
            (
                "marketplaces:\n  Acme:\n    git: https://h/m\n",
                2,
                &["`Acme`", "`acme`"],
            ),
            (
                "marketplaces:\n  acme:\n    git: https://h/m\n    ref: 1.2\n",
                4,
                &["`marketplaces.acme.ref`", "quotes"],
            ),
            (
                "marketplaces:\n  acme:\n    git: https://h/m\n    ref: --upload-pack=x\n",
                4,
                &["`marketplaces.acme.ref`"],
            ),
            (
                "marketplaces:\n  acme:\n    git: https://h/m\n    plugins:\n      - flow\n      - flow\n",
                6,
                &["`flow`", "twice"],
            ),
            (
                "marketplaces:\n  a:\n    git: https://h/a\n    plugins: [flow]\n  b:\n    git: https://h/b\n    plugins: [flow]\n",
                7,
                &["`a`", "`b`"],
            ),
            (
                "marketplaces:\n  acme:\n    git: https://h/m\n    plugins: flow\n",
                4,
                &["`marketplaces.acme.plugins`", "list"],
            ),
            (
                "marketplaces:\n  acme:\n    git: https://h/m\n    plugins: [../flow]\n",
                4,
                &["`../flow`"],
            ),
            (
                "marketplaces:\n  uze:\n    git: https://h/m\n",
                3,
                &["built into UZE"],
            ),
            (
                "marketplaces:\n  uze:\n    plugins: [uze]\n",
                3,
                &["bundled"],
            ),
            (
                "projects:\n  back:\n    git: git@h:t/back\n  Back:\n    git: git@h:t/other\n",
                4,
                &["`Back`", "`back`"],
            ),
            (
                "projects:\n  back:\n    git: git@h:t/back.git\n  api:\n    git: https://h/t/back\n",
                4,
                &["same repository", "`api`", "`back`"],
            ),
            ("projects: [back]\n", 1, &["`projects`"]),
            ("- a\n", 1, &["keys and values"]),
            (
                "projects:\n  back:\n    git: git@h:t/a\n  back:\n    git: git@h:t/b\n",
                4,
                &["twice", "back"],
            ),
            ("projects: [\n", 2, &["YAML"]),
        ] {
            let (named, message) = refusal(text);
            assert_eq!(named, line, "{text}\n{message}");
            assert!(
                message.starts_with(&format!("/dots/acme/dots.yaml:{line}: ")),
                "{message}"
            );
            for part in says {
                assert!(message.contains(part), "{part} is not in {message}");
            }
        }
    }

    /// A key nested under one of its own name does not lend it its line.
    #[test]
    fn a_key_is_found_at_its_own_line() {
        let (line, _) = refusal("projects:\n  git:\n    # a comment\n    git: /srv/x\n");
        assert_eq!(line, 4);
        let (line, _) = refusal("\"projectz\":\n  projectz:\n    a: b\n");
        assert_eq!(line, 1);
        let (line, _) = refusal("projects: {back: {git: 'git@h:b', path: /x}}\n");
        assert_eq!(line, 1);
    }

    #[test]
    fn a_subdirectory_stays_inside_the_repository() {
        for refused in [
            "/etc",
            "..",
            "a/../..",
            "../market",
            "'a\\b'",
            "'C:x'",
            "\"\"",
            ".",
        ] {
            let (_, message) = refusal(&format!(
                "marketplaces:\n  acme:\n    git: https://h/m\n    subdirectory: {refused}\n"
            ));
            assert!(
                message.contains("`marketplaces.acme.subdirectory`"),
                "{message}"
            );
        }
    }

    #[test]
    fn nothing_of_the_file_acts_on_the_terminal_or_repeats_a_credential() {
        for text in [
            "\"x\\e[2Ky\": 1\n",
            "projects:\n  \"x\\e[2Ky\":\n    git: git@h:b\n",
            "projects:\n  back:\n    \"x\\e[2Ky\": 1\n",
            "projects:\n  back:\n    git: \"git@h:b\\e[2K\"\n",
            "marketplaces:\n  acme:\n    git: https://h/m\n    plugins: [\"x\\e[2Ky\"]\n",
            "marketplaces:\n  acme:\n    git: https://h/m\n    ref: \"x\\e[2Ky\"\n",
            "\"x\\e[2Ky\": 1\n\"x\\e[2Ky\": 2\n",
        ] {
            let message = parsed(text).unwrap_err().to_string();
            assert!(!message.contains('\u{1b}'), "{message:?}");
        }
        let (_, message) = refusal("projects:\n  back:\n    git: https://me:s3cret@h/b\n");
        assert!(message.contains("credential"), "{message}");
        assert!(!message.contains("s3cret"), "{message}");
        let (_, long) = refusal(&format!("{}: 1\n", "x".repeat(5000)));
        assert!(long.len() < 400, "{long}");
    }

    #[test]
    fn a_document_made_to_exhaust_the_parser_is_refused() {
        let aliased = parsed("projects: &x\n  back: {git: git@h:b}\nmarketplaces: *x\n");
        let message = aliased.unwrap_err().to_string();
        assert!(message.contains("alias"), "{message}");
        let nested = format!("projects: {}{}\n", "[".repeat(9000), "]".repeat(9000));
        let message = parsed(&nested).unwrap_err().to_string();
        assert!(
            message.contains("recursion depth limit exceeded: 65"),
            "{message}"
        );
    }
}
