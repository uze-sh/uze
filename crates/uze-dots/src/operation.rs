//! Changing a solution, one process at a time.

use std::{path::Path, time::Duration};

use uze_core::{
    UzeError,
    manifest::{BUILT_IN_MARKETPLACE, DeclaredMarketplace, edit::ManifestDocument},
    persistence::FileLock,
};

use crate::{Declaration, DotsError, Name, Remote, Result, Solution};

/// Enough for another command that only edits the file. One that clones runs
/// for minutes, and waiting for it in silence reads as a hang.
const PATIENCE: Duration = Duration::from_secs(2);
const RETRY: Duration = Duration::from_millis(20);

/// The right to change a solution, held until it is dropped. What takes
/// several steps, such as cloning its projects, holds one throughout.
pub struct Operation<'a> {
    solution: &'a Solution,
    _held: FileLock,
}

impl Solution {
    /// Takes the solution's lock, at the path `UzeHome` names for it, or
    /// answers [`DotsError::Busy`] when another process keeps it.
    pub fn begin(&self, lock: &Path) -> Result<Operation<'_>> {
        match FileLock::acquire(lock, PATIENCE, RETRY) {
            Ok(held) => Ok(Operation {
                solution: self,
                _held: held,
            }),
            Err(UzeError::MutationInProgress { .. }) => Err(DotsError::Busy(self.name().clone())),
            Err(error) => Err(error.into()),
        }
    }
}

/// Edits to `dots.yaml`, each written at once and answering whether the file
/// changed. Everything around what is edited keeps its bytes, and nothing is
/// committed.
impl Operation<'_> {
    pub(crate) fn solution(&self) -> &Solution {
        self.solution
    }

    /// Whether [`declare_project`](Self::declare_project) would accept the
    /// name, asked before a repository is cloned for it.
    pub fn admits_project(&self, name: &Name, remote: &Remote) -> Result<()> {
        declares(&self.solution.read()?, name, remote).map(|_| ())
    }

    pub fn declare_project(&self, name: &Name, remote: &Remote) -> Result<bool> {
        self.edit(|declaration, document| {
            if declares(declaration, name, remote)? {
                return Ok(());
            }
            document.set_in(
                "projects",
                name.as_str(),
                &std::collections::BTreeMap::from([("git", remote.as_str())]),
            )?;
            declaration.projects.insert(name.clone(), remote.clone());
            Ok(())
        })
    }

    /// Lists `plugin` under `marketplace`. Where the marketplace is declared
    /// already, its source is the team's and `source` is not written.
    pub fn declare_plugin(
        &self,
        marketplace: &str,
        source: &DeclaredMarketplace,
        plugin: &str,
    ) -> Result<bool> {
        self.edit(|declaration, document| {
            if let Some(declared) = declaration.marketplaces.get_mut(marketplace) {
                if !declared.plugins.iter().any(|held| held == plugin) {
                    document.push_unique(&format!("marketplaces.{marketplace}.plugins"), plugin)?;
                    declared.plugins.push(plugin.to_owned());
                }
                return Ok(());
            }
            let declared = DeclaredMarketplace {
                plugins: vec![plugin.to_owned()],
                ..source.clone()
            };
            document.set_in("marketplaces", marketplace, &declared)?;
            declaration
                .marketplaces
                .insert(marketplace.to_owned(), declared);
            Ok(())
        })
    }

    /// Takes `plugin` out of `marketplace`, whose source stays.
    pub fn undeclare_plugin(&self, marketplace: &str, plugin: &str) -> Result<bool> {
        self.edit(|declaration, document| {
            let Some(declared) = declaration.marketplaces.get_mut(marketplace) else {
                return Ok(());
            };
            let before = declared.plugins.len();
            declared.plugins.retain(|held| held != plugin);
            if declared.plugins.len() == before {
                return Ok(());
            }
            // The one built into UZE has no source to keep.
            if declared.plugins.is_empty() && marketplace == BUILT_IN_MARKETPLACE {
                declaration.marketplaces.remove(marketplace);
                document.unset_under_heading("marketplaces", marketplace)?;
            } else {
                document.remove_from(&format!("marketplaces.{marketplace}.plugins"), plugin)?;
            }
            Ok(())
        })
    }

    /// Makes one change twice, to what the file declares and to its text, and
    /// writes the text only when it reads back as the first: a file laid out
    /// in a way the editor mistakes is left for its author.
    fn edit(
        &self,
        change: impl FnOnce(&mut Declaration, &mut ManifestDocument) -> Result<()>,
    ) -> Result<bool> {
        let path = self.solution.file();
        let text = self.solution.text()?;
        let refused = |reason: String| DotsError::Malformed {
            path: path.clone(),
            line: None,
            reason,
        };
        let mut wanted = self.solution.declared_in(&text)?;
        // The editor says "agents.yaml" of any file it cannot edit.
        let unedited = |error| match error {
            DotsError::Core(UzeError::MalformedManifest { reason, .. }) => refused(reason),
            other => other,
        };
        let mut document =
            ManifestDocument::from_source(&path, &text).map_err(|error| unedited(error.into()))?;
        change(&mut wanted, &mut document).map_err(unedited)?;
        if document.source() == text {
            return Ok(false);
        }
        let written = self
            .solution
            .declared_in(document.source())
            .map_err(|error| {
                let why = match error {
                    DotsError::Malformed { reason, .. } => reason,
                    other => other.to_string(),
                };
                refused(format!("nothing was written, because {why}"))
            })?;
        if written != wanted {
            return Err(refused(
                "nothing was written, because uze cannot edit it as it is laid out; make this \
                 change by hand"
                    .to_owned(),
            ));
        }
        document.save()?;
        Ok(true)
    }
}

/// Whether `name` is declared as `remote` already. One declared as another
/// repository is refused.
fn declares(declaration: &Declaration, name: &Name, remote: &Remote) -> Result<bool> {
    match declaration.projects.get(name) {
        None => Ok(false),
        Some(declared) if declared.same_repository(remote) => Ok(true),
        Some(declared) => Err(DotsError::ProjectDeclared {
            project: name.clone(),
            remote: declared.as_str().to_owned(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uze_testkit::temp::TempDir;

    const AUTHORED: &str = "\
# What the team shares.
marketplaces:
  # pinned until #431
  acme:
    git: 'https://git.example.com/team/market'   # ours
    plugins:
      - openspec  # specs
      - web

projects:
  front: { git: \"git@git.example.com:team/front.git\" }   # the site
  # the API
  back:
    git: git@git.example.com:team/back.git
";

    struct World {
        scratch: TempDir,
        solution: Solution,
    }

    impl World {
        fn new(text: &str) -> Self {
            let scratch = TempDir::new("dots-edit");
            let solution = Solution::new(scratch.path(), "acme".parse().unwrap());
            std::fs::create_dir_all(solution.root()).unwrap();
            std::fs::write(solution.file(), text).unwrap();
            Self { scratch, solution }
        }

        fn begin(&self) -> Operation<'_> {
            self.solution
                .begin(&self.scratch.join("acme.lock"))
                .unwrap()
        }

        fn text(&self) -> String {
            std::fs::read_to_string(self.solution.file()).unwrap()
        }
    }

    fn remote(written: &str) -> Remote {
        Remote::parse(written).unwrap()
    }

    fn from_git(url: &str) -> DeclaredMarketplace {
        DeclaredMarketplace {
            git: Some(url.to_owned()),
            ..DeclaredMarketplace::default()
        }
    }

    /// What is in `after` and not in `before`, and that nothing else moved.
    fn lines_added(before: &str, after: &str) -> Vec<String> {
        let mut kept = before.lines().peekable();
        let added = after
            .lines()
            .filter(|line| kept.next_if_eq(line).is_none())
            .map(str::to_owned)
            .collect();
        assert_eq!(kept.next(), None, "a line was changed or moved:\n{after}");
        added
    }

    #[test]
    fn declaring_a_project_adds_its_lines_and_moves_nothing() {
        let world = World::new(AUTHORED);
        let changed = world
            .begin()
            .declare_project(
                &"next.js".parse().unwrap(),
                &remote("git@git.example.com:team/next.js.git"),
            )
            .unwrap();
        assert!(changed);
        assert_eq!(
            lines_added(AUTHORED, &world.text()),
            [
                "  next.js:",
                "    git: git@git.example.com:team/next.js.git"
            ]
        );
    }

    #[test]
    fn a_project_declared_already_is_not_written_again() {
        let world = World::new(AUTHORED);
        let operation = world.begin();
        let back = "back".parse().unwrap();
        assert!(
            !operation
                .declare_project(&back, &remote("https://git.example.com/team/back"))
                .unwrap()
        );
        let error = operation
            .declare_project(&back, &remote("https://git.example.com/team/other"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("team/back.git"), "{error}");
        let error = operation
            .declare_project(
                &"api".parse().unwrap(),
                &remote("https://git.example.com/team/back"),
            )
            .unwrap_err()
            .to_string();
        assert!(error.contains("same repository"), "{error}");
        assert_eq!(world.text(), AUTHORED);
    }

    #[test]
    fn a_plugin_is_listed_under_its_marketplace_and_keeps_every_comment() {
        let world = World::new(AUTHORED);
        let operation = world.begin();
        let elsewhere = from_git("https://elsewhere.example.com/market");
        assert!(
            operation
                .declare_plugin("acme", &elsewhere, "flow")
                .unwrap()
        );
        assert!(
            !operation
                .declare_plugin("acme", &elsewhere, "flow")
                .unwrap()
        );
        assert_eq!(lines_added(AUTHORED, &world.text()), ["      - flow"]);

        assert!(operation.undeclare_plugin("acme", "flow").unwrap());
        assert!(!operation.undeclare_plugin("acme", "flow").unwrap());
        assert!(!operation.undeclare_plugin("other", "flow").unwrap());
        assert_eq!(world.text(), AUTHORED);
    }

    #[test]
    fn the_source_of_a_marketplace_outlives_its_last_plugin() {
        let world = World::new(AUTHORED);
        let operation = world.begin();
        operation.undeclare_plugin("acme", "openspec").unwrap();
        operation.undeclare_plugin("acme", "web").unwrap();
        let acme = &world.solution.read().unwrap().marketplaces["acme"];
        assert_eq!(acme, &from_git("https://git.example.com/team/market"));
        assert!(world.text().contains("# pinned until #431"));
        assert!(operation.declare_plugin("acme", acme, "web").unwrap());
    }

    #[test]
    fn a_first_entry_lands_under_its_heading_or_makes_it() {
        let text = "# ours\nprojects:\n  # back: where the API is\n";
        let world = World::new(text);
        let operation = world.begin();
        operation
            .declare_project(&"back".parse().unwrap(), &remote("git@h:t/back"))
            .unwrap();
        operation
            .declare_plugin("acme", &from_git("https://h/m"), "flow")
            .unwrap();
        operation
            .declare_plugin("uze", &DeclaredMarketplace::default(), "workspace")
            .unwrap();
        assert_eq!(world.text().matches("projects:").count(), 1);
        lines_added(text, &world.text());
        let read = world.solution.read().unwrap();
        assert_eq!(read.projects.len(), 1);
        assert_eq!(read.marketplaces["acme"].plugins, ["flow"]);
    }

    #[test]
    fn the_built_in_marketplace_goes_with_its_last_plugin_and_takes_no_other_line() {
        let kept = ["# head\nmarketplaces:\n", "# tail\nprojects:\n"];
        let built_in = "  # about uze\n  uze:\n    plugins: [workspace]\n";
        let world = World::new(&format!("{}{built_in}{}", kept[0], kept[1]));
        assert!(world.begin().undeclare_plugin("uze", "workspace").unwrap());
        assert_eq!(world.text(), kept.concat());

        let world = World::new("marketplaces: {uze: {plugins: [workspace]}}\nprojects:\n");
        assert!(world.begin().undeclare_plugin("uze", "workspace").unwrap());
        assert_eq!(world.text(), "projects:\n");
    }

    #[test]
    fn a_declaration_the_file_may_not_hold_is_not_written() {
        let world = World::new(AUTHORED);
        let operation = world.begin();
        let on_this_disk = DeclaredMarketplace {
            path: Some("/home/me/market".into()),
            ..DeclaredMarketplace::default()
        };
        let error = operation
            .declare_plugin("mine", &on_this_disk, "flow")
            .unwrap_err()
            .to_string();
        assert!(error.contains("uze market link"), "{error}");
        let error = operation
            .declare_plugin("other", &from_git("https://h/m"), "web")
            .unwrap_err()
            .to_string();
        assert!(error.contains("`acme`"), "{error}");
        assert_eq!(world.text(), AUTHORED);
    }

    #[test]
    fn a_layout_the_editor_mistakes_is_left_as_it_is() {
        for text in [
            "marketplaces:\n  acme:\n    git: https://h/m\n    plugins:\n      # none yet\n",
            "marketplaces:\n  acme: &acme\n    git: https://h/m\n    plugins: [web]\n",
            "---\nmarketplaces:\n  acme:\n    git: https://h/m\n",
        ] {
            let world = World::new(text);
            let error = world
                .begin()
                .declare_plugin("acme", &DeclaredMarketplace::default(), "flow")
                .unwrap_err()
                .to_string();
            assert!(error.contains("by hand"), "{error}");
            assert!(!error.contains("agents.yaml"), "{error}");
            assert_eq!(world.text(), text);
        }
    }

    /// The editor reads `projects.back.git` as the address of `back`.
    #[test]
    fn an_edit_that_would_change_something_else_is_not_written() {
        let world = World::new(AUTHORED);
        let error = world
            .begin()
            .declare_project(&"back.git".parse().unwrap(), &remote("git@h:t/other"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("nothing was written"), "{error}");
        assert_eq!(world.text(), AUTHORED);
    }

    #[test]
    fn a_file_saved_on_windows_keeps_its_line_endings() {
        let text = AUTHORED.replace('\n', "\r\n");
        let world = World::new(&text);
        world
            .begin()
            .declare_project(&"api".parse().unwrap(), &remote("git@h:t/api"))
            .unwrap();
        let after = world.text();
        assert!(after.starts_with(&text), "{after:?}");
        assert_eq!(after.matches('\n').count(), after.matches("\r\n").count());
    }

    #[test]
    fn two_processes_do_not_change_one_solution_together() {
        let world = World::new(AUTHORED);
        let first = world.begin();
        let second = world.solution.begin(&world.scratch.join("acme.lock"));
        assert!(matches!(second, Err(DotsError::Busy(name)) if name.as_str() == "acme"));
        drop(first);
        world.begin();
    }
}
