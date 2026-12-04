//! Launching agents: the picker's options, isolating one in a checkout of its own, and landing it in its tab or space.

use super::*;

impl Attach<'_> {
    /// Where the harness picker opens when no click placed it: under the
    /// button that opens it by pointer, wherever it was asked from — one
    /// menu, in one place.
    pub(in crate::ui::orchestrator) fn new_agent_anchor(&self) -> Rect {
        let found = |wanted: &dyn Fn(&WorkspaceHit, Rect) -> bool| {
            self.model
                .hits
                .iter()
                .find_map(|(rect, hit)| wanted(hit, *rect).then_some(*rect))
        };
        // The column's own control when it is drawn; otherwise the nearest
        // thing the operator can see, never the screen's corner: the top
        // strip's space and agent in the focused layout.
        found(&|hit, _| *hit == WorkspaceHit::NewAgentMenu)
            .or_else(|| found(&|hit, _| *hit == WorkspaceHit::OpenAgentMenu))
            .unwrap_or_default()
    }

    /// Opens the new agent's popup beside `anchor`, for the space in front:
    /// the directories, prefilled with where that space is working (see
    /// [`WorkspaceModel::directory_to_offer`]), and the harness the last
    /// agent was started with.
    pub(super) fn offer_directories(&mut self, anchor: Rect) {
        // From the menu of agents the popup stands beside the menu's card,
        // its first row level with the `new` that asked, as the context
        // menu's panel does: under the `new` it would cover the card.
        let anchor = self
            .model
            .menu_open
            .then(|| {
                self.model.hits.iter().find_map(|(rect, hit)| {
                    (*hit == WorkspaceHit::AgentMenuSurface)
                        .then(|| Rect::new(rect.right() + 1, anchor.y.saturating_sub(1), 1, 1))
                })
            })
            .flatten()
            .unwrap_or(anchor);
        let Some(space) = self
            .model
            .session
            .as_ref()
            .map(|session| session.selected_space().id)
        else {
            return;
        };
        let offered = self.model.directory_to_offer();
        let beside = offered
            .as_deref()
            .and_then(Path::parent)
            .map_or_else(|| "~".to_owned(), |parent| parent.display().to_string());
        let picker = RootPicker::opened_in(&beside, offered.as_deref());
        let rows = new_agent_popup_rows(picker.match_count());
        let harnesses = agent_options(self.home);
        let harness = self
            .model
            .last_harness
            .as_deref()
            .and_then(|last| {
                harnesses
                    .iter()
                    .position(|option| option.integration == last)
            })
            .unwrap_or(0);
        self.model.directory_step = Some(DirectoryStep::new(
            picker, space, anchor, rows, harnesses, harness,
        ));
        // Read now, not when the overrides view opens: the agent launches
        // with the last selection from here too, and the foot says so.
        self.ask_recent_overrides();
        self.model.dirty = true;
    }

    /// Starts the agent where the popup is: in the directory it is on, with
    /// the harness in its field. Nothing chosen in the listing yet walks
    /// into the row instead, and with no harness set up it leads to setting
    /// one up.
    pub(super) fn confirm_directory(&mut self) {
        let Some(step) = self.model.directory_step.as_mut() else {
            return;
        };
        let Some(directory) = step.picker.chosen() else {
            step.picker.descend();
            self.model.dirty = true;
            return;
        };
        let Some(step) = self.model.directory_step.take() else {
            return;
        };
        let overrides = step.launch_words();
        let remember_selection = step.remembers_selection();
        let DirectoryStep {
            space,
            mut harnesses,
            harness,
            ..
        } = step;
        self.model.dirty = true;
        if harness >= harnesses.len() {
            self.open_manage_at(Route::Harnesses);
            return;
        }
        let option = harnesses.swap_remove(harness);
        self.start_agent(
            option,
            AgentLaunch::New(NewPlace {
                space,
                directory,
                overrides,
                remember_selection,
            }),
        );
    }

    /// Asks which harness a resumed agent runs — unless exactly one is set
    /// up, where the picker would be a single row to confirm, and the agent
    /// starts at once. None set up still opens it: its one row is the way
    /// to setting one up.
    ///
    /// An agent that names the harness it ran with is launched with it at
    /// once while that harness is still set up: its conversation is that
    /// harness's, and asking would only offer the chance to lose it.
    pub(super) fn offer_agents(&mut self, anchor: Rect, resume: ResumeTarget) {
        let mut options = agent_options(self.home);
        let previous = resume.harness.as_deref().and_then(|harness| {
            options
                .iter()
                .position(|option| option.integration == harness)
        });
        let launch = AgentLaunch::Resume(resume);
        if let Some(previous) = previous {
            self.start_agent(options.remove(previous), launch);
        } else if options.len() == 1 {
            self.start_agent(options.remove(0), launch);
        } else {
            self.model.agent_picker = Some(AgentPicker {
                options,
                selected: 0,
                anchor,
                launch,
            });
        }
        // A purely local change on the picker's side, with no server round
        // trip to mark the model dirty through `apply()`.
        self.model.dirty = true;
    }

    pub(super) fn start_agent(&mut self, option: AgentOption, launch: AgentLaunch) {
        let label = next_agent_label(&self.model);
        // The one the next agent offers first, kept for the next run too.
        if self.model.last_harness.as_deref() != Some(option.integration.as_str()) {
            self.model.last_harness = Some(option.integration.clone());
            self.model.remember_sidebar();
        }
        // Said before the tab opens, because it is a fact about the agent
        // being started rather than about the placement it is started into.
        if let Some(gap) = &option.continuity_gap {
            self.model
                .raise_toast(ToastKind::Warned, gap, label.clone(), None);
        }
        self.launch_agent(label, option.command, option.integration, launch);
    }

    /// Opens a tab for an agent, once placement has recorded it.
    ///
    /// Every agent is placed before its tab opens — a new one where the
    /// project it was started in says, a resumed one into its task's slot
    /// — because the record is what the launch's identity names. Acquiring
    /// a slot is `git worktree add` plus the project's own link
    /// materialization and `setup` command: far too much to run where a
    /// keystroke is being handled, so it is asked for here and the tab
    /// opens in [`Attach::absorb_placement`] when the answer lands.
    pub(super) fn launch_agent(
        &mut self,
        label: String,
        command: TabCommand,
        harness: String,
        launch: AgentLaunch,
    ) {
        let (request, replacing) = match launch {
            AgentLaunch::Resume(target) => (
                PlacementRequest::Resume {
                    primary: target.primary,
                    task: target.task,
                    harness,
                },
                target.replacing,
            ),
            AgentLaunch::New(NewPlace {
                space,
                directory,
                overrides,
                remember_selection,
            }) => (
                PlacementRequest::New {
                    from: directory,
                    harness,
                    space,
                    overrides,
                    remember_selection,
                },
                None,
            ),
        };
        if self.model.placement_pending {
            return;
        }
        self.model.placement_pending = true;
        self.model.set_busy_notice(format!("{label}: preparing"));
        let occupied: Vec<PathBuf> = self
            .model
            .remembered
            .occupied_checkouts
            .iter()
            .cloned()
            .collect();
        spawn_agent_placement(
            self.home,
            request,
            occupied,
            label,
            command,
            replacing,
            self.channels.placements.sender.clone(),
        );
    }

    /// Whether this tab's agent could be given a checkout of its own:
    /// it is an agent UZE launched, it has no checkout yet, and the
    /// space it stands in is a repository with a commit to branch from.
    pub(super) fn can_isolate(&self, tab: TabId) -> bool {
        let Some((_, found)) = self.space_and_tab(tab) else {
            return false;
        };
        if launched_agent_id(found).is_none() {
            return false;
        }
        // Already isolated: there is nothing to offer. Asked of the
        // record rather than of the branch, which every agent has.
        if self.model.tab_task(tab).is_some_and(|task| task.isolated) {
            return false;
        }
        // Whether a slot can be cut here is a Git question, and nothing
        // the client draws waits on Git: the evaluation already answers
        // it off the frame, because a directory with a branch is a
        // repository with a commit.
        self.model
            .remembered
            .branches
            .contains_key(&evaluation_key(&named_checkout(&found.pane.cwd)))
    }

    /// The space `tab` stands in, and the tab.
    fn space_and_tab(&self, tab: TabId) -> Option<(&Space, &Tab)> {
        self.model
            .session
            .as_ref()?
            .workspace
            .spaces
            .iter()
            .find_map(|space| {
                let found = space.tabs.iter().find(|candidate| candidate.id == tab)?;
                Some((space, found))
            })
    }

    pub(in crate::ui::orchestrator) fn perform_menu_action(
        &mut self,
        target: MenuTarget,
        action: Action,
    ) {
        if target == MenuTarget::Recent {
            self.recent_action(action);
            return;
        }
        match action {
            Action::IsolateAgent => {
                self.isolate_agent(target, uze_application::Carry::CopyOfChanges)
            }
            Action::IsolateAgentAtCommit => {
                self.isolate_agent(target, uze_application::Carry::Nothing)
            }
            _ => dispatch_menu_action(
                &mut self.stream,
                &mut self.model,
                &self.identities,
                target,
                action,
            ),
        }
        self.model.dirty = true;
    }

    /// Opens the selected tab's menu where its row is, the menu a right-click
    /// on that row opens: one key for every action of an agent, and Up,
    /// Down, Right and Enter to reach any of them.
    pub(super) fn open_tab_menu_from_the_keyboard(&mut self) {
        let Some(tab) = self.model.selected_tab() else {
            return;
        };
        let row = self.model.hits.iter().find_map(|(rect, hit)| match hit {
            WorkspaceHit::SelectTab(found) if *found == tab => Some(*rect),
            _ => None,
        });
        // Under the row's label, as a pointer on it would have put it; the
        // pane's corner when the row is not drawn (a folded space).
        let anchor = row.map_or_else(
            || Rect::new(0, 0, 1, 1),
            |row| Rect::new(row.x + 2, row.y, 1, 1),
        );
        self.model.context_menu = Some(self.tab_menu(tab, anchor));
        self.model.dirty = true;
    }

    /// The menu a tab's row opens, by the pointer or by `Alt+.`.
    pub(super) fn tab_menu(&self, tab: TabId, anchor: Rect) -> ContextMenu {
        let mut items = vec![Action::RenameSelection];
        // Offered only where it can be honoured: an agent
        // already in a checkout of its own has nothing to be
        // given, and a directory that is no repository has
        // nothing to cut one from.
        if self.can_isolate(tab) {
            // Isolating takes the work with it: at the moment
            // an agent is moved, what the tree holds is
            // usually what that agent was doing, and a
            // checkout without it is one where the file it
            // was mid-edit on went back to its last commit.
            items.push(Action::IsolateAgent);
            // Starting from the commit instead is the
            // exception, and it is offered only where it is
            // one: a tree the last evaluation found dirty.
            // Gated this way round on purpose — the answer
            // can be up to a refresh old, and a stale *clean*
            // reading costs the operator nothing, where a
            // stale reading on the carrying row would take
            // away the very thing they had just edited.
            if self
                .model
                .tab_task(tab)
                .is_some_and(|task| task.state == WorkStateView::Uncommitted)
            {
                items.push(Action::IsolateAgentAtCommit);
            }
        }
        if can_close_tab_from_menu(&self.model, &self.identities, tab) {
            items.push(Action::CloseTab);
        }
        // Right after the name: continuing elsewhere is what a
        // person reaches for when this harness stopped working.
        ContextMenu::new(MenuTarget::Tab(tab), items, anchor)
            .offering_restart(1, self.restarts(tab))
            .offering_project_rename(self.renames_project(tab))
    }

    /// Whether `tab`'s rename offers the project too: an agent's tab whose
    /// project is known. A shell names no project.
    fn renames_project(&self, tab: TabId) -> bool {
        self.space_and_tab(tab)
            .is_some_and(|(_, found)| launched_agent_id(found).is_some())
            && self.model.project_of_tab(tab).is_some()
    }

    /// Whether `tab`'s agent can be restarted where it stands: an agent UZE
    /// launched, whose harness, set up here, is alive in the pane. A tab
    /// whose agent exited is resumed from recent, where a harness is picked
    /// anyway.
    pub(super) fn restarts(&self, tab: TabId) -> bool {
        self.space_and_tab(tab).is_some_and(|(_, found)| {
            launched_agent_id(found).is_some()
                && agent_for_tab(&self.identities, found).is_some_and(|current| current.configured)
        })
    }

    /// Opens the `Restart in` panel over `target`'s agent, beside the menu
    /// entry it was asked from, which stays open behind it.
    pub(in crate::ui::orchestrator) fn open_restart_panel(&mut self, target: MenuTarget) {
        let MenuTarget::Tab(tab) = target else {
            return;
        };
        let Some((space, restart)) = self.space_and_tab(tab).and_then(|(space, found)| {
            Some((
                space.id,
                RestartOf {
                    target,
                    agent: launched_agent_id(found)?.to_owned(),
                    from: named_checkout(&found.pane.cwd),
                    current: agent_for_tab(&self.identities, found)?
                        .integration
                        .to_owned(),
                    recorded: BTreeMap::new(),
                },
            ))
        }) else {
            return;
        };
        let anchor = self
            .model
            .context_menu
            .as_ref()
            .map_or_else(|| Rect::new(0, 0, 1, 1), |menu| menu.anchor);
        self.model.directory_step = Some(DirectoryStep::restarting(
            restart,
            space,
            anchor,
            options_of(&self.identities),
        ));
        self.ask_recent_overrides();
        self.model.dirty = true;
    }

    /// What a choice made in an open submenu does.
    pub(in crate::ui::orchestrator) fn choose(
        &mut self,
        target: MenuTarget,
        choice: SubmenuChoice,
    ) {
        match (choice, target) {
            (SubmenuChoice::RenameAgent, _) => begin_rename(&mut self.model, target),
            (SubmenuChoice::RenameProject, MenuTarget::Tab(tab)) => {
                begin_project_rename(&mut self.model, tab);
            }
            (SubmenuChoice::RenameProject, _) => {}
        }
    }

    /// Relaunches `target`'s agent on `choice`'s harness, in the place it
    /// stands, replacing its tab, with `overrides` as its set there: a
    /// restart when that is the harness it runs, a switch otherwise — or,
    /// when it is mid-turn and the operator has not `confirmed` it, asks
    /// first, since the relaunch ends whatever it is doing.
    pub(in crate::ui::orchestrator) fn continue_in(
        &mut self,
        target: MenuTarget,
        choice: HarnessChoice,
        confirmed: bool,
        overrides: Vec<String>,
    ) {
        let MenuTarget::Tab(tab) = target else {
            return;
        };
        let Some((agent, label, from_harness, from, pane)) =
            self.space_and_tab(tab).and_then(|(_, found)| {
                Some((
                    launched_agent_id(found)?.to_owned(),
                    found.label.clone(),
                    agent_for_tab(&self.identities, found)?
                        .integration
                        .to_owned(),
                    named_checkout(&found.pane.cwd),
                    found.pane.id,
                ))
            })
        else {
            return;
        };
        if !confirmed && self.model.agent_tab_status(pane, false) == AgentTabStatus::Working {
            self.model.interrupt = Some(InterruptDialog {
                target,
                label,
                restart: choice.integration == from_harness,
                choice,
                overrides,
                on_confirm: false,
            });
            return;
        }
        let Some(launch) = self
            .identities
            .iter()
            .find(|identity| identity.integration == choice.integration)
            .map(TabCommand::of)
        else {
            return;
        };
        if self.model.placement_pending {
            return;
        }
        let restart = choice.integration == from_harness;
        if let Some(gap) = &choice.continuity_gap {
            self.model
                .raise_toast(ToastKind::Warned, gap, label.clone(), None);
        }
        self.model.placement_pending = true;
        self.model.set_busy_notice(if restart {
            format!("{label}: restarting")
        } else {
            format!("{label}: continuing in {}", choice.display_name)
        });
        spawn_agent_placement(
            self.home,
            PlacementRequest::Switch {
                from,
                agent,
                was: from_harness,
                to: choice.integration,
                overrides,
            },
            Vec::new(),
            label,
            launch,
            Some(tab),
            self.channels.placements.sender.clone(),
        );
    }

    /// Gives one agent a checkout of its own and relaunches it there,
    /// continuing the conversation it is in.
    ///
    /// The same three steps a resume takes — place, open the tab, close
    /// the one it took over from — because that is what moving an agent
    /// between directories is: a process cannot be told to stand
    /// somewhere else.
    pub(super) fn isolate_agent(&mut self, target: MenuTarget, carry: uze_application::Carry) {
        let MenuTarget::Tab(tab) = target else {
            return;
        };
        let Some((agent, label, harness, from)) = self.space_and_tab(tab).and_then(|(_, found)| {
            Some((
                // The identity the launch stamped: the one thing that
                // survives the agent moving, and what the isolation is
                // recorded against.
                launched_agent_id(found)?.to_owned(),
                found.label.clone(),
                TabCommand::of(agent_for_tab(&self.identities, found)?),
                named_checkout(&found.pane.cwd),
            ))
        }) else {
            return;
        };
        let command = harness;
        if self.model.placement_pending {
            return;
        }
        self.model.placement_pending = true;
        self.model.set_busy_notice(format!("{label}: isolating"));
        let occupied: Vec<PathBuf> = self
            .model
            .remembered
            .occupied_checkouts
            .iter()
            .cloned()
            .collect();
        spawn_agent_placement(
            self.home,
            PlacementRequest::Isolate { from, agent, carry },
            occupied,
            label,
            command,
            Some(tab),
            self.channels.placements.sender.clone(),
        );
    }

    /// The one place a `CreateTab` for an agent is sent: an agent tab
    /// always carries the identity its placement recorded, and the key its
    /// placement issued.
    ///
    /// An environment the terminal runtime would refuse opens no tab and
    /// says why: the overrides were the operator's, and a launch that
    /// dropped some of them would be one they did not ask for.
    pub(super) fn open_agent_tab(&mut self, pending: AgentTab) {
        let mut env = pending.env;
        env.push((
            uze_terminal::launch::AGENT_IDENTITY_VARIABLE.to_owned(),
            pending.agent,
        ));
        env.push((
            uze_terminal::launch::AGENT_KEY_VARIABLE.to_owned(),
            pending.launch_key,
        ));
        if let Err(refusal) = uze_terminal::launch::admits(&env) {
            self.model.raise_toast(
                ToastKind::Failed,
                format!("not launched: {refusal}"),
                pending.label,
                None,
            );
            return;
        }
        let _ = send_request(
            &mut self.stream,
            &ClientRequest::CreateTab {
                space: Some(pending.space),
                cwd: Some(pending.cwd),
                label: pending.label,
                agent: None,
                columns: pending.size.0,
                rows: pending.size.1,
                command: Some(pending.command),
                env,
            },
        );
    }

    /// Opens the tab a placement was acquired for.
    pub(super) fn absorb_placement(&mut self, resolution: PlacementResolution) {
        self.model.placement_pending = false;
        self.ask_last_selection_again();
        self.model.clear_busy_notice();
        self.model.occupancy_stale = true;
        let PlacementResolution {
            label,
            command,
            placement,
            replacing,
            space,
        } = resolution;
        // A resume with nowhere to go opens nothing: the task keeps its
        // branch and stays in the preserved list, and the reason is said.
        let mut placement = match placement {
            Ok(placement) => placement,
            Err(reason) => {
                self.model
                    .raise_toast(ToastKind::Failed, reason, label.clone(), None);
                return;
            }
        };
        // A plain binary is handed the agent's overrides here, since nothing
        // between the tab and the binary would add them; UZE's launcher adds
        // them itself. Decided by the command this tab runs, never by
        // whether a launcher exists now.
        let TabCommand {
            argv: mut command,
            through_launcher,
        } = command;
        let bare_launch = std::mem::take(&mut placement.bare_launch);
        let mut launch_env = Vec::new();
        if !through_launcher {
            command.extend(bare_launch.args);
            launch_env = bare_launch.env;
            placement.warnings.extend(bare_launch.said);
        }
        // What preparing the checkout could not do, said once — the tab
        // opens either way. A placement that could not do what was asked
        // never reaches here: it answered `Err` above and opened nothing.
        // A checkout placed without the project's commands asks about
        // them instead of saying it went without: the question is what the
        // reader can act on.
        let first_warning = placement
            .warnings
            .iter()
            .find(|warning| {
                placement.awaiting_approval.is_none()
                    || warning.as_str() != uze_application::SETUP_AWAITS_APPROVAL
            })
            .cloned();
        if let Some(awaiting) = placement.awaiting_approval.clone() {
            self.model.commands_await(awaiting, true);
        }
        match (first_warning, placement.told.clone()) {
            (Some(text), _) => self
                .model
                .raise_toast(ToastKind::Warned, text, label.clone(), None),
            (None, Some(text)) => {
                self.model
                    .raise_toast(ToastKind::Told, text, label.clone(), None)
            }
            (None, None) => {
                self.model.remembered.notice = None;
                self.model.dirty = true;
            }
        }
        // Before the evaluation is even asked for: it is a Git pass over
        // the whole repository, and until it answers the column would
        // draw this agent in the group it is not in.
        if let Some(view) = placement.view.clone() {
            self.model.seed_task(&placement.project, view);
        }
        self.model.schedule_evaluation(
            self.home,
            placement.cwd.clone(),
            &self.channels.tasks.sender,
        );
        // The launch carries the agent's identity, whichever kind of record
        // it is: what the shim resumes the conversation by, and what this
        // client reads back from the session to know which agent the tab
        // is for. The size is the last frame's, the value the resize path
        // keeps in step with the layout.
        let agent = placement.placement.agent().as_str().to_owned();
        let size = self.model.last_size;
        // A new agent was asked for in one space, and waits there if the
        // operator moved on; work resumed is asked for now, wherever it
        // lands, and the operator is taken to it.
        let follow = space.is_none();
        let Some(space) = self
            .model
            .landing_space(space, replacing, &placement.project)
        else {
            return;
        };
        tracing::info!(
            project = %placement.project.display(),
            space = space.0,
            "placing an agent's tab"
        );
        self.open_agent_tab(AgentTab {
            space,
            label,
            command,
            cwd: placement.cwd,
            agent,
            launch_key: placement.launch_key,
            env: launch_env,
            size,
        });
        if follow {
            let _ = send_request(&mut self.stream, &ClientRequest::SelectSpace { space });
        }
        // The agent this one took over from stood in a directory that no
        // longer exists: nothing it is told can reach the task any more,
        // and the operator asked for that task to continue here. Sent
        // after the new tab, so the space is never left without one.
        //
        // Through the same guard every other close goes through. The tab
        // that lands above is an *agent*, and a space's own shell is the
        // one thing an agent is not: a space whose tabs were all agents
        // came out of this with nothing of its own to land on, which is a
        // space whose header answers no click at all. It took four agents
        // and one resume to reach, and nothing on the way said so.
        if let Some(tab) = replacing {
            close_tab_keeping_a_shell(&mut self.stream, &self.model, &self.identities, tab);
        }
    }

    /// Turns a finished reconciliation into what the operator sees: one
    /// notice for every agent that ended with work kept for it rather than
    /// dropped — however many a pass released, the first one after an
    /// upgrade among them — and a re-read of every repository whose tasks
    /// actually moved.
    pub(super) fn absorb_occupancy(&mut self, resolution: OccupancyResolution) {
        self.model.occupancy_pending = false;
        let OccupancyResolution { reconciliation } = resolution;
        let retry = &mut self.model.remembered.occupancy_retry;
        if !reconciliation.waiting.is_empty() {
            *retry = Some(OccupancyRetry::after(
                retry.as_ref(),
                reconciliation.waiting.clone(),
                Instant::now(),
            ));
        } else if retry.as_ref().is_some_and(|retry| retry.look_in.is_empty()) {
            *retry = None;
        }
        let unfinished: Vec<&str> = reconciliation
            .released
            .iter()
            .filter(|task| task.unfinished)
            .map(|task| task.label.as_str())
            .collect();
        if let Some(detail) = unfinished_detail(&unfinished) {
            self.model
                .raise_toast(ToastKind::Told, "work kept", detail, None);
        }
        for cwd in reconciliation.changed {
            self.model
                .schedule_evaluation(self.home, cwd, &self.channels.tasks.sender);
        }
    }
}

/// What a notice says about the agents that ended with unfinished work:
/// the one by name, several by count, and where to pick them up either way.
fn unfinished_detail(labels: &[&str]) -> Option<String> {
    match labels {
        [] => None,
        [only] => Some(format!("{only} · in recent, alt+p")),
        many => Some(format!("{} agents · in recent, alt+p", many.len())),
    }
}
