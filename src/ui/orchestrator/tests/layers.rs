//! What is drawn on top is what answers: whatever two of the client's
//! layers stand at once, the one the frame shows over the other is the one
//! a key and the pointer are for, and the other is left as it is.

use super::declared_gestures::{MANIFEST, hosting_declared, mail, on_screen, slot_of};
use super::front::{Asked, Front, Layer};
use super::support::*;
use super::{
    AgentLaunch, AgentPicker, ApprovalDialog, ClientRequest, ContextMenu, DraggingSpace,
    DraggingTab, EdgeDrag, ExtensionOfferDialog, FootGrab, HarnessChoice, InterruptDialog,
    MenuTarget, OfferStep, OverviewQuestion, ProposalDialog, RenameBuffer, RenameTarget,
    ResumeTarget, WorkspaceHit, WorkspaceModel, WorktreeRemoval,
};
use crossterm::event::{KeyModifiers, MouseButton, MouseEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use uze_application::UzeHome;
use uze_extensions::declared::RELAYOUT_GUARD;
use uze_extensions::view::{Caret, ViewHit};
use uze_keys::Action;

/// The layers as it was decided they stand, from the bottom up: every popup
/// over an overlay, the index over the popup whose actions it lists, and a
/// question over whatever is not one.
pub(super) const DECIDED: [Layer; 18] = [
    Layer::Workspace,
    Layer::Overlay,
    Layer::ViewQuestion,
    Layer::ReleaseNotes,
    Layer::Directory,
    Layer::AgentPicker,
    Layer::StatusCatalog,
    Layer::CommitDetail,
    Layer::Menu,
    Layer::ActionIndex,
    Layer::Manage,
    Layer::Approval,
    Layer::AgentWrite,
    Layer::Offer,
    Layer::Proposal,
    Layer::Interrupt,
    Layer::OverviewQuestion,
    Layer::SpaceIssues,
];

const QUESTIONS: [Layer; 7] = [
    Layer::Approval,
    Layer::AgentWrite,
    Layer::Offer,
    Layer::Proposal,
    Layer::Interrupt,
    Layer::OverviewQuestion,
    Layer::SpaceIssues,
];

/// What every layer is raised with, read once.
struct Stage {
    root: PathBuf,
    home: UzeHome,
    awaiting: uze_application::CommandsAwaitingApproval,
    offers: Vec<uze_application::ExtensionReport>,
    fact: uze_application::application::memory::Entry,
}

impl Stage {
    fn new(label: &str) -> Self {
        let root = uze_testkit::temp::scratch(label);
        let home = UzeHome::at(root.join("uze"));
        let (_, _, awaiting) = super::approval::project_awaiting_approval(&format!("{label}-ask"));
        Self {
            fact: super::approval::proposed(&home, "reply-ptbr"),
            offers: super::extension_offer::offered(&format!("{label}-offer")),
            awaiting,
            root,
            home,
        }
    }

    /// A workspace whose space has an overview, with a view and an overlay
    /// of an extension's to open.
    fn workspace(&self) -> Driven<'_> {
        let declared = MANIFEST.replace("slot=\"drawer\"", "slot=\"overlay\"").replace(
            "source \"mail\" {",
            "surface \"note\" slot=\"view\" view=\"note.uze\" source=\"mail\" title=\"Note\"\n\nsource \"mail\" {",
        ) + "action \"clear\" label=\"Clear\" on=\"note\" confirm=\"Clear it all?\" { clipboard \"cleared\"; }\n";
        let inbox =
            "<view>\nText each=\"mail\" \"{subject} {subject} {subject} {subject}\"\n</view>\n";
        let note = "<view>\nButton \"Clear\" action=\"clear\"\n</view>\n";
        let views = [("inbox.uze", inbox), ("note.uze", note)];
        let mut model = hosting_declared(&self.root, &self.home, &declared, &views, &mail(30));
        // The agent in front is the one launched, which is the first there is.
        let tab = model.selected_tab().unwrap();
        let space = &mut model.session.as_mut().unwrap().workspace.spaces[0];
        let first = space.tabs.iter().position(|one| one.id == tab);
        space.tabs.swap(0, first.unwrap());
        launch_agent_a1(&mut model);
        let mut driven = driven(model, &self.home);
        driven.area = Rect::new(0, 0, 120, 40);
        driven.attach.toggle_space_overview();
        driven.frame();
        assert!(driven.attach.model.space_overview.is_some());
        driven
    }

    /// Raises `layer`, whatever stands already.
    fn raise(&self, driven: &mut Driven<'_>, layer: Layer) {
        // Where the cards of the centre of the frame are.
        let anchor = Rect::new(45, 14, 6, 1);
        let model = &mut driven.attach.model;
        let tab = model.selected_tab().unwrap();
        match layer {
            Layer::Workspace => {}
            Layer::Overlay => {
                let inbox = slot_of(model, "inbox");
                model.open_overlay = Some(inbox);
            }
            Layer::ViewQuestion => {
                let over = model.open_overlay.take();
                show_the_view(model);
                let clear = on_screen(driven, "clear").expect("the view's button");
                driven.frame();
                driven.press(clear.0, clear.1);
                driven.attach.model.open_overlay = over;
            }
            Layer::ReleaseNotes => {
                let mut notes = crate::ui::release_notes::ReleaseNotesModal::opening("1.0.0");
                let body = "- what changed in this release, said at length\n".repeat(40);
                let read = crate::self_update::ReleaseNotes {
                    version: "1.0.0".to_owned(),
                    date: None,
                    body,
                };
                assert!(notes.absorb("1.0.0", Some(read)));
                model.release_notes = Some(notes);
            }
            Layer::Directory => {
                super::picker::directory_step_over(model, &self.root, &self.home);
                model.directory_step.as_mut().unwrap().anchor = anchor;
            }
            Layer::AgentPicker => {
                model.agent_picker = Some(AgentPicker {
                    options: Vec::new(),
                    selected: 0,
                    anchor,
                    launch: AgentLaunch::Resume(ResumeTarget {
                        primary: self.root.clone(),
                        task: "task".to_owned(),
                        replacing: None,
                        harness: None,
                    }),
                });
            }
            Layer::StatusCatalog => model.status_catalog = Some(anchor),
            Layer::CommitDetail => {
                model.commit_detail = Some(super::timeline::commit_popup(anchor));
            }
            Layer::Menu => {
                let items = vec![Action::RenameSelection, Action::CloseTab];
                let menu = ContextMenu::new(MenuTarget::Tab(tab), items, anchor);
                model.context_menu = Some(menu);
            }
            Layer::ActionIndex => {
                model.action_index = Some(super::ActionIndexOverlay {
                    scopes: vec![uze_keys::Scope::Global, uze_keys::Scope::Workspace],
                    offered: Vec::new(),
                    filter: String::new(),
                    selected: 0,
                    grabbed: false,
                });
            }
            Layer::Manage => driven.attach.open_manage(),
            Layer::Approval => {
                model.approval = Some(ApprovalDialog {
                    project: "repo".to_owned(),
                    awaiting: self.awaiting.clone(),
                    on_approve: false,
                });
            }
            Layer::AgentWrite => {
                model.ask_of_agent(
                    super::Owner::Builtin("probe"),
                    super::agent_writes::prompt("Review PLAN.md"),
                );
            }
            Layer::Offer => {
                model.extension_offer = Some(ExtensionOfferDialog::new(
                    self.root.clone(),
                    "repo".to_owned(),
                    self.offers.clone(),
                ));
            }
            Layer::Proposal => {
                model.proposal = Some(ProposalDialog {
                    fact: self.fact.clone(),
                    focus: crate::ui::widget::dialog::CANCEL,
                });
            }
            Layer::Interrupt => {
                model.interrupt = Some(InterruptDialog {
                    target: MenuTarget::Tab(tab),
                    label: "agent 1".into(),
                    choice: HarnessChoice {
                        integration: "other".into(),
                        display_name: "Other".into(),
                        continuity_gap: None,
                    },
                    restart: false,
                    overrides: Vec::new(),
                    on_confirm: false,
                });
            }
            Layer::OverviewQuestion => {
                let asked = super::overview_question::Asked::RemoveWorktree(WorktreeRemoval {
                    path: self.root.join("none"),
                    name: "none".to_owned(),
                    bytes: 1,
                });
                let overview = model.space_overview.as_mut().unwrap();
                overview.question = Some(OverviewQuestion::new(asked));
            }
            Layer::SpaceIssues => model.set_space_issues(true),
        }
        let model = &mut driven.attach.model;
        model.dirty = true;
        assert!(model.standing(layer).is_some(), "{layer:?} stands");
    }

    /// Leaves `layers` standing and no other, each raised after the one
    /// before, as the frame shows them.
    fn only(&self, driven: &mut Driven<'_>, layers: &[Layer]) {
        put_away_all(driven);
        for layer in layers {
            self.raise(driven, *layer);
        }
        driven.frame();
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The view in the pane, over the overview, which stays open under it.
fn show_the_view(model: &mut WorkspaceModel) {
    let note = slot_of(model, "note");
    let overview = model.space_overview.take();
    super::open_surface(model, note);
    model.space_overview = overview;
}

/// Puts away every layer over the workspace, and the view that asked.
fn put_away_all(driven: &mut Driven<'_>) {
    driven.attach.close_manage();
    let model = &mut driven.attach.model;
    if model.open_slot.is_some() {
        let overview = model.space_overview.take();
        model.close_surface();
        model.space_overview = overview;
    }
    model.open_overlay = None;
    model.release_notes = None;
    model.directory_step = None;
    model.agent_picker = None;
    model.status_catalog = None;
    model.commit_detail = None;
    model.context_menu = None;
    model.action_index = None;
    model.approval = None;
    model.agent_write = None;
    model.extension_offer = None;
    model.proposal = None;
    model.interrupt = None;
    model.space_overview.as_mut().unwrap().question = None;
    model.set_space_issues(false);
    model.remembered.toasts.clear();
    assert_eq!(standing(model), [Layer::Workspace]);
}

fn standing(model: &WorkspaceModel) -> Vec<Layer> {
    let stands = |layer: &Layer| model.standing(*layer).is_some();
    Layer::DRAWN.iter().copied().filter(stands).collect()
}

/// Every two layers that are not the workspace, the one decided to be under
/// first.
fn pairs() -> impl Iterator<Item = (Layer, Layer)> {
    (1..DECIDED.len()).flat_map(|under| {
        (under + 1..DECIDED.len()).map(move |over| (DECIDED[under], DECIDED[over]))
    })
}

/// A layer over the workspace alone: the frame without it, the frame with
/// it, and what answers the pointer then.
struct Alone {
    bare: Buffer,
    drawn: Buffer,
    answering: Vec<(Rect, WorkspaceHit)>,
}

impl Alone {
    /// Whether the cell at `at` is one this layer draws, blank where its
    /// card is or not.
    fn draws(&self, at: usize) -> bool {
        let (x, y) = self.drawn.pos_of(at);
        self.drawn.content[at].symbol() != self.bare.content[at].symbol()
            || self
                .answering
                .iter()
                .any(|(rect, _)| rect.contains((x, y).into()))
    }
}

/// How many of the cells two layers both draw, and otherwise than each
/// other, `both` shows as the one and as the other.
fn shown_of(one: &Alone, other: &Alone, both: &Buffer) -> (usize, usize) {
    let (mut ones, mut others) = (0, 0);
    for (at, shown) in both.content.iter().enumerate() {
        let (as_one, as_other) = (&one.drawn.content[at], &other.drawn.content[at]);
        if one.draws(at) && other.draws(at) && as_one.symbol() != as_other.symbol() {
            ones += usize::from(shown.symbol() == as_one.symbol());
            others += usize::from(shown.symbol() == as_other.symbol());
        }
    }
    (ones, others)
}

fn escape() -> crossterm::event::KeyEvent {
    key_event(uze_keys::Chord::parse("esc").unwrap())
}

#[test]
fn the_layers_are_drawn_in_the_order_decided() {
    assert_eq!(Layer::DRAWN, DECIDED);
}

/// For every two layers that can stand together, whichever was raised
/// first: the one on top on the screen is the front, its targets are the
/// only ones the pointer is resolved among, and the key that puts it away
/// leaves the other standing.
#[test]
fn the_layer_on_top_on_the_screen_is_the_one_that_answers() {
    let stage = Stage::new("layers-pairs");
    let mut driven = stage.workspace();
    let alone = DECIDED.map(|layer| {
        put_away_all(&mut driven);
        if layer == Layer::ViewQuestion {
            show_the_view(&mut driven.attach.model);
        }
        driven.frame();
        let bare = driven.drawn.clone();
        put_away_all(&mut driven);
        stage.raise(&mut driven, layer);
        driven.frame();
        let model = &driven.attach.model;
        Alone {
            bare,
            drawn: driven.drawn.clone(),
            answering: model.answering_hits().copied().collect(),
        }
    });
    let of = |layer| &alone[DECIDED.iter().position(|one| *one == layer).unwrap()];
    for (under, over) in pairs() {
        for over_last in [true, false] {
            // The view asks before anything of uze's stands over it, and
            // the manage modal puts the index away as it opens.
            let never = match (under, over) {
                (Layer::ViewQuestion, _) => !over_last,
                (Layer::ActionIndex, Layer::Manage) => over_last,
                _ => false,
            };
            if never {
                continue;
            }
            let raised = if over_last {
                [under, over]
            } else {
                [over, under]
            };
            stage.only(&mut driven, &raised);
            let said = format!("{over:?} over {under:?}, raised {raised:?}");
            let (unders, overs) = shown_of(of(under), of(over), &driven.drawn);
            assert!(overs > 0 && unders == 0, "{said}: {unders} of it, {overs}");

            let model = &driven.attach.model;
            assert_eq!(model.front_layer(), over, "{said}");
            let answering: Vec<_> = model.answering_hits().copied().collect();
            assert_eq!(
                answering,
                of(over).answering,
                "{said}: only its targets answer"
            );

            driven.press_key(escape());
            let model = &driven.attach.model;
            assert!(model.standing(over).is_none(), "{said}: esc is its own");
            assert!(model.standing(under).is_some(), "{said}: and only its");
        }
    }
}

/// The answers a question shows are its answers, whatever it stands over,
/// and a press beside it is its "no": what is under it stands as it stood.
#[test]
fn the_answers_shown_are_the_ones_pressed() {
    let stage = Stage::new("layers-answers");
    let mut driven = stage.workspace();
    let yes = |hit: &WorkspaceHit| {
        matches!(
            hit,
            WorkspaceHit::ApprovalAnswer(true)
                | WorkspaceHit::AgentWriteAnswer(true)
                | WorkspaceHit::InterruptAnswer(true)
                | WorkspaceHit::OverviewAnswer(true)
        )
    };
    let asked = [
        Layer::Approval,
        Layer::AgentWrite,
        Layer::Interrupt,
        Layer::OverviewQuestion,
    ];
    for question in asked {
        let first = DECIDED.iter().position(|one| *one == Layer::Approval);
        for under in &DECIDED[1..first.unwrap()] {
            for answered in [true, false] {
                stage.only(&mut driven, &[*under, question]);
                let at = match answered {
                    true => driven.hit(yes),
                    false => Rect::new(1, 39, 1, 1),
                };
                driven.press(at.x, at.y);
                driven.mouse(at.x, at.y, MouseEventKind::Up(MouseButton::Left));
                let said = format!("{question:?} over {under:?}, {answered}");
                let model = &driven.attach.model;
                assert!(model.standing(question).is_none(), "{said}: answered");
                assert!(model.standing(*under).is_some(), "{said}: left as it was");
            }
        }
    }
}

/// A question under another waits: the one on top takes the key and the
/// press, and the one under it is asked next, unanswered.
#[test]
fn the_question_under_another_is_answered_after_it() {
    let stage = Stage::new("layers-programs");
    let mut driven = stage.workspace();
    stage.only(&mut driven, &[Layer::Approval, Layer::Offer]);
    let offer = driven.attach.model.extension_offer.as_mut().unwrap();
    offer.step = OfferStep::Programs;
    driven.frame();
    let front = driven.attach.model.front();
    assert_eq!(front, Front::Question(Asked::Offer));
    driven.press_key(escape());
    let model = &driven.attach.model;
    assert!(model.approval.is_some(), "still asked");
    assert!(
        !model
            .extension_offer
            .as_ref()
            .is_some_and(|offer| offer.step == OfferStep::Programs),
        "the one on top was answered"
    );
}

/// While a question stands nothing else is opened: not the index, not the
/// manage modal, not a menu, not what a message offers.
#[test]
fn nothing_opens_while_a_question_stands() {
    let stage = Stage::new("layers-refused");
    let mut driven = stage.workspace();
    let row = on_screen(&mut driven, "Agent one").expect("an agent's row");
    for question in QUESTIONS {
        put_away_all(&mut driven);
        driven.attach.model.remembered.commands_awaiting.clear();
        stage.raise(&mut driven, question);
        driven
            .attach
            .model
            .commands_await(stage.awaiting.clone(), false);
        driven.frame();
        let before = standing(&driven.attach.model);

        for action in [Action::OpenActionIndex, Action::SwitchMode] {
            let chord = uze_keys::active().chord_for(action, &[uze_keys::Scope::Global]);
            driven.press_key(key_event(chord.expect("a key of its own")));
            assert_eq!(standing(&driven.attach.model), before, "{action:?}");
        }
        driven.mouse(row.0, row.1, MouseEventKind::Down(MouseButton::Right));
        assert_eq!(
            standing(&driven.attach.model),
            before,
            "a menu, {question:?}"
        );

        let offer = driven.hit(|hit| matches!(hit, WorkspaceHit::ToastAction(_)));
        driven.press(offer.x, offer.y);
        driven.mouse(offer.x, offer.y, MouseEventKind::Up(MouseButton::Left));
        let model = &mut driven.attach.model;
        assert_eq!(standing(model), before, "what is offered, {question:?}");
        assert_eq!(model.toast_stack().len(), 1, "and it is still offered");
        let inbox = slot_of(model, "inbox");
        model.open_overlay(inbox);
        assert_eq!(standing(model), before, "an overlay, {question:?}");
    }
}

/// No menu opens over, or under, whatever covers the row it would be of,
/// and no control under it lights.
#[test]
fn a_row_under_something_else_has_no_menu_and_does_not_light() {
    let stage = Stage::new("layers-menu");
    let mut driven = stage.workspace();
    let row = on_screen(&mut driven, "Agent one").expect("an agent's row");
    for over in &DECIDED[1..] {
        stage.only(&mut driven, &[*over]);
        driven.attach.model.hovered = None;
        let menu = driven.attach.model.context_menu.is_some();
        driven.mouse(row.0, row.1, MouseEventKind::Moved);
        assert_eq!(driven.attach.model.hovered, None, "{over:?}");
        driven.mouse(row.0, row.1, MouseEventKind::Down(MouseButton::Right));
        let model = &driven.attach.model;
        assert_eq!(model.context_menu.is_some(), menu, "{over:?}");
    }
}

/// A name being typed in the sidebar keeps the keys: a menu would take them
/// from it.
#[test]
fn no_menu_opens_while_a_name_is_typed() {
    let stage = Stage::new("layers-rename");
    let mut driven = stage.workspace();
    let row = on_screen(&mut driven, "Agent two").expect("another agent's row");
    for renaming in [true, false] {
        let model = &mut driven.attach.model;
        let tab = model.selected_tab().unwrap();
        model.renaming = renaming.then(|| (RenameTarget::Tab(tab), RenameBuffer::default()));
        model.dirty = true;
        driven.frame();
        driven.mouse(row.0, row.1, MouseEventKind::Down(MouseButton::Right));
        let model = &driven.attach.model;
        assert_eq!(model.context_menu.is_none(), renaming);
        assert_eq!(model.renaming.is_some(), renaming);
    }
}

fn reaches_the_pane(sent: &[ClientRequest]) -> bool {
    sent.iter().any(|request| {
        matches!(
            request,
            ClientRequest::Select { .. }
                | ClientRequest::CopySelection { .. }
                | ClientRequest::Input { .. }
                | ClientRequest::Scroll { .. }
        )
    })
}

/// The overview stands where the pane is: a click, a drag and the wheel on
/// it are not the program's behind it.
#[test]
fn nothing_the_pointer_does_on_the_overview_reaches_the_pane() {
    let stage = Stage::new("layers-overview");
    let mut driven = stage.workspace();
    for program_has_the_mouse in [false, true] {
        let model = &mut driven.attach.model;
        super::selection::pane_showing(model, "a line", program_has_the_mouse);
        let _ = driven.sent();
        for held in [KeyModifiers::empty(), KeyModifiers::SHIFT] {
            for (x, y) in [(60, 30), (100, 36), (40, 20)] {
                let down = MouseEventKind::Down(MouseButton::Left);
                let drag = MouseEventKind::Drag(MouseButton::Left);
                let up = MouseEventKind::Up(MouseButton::Left);
                let _ = driven.mouse_holding(x, y, down, held);
                let _ = driven.mouse_holding(x + 6, y + 1, drag, held);
                let _ = driven.mouse_holding(x + 6, y + 1, up, held);
                let _ = driven.mouse_holding(x, y, MouseEventKind::ScrollDown, held);
                driven.frame();
            }
        }
        let sent = driven.sent();
        assert!(!reaches_the_pane(&sent), "{sent:?}");
    }
}

/// What is pasted while the overview stands over the pane is not the
/// program's behind it, and is again once the overview is put away.
#[test]
fn nothing_pasted_on_the_overview_reaches_the_pane() {
    let stage = Stage::new("layers-overview-paste");
    let mut driven = stage.workspace();
    super::selection::pane_showing(&mut driven.attach.model, "a line", false);
    let _ = driven.sent();
    driven.paste("a line of text");
    let pane = driven.attach.model.focused_pane();
    let prompts = &driven.attach.model.remembered.prompt_buffers;
    assert!(
        !prompts.contains_key(&pane),
        "nor is it kept as typed there"
    );
    let sent = driven.sent();
    assert!(!reaches_the_pane(&sent), "{sent:?}");

    driven.attach.toggle_space_overview();
    driven.frame();
    let _ = driven.sent();
    driven.paste("a line of text");
    assert!(reaches_the_pane(&driven.sent()));
}

/// What the button held when something came over it is let go of: the drag
/// goes no further and the release finishes nothing.
#[test]
fn what_was_held_when_a_question_came_is_let_go_of() {
    let stage = Stage::new("layers-held");
    for question in QUESTIONS {
        let mut driven = stage.workspace();
        driven.attach.model.space_overview = None;
        driven.frame();
        let down = MouseEventKind::Down(MouseButton::Left);
        driven.mouse(60, 20, down);
        driven.mouse(66, 20, MouseEventKind::Drag(MouseButton::Left));
        assert!(reaches_the_pane(&driven.sent()), "it is being selected");
        if matches!(question, Layer::OverviewQuestion | Layer::SpaceIssues) {
            driven.attach.toggle_space_overview();
        }
        stage.raise(&mut driven, question);
        driven.frame();
        driven.mouse(70, 20, MouseEventKind::Drag(MouseButton::Left));
        driven.mouse(70, 20, MouseEventKind::Up(MouseButton::Left));
        let sent = driven.sent();
        let copied =
            |request: &ClientRequest| matches!(request, ClientRequest::CopySelection { .. });
        assert!(!sent.iter().any(copied), "{question:?}: {sent:?}");
        let model = &driven.attach.model;
        assert!(model.selection.is_none(), "{question:?}");
        assert_eq!(model.front_layer(), question, "and it stands unanswered");
    }
}

/// The release notes' way to the changelog asks for that page, and under
/// test nothing opens it.
#[test]
fn the_release_notes_link_is_asked_for_and_opened_by_nothing() {
    let stage = Stage::new("layers-link");
    let mut driven = stage.workspace();
    stage.only(&mut driven, &[Layer::ReleaseNotes]);
    driven.press_key(key_event(uze_keys::Chord::parse("enter").unwrap()));
    let changelog = crate::self_update::changelog_entry("1.0.0");
    assert_eq!(crate::ui::worker::opened::taken(), [changelog]);
}

/// What the person is at is looked at in the frame first, and for a moment.
fn looked_at(driven: &mut Driven<'_>, since: Instant, long: Duration) {
    let model = &mut driven.attach.model;
    model.pass_engines(since);
    model.pass_engines(since + long);
}

/// A question that has just come there, and one left in front by another, is
/// answered by neither a key nor a press until a frame has shown it for a
/// moment.
#[test]
fn a_question_answers_nothing_until_it_was_seen() {
    let stage = Stage::new("layers-too-soon");
    let mut driven = stage.workspace();
    let now = Instant::now();
    let moment = Duration::from_millis(1);
    let yes = |hit: &WorkspaceHit| matches!(hit, WorkspaceHit::ApprovalAnswer(true));
    for pressed in [true, false] {
        put_away_all(&mut driven);
        driven.attach.model.look_at_the_front();
        driven.hurried = true;
        stage.raise(&mut driven, Layer::Approval);
        let answer = |driven: &mut Driven<'_>| {
            let at = driven.hit(yes);
            match pressed {
                true => driven.press(at.x, at.y),
                false => driven.press_key(escape()),
            }
            driven.attach.model.approval.is_none()
        };
        if !pressed {
            for _ in 0..2 {
                driven.press_key(escape());
                assert!(driven.attach.model.approval.is_some(), "no frame showed it");
                looked_at(&mut driven, now, RELAYOUT_GUARD);
            }
        }
        driven.frame();
        assert!(!answer(&mut driven), "{pressed}: it has just been drawn");
        looked_at(&mut driven, now, RELAYOUT_GUARD - moment);
        assert!(!answer(&mut driven), "{pressed}: too soon");
        looked_at(&mut driven, now, RELAYOUT_GUARD);
        assert!(answer(&mut driven), "{pressed}: seen");
        driven.hurried = false;
    }
}

/// Two keys with no frame between them answer one question, not the one
/// under it, nor one that came between them.
#[test]
fn a_burst_answers_one_question() {
    let stage = Stage::new("layers-burst");
    let mut driven = stage.workspace();
    stage.only(&mut driven, &[Layer::Approval, Layer::Interrupt]);
    driven.attach.model.look_at_the_front();
    driven.hurried = true;
    let esc = || crossterm::event::Event::Key(escape());
    let _ = driven.burst(vec![esc(), esc()]);
    assert_eq!(standing(&driven.attach.model)[1..], [Layer::Approval]);

    driven.attach.model.look_at_the_front();
    stage.raise(&mut driven, Layer::Interrupt);
    let _ = driven.burst(vec![esc(), esc()]);
    let both = [Layer::Approval, Layer::Interrupt];
    assert_eq!(standing(&driven.attach.model)[1..], both);

    stage.only(&mut driven, &[Layer::Menu, Layer::Interrupt]);
    driven.attach.model.look_at_the_front();
    let _ = driven.burst(vec![esc(), esc()]);
    assert_eq!(standing(&driven.attach.model)[1..], [Layer::Menu]);

    stage.only(&mut driven, &both);
    // Answered and asked again is another question, though of its kind.
    driven.attach.model.look_at_the_front();
    let _ = driven.burst(vec![esc()]);
    stage.raise(&mut driven, Layer::Interrupt);
    let _ = driven.burst(vec![esc()]);
    assert_eq!(standing(&driven.attach.model)[1..], both);
}

/// What the person opened answers at once, and so does the workspace once a
/// question has gone.
#[test]
fn what_is_no_question_answers_at_once() {
    let stage = Stage::new("layers-at-once");
    let mut driven = stage.workspace();
    stage.only(&mut driven, &[Layer::Interrupt]);
    driven.attach.model.look_at_the_front();
    driven.hurried = true;
    driven.press_key(escape());
    stage.raise(&mut driven, Layer::ActionIndex);
    driven.press_key(key_event(uze_keys::Chord::parse("z").unwrap()));
    let index = driven.attach.model.action_index.as_ref().unwrap();
    assert_eq!(index.filter, "z");
    driven.press_key(escape());
    let model = &mut driven.attach.model;
    model.space_overview = None;
    super::selection::pane_showing(model, "a line", false);
    stage.raise(&mut driven, Layer::Interrupt);
    driven.frame();
    driven.attach.model.look_at_the_front();
    let _ = driven.sent();
    driven.press_key(escape());
    driven.press_key(key_event(uze_keys::Chord::parse("z").unwrap()));
    assert!(reaches_the_pane(&driven.sent()));
}

/// A press on what stands over the overview is none beside what is typed
/// there: the search and the edit under it stay as they were, and nothing
/// of them is saved.
#[test]
fn a_press_on_a_question_leaves_what_is_typed_under_it() {
    let stage = Stage::new("layers-search");
    let mut driven = stage.workspace();
    for over in [Layer::Approval, Layer::SpaceIssues, Layer::Menu] {
        for searched in [true, false] {
            put_away_all(&mut driven);
            let overview = driven.attach.model.space_overview.as_mut().unwrap();
            overview.edit.text = None;
            overview.filtering = searched;
            if !searched {
                let buffer = RenameBuffer::new("half".to_owned());
                let state = uze_application::ActionState::OnFail;
                overview.edit.text = Some((state, buffer));
            }
            stage.raise(&mut driven, over);
            driven.frame();
            let hit = driven.attach.model.answering_hits().next().copied();
            let (at, _) = hit.expect("something of its own");
            driven.press(at.x, at.y);
            let overview = driven.attach.model.space_overview.as_ref().unwrap();
            assert_eq!(overview.filtering, searched, "{over:?}");
            let typed = overview.edit.text.as_ref();
            let typed = typed.map(|(_, buffer)| buffer.text());
            assert_eq!(typed, (!searched).then_some("half"), "{over:?}");
        }
    }
}

/// A drag that a question interrupts is let go of whole, whichever it was.
#[test]
fn each_thing_held_is_let_go_of_when_a_question_comes() {
    use crate::ui::selection::{PaneSelection, Selection, TextSelection};
    type Holds = fn(&mut WorkspaceModel);
    type Held = fn(&WorkspaceModel) -> bool;
    let held: [(&str, Holds, Held); 16] = [
        (
            "text being marked",
            |model| {
                let marking = TextSelection::pressed(Caret { line: 0, column: 0 }, String::new());
                model.selection = Some(Selection::Text(marking));
            },
            |model| model.selection.is_some(),
        ),
        (
            "a pane's selection",
            |model| {
                let pane =
                    PaneSelection::pressed(model.focused_pane(), Rect::new(0, 0, 80, 24), 1, 1);
                model.selection = Some(Selection::Pane(pane));
            },
            |model| model.selection.is_some(),
        ),
        (
            "the index's bar",
            |model| model.action_index.as_mut().unwrap().grabbed = true,
            |model| model.action_index.as_ref().unwrap().grabbed,
        ),
        (
            "the overrides' bar",
            |model| overrides(model).grabbed = true,
            |model| {
                let step = model.directory_step.as_ref().unwrap();
                step.overrides.as_ref().unwrap().grabbed
            },
        ),
        (
            "lines being marked",
            |model| model.marking_lines = true,
            |model| model.marking_lines,
        ),
        (
            "a board",
            |model| {
                model.board_grab = Some(super::DiagramGrab {
                    last: (1, 1),
                    moved: true,
                    click: ViewHit::DragContentScrollbar,
                });
            },
            |model| model.board_grab.is_some(),
        ),
        (
            "a navigator's edge",
            |model| model.edge_drag = Some(EdgeDrag::armed_at(1, 1)),
            |model| model.edge_drag.is_some(),
        ),
        (
            "a content's bar",
            |model| model.dragging_content = true,
            |model| model.dragging_content,
        ),
        (
            "recent's edge",
            |model| model.recent.grab = Some(EdgeDrag::armed_at(1, 1)),
            |model| model.recent.grab.is_some(),
        ),
        (
            "a section's header",
            |model| {
                model.timeline_grab = Some(FootGrab {
                    offset: 0,
                    pressed_at: 1,
                    moved: true,
                    fold: WorkspaceHit::ToggleRecent,
                });
            },
            |model| model.timeline_grab.is_some(),
        ),
        (
            "the sidebar's edge",
            |model| model.dragging_sidebar = true,
            |model| model.dragging_sidebar,
        ),
        (
            "the overview's drawer",
            |model| model.dragging_overview_drawer = true,
            |model| model.dragging_overview_drawer,
        ),
        (
            "a drawer's edge",
            |model| model.dragging_dock = true,
            |model| model.dragging_dock,
        ),
        (
            "a drawer's bar",
            |model| model.dragging_dock_content = true,
            |model| model.dragging_dock_content,
        ),
        (
            "a space",
            |model| {
                let space = model.session.as_ref().unwrap().selected_space().id;
                model.dragging_space = Some(DraggingSpace::armed_at(space, 1));
            },
            |model| model.dragging_space.is_some(),
        ),
        (
            "a tab",
            |model| {
                let space = model.session.as_ref().unwrap().selected_space().id;
                model.dragging_tab = Some(DraggingTab {
                    tab: model.selected_tab().unwrap(),
                    group: super::TabDragGroup::Strip(space, None),
                    origin: 1,
                    armed: true,
                    pending: None,
                });
            },
            |model| model.dragging_tab.is_some(),
        ),
    ];
    let stage = Stage::new("layers-each-held");
    let mut driven = stage.workspace();
    for (what, holds, is_held) in held {
        stage.only(&mut driven, &[Layer::Directory, Layer::ActionIndex]);
        let model = &mut driven.attach.model;
        let _ = overrides(model);
        holds(model);
        model.pressed_in = Some(Layer::ActionIndex);
        assert!(is_held(model), "{what}");
        stage.raise(&mut driven, Layer::Approval);
        driven.mouse(1, 1, MouseEventKind::Up(MouseButton::Left));
        let model = &driven.attach.model;
        assert!(!is_held(model), "{what} is still held");
        assert!(model.pressed_in.is_none(), "{what}");
    }
}

fn overrides(model: &mut WorkspaceModel) -> &mut super::launch_overrides::OverridesStep {
    let step = model.directory_step.as_mut().unwrap();
    step.overrides
        .get_or_insert_with(super::launch_overrides::OverridesStep::new)
}
