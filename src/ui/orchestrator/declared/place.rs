//! The place each agent stands in, as extensions are enabled in it: its
//! project, or its folder where it belongs to none (`extension-anywhere`
//! D1, D11). The runner judges by it, so what is drawn as enabled is read
//! by the same rule (`Extensions::place_here`), on a thread, since the rule
//! asks Git whether there is a checkout.

use super::*;
use crate::ui::orchestrator::reads::ExtensionPlaceRead;
use uze_application::ExtensionPlace;

/// How long a folder with no checkout is taken to have none before it is
/// looked at again: one becomes a repository while an agent works in it.
pub(in crate::ui::orchestrator) const RELOOK: Duration = Duration::from_secs(10);

/// What is known of each directory, by how the session spells it.
#[derive(Debug, Default)]
pub(in crate::ui::orchestrator) struct Places {
    known: BTreeMap<PathBuf, (ExtensionPlace, Instant)>,
    /// Asked and not yet answered.
    out: BTreeSet<PathBuf>,
}

impl WorkspaceModel {
    /// The directories whose place is to be found now: where an agent
    /// stands and what is in front, not known yet or due another look.
    /// None while no plugin declares an extension.
    pub(in crate::ui::orchestrator) fn directories_to_place(
        &mut self,
        now: Instant,
    ) -> Vec<PathBuf> {
        if self.remembered.declared.extensions.is_empty() {
            return Vec::new();
        }
        let wanted: BTreeSet<PathBuf> = self
            .projects
            .keys()
            .cloned()
            .chain(self.focused_cwd().map(|cwd| named_checkout(&cwd)))
            .collect();
        let places = &mut self.remembered.declared.agent_places;
        places
            .known
            .retain(|directory, _| wanted.contains(directory));
        let due: Vec<PathBuf> = wanted
            .into_iter()
            .filter(|directory| !places.out.contains(directory))
            .filter(|directory| match places.known.get(directory) {
                None => true,
                Some((place, at)) => {
                    place.no_checkout.is_some() && now.saturating_duration_since(*at) >= RELOOK
                }
            })
            .collect();
        places.out.extend(due.iter().cloned());
        due
    }

    pub(in crate::ui::orchestrator) fn absorb_extension_place(
        &mut self,
        read: ExtensionPlaceRead,
        now: Instant,
    ) {
        let places = &mut self.remembered.declared.agent_places;
        places.out.remove(&read.directory);
        // A directory that is gone keeps the place its agent was in.
        let place = read.place.unwrap_or_else(|| ExtensionPlace {
            root: self
                .projects
                .get(&read.directory)
                .cloned()
                .unwrap_or_else(|| read.directory.clone()),
            no_checkout: Some(format!("{} is not there", read.directory.display())),
        });
        let known = places.known.insert(read.directory, (place.clone(), now));
        self.dirty |= known.is_none_or(|(before, _)| before != place);
    }

    /// The place `directory` belongs to, for what is drawn: the project the
    /// session placed it in until its place is found, so the first frame of
    /// a project lays out its bands.
    pub(in crate::ui::orchestrator) fn place_of_directory(
        &self,
        directory: &Path,
    ) -> Option<PathBuf> {
        self.found_place(directory)
            .or_else(|| self.projects.get(directory).map(PathBuf::as_path))
            .map(Path::to_path_buf)
    }

    /// The place `directory` is known to belong to, for what an extension
    /// is told or may do: nothing while it is still being found, save for a
    /// project's own root, which is its place either way.
    pub(in crate::ui::orchestrator) fn found_place(&self, directory: &Path) -> Option<&Path> {
        match self.remembered.declared.agent_places.known.get(directory) {
            Some((place, _)) => Some(&place.root),
            None => self
                .projects
                .get(directory)
                .map(PathBuf::as_path)
                .filter(|project| *project == directory),
        }
    }

    /// The place of the agent in `pane`.
    pub(in crate::ui::orchestrator) fn place_of_pane(&self, pane: PaneId) -> Option<PathBuf> {
        let directory = named_checkout(&self.tab_of_pane(pane)?.pane.cwd);
        self.projects.contains_key(&directory).then_some(())?;
        self.place_of_directory(&directory)
    }

    /// Opens `target` for what the extension in slot `from` answered. A
    /// plugin's opens a file of a checkout it may read and nothing where
    /// there is none, as its scripts read none there.
    pub(in crate::ui::orchestrator) fn open_path_for(
        &mut self,
        from: Option<SlotId>,
        project: &Path,
        target: &Path,
        line: Option<u32>,
    ) {
        let declared = from
            .and_then(|id| self.remembered.declared.slot(id))
            .is_some_and(|slot| slot.owner.declared().is_some());
        if declared && let Some(reason) = self.no_checkout_at(project) {
            let detail = self.attributed(from, format!("needs a checkout: {reason}"));
            self.say_failed("not opened", detail);
            return;
        }
        open_code_at(self, project, target, line);
    }

    /// Why `directory` is no checkout an extension may read, when it is not
    /// known to be one.
    fn no_checkout_at(&self, directory: &Path) -> Option<String> {
        let directory = named_checkout(directory);
        match self.remembered.declared.agent_places.known.get(&directory) {
            Some((place, _)) => place.no_checkout.clone(),
            None => Some(format!("{} is still being looked at", directory.display())),
        }
    }
}
