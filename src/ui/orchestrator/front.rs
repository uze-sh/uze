//! What stands in front of the person, said once: which scopes a key is
//! read in, where text goes, and which extension's surface has the keys all
//! follow from it, so none of them can disagree about what is on top.

use uze_contract::Clean;
use uze_extensions::view::{Command, Size};

use super::*;

macro_rules! layers {
    ($($(#[$doc:meta])* $layer:ident,)*) => {
        /// What the client draws, each thing over the ones before it. The
        /// one order there is: a frame draws the layers in it, and the
        /// last of them standing is the front, which alone answers a key
        /// and the pointer.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(super) enum Layer {
            $($(#[$doc])* $layer,)*
        }

        impl Layer {
            /// Every layer, from the bottom up.
            pub(super) const DRAWN: &'static [Self] = &[$(Self::$layer,)*];
        }
    };
}

layers! {
    /// The sidebar, the strip, the pane or what stands in it, the drawer.
    Workspace,
    /// An extension's overlay, under every popup of uze's.
    Overlay,
    /// What the view in the pane asks.
    ViewQuestion,
    ReleaseNotes,
    Directory,
    AgentPicker,
    StatusCatalog,
    CommitDetail,
    /// A context menu, and the panel one of its rows opens beside it.
    Menu,
    /// Over the popups, whose actions it lists when opened from one.
    ActionIndex,
    Manage,
    Approval,
    AgentWrite,
    Offer,
    Proposal,
    Interrupt,
    OverviewQuestion,
    SpaceIssues,
}

/// What is in front, whatever is behind it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Front {
    /// The management modal, whose every key and press is its own.
    Manage,
    /// The legend of statuses and a commit's account: notices, which the
    /// next key or press puts away and does nothing else.
    StatusCatalog,
    CommitDetail,
    ActionIndex,
    ReleaseNotes,
    /// The extensions a project recommends, several to choose from.
    OfferChoice,
    /// Something asked of the person, which only its own keys answer.
    Question(Asked),
    /// An extension's overlay: modal.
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
    /// What the view in the pane asks, over everything beside it.
    ViewQuestion(SlotId),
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
    /// What the topmost layer standing is: what a key and a press are for.
    pub(super) fn front(&self) -> Front {
        self.topmost(|_| true).1
    }

    /// The layer [`Self::front`] is in.
    pub(super) fn front_layer(&self) -> Layer {
        self.topmost(|_| true).0
    }

    /// [`Self::front`], the action index looked through: what it was opened
    /// over, whose actions it lists and runs.
    pub(super) fn front_under_the_index(&self) -> Front {
        self.topmost(|layer| layer != Layer::ActionIndex).1
    }

    fn topmost(&self, counts: impl Fn(Layer) -> bool) -> (Layer, Front) {
        Layer::DRAWN
            .iter()
            .rev()
            .filter(|layer| counts(**layer))
            .find_map(|layer| Some((*layer, self.standing(*layer)?)))
            .unwrap_or((Layer::Workspace, Front::Pane))
    }

    /// What `layer` has in front, when something of it stands.
    pub(super) fn standing(&self, layer: Layer) -> Option<Front> {
        let asked = |asks: bool, asked| asks.then_some(Front::Question(asked));
        match layer {
            Layer::Workspace => Some(self.front_of_the_workspace()),
            Layer::Overlay => self.overlay_slot().map(|slot| Front::Overlay(slot.id)),
            Layer::ViewQuestion => self
                .open_slot
                .filter(|_| self.view_asks())
                .map(Front::ViewQuestion),
            Layer::ReleaseNotes => self.release_notes.as_ref().map(|_| Front::ReleaseNotes),
            Layer::Directory => self.directory_in(false),
            Layer::AgentPicker => self.agent_picker.as_ref().map(|_| Front::AgentPicker),
            Layer::StatusCatalog => self.status_catalog.map(|_| Front::StatusCatalog),
            Layer::CommitDetail => self.commit_detail_open().then_some(Front::CommitDetail),
            Layer::Menu => self
                .directory_in(true)
                .or_else(|| self.context_menu.as_ref().map(|_| Front::ContextMenu)),
            Layer::ActionIndex => self.action_index.as_ref().map(|_| Front::ActionIndex),
            Layer::Manage => self.manage.as_ref().map(|_| Front::Manage),
            Layer::Approval => asked(self.approval.is_some(), Asked::Approval),
            Layer::AgentWrite => asked(self.agent_write.is_some(), Asked::AgentWrite),
            Layer::Offer if self.extension_offer_chooses() => Some(Front::OfferChoice),
            Layer::Offer => asked(self.extension_offer.is_some(), Asked::Offer),
            Layer::Proposal => asked(self.proposal.is_some(), Asked::Proposal),
            Layer::Interrupt => asked(self.interrupt.is_some(), Asked::Interrupt),
            Layer::OverviewQuestion => asked(self.asks_overview_question(), Asked::Overview),
            Layer::SpaceIssues => asked(self.shows_space_issues(), Asked::SpaceIssues),
        }
    }

    /// The new agent's popup, `beside_a_menu` as a restart's is or on its
    /// own.
    fn directory_in(&self, beside_a_menu: bool) -> Option<Front> {
        let step = self.directory_step.as_ref()?;
        (step.restart.is_some() == beside_a_menu).then_some(Front::Directory {
            overrides: step.overrides.is_some(),
        })
    }

    fn front_of_the_workspace(&self) -> Front {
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

    /// Whether a question of uze's waits for an answer in front: until it
    /// has one, nothing else is opened, under it or behind it.
    pub(super) fn a_question_stands(&self) -> bool {
        matches!(self.front(), Front::Question(_) | Front::OfferChoice)
    }

    /// Whether the sidebar, the strip and a drawer answer: nothing is in
    /// front but what stands in the pane, which covers only the pane.
    pub(super) fn chrome_answers(&self) -> bool {
        self.action_index.is_none() && self.nothing_over_but_the_index()
    }

    /// [`Self::chrome_answers`], the action index open or not.
    pub(super) fn nothing_over_but_the_index(&self) -> bool {
        matches!(
            self.front_under_the_index(),
            Front::View(_) | Front::Overview | Front::Pane
        )
    }

    /// Whether the pane's program is in front: what nobody of uze's takes,
    /// a letter, a paste, a press, a drag or the wheel, is its.
    pub(super) fn pane_answers(&self) -> bool {
        self.front() == Front::Pane
    }

    /// Whether something drawn over the workspace answers a press before
    /// the workspace does: a dialog, a popup, a menu, a question. What
    /// such a thing answers is its own, and moves nothing beneath it. What
    /// has the keys in a place of its own, recent in the sidebar or an
    /// input of the inspector, is beside the rest and not over it.
    pub(super) fn something_is_over_the_workspace(&self) -> bool {
        self.front_layer() != Layer::Workspace || self.renaming.is_some()
    }

    /// Who takes text now: what a letter is typed into is what a paste goes
    /// to. `None` while nobody of uze's does.
    pub(super) fn takes_text(&self) -> Option<TakesText> {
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
            Front::View(_) | Front::ViewQuestion(_) => {
                self.open_typing().then_some(TakesText::View)
            }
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
            | Front::Manage
            | Front::StatusCatalog
            | Front::CommitDetail
            | Front::Pane => None,
        }
    }

    /// The one surface of an extension the keys are on, when they are on any:
    /// what is under something else, or beside what has them, has none.
    pub(super) fn surface_with_the_keys(&self) -> Option<SlotId> {
        match self.front() {
            Front::Overlay(overlay) => Some(overlay),
            Front::View(_) | Front::Overview | Front::Pane if self.drawer_focused() => {
                self.open_drawer()
            }
            Front::View(view) => (!self.inspector_holds_keys()).then_some(view),
            Front::ViewQuestion(view) => Some(view),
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
        self.arrival_drawn();
        self.pages_drawn();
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
