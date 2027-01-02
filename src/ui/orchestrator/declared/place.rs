//! The place each agent stands in, as extensions are enabled in it: its
//! project, or its folder where it belongs to none (`extension-anywhere`
//! D1, D11). The runner judges by it, so what is drawn as enabled is read
//! by the same rule (`Extensions::place_here`), on a thread, since the rule
//! asks Git whether there is a checkout.

use super::*;
use crate::ui::orchestrator::reads::{ExtensionPlaceRead, PlaceFound};
use uze_application::{ExtensionPlace, NotACheckout};

/// How long a place stands before it is looked at again: a folder becomes a
/// repository or stops being one, and an `agents.yaml` appears or goes,
/// while an agent works there.
pub(in crate::ui::orchestrator) const RELOOK: Duration = Duration::from_secs(10);

/// What is known of each directory, by how the session spells it.
#[derive(Debug, Default)]
pub(in crate::ui::orchestrator) struct Places {
    known: BTreeMap<PathBuf, Looked>,
    /// Asked and not yet answered.
    out: BTreeSet<PathBuf>,
}

/// One look at a directory: what the looks so far found, and when the last
/// answered.
#[derive(Debug)]
struct Looked {
    found: Found,
    at: Instant,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Found {
    /// No look has answered yet.
    Nothing,
    At(ExtensionPlace),
    /// The directory is not there, and is no place.
    Gone,
}

impl Places {
    fn of(&self, directory: &Path) -> &Found {
        self.known
            .get(directory)
            .map_or(&Found::Nothing, |looked| &looked.found)
    }
}

impl WorkspaceModel {
    /// The directories whose place is to be found now: each one wanted that
    /// is not known yet or is due another look. None while no plugin
    /// declares an extension.
    pub(in crate::ui::orchestrator) fn directories_to_place(
        &mut self,
        now: Instant,
    ) -> Vec<PathBuf> {
        if self.remembered.declared.extensions.is_empty() {
            return Vec::new();
        }
        let wanted = self.directories_wanted();
        let places = &mut self.remembered.declared.agent_places;
        places
            .known
            .retain(|directory, _| wanted.contains(directory));
        let due: Vec<PathBuf> = wanted
            .into_iter()
            .filter(|directory| !places.out.contains(directory))
            .filter(|directory| {
                places
                    .known
                    .get(directory)
                    .is_none_or(|looked| now.saturating_duration_since(looked.at) >= RELOOK)
            })
            .collect();
        places.out.extend(due.iter().cloned());
        due
    }

    /// Where an agent stands, what is in front, and what an open surface or
    /// one put away is still about after its agent moved on.
    fn directories_wanted(&self) -> BTreeSet<PathBuf> {
        let declared = &self.remembered.declared;
        self.projects
            .keys()
            .cloned()
            .chain(self.focused_cwd())
            .chain(
                declared
                    .standing
                    .values()
                    .map(|standing| standing.root.clone()),
            )
            .chain(
                declared
                    .engines
                    .values()
                    .flat_map(|engine| engine.directories()),
            )
            .map(|directory| named_checkout(&directory))
            .collect()
    }

    /// Takes one look. A place that is not what it was has every extension
    /// about that directory ask again: what it shows was answered from the
    /// other place's store.
    pub(in crate::ui::orchestrator) fn absorb_extension_place(
        &mut self,
        read: ExtensionPlaceRead,
        now: Instant,
    ) {
        let ExtensionPlaceRead { directory, found } = read;
        let places = &mut self.remembered.declared.agent_places;
        places.out.remove(&directory);
        let before = places
            .known
            .remove(&directory)
            .map_or(Found::Nothing, |was| was.found);
        let found = match found {
            PlaceFound::At(place) => Found::At(place),
            PlaceFound::Gone => Found::Gone,
            PlaceFound::Unread => before.clone(),
        };
        let moved = before != found;
        self.dirty |= moved;
        if moved && before != Found::Nothing {
            for engine in self.remembered.declared.engines.values_mut() {
                if engine
                    .directories()
                    .iter()
                    .any(|about| named_checkout(about) == directory)
                {
                    engine.reconsider();
                }
            }
        }
        self.remembered
            .declared
            .agent_places
            .known
            .insert(directory, Looked { found, at: now });
    }

    /// The place `directory` belongs to, for what is drawn: the project the
    /// session placed it in until its place is found, so the first frame of
    /// a project lays out its bands.
    pub(in crate::ui::orchestrator) fn place_of_directory(
        &self,
        directory: &Path,
    ) -> Option<PathBuf> {
        match self.remembered.declared.agent_places.of(directory) {
            Found::Nothing => self.projects.get(directory).cloned(),
            _ => self.found_place(directory).map(Path::to_path_buf),
        }
    }

    /// The place `directory` is known to belong to, for what an extension
    /// is told or may do: nothing while it is still being found, save for a
    /// project's own root, which is its place either way.
    pub(in crate::ui::orchestrator) fn found_place(&self, directory: &Path) -> Option<&Path> {
        match self.remembered.declared.agent_places.of(directory) {
            Found::At(place) => Some(&place.root),
            Found::Gone => None,
            Found::Nothing => self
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

    /// Opens `target` for what the extension in slot `from` answered, the
    /// action called `label` having asked. An extension's opens a file of the
    /// checkout it may use there and nothing where it has none, as its
    /// scripts read none there.
    pub(in crate::ui::orchestrator) fn open_path_for(
        &mut self,
        from: Option<SlotId>,
        label: Option<String>,
        project: &Path,
        target: &Path,
        line: Option<u32>,
    ) {
        let refused = from
            .and_then(|id| self.remembered.declared.slot(id))
            .and_then(|slot| self.no_checkout_for(&slot.owner, project));
        if let Some(refused) = refused {
            let what = label.unwrap_or_else(|| "Opening the file".to_owned());
            self.say_failed(
                &format!("{what} did not run"),
                refused.in_short().to_owned(),
            );
            return;
        }
        open_code_at(self, project, target, line);
    }

    /// Why the extension `owner` has no checkout at `directory`, when it is
    /// not known to have one. A bundled extension is the workspace's own
    /// and is never refused.
    pub(in crate::ui::orchestrator) fn no_checkout_for(
        &self,
        owner: &Owner,
        directory: &Path,
    ) -> Option<NotACheckout> {
        owner.declared()?;
        let directory = named_checkout(directory);
        match self.remembered.declared.agent_places.of(&directory) {
            Found::At(place) => place
                .checkout_for(|project| self.enabled_in(owner, project))
                .err(),
            Found::Gone => Some(NotACheckout::Gone(directory)),
            Found::Nothing => Some(NotACheckout::NotLookedAtYet(directory)),
        }
    }
}
