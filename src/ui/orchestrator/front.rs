//! What stands in front of the person, said once: which scopes a key is
//! read in, where text goes, and which plugin's surface has the keys all
//! follow from it, so none of them can disagree about what is on top.

use uze_contract::Clean;
use uze_extensions::view::{Command, Size};

use super::*;

/// What is in front, whatever is behind it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Front {
    ActionIndex,
    ReleaseNotes,
    /// A plugin's extension offered, several to choose from.
    OfferChoice,
    /// Something asked of the person, which only its own keys answer.
    Question(Asked),
    /// A plugin's overlay: modal.
    Overlay(SlotId),
    Directory {
        overrides: bool,
    },
    Rename,
    AgentPicker,
    ContextMenu,
    Recent,
    /// A source's input edited in the inspector.
    InspectorInput,
    View(SlotId),
    Overview,
    /// Nothing of uze's: the program in the pane.
    Pane,
}

/// Which question it is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Asked {
    Approval,
    Offer,
    AgentWrite,
    Proposal,
    Interrupt,
    Overview,
    SpaceIssues,
}

/// What takes a letter, and what is pasted, as text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TakesText {
    ActionIndex,
    Overlay,
    Drawer,
    Directory,
    Rename,
    Recent,
    InspectorInput,
    View,
    OverviewSearch,
    OverviewText,
    OverviewField,
}

/// Something typed: one character, or all of a paste.
#[derive(Clone, Copy, Debug)]
pub(super) enum Typed<'t> {
    Character(char),
    Pasted(&'t str),
}

impl Typed<'_> {
    /// As an input of one line takes it: a paste's first line, with nothing
    /// in it that is not text.
    fn on_one_line(self) -> String {
        match self {
            Self::Character(character) => character.to_string(),
            Self::Pasted(text) => {
                let clean = Clean::text(text);
                let line = clean.as_str().split('\n').next();
                line.unwrap_or_default().to_owned()
            }
        }
    }

    /// As it came, without the break that ends a copied line.
    fn as_it_came(self) -> String {
        match self {
            Self::Character(character) => character.to_string(),
            Self::Pasted(text) => text.trim_end_matches(['\r', '\n']).to_owned(),
        }
    }
}

impl WorkspaceModel {
    pub(super) fn front(&self) -> Front {
        match self.action_index {
            Some(_) => Front::ActionIndex,
            None => self.front_under_the_index(),
        }
    }

    /// [`Self::front`], the action index looked through: what it was opened
    /// over, whose actions it lists and runs.
    pub(super) fn front_under_the_index(&self) -> Front {
        if self.release_notes.is_some() {
            return Front::ReleaseNotes;
        }
        if self.extension_offer_chooses() {
            return Front::OfferChoice;
        }
        if let Some(asked) = self.asked() {
            return Front::Question(asked);
        }
        if let Some(step) = &self.directory_step {
            return Front::Directory {
                overrides: step.overrides.is_some(),
            };
        }
        if self.agent_picker.is_some() {
            return Front::AgentPicker;
        }
        if self.context_menu.is_some() {
            return Front::ContextMenu;
        }
        // Under every popup, as it is drawn.
        if let Some(overlay) = self.open_overlay {
            return Front::Overlay(overlay);
        }
        if self.renaming.is_some() {
            return Front::Rename;
        }
        if self.recent.has_keys() {
            return Front::Recent;
        }
        if self.inspector.edit.is_some() {
            return Front::InspectorInput;
        }
        if let Some(view) = self.open_slot {
            return Front::View(view);
        }
        match self.space_overview {
            Some(_) => Front::Overview,
            None => Front::Pane,
        }
    }

    fn asked(&self) -> Option<Asked> {
        if self.approval.is_some() {
            Some(Asked::Approval)
        } else if self.extension_offer.is_some() {
            Some(Asked::Offer)
        } else if self.agent_write.is_some() {
            Some(Asked::AgentWrite)
        } else if self.proposal.is_some() {
            Some(Asked::Proposal)
        } else if self.interrupt.is_some() {
            Some(Asked::Interrupt)
        } else if self.asks_overview_question() {
            Some(Asked::Overview)
        } else if self.shows_space_issues() {
            Some(Asked::SpaceIssues)
        } else {
            None
        }
    }

    /// Whether a notice stands over everything, which the next key puts
    /// away and does nothing else, or the management modal, whose every key
    /// is its own.
    pub(super) fn sealed(&self) -> bool {
        self.manage.is_some() || self.commit_detail_open() || self.status_catalog.is_some()
    }

    /// Whether the sidebar, the strip and a drawer answer: nothing is in
    /// front but what stands in the pane, which covers only the pane.
    pub(super) fn chrome_answers(&self) -> bool {
        self.action_index.is_none() && self.nothing_over_but_the_index()
    }

    /// [`Self::chrome_answers`], the action index open or not.
    pub(super) fn nothing_over_but_the_index(&self) -> bool {
        let in_the_pane = matches!(
            self.front_under_the_index(),
            Front::View(_) | Front::Overview | Front::Pane
        );
        in_the_pane && !self.sealed()
    }

    /// Whether the pane's program is in front but for the space's overview:
    /// what a drag, a release or a scroll nothing else claimed goes to.
    pub(super) fn no_modal_open(&self) -> bool {
        !self.sealed() && matches!(self.front(), Front::Overview | Front::Pane)
    }

    /// Whether what nobody of uze's takes, a letter or a paste, is the pane's
    /// program's.
    pub(super) fn pane_takes_keys(&self) -> bool {
        !self.sealed() && self.front() == Front::Pane
    }

    /// Whether something drawn over the workspace answers a press before
    /// the workspace does: a dialog, a popup, a menu, a question. What
    /// such a thing answers is its own, and moves nothing beneath it. What
    /// has the keys in a place of its own, recent in the sidebar or an
    /// input of the inspector, is beside the rest and not over it.
    pub(super) fn something_is_over_the_workspace(&self) -> bool {
        let beside = matches!(
            self.front(),
            Front::Recent | Front::InspectorInput | Front::View(_) | Front::Overview | Front::Pane
        );
        self.sealed() || !beside
    }

    /// Who takes text now: what a letter is typed into is what a paste goes
    /// to. `None` while nobody of uze's does.
    pub(super) fn takes_text(&self) -> Option<TakesText> {
        if self.sealed() {
            return None;
        }
        match self.front() {
            Front::ActionIndex => Some(TakesText::ActionIndex),
            Front::Overlay(_) => self.overlay_typing().then_some(TakesText::Overlay),
            Front::Directory { .. } => Some(TakesText::Directory),
            Front::Rename => Some(TakesText::Rename),
            Front::Recent => self.recent.filtering.then_some(TakesText::Recent),
            Front::InspectorInput => Some(TakesText::InspectorInput),
            Front::View(_) | Front::Overview | Front::Pane if self.drawer_typing() => {
                Some(TakesText::Drawer)
            }
            Front::View(_) => self.open_typing().then_some(TakesText::View),
            Front::Overview => {
                let overview = self.space_overview.as_ref()?;
                if overview.filtering {
                    Some(TakesText::OverviewSearch)
                } else if overview.edit.text.is_some() {
                    Some(TakesText::OverviewText)
                } else {
                    let field = overview.edit.field.as_ref();
                    field.map(|_| TakesText::OverviewField)
                }
            }
            Front::ReleaseNotes
            | Front::OfferChoice
            | Front::Question(_)
            | Front::AgentPicker
            | Front::ContextMenu
            | Front::Pane => None,
        }
    }

    /// The one surface of a plugin the keys are on, when they are on any:
    /// what is under something else, or beside what has them, has none.
    pub(super) fn surface_with_the_keys(&self) -> Option<SlotId> {
        if self.sealed() {
            return None;
        }
        match self.front() {
            Front::Overlay(overlay) => Some(overlay),
            Front::View(_) | Front::Overview | Front::Pane if self.drawer_focused() => {
                self.open_drawer()
            }
            Front::View(view) => (!self.inspector_holds_keys()).then_some(view),
            _ => None,
        }
    }

    /// Takes the keys from every surface they are not on, so that none has
    /// them again but by a gesture: whatever it was typing into or standing
    /// on is over, not put by. Asked at each event, each thing the server
    /// says and each frame, rather than of whatever may have moved them.
    pub(super) fn settle_the_keys(&mut self) {
        let lent = self.dock_lent.is_some();
        if lent && !self.drawer_keeps_its_keys() {
            self.dock_lent = None;
            self.dirty = true;
        }
        let on = self.surface_with_the_keys();
        let HostedExtensions { slots, engines, .. } = &mut self.remembered.declared;
        for slot in slots.iter().filter(|slot| Some(slot.id) != on) {
            if let Some(engine) = engines.get_mut(&slot.owner) {
                self.dirty |= engine.leave_the_keys(&slot.surface.id);
            }
        }
    }

    /// Settles what a frame just drawn said of the keys: another is drawn
    /// when it is not what that one showed.
    pub(super) fn frame_drawn(&mut self) {
        self.dirty = self.keys_redrawn.take();
        self.notice_typing_cut_short();
        self.settle_the_keys();
    }

    /// Whether a key pressed now would be read against a frame not drawn
    /// yet: the keys moved on the surface that has them.
    pub(super) fn keys_await_a_frame(&self) -> bool {
        let declared = &self.remembered.declared;
        self.surface_with_the_keys()
            .and_then(|id| declared.slot(id))
            .and_then(|slot| Some((slot, declared.engine(&slot.owner)?)))
            .is_some_and(|(slot, engine)| engine.keys_moved(&slot.surface.id))
    }

    /// Hands `typed` to what takes text now.
    pub(super) fn type_text(&mut self, typed: Typed<'_>, pane: Size) {
        let Some(takes) = self.takes_text() else {
            return;
        };
        self.dirty = true;
        match takes {
            TakesText::ActionIndex => {
                if let Some(index) = self.action_index.as_mut() {
                    index.filter.push_str(&typed.on_one_line());
                    index.selected = 0;
                }
            }
            TakesText::Overlay => match typed {
                Typed::Character(character) => self.tell_overlay(Command::Type(character)),
                Typed::Pasted(text) => self.paste_into_overlay(text),
            },
            TakesText::Drawer => match typed {
                Typed::Character(character) => self.tell_drawer(Command::Type(character)),
                Typed::Pasted(text) => self.paste_into_drawer(text),
            },
            TakesText::View => match typed {
                Typed::Character(character) => self.tell_surface(Command::Type(character), pane),
                Typed::Pasted(text) => self.paste_into_open(text, pane),
            },
            TakesText::Directory => {
                if let Some(step) = self.directory_step.as_mut() {
                    match (step.overrides.is_some(), typed) {
                        (true, _) => {
                            for character in typed.as_it_came().chars() {
                                step.type_override(character);
                            }
                        }
                        (false, Typed::Character(character)) => step.picker.typed(character),
                        (false, _) => step.picker.pasted(&typed.as_it_came()),
                    }
                }
            }
            TakesText::Rename => {
                if let Some((_, buffer)) = self.renaming.as_mut() {
                    buffer.insert_str(&typed.as_it_came());
                }
            }
            TakesText::InspectorInput => {
                if let Some((_, buffer)) = self.inspector.edit.as_mut() {
                    buffer.insert_str(&typed.as_it_came());
                }
            }
            TakesText::Recent => self.recent.filter.push_str(&typed.on_one_line()),
            TakesText::OverviewSearch | TakesText::OverviewText | TakesText::OverviewField => {
                let Some(overview) = self.space_overview.as_mut() else {
                    return;
                };
                let text = typed.on_one_line();
                match takes {
                    TakesText::OverviewSearch => {
                        text.chars()
                            .for_each(|character| overview.type_into_search(character));
                    }
                    TakesText::OverviewText => {
                        if let Some((_, buffer)) = overview.edit.text.as_mut() {
                            buffer.insert_str(&text);
                        }
                    }
                    _ => {
                        if let Some(field) = overview.edit.field.as_mut() {
                            field.buffer.insert_str(&text);
                            field.picked = 0;
                        }
                    }
                }
            }
        }
    }
}
