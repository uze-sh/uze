//! The folders of plugin rules the record carries, for the rules engine to
//! read where each plugin is installed (ADR-063).

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use uze_core::{
    digest::sha256,
    rules::Handed,
    store::{InstalledRules, PackageId},
};

use super::{Belonging, Clones, ClonesRecord, MainClone};
use crate::{Dots, Result};

/// Where each plugin's rules are on this machine.
pub(super) type PluginRules = BTreeMap<PackageId, PathBuf>;

fn rules_of(installed: &[InstalledRules], handed: impl Fn(&InstalledRules) -> bool) -> PluginRules {
    installed
        .iter()
        .filter(|rules| handed(rules))
        .map(|rules| (rules.id.clone(), rules.folder.clone()))
        .collect()
}

impl Clones {
    /// What an agent in `directory` is handed beside the checkout's own
    /// rules, as the rules engine answers it: its dots' and that
    /// dots' plugins', or the person's own plugins' in no dots.
    pub fn handed(&self, directory: &Path) -> Handed {
        // Asking Git is the costly part, and a machine with no dots has
        // the answer already.
        let clone = (!self.dots.is_empty())
            .then(|| MainClone::of(directory))
            .flatten();
        let holders: Vec<Belonging> = clone.iter().flat_map(|clone| self.holders(clone)).collect();
        match holders.as_slice() {
            [] => Handed {
                plugins: self.personal.clone(),
                ..Handed::default()
            },
            [holder] => Handed {
                dots: holder.project.is_some().then(|| {
                    let dots = &holder.dots;
                    (dots.name().to_string(), dots.root().to_path_buf())
                }),
                plugins: self.dots[holder.dots.name()].rules.clone(),
                ..Handed::default()
            },
            several => Handed {
                held_by: several.iter().map(ToString::to_string).collect(),
                ..Handed::default()
            },
        }
    }

    /// Takes each folder of rules as `installed` has it. What a dots
    /// declares is read from the `dots.yaml` the record is in step with: one
    /// it is behind may be half-written, so until it is brought in step the
    /// dots keeps the plugins it had, of those still installed.
    pub(super) fn take_rules(&mut self, installed: &[InstalledRules]) {
        self.personal = rules_of(installed, |rules| rules.asked_by_person);
        for (name, held) in &mut self.dots {
            let dots = Dots::at(name.clone(), held.path.clone());
            let declared = dots
                .text()
                .ok()
                .filter(|text| sha256(text.as_bytes()) == held.read)
                .and_then(|text| dots.declared_in(&text).ok());
            held.rules = rules_of(installed, |rules| match &declared {
                Some(declared) => declared.declares(&rules.id),
                None => held.rules.contains_key(&rules.id),
            });
        }
    }
}

impl ClonesRecord {
    /// Brings every folder of plugin rules in step with what is installed,
    /// which any change of the record does too. A machine with no dots
    /// and no plugin of the person's that ships rules never has the record:
    /// with no lock file either, no change of it has begun, and one that
    /// begins later reads what is installed by then.
    pub fn bring_rules_in_step(&self) -> Result<()> {
        let to_record = || -> Result<bool> {
            let installed = self.store.installed_rules()?;
            Ok(installed.iter().any(|rules| rules.asked_by_person))
        };
        if !self.path.exists() && !self.lock.exists() && !to_record()? {
            return Ok(());
        }
        self.change(|_| Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clones::{
        WRITE_PATIENCE, WRITE_RETRY,
        tests::{BOTH, World, project_of},
    };
    use uze_core::{
        PackageSource, home::UzeHome, path::canonical, persistence::FileLock, store::UzeStore,
    };
    use uze_testkit::temp::TempDir;

    impl World {
        /// Installs `plugin`, which ships one rule when `rule` says it, and
        /// answers the folder its rules are in.
        fn install(&self, plugin: &str, rule: Option<&str>) -> (PackageId, PathBuf) {
            self.install_asked(plugin, rule, false)
        }

        fn install_asked(
            &self,
            plugin: &str,
            rule: Option<&str>,
            by_person: bool,
        ) -> (PackageId, PathBuf) {
            let source = self.scratch.join("packages").join(plugin);
            std::fs::create_dir_all(source.join("rules")).unwrap();
            std::fs::write(
                source.join("plugin.json"),
                format!("{{\"name\": \"{plugin}\", \"version\": \"1.0.0\"}}"),
            )
            .unwrap();
            if let Some(rule) = rule {
                std::fs::write(source.join("rules/ui.md"), rule).unwrap();
            }
            let package = uze_core::acquisition::acquire(&PackageSource::local(source))
                .unwrap()
                .asked_by_person(by_person);
            let stored = self.record.store.ingest(&package, "corp", None).unwrap();
            (stored.id, stored.root.join("rules"))
        }

        fn handed(&self, pointer: &str) -> serde_json::Value {
            let record: serde_json::Value = serde_json::from_str(&self.bytes()).unwrap();
            record.pointer(pointer).cloned().unwrap_or_default()
        }
    }

    const RULE: &str = "---\ntrigger: always_on\n---\nSay it.\n";

    fn declaring(plugins: &str) -> String {
        format!(
            "marketplaces:\n  corp:\n    git: https://git.example.com/team/plugins.git\n    \
             plugins: [{plugins}]\n{BOTH}"
        )
    }

    #[test]
    fn a_dots_is_recorded_with_the_rule_folders_of_what_it_declares() {
        let world = World::new("clones-rules");
        let (_, web) = world.install("web", Some(RULE));
        world.install("quiet", None);
        let (_, other) = world.install("other", Some(RULE));
        let acme = world.dots("acme", &declaring("web, quiet, absent"));
        let back = world.repository("src/back");
        world.take(&acme, "back", &back).unwrap();
        assert_eq!(
            world.handed("/dots/acme/rules"),
            serde_json::json!({ "web@corp": web })
        );
        assert_eq!(world.handed("/personal"), serde_json::Value::Null);

        std::fs::write(acme.file(), declaring("other")).unwrap();
        world.record.bring_in_step(&acme).unwrap();
        assert_eq!(
            world.handed("/dots/acme/rules"),
            serde_json::json!({ "other@corp": other })
        );
    }

    /// With the lock held elsewhere, only a record already in step answers.
    #[test]
    fn a_clone_waiting_to_be_declared_locks_nothing_where_there_are_rules() {
        let world = World::new("clones-rules-waiting");
        world.install("web", Some(RULE));
        let acme = world.dots("acme", &declaring("web"));
        let back = world.repository("src/back");
        world.take(&acme, "back", &back).unwrap();
        let without_projects = declaring("web").replace(BOTH, "");
        std::fs::write(acme.file(), without_projects).unwrap();
        world.record.bring_in_step(&acme).unwrap();

        let lock = world.scratch.join("state/clones.lock");
        let _elsewhere = FileLock::acquire(&lock, WRITE_PATIENCE, WRITE_RETRY).unwrap();
        assert!(!world.record.bring_in_step(&acme).unwrap());
    }

    #[test]
    fn a_checkout_is_handed_what_the_shared_table_says() {
        for case in uze_testkit::fixtures::handed_rules_cases() {
            let scratch = TempDir::new("clones-handed");
            let world = case.stage(&canonical(&scratch.join("")).unwrap());
            let record = ClonesRecord::new(
                world.record.clone(),
                scratch.join("clones.lock"),
                scratch.join("dots"),
                UzeStore::new(UzeHome::at(scratch.join("uze"))),
            );
            let handed = record
                .read()
                .map(|clones| clones.handed(&world.checkout))
                .unwrap_or_default();
            let own = uze_core::rules::discover(&world.checkout).unwrap();
            let handed = handed.read(&own);
            let found: Vec<&Path> = own
                .rules
                .iter()
                .chain(handed.from.iter().flat_map(|(_, rules)| rules))
                .map(|rule| Path::new(&rule.path))
                .collect();
            let expected: Vec<&Path> = world.expected.iter().map(Path::new).collect();
            assert_eq!(found, expected, "{}", case.name);
        }
    }

    /// Another process, holding the lock, writes what it read before the
    /// plugin went in.
    #[test]
    fn what_another_process_is_writing_is_brought_in_step_after_it() {
        let world = World::new("clones-rules-raced");
        let (_, mine) = world.install_asked("mine", Some(RULE), true);
        world.record.bring_rules_in_step().unwrap();
        let held = FileLock::acquire(
            &world.scratch.join("state/clones.lock"),
            WRITE_PATIENCE,
            WRITE_RETRY,
        )
        .unwrap();
        let record = &world.record;
        let (answers, answered) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(move || answers.send(record.bring_rules_in_step()));
            let early = answered.recv_timeout(std::time::Duration::from_millis(300));
            assert!(early.is_err(), "it answered from what it read unlocked");
            let stale = serde_json::to_string(&Clones::default()).unwrap();
            std::fs::write(world.scratch.join("state/clones.json"), stale).unwrap();
            drop(held);
            answered.recv().unwrap().unwrap();
        });
        assert_eq!(
            world.handed("/personal"),
            serde_json::json!({ "mine@corp": mine })
        );
    }

    #[test]
    fn what_is_installed_and_removed_moves_the_rule_folders() {
        let world = World::new("clones-rules-moved");
        world.record.bring_rules_in_step().unwrap();
        assert!(!world.scratch.join("state").exists(), "nothing to record");

        let acme = world.dots("acme", &declaring("web"));
        let back = world.repository("src/back");
        world.take(&acme, "back", &back).unwrap();
        let (web, folder) = world.install("web", Some(RULE));
        let (mine, own) = world.install_asked("mine", Some(RULE), true);
        world.record.bring_rules_in_step().unwrap();
        assert_eq!(
            world.handed("/dots/acme/rules"),
            serde_json::json!({ "web@corp": folder })
        );
        assert_eq!(
            world.handed("/personal"),
            serde_json::json!({ "mine@corp": own })
        );
        assert_eq!(world.belonging(&back), project_of("acme", "back"));

        // A file being written does not take away what it declared.
        for half in ["", "marketplaces: ["] {
            std::fs::write(acme.file(), half).unwrap();
            world.record.bring_rules_in_step().unwrap();
            assert_eq!(
                world.handed("/dots/acme/rules"),
                serde_json::json!({ "web@corp": folder })
            );
        }

        for id in [&web, &mine] {
            world.record.store.remove_package(id).unwrap();
        }
        world.record.bring_rules_in_step().unwrap();
        assert_eq!(world.handed("/dots/acme/rules"), serde_json::Value::Null);
        assert_eq!(world.handed("/personal"), serde_json::Value::Null);
    }
}
