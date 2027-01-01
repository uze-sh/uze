//! Keys: which scopes are live, what a chord means in them, and performing the action it names.

use super::*;

impl Attach<'_> {
    /// What is open, outermost first.
    ///
    /// This is the list that used to be the order of the guards in one
    /// `match` — and being an order rather than a value is what made it
    /// wrong: three chords sat above the Git overlay's arm and fired while
    /// it was open, five sat below it and did not. As a stack, a sealed
    /// surface answers for everything, and a test can ask.
    pub(super) fn scopes(&self) -> Vec<Scope> {
        let mut scopes = vec![Scope::Global, Scope::Workspace];
        if self.model.action_index.is_some() {
            // Innermost of all: it is what the operator opened last, and
            // it takes typing, so nothing behind it may answer a letter.
            scopes.push(Scope::ActionIndex);
            return scopes;
        }
        if self.model.release_notes.is_some() {
            scopes.push(Scope::ReleaseNotes);
            return scopes;
        }
        if self.model.extension_offer_chooses() {
            scopes.push(Scope::Choose);
            return scopes;
        }
        if self.model.approval.is_some()
            || self.model.extension_offer.is_some()
            || self.model.agent_write.is_some()
            || self.model.interrupt.is_some()
            || self.model.proposal.is_some()
            || self.model.asks_overview_question()
            || self.model.shows_space_issues()
        {
            scopes.push(Scope::Confirm);
            return scopes;
        }
        // A plugin's overlay is modal: what it declares and the moves every
        // declared surface answers, and nothing behind it.
        if self.model.open_overlay.is_some() {
            scopes.push(match self.model.overlay_typing() {
                true => Scope::CodeEditing,
                false => Scope::Declared,
            });
            return scopes;
        }
        let surface = if let Some(step) = &self.model.directory_step {
            if step.overrides.is_some() {
                Scope::LaunchOverrides
            } else {
                Scope::RootPicker
            }
        } else if self.model.renaming.is_some() {
            Scope::Rename
        } else if self.model.agent_picker.is_some() {
            Scope::AgentPicker
        } else if self.model.context_menu.is_some() {
            Scope::ContextMenu
        } else if self.model.recent.has_keys() && self.model.recent.filtering {
            Scope::RecentFilter
        } else if self.model.recent.has_keys() {
            Scope::Recent
        } else if self.model.inspector.edit.is_some() {
            // A source's input being edited takes text as a name does.
            Scope::Rename
        } else if self.model.showing(review::CATALOG.id) && self.model.open_typing() {
            Scope::ReviewComposing
        } else if self.model.showing(review::CATALOG.id) {
            Scope::Review
        } else if self.model.open_typing() {
            // A file or a new name taking text seals everything behind
            // it, the same way the action index does: nothing else may
            // answer a letter.
            Scope::CodeEditing
        } else if self.model.showing(architect::CATALOG.id) {
            Scope::Architect
        } else if self.model.showing(spec::CATALOG.id) {
            Scope::Spec
        } else if self.model.showing(code::CATALOG.id) {
            Scope::Code
        } else if self.model.open_slot.is_some() {
            Scope::Declared
        } else if let Some(overview) = &self.model.space_overview {
            if overview.filtering {
                Scope::SpaceOverviewFilter
            } else if overview.edit.field.is_some() || overview.edit.text.is_some() {
                Scope::SpaceOverviewEditing
            } else {
                Scope::SpaceOverview
            }
        } else {
            // Last, and total: anything uze does not claim is the
            // program's in the pane.
            Scope::Pane
        };
        scopes.push(surface);
        // The doors to the surfaces stand over the pane and over each
        // surface alike, so a surface is left for another by its own
        // chord. Innermost, because a surface seals everything behind it.
        if matches!(
            surface,
            Scope::Pane
                | Scope::Code
                | Scope::Review
                | Scope::Architect
                | Scope::Spec
                | Scope::Declared
                | Scope::SpaceOverview
        ) {
            scopes.push(Scope::Surfaces);
        }
        scopes
    }

    /// What is on offer where the index is opened beyond the host's own
    /// vocabulary: what recent's selected row offers, or the declared
    /// surface in front's actions, with their keys or by pointer alone,
    /// and, over the pane or a surface standing in it, delivering every
    /// task of the space.
    fn offered_without_a_key(&self) -> Vec<Action> {
        if self.model.recent.has_keys() {
            return recent_offered(&self.model);
        }
        let in_the_pane = self.scopes().last() == Some(&Scope::Surfaces);
        let mut offered: Vec<Action> = self
            .model
            .declared_actions()
            .into_iter()
            .map(|(action, _)| action)
            .collect();
        if in_the_pane && self.model.focused_cwd().is_some() {
            offered.push(Action::DeliverAllTasks);
        }
        if self.model.focused_cwd().is_some() {
            offered.extend(self.model.declared_view_doors());
        }
        if self.model.offers_waiting() {
            offered.push(Action::ReviewExtensions);
        }
        if self.model.release_waiting().is_some() {
            offered.push(Action::RestartUze);
        }
        offered.push(Action::ToggleFocus);
        offered
    }

    /// Keyboard input: say what is open, then act on what the keystroke
    /// means. Which key that was is `crate::ui::keys`'s business.
    pub(super) fn key(&mut self, key: KeyEvent, viewport: &Viewport) -> Flow {
        if !crate::ui::keys::is_keystroke(&key) {
            return Flow::Continue;
        }
        self.drop_selection();
        self.model.dirty |= self.model.pane_links.leave();
        self.let_go_of_held_click();
        // Two surfaces are notices rather than questions — read, then
        // gone — so any keystroke dismisses one. That is a property of a
        // surface with nothing to answer, not a binding, and so not the
        // keymap's to hold.
        if self.model.commit_detail_open() {
            self.model.dismiss_commit_detail();
            return Flow::Continue;
        }
        if self.model.status_catalog.is_some() {
            self.model.status_catalog = None;
            self.model.dirty = true;
            return Flow::Continue;
        }

        let Some(chord) = crate::ui::keys::chord_of(key) else {
            return Flow::Continue;
        };
        if is_the_pause(chord) {
            return self.act(Action::PauseAgentWrites, viewport);
        }
        if let Some(flow) = self.resident_key(chord) {
            return flow;
        }
        if let Some(flow) = self.drawer_key(key, chord) {
            return flow;
        }
        let scopes = self.scopes();
        let front = self.model.declared_front();
        let front = front
            .as_ref()
            .map(|(owner, surface)| uze_keys::Front { owner, surface });
        match uze_keys::active().resolve_for(chord, &scopes, front) {
            Resolution::Act(action) if !self.model.offers_action(action) => {
                self.unclaimed(key, chord);
                Flow::Continue
            }
            Resolution::Act(action) => self.act(action, viewport),
            Resolution::Text => {
                if let Some(character) = crate::ui::keys::text_of(key) {
                    self.type_character(character);
                }
                Flow::Continue
            }
            Resolution::Fallthrough => {
                self.unclaimed(key, chord);
                Flow::Continue
            }
        }
    }

    /// A keystroke nothing claimed. With nothing of uze's open it is the
    /// pane's; with a picker or a menu open it dismisses, which is that
    /// surface's own "anything else means no".
    pub(super) fn unclaimed(&mut self, key: KeyEvent, chord: Chord) {
        if self.model.approval.is_some()
            || self.model.extension_offer.is_some()
            || self.model.agent_write.is_some()
            || self.model.interrupt.is_some()
            || self.model.proposal.is_some()
            || self.model.asks_overview_question()
            || self.model.shows_space_issues()
        {
            // Nothing the question did not ask for reaches anything: not
            // the pane behind it, and not an answer.
        } else if self.model.action_index.is_some() {
            self.model.action_index = None;
            self.model.dirty = true;
        } else if self.model.agent_picker.is_some() {
            self.model.agent_picker = None;
            self.model.dirty = true;
        } else if self.model.context_menu.is_some() {
            self.model.context_menu = None;
            self.model.dirty = true;
        } else if self.model.recent.has_keys() {
            // A key that is not the confirmation withdraws the question.
            self.model.recent.asking = false;
            self.model.dirty = true;
        } else if self.model.space_overview.is_some() {
            // Standing where the pane is, it is what a stray key would
            // have reached: nothing behind it may answer one.
        } else if self.model.no_modal_open() {
            self.pane_key(key, chord);
        }
    }

    /// Types one character into whichever surface is taking text.
    pub(super) fn type_character(&mut self, character: char) {
        if let Some(index) = self.model.action_index.as_mut() {
            index.filter.push(character);
            index.selected = 0;
        } else if self.model.overlay_typing() {
            self.model.tell_overlay(Command::Type(character));
            return;
        } else if let Some(step) = self.model.directory_step.as_mut() {
            if step.overrides.is_some() {
                step.type_override(character);
            } else {
                step.picker.typed(character);
            }
        } else if let Some((_, buffer)) = self.model.renaming.as_mut() {
            buffer.insert(character);
        } else if let Some((_, buffer)) = self.model.inspector.edit.as_mut() {
            buffer.insert(character);
        } else if self.model.recent.has_keys() && self.model.recent.filtering {
            self.model.recent.filter.push(character);
        } else if let Some(overview) = self
            .model
            .space_overview
            .as_mut()
            .filter(|overview| overview.filtering)
        {
            overview.type_into_search(character);
        } else if let Some((_, buffer)) = self
            .model
            .space_overview
            .as_mut()
            .and_then(|overview| overview.edit.text.as_mut())
        {
            buffer.insert(character);
        } else if let Some(field) = self
            .model
            .space_overview
            .as_mut()
            .and_then(|overview| overview.edit.field.as_mut())
        {
            field.buffer.insert(character);
            field.picked = 0;
        } else if self.model.open_typing() {
            let space = self.surface_space();
            self.model.tell_surface(Command::Type(character), space);
            return;
        }
        self.model.dirty = true;
    }

    /// One action, performed, and noted if it was a first step that landed.
    ///
    /// Every action this client performs passes through here, whichever way
    /// it was reached, so this is the one place the first-steps list can
    /// learn what has been done without every call site remembering to
    /// tell it. It asks *after*, and asks for evidence: a gesture that did
    /// nothing would otherwise tick itself off.
    pub(super) fn act(&mut self, action: Action, viewport: &Viewport) -> Flow {
        if !self.model.offers_action(action) {
            return Flow::Continue;
        }
        self.asked_for_a_tab = false;
        // The gesture, named the way the operator would name it, and the
        // parent of everything it starts — the workspace's counterpart to
        // the management screen's `tui.intent` (`src/ui/worker.rs`). Only
        // a bound action opens one; a keystroke going into a pane is not a
        // gesture UZE performed. Without it a journal has the work and not
        // the ask, which is the half a report is written from.
        let _span = tracing::info_span!("tui.gesture", action = %action.name()).entered();
        let flow = self.perform(action, viewport);
        if self.step_landed(action) && self.model.note_step(action) {
            self.model.remember_sidebar();
        }
        flow
    }

    /// What a first step looks like once it has actually happened.
    pub(super) fn step_landed(&self, action: Action) -> bool {
        match action {
            // The step opens the new agent's popup on its directory.
            Action::NewAgent => self.model.directory_step.is_some(),
            Action::NextAgent => self.asked_for_a_tab,
            Action::ToggleChanges => self.model.showing(review::CATALOG.id),
            Action::ToggleFiles => self.model.showing(code::CATALOG.id),
            Action::ToggleRecent => self.model.recent.open,
            Action::OpenActionIndex => self.model.action_index.is_some(),
            _ => false,
        }
    }

    /// Performs one action. The two that leave the screen answer first,
    /// wherever they were asked from — which is what makes sealing a
    /// surface safe.
    pub(super) fn perform(&mut self, action: Action, viewport: &Viewport) -> Flow {
        let Viewport { columns, rows, .. } = *viewport;
        match action {
            Action::SwitchMode => {
                self.open_manage();
                return Flow::Continue;
            }
            Action::Quit => {
                let _ = send_request(&mut self.stream, &ClientRequest::Detach);
                return Flow::Exit(WorkspaceExit::Quit);
            }
            // The client alone: the runtime keeps every pane, and the
            // release that takes this client's place attaches to it.
            Action::RestartUze if self.model.release_waiting().is_some() => {
                let _ = send_request(&mut self.stream, &ClientRequest::Detach);
                return Flow::Exit(WorkspaceExit::Restart);
            }
            // The brake works wherever it is pressed, whatever stands in
            // front: it is an extension's writes it stops, and an
            // extension's surface or a question about one must never
            // swallow it.
            Action::PauseAgentWrites => {
                self.model.toggle_agent_writes();
                return Flow::Continue;
            }
            Action::OpenActionIndex if self.model.action_index.is_none() => {
                self.model.action_index = Some(ActionIndexOverlay {
                    scopes: self.scopes(),
                    offered: self.offered_without_a_key(),
                    filter: String::new(),
                    selected: 0,
                    grabbed: false,
                });
                self.model.dirty = true;
                return Flow::Continue;
            }
            _ => {}
        }
        if self.model.action_index.is_some() {
            return self.action_index_action(action, viewport);
        }
        if let Some(modal) = &mut self.model.release_notes {
            use crate::ui::release_notes::Outcome;
            match modal.act(action) {
                Outcome::None => {}
                Outcome::Close => self.model.release_notes = None,
                Outcome::OpenLink(url) => crate::ui::worker::open_link(url, |_, _| {}),
            }
            self.model.dirty = true;
            return Flow::Continue;
        }
        if self.model.approval.is_some() {
            self.approval_action(action);
            return Flow::Continue;
        }
        if self.model.extension_offer.is_some() {
            self.extension_offer_action(action);
            return Flow::Continue;
        }
        if self.model.agent_write.is_some() {
            self.agent_write_action(action);
            return Flow::Continue;
        }
        if self.model.proposal.is_some() {
            self.proposal_action(action);
            return Flow::Continue;
        }
        if self.model.interrupt.is_some() {
            self.interrupt_action(action);
            return Flow::Continue;
        }
        if self.model.asks_overview_question() {
            self.overview_question_action(action);
            return Flow::Continue;
        }
        if self.model.shows_space_issues() {
            self.space_issues_action(action);
            return Flow::Continue;
        }
        if self.model.open_overlay.is_some() {
            self.overlay_action(action);
            return Flow::Continue;
        }
        if self.model.directory_step.is_some() {
            self.directory_step_action(action);
            return Flow::Continue;
        }
        if self.model.renaming.is_some() {
            self.rename_action(action);
            return Flow::Continue;
        }
        if self.model.inspector.edit.is_some() {
            self.inspector_edit_action(action);
            return Flow::Continue;
        }
        if self.model.agent_picker.is_some() {
            self.agent_picker_action(action);
            return Flow::Continue;
        }
        if self.model.context_menu.is_some() {
            self.context_menu_action(action);
            return Flow::Continue;
        }
        if self.model.recent.has_keys() {
            self.recent_action(action);
            return Flow::Continue;
        }
        // Asked for from the index over the drawer, or by its own key.
        if let Action::Extension(_) = action
            && self.model.drawer_in_keys().is_some()
            && self
                .model
                .declared_actions()
                .iter()
                .any(|(own, _)| *own == action)
        {
            self.dock_action(action);
            return Flow::Continue;
        }
        // The drawer's door stands over every surface: the drawer is laid
        // beside whatever the pane shows rather than in its place.
        if action == Action::ToggleDrawer {
            if let Some(slot) = self.model.drawer_in_front() {
                let room = self.agent_room(viewport);
                self.model.toggle_drawer(slot, room);
            }
            return Flow::Continue;
        }
        // The overview's door stands over the surfaces too, as theirs do
        // over each other: one of them in front must not swallow it.
        if action == Action::OpenSpaceOverview {
            self.toggle_space_overview();
            return Flow::Continue;
        }
        // A declared view's door, from the index: it opens over whatever
        // stands in the pane, as its button on the strip does.
        if let Action::Extension(id) = action
            && self.model.open_declared_door(id)
        {
            return Flow::Continue;
        }
        if self.model.open_slot.is_some() {
            self.surface_action(action);
            return Flow::Continue;
        }
        if self.model.space_overview.is_some() && overview_answers(action) {
            self.space_overview_action(action);
            return Flow::Continue;
        }
        match action {
            Action::NewShellTab => {
                self.model.put_away_space_overview();
                let _ = send_request(
                    &mut self.stream,
                    &ClientRequest::CreateTab {
                        space: None,
                        label: next_shell_label(&self.model, &self.identities),
                        agent: context_agent(&self.model, &self.identities),
                        columns,
                        rows,
                        cwd: new_shell_cwd(&self.model, &self.identities),
                        command: None,
                        env: Vec::new(),
                    },
                );
            }
            Action::CloseTab => {
                if let Some(tab) = self.model.selected_tab() {
                    close_tab_keeping_a_shell(&mut self.stream, &self.model, &self.identities, tab);
                }
            }
            Action::NewAgent => {
                self.model.put_away_space_overview();
                let anchor = self.new_agent_anchor();
                self.offer_directories(anchor);
            }
            Action::OpenMenu => self.open_tab_menu_from_the_keyboard(),
            Action::NewSpace => self.open_new_space(columns, rows),
            Action::RenameSelection => {
                if let Some(tab) = self.model.selected_tab() {
                    begin_rename(&mut self.model, MenuTarget::Tab(tab));
                    self.model.dirty = true;
                }
            }
            Action::ToggleChanges => open_review(&mut self.model),
            Action::ToggleFiles => open_code(&mut self.model, code::FILES),
            Action::ToggleArchitect => open_architect(&mut self.model),
            Action::ToggleSpec => open_spec(&mut self.model),
            Action::NextSpace => self.step_space(1, columns, rows),
            Action::PreviousSpace => self.step_space(-1, columns, rows),
            Action::NextAgent => self.step_agent(1, columns, rows),
            Action::PreviousAgent => self.step_agent(-1, columns, rows),
            Action::SelectTab(position) => {
                let index = usize::from(position).saturating_sub(1);
                // Counted along the strip, which is what the number on
                // screen belongs to — the agent in front of the person and
                // the shells opened alongside it. The space's own tab list
                // holds every other agent's too, and walking that one made
                // a number that meant "the third chip" land somewhere no
                // chip was, changing which agent the workspace was about.
                let identities = &self.identities;
                if let Some(tab) = self.model.session.as_ref().and_then(|session| {
                    let space = session.selected_space();
                    let context = space_context_agent(space, identities);
                    strip_tabs(space, context, identities)
                        .get(index)
                        .map(|tab| tab.id)
                }) {
                    self.land_on_tab(tab, columns, rows);
                }
            }
            Action::DeliverTask => {
                deliver_selected_tab(&mut self.model, self.home, &self.channels.deliveries.sender);
            }
            Action::DeliverAllTasks => {
                if let Some(cwd) = self.model.focused_cwd() {
                    spawn_delivery(
                        self.home,
                        cwd,
                        None,
                        self.channels.deliveries.sender.clone(),
                    );
                    self.model.set_busy_notice("delivering all".to_owned());
                }
            }
            Action::ToggleRecent => self.open_recent(),
            Action::ToggleFocus => self.model.toggle_focus(),
            Action::ReviewExtensions => self.model.review_extensions(),
            _ => {}
        }
        Flow::Continue
    }

    /// Selects a tab and gives its pane the frame's size — the one
    /// sequence every "land somewhere" gesture shares, whether it came
    /// from a click, a position, or walking the sidebar.
    pub(in crate::ui::orchestrator) fn land_on_tab(&mut self, tab: TabId, columns: u16, rows: u16) {
        self.model.put_away_space_overview();
        self.asked_for_a_tab = true;
        self.model.acknowledge_completed_tab(tab);
        let _ = send_request(&mut self.stream, &ClientRequest::SelectTab { tab });
        if let Some(pane) = self.model.pane_for_tab(tab) {
            resize_pane(&mut self.stream, &mut self.model, pane, columns, rows);
        }
    }

    /// Lands on a space the way clicking its header does: on the shell
    /// that belongs to no agent when it has one, since that is the way
    /// back to a space's own shells, and on the space itself otherwise.
    pub(in crate::ui::orchestrator) fn land_on_space(
        &mut self,
        space: SpaceId,
        columns: u16,
        rows: u16,
    ) {
        let landing = self.model.session.as_ref().and_then(|session| {
            let space = session
                .workspace
                .spaces
                .iter()
                .find(|candidate| candidate.id == space)?;
            // The focused layout draws no row for the space itself, so
            // landing on its own shell would show a strip with no agent in
            // it: the space is entered by its agent instead.
            let landing_tab = if self.model.focus {
                space_context_agent(space, &self.identities)
                    .or_else(|| {
                        agents_in_drawing_order(&self.model, space, &self.identities)
                            .first()
                            .map(|tab| tab.id)
                    })
                    .or_else(|| space_own_tab(space, &self.identities))
            } else {
                space_own_tab(space, &self.identities)
            };
            Some((space.selected_tab, landing_tab))
        });
        if let Some((selected, own)) = landing {
            self.model
                .acknowledge_completed_tab(own.unwrap_or(selected));
        }
        let _ = match landing.and_then(|(_, own)| own) {
            Some(tab) => send_request(&mut self.stream, &ClientRequest::SelectTab { tab }),
            None => send_request(&mut self.stream, &ClientRequest::SelectSpace { space }),
        };
        if let Some(pane) = landing
            .map(|(selected, own)| own.unwrap_or(selected))
            .and_then(|tab| self.model.pane_for_tab(tab))
        {
            resize_pane(&mut self.stream, &mut self.model, pane, columns, rows);
        }
    }

    /// Walks the sidebar's spaces. The sidebar is vertical and holds
    /// spaces; the strip is horizontal and holds tabs — which is the whole
    /// mnemonic for why one is Ctrl and the other Alt.
    pub(super) fn step_space(&mut self, delta: isize, columns: u16, rows: u16) {
        let Some(target) = self.model.session.as_ref().and_then(|session| {
            let spaces = &session.workspace.spaces;
            let current = session.selected_space().id;
            let index = spaces.iter().position(|space| space.id == current)?;
            let count = spaces.len() as isize;
            let next = (index as isize + delta).rem_euclid(count) as usize;
            spaces.get(next).map(|space| space.id)
        }) else {
            return;
        };
        self.model.follow_navigation(std::time::Instant::now());
        self.land_on_space(target, columns, rows);
    }

    /// Walks the agents of the selected space, in the order the sidebar
    /// draws them. From a shell — where no agent row is selected — the
    /// first step lands on the nearest end rather than nowhere.
    pub(super) fn step_agent(&mut self, delta: isize, columns: u16, rows: u16) {
        let identities = &self.identities;
        let model = &self.model;
        let Some(target) = model.session.as_ref().and_then(|session| {
            let space = session.selected_space();
            let agents: Vec<TabId> = agents_in_drawing_order(model, space, identities)
                .iter()
                .map(|tab| tab.id)
                .collect();
            if agents.is_empty() {
                return None;
            }
            let next = match agents.iter().position(|id| *id == space.selected_tab) {
                Some(index) => (index as isize + delta).rem_euclid(agents.len() as isize) as usize,
                None if delta > 0 => 0,
                None => agents.len() - 1,
            };
            agents.get(next).copied()
        }) else {
            return;
        };
        self.model.follow_navigation(std::time::Instant::now());
        self.land_on_tab(target, columns, rows);
    }
}

/// Where the pause's chord is looked up: where the keymap binds it, read
/// as if nothing stood in front, so no surface, overlay or question that
/// seals the keyboard can take it from the host.
const PAUSE_STACK: [Scope; 3] = [Scope::Global, Scope::Workspace, Scope::Surfaces];

/// Whether `chord` is the pause, wherever it is pressed.
fn is_the_pause(chord: Chord) -> bool {
    matches!(
        uze_keys::active().resolve(chord, &PAUSE_STACK),
        Resolution::Act(Action::PauseAgentWrites)
    )
}

/// What `chord` means to an open drawer.
fn drawer_meaning(chord: Chord) -> Option<Action> {
    match uze_keys::active().resolve(chord, &[Scope::Global, Scope::Workspace, Scope::Declared]) {
        Resolution::Act(action) => Some(action),
        _ => None,
    }
}

impl Attach<'_> {
    /// A key a focused resident surface reads raw, before anything else
    /// hears it: every key but Esc, which lets go of the surface, and F1
    /// and F8, which stay the host's. `None` hands the key on.
    fn resident_key(&mut self, chord: Chord) -> Option<Flow> {
        let id = self.model.raw_input_slot()?;
        match chord.key {
            uze_keys::Key::F(1 | 8) => return None,
            uze_keys::Key::Esc => self.model.release_resident(),
            _ => self.model.give_raw_input(id, raw_key(chord)),
        }
        Some(Flow::Continue)
    }

    /// Whose the navigation keys are, settled before each event is routed:
    /// the docked drawer's while the operator's last gesture was in it and
    /// they stand where they made it. A key it does not answer, a paste, a
    /// press outside it and anything else coming to the front give them
    /// back, by whatever path, so nothing that moves the focus has to.
    ///
    /// Its own actions' keys are answered too, and the index opened from it
    /// is its, and so is what is typed while one of its fields is: the index lists the drawer's actions, and until it closes the
    /// keys are neither the drawer's nor given back.
    pub(super) fn settle_drawer_keys(&mut self, event: &Event) {
        if self.model.action_index.is_some() {
            return;
        }
        let held = match event {
            Event::Mouse(mouse) if mouse.kind == MouseEventKind::Down(MouseButton::Left) => {
                match self.model.hit_at(mouse.column, mouse.row) {
                    // Sizing the drawer is not using it.
                    Some(WorkspaceHit::ResizeDock) => self.model.drawer_focused(),
                    over => self.on_drawer(over),
                }
            }
            Event::Key(key) if crate::ui::keys::is_keystroke(key) => {
                self.model.drawer_focused()
                    && crate::ui::keys::chord_of(*key).is_none_or(|chord| {
                        self.model.drawer_action(chord).is_some()
                            || (self.model.drawer_typing() && field_answers(chord).is_some())
                            || drawer_meaning(chord).is_some_and(|action| {
                                action == Action::OpenActionIndex || self.model.drawer_takes(action)
                            })
                    })
            }
            // Into the field typed into; else the agent's, as what is typed.
            Event::Paste(_) => self.model.drawer_typing(),
            _ => self.model.drawer_focused(),
        };
        let lent = self.model.drawer_stand().filter(|_| held);
        // The drawer's hairline says who holds them.
        self.model.dirty |= lent != self.model.dock_lent;
        self.model.dock_lent = lent;
        self.model.leave_drawer_field();
    }

    /// A key the open drawer answers before anything else: Esc, which
    /// closes a floating drawer wherever the keys are, and a docked one that
    /// holds them; and the navigation keys while it holds them. `None` hands
    /// the key on as if no drawer were open: Esc beside a docked drawer the
    /// pane holds the keys of is the agent's, which interrupts its turn with
    /// it.
    fn drawer_key(&mut self, key: KeyEvent, chord: Chord) -> Option<Flow> {
        self.model.drawer_stand()?;
        if let Some(action) = self.model.drawer_action(chord) {
            self.dock_action(action);
            return Some(Flow::Continue);
        }
        if self.model.drawer_typing() {
            let command = match field_answers(chord)? {
                FieldKey::Edit(command) => Some(command),
                FieldKey::Text => crate::ui::keys::text_of(key).map(Command::Type),
            };
            if let Some(command) = command {
                self.model.tell_drawer(command);
            }
            return Some(Flow::Continue);
        }
        let meaning = drawer_meaning(chord)?;
        if meaning == Action::Dismiss && (self.model.drawer_floats() || self.model.drawer_focused())
        {
            self.model.close_drawer();
            return Some(Flow::Continue);
        }
        if !self.model.drawer_takes(meaning) {
            return None;
        }
        self.dock_action(meaning);
        Some(Flow::Continue)
    }

    /// The docked drawer, holding the navigation keys: Esc closes it;
    /// every other key is a command its engine answers.
    pub(super) fn dock_action(&mut self, action: Action) {
        match action {
            Action::Dismiss => self.model.close_drawer(),
            Action::Extension(id) => self.model.press_declared_action(id),
            _ => {
                if let Some(command) = crate::ui::extension_view::command_for(action) {
                    self.model.tell_drawer(command);
                }
            }
        }
        self.model.dirty = true;
    }
}
