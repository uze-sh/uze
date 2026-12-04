//! Every chord has something to click.
//!
//! The product's thesis is that the keyboard is an accelerator, never the
//! way in: everything clickable, nothing behind a keystroke you had to
//! read about first. That is a claim about the whole action vocabulary,
//! and a claim nothing checks is a claim that decays — the alphabet this
//! change replaced grew one letter at a time, each of them reasonable, and
//! none of them ever offered on screen.
//!
//! So each action says where its pointer lands. The table is the point: a
//! new binding does not compile past it without someone answering "and
//! where do you click that?", which is the question that keeps this a
//! product you can use without a manual.
//!
//! The converse is deliberately *not* required. An affordance needs no
//! chord: "new space" is a button and an index entry with no key at all,
//! and that is a finished design rather than a gap.

use std::collections::BTreeMap;

use uze_keys::{ALL_ACTIONS, Action, Scope, default_keymap};

/// Where an action is reachable with the pointer alone.
enum Affordance {
    /// A control drawn for it: a button, a row, a tab, a menu entry.
    Control(&'static str),
    /// Reached from the index of everything, which is itself opened by a
    /// persistent on-screen control. Every action is reachable this way;
    /// this is for the ones that have no *other* control.
    Index,
    /// Genuinely keyboard-only, with the reason. Nothing may sit here
    /// because writing the affordance was inconvenient.
    KeyboardOnly(&'static str),
}

fn affordances() -> BTreeMap<Action, Affordance> {
    use Affordance::{Control, Index, KeyboardOnly};

    let mut map = BTreeMap::new();
    let mut put = |action: Action, affordance: Affordance| {
        map.insert(action, affordance);
    };

    // --- Everywhere -----------------------------------------------------
    put(
        Action::OpenActionIndex,
        Control("the first-steps section, at the foot of both sidebars"),
    );
    put(
        Action::SwitchMode,
        Control("`≡ uze` at the right end of the bar, and the modal's close mark"),
    );
    put(
        Action::Quit,
        Control("the sidebar's quick strip, in both modes"),
    );

    // --- Navigation -----------------------------------------------------
    // Every list row, tab and menu entry is clickable, and the wheel moves
    // a selection; these are what a pointer does natively.
    put(Action::SelectNext, Control("clicking a row, or the wheel"));
    put(
        Action::SelectPrevious,
        Control("clicking a row, or the wheel"),
    );
    put(Action::FocusNext, Control("clicking the part you want"));
    put(Action::FocusPrevious, Control("clicking the part you want"));
    put(Action::Activate, Control("clicking the row itself"));
    put(
        Action::Dismiss,
        Control("clicking away from what is open, or its close control"),
    );
    put(Action::Expand, Control("clicking a row's disclosure"));
    put(Action::Collapse, Control("clicking a row's disclosure"));
    put(Action::ScrollPageDown, Control("the wheel"));
    put(Action::ScrollPageUp, Control("the wheel"));
    put(
        Action::EraseBack,
        KeyboardOnly("erasing a character is what a keyboard is for"),
    );

    // --- Management -----------------------------------------------------
    put(Action::FocusSidebar, Control("clicking the sidebar"));
    put(Action::FocusContent, Control("clicking the screen"));
    put(Action::Refresh, Control("the first-steps section"));
    put(Action::StartFilter, Control("clicking the search field"));
    put(Action::ChangeKey, Control("the drawer's buttons"));
    put(Action::ResetKey, Control("the drawer's buttons"));
    put(Action::OpenGlossary, Index);

    put(Action::InstallPlugin, Control("the drawer's buttons"));
    put(Action::UpdatePlugin, Control("the drawer's buttons"));
    put(Action::RemovePlugin, Control("the drawer's buttons"));
    put(
        Action::AddMarketplace,
        Control("the marketplace rail's add row"),
    );
    put(
        Action::RemoveMarketplace,
        Control("a marketplace drawer's buttons"),
    );
    put(Action::InstallProjectEnvironment, Index);
    put(Action::ClearPromptHistory, Index);
    put(Action::EnableExtension, Control("the drawer's buttons"));
    put(Action::DisableExtension, Control("the drawer's buttons"));
    put(
        Action::EditPreferences,
        Control("the Preferences button in a declared extension's drawer, and a click on a row"),
    );
    put(
        Action::ShowExtension,
        Control("the open link in the Marketplace panel of an extension a plugin declares"),
    );
    put(
        Action::ShowPlugin,
        Control("the plugin line in a declared extension's drawer"),
    );
    put(
        Action::ResolvePrograms,
        Control("the Resolve again button in a declared extension's drawer"),
    );
    put(Action::SetupHarness, Control("the drawer's buttons"));
    put(Action::AnalyzeContext, Index);
    put(Action::ApplyContextPlan, Index);
    put(
        Action::NextValue,
        Control("an extension preference row's `›`"),
    );
    put(
        Action::PreviousValue,
        Control("an extension preference row's `‹`"),
    );

    // --- Workspace ------------------------------------------------------
    put(Action::NewShellTab, Control("the tab strip's `+`"));
    put(Action::CloseTab, Control("a tab's close control"));
    put(Action::NewAgent, Control("the tab strip's `✦`"));
    put(
        Action::OpenOverrides,
        Control("the new agent popup's `overrides` row, and its foot's hint"),
    );
    put(Action::NewSpace, Control("the sidebar's `+ new` row"));
    put(
        Action::IsolateAgent,
        Control("an agent row's actions, in a repository"),
    );
    put(
        Action::IsolateAgentAtCommit,
        Control("an agent row's actions, where the tree is dirty"),
    );
    put(
        Action::SwitchHarness,
        Control("an agent row's actions, one entry per other harness"),
    );
    put(
        Action::RenameSelection,
        Control(
            "double-clicking the label or the row's project, or the row's actions, where an agent's opens Agent and Project",
        ),
    );
    put(Action::NextSpace, Control("clicking a space header"));
    put(Action::PreviousSpace, Control("clicking a space header"));
    put(Action::NextAgent, Control("clicking an agent row"));
    put(Action::PreviousAgent, Control("clicking an agent row"));
    put(
        Action::ToggleChanges,
        Control("the tab strip's changes chip, which is drawn at zero too"),
    );
    put(
        Action::ToggleFiles,
        Control("the tab strip's code chip, beside the changes one"),
    );
    put(
        Action::ToggleArchitect,
        Control("the tab strip's architect chip, beside the code one"),
    );
    put(
        Action::ToggleSpec,
        Control("the tab strip's spec chip, before the architect one"),
    );
    for pan in [
        Action::PanLeft,
        Action::PanRight,
        Action::PanUp,
        Action::PanDown,
    ] {
        put(
            pan,
            Control("dragging the board, or a click on its minimap"),
        );
    }
    put(Action::NextDiagram, Control("clicking the diagram's tab"));
    put(
        Action::PreviousDiagram,
        Control("clicking the diagram's tab"),
    );
    put(
        Action::NextRendering,
        Control("clicking a rendering segment"),
    );
    put(
        Action::ChooseArea,
        Control("the area selector at the head of the board's menu"),
    );
    put(
        Action::ChooseArtifact,
        Control("the artifact selector beside the area one"),
    );
    for select in [
        Action::SelectBoxLeft,
        Action::SelectBoxRight,
        Action::SelectBoxUp,
        Action::SelectBoxDown,
    ] {
        put(select, Control("clicking the box"));
    }
    put(
        Action::LevelUp,
        Control("clicking an earlier step of the board's trail"),
    );

    // --- The code surface, and typing into a file -----------------------
    put(
        Action::EditFile,
        Control("a click on a line of a file's contents, which types there"),
    );
    put(
        Action::FindInFiles,
        Control("the code surface's search tab and its field"),
    );
    put(
        Action::CloseFileTab,
        Control("the close mark on each tab over the code surface's content"),
    );
    put(
        Action::NextFileTab,
        Control("the tabs over the code surface's content"),
    );
    put(
        Action::PreviousFileTab,
        Control("the tabs over the code surface's content"),
    );
    put(
        Action::SaveFile,
        KeyboardOnly(
            "the hands are already on the keyboard: a save reachable only by \
             leaving the text to find a button is a save nobody presses",
        ),
    );
    put(Action::DeleteFile, Index);
    put(
        Action::OpenMenu,
        Control(
            "the secondary button on a changed file's row in the code surface, and a \
             right-click on an agent's row",
        ),
    );
    put(
        Action::TogglePreview,
        Control("the Preview/Source control on a document's heading row"),
    );
    for caret in [
        Action::CaretLeft,
        Action::CaretRight,
        Action::CaretLineStart,
        Action::CaretLineEnd,
        Action::InsertNewline,
        Action::InsertIndent,
        Action::EraseForward,
    ] {
        put(
            caret,
            KeyboardOnly(
                "a caret is what a keyboard has; the pointer's own way to \
                 reach a character is clicking it, which places the caret \
                 there directly",
            ),
        );
    }
    put(
        Action::ToggleMap,
        Control("the Map chip, beside the code surface's other views"),
    );
    put(
        Action::ToggleInspector,
        Control("the inspector key in a plugin's view footer"),
    );
    put(
        Action::ToggleDrawer,
        Control("a plugin drawer's button in the tab strip, beside its views"),
    );
    put(
        Action::DeliverTask,
        Control("the deliver key in a ready row's hint in recent"),
    );
    // A deliberate bulk gesture: no button stands one misclick from it,
    // and the index lists it only where there is a space to deliver.
    put(Action::DeliverAllTasks, Index);
    put(Action::ToggleRecent, Control("the sidebar header's name"));
    put(
        Action::ToggleSidebar,
        Control("the sidebar header's hide mark, and the top bar's control while it is hidden"),
    );
    // A brake, pressed while an extension types where it should not: its
    // key over any pane, and the index's row, which lists it there.
    put(Action::PauseAgentWrites, Index);
    put(
        Action::ReviewExtensions,
        Control("the Review button of the toast that offers a project's extensions"),
    );
    put(
        Action::RestartUze,
        Control("the restart button at the right end of the bar under the agent area"),
    );
    // Taking work away is never one misclick from a pointer: the index
    // offers it for recent's selected row, and only where it applies.
    put(Action::DiscardTask, Index);
    put(
        Action::ToggleAllWork,
        Control("clicking the key beside recent's search"),
    );
    // --- The space overview ----------------------------------------------
    put(
        Action::OpenSpaceOverview,
        Control("the space button at the strip's right end"),
    );
    put(
        Action::AddItem,
        Control("the add hint along the overview's foot, in Workspace"),
    );
    put(
        Action::RemoveItem,
        Control(
            "the remove hint along the overview's foot, in Workspace, and the Remove \
             button in a free worktree's drawer",
        ),
    );
    put(
        Action::MoveItemUp,
        Control(
            "the up hint along the overview's foot, on a list's entry, and the Move up \
             button in the drawer of an extension that draws a status row",
        ),
    );
    put(
        Action::MoveItemDown,
        Control(
            "the down hint along the overview's foot, on a list's entry, and the Move \
             down button in the drawer of an extension that draws a status row",
        ),
    );
    put(
        Action::DiscardChanges,
        Control("the Discard button under the edits agents.yaml refused"),
    );
    put(
        Action::ReviewCommands,
        Control(
            "the Review button in the Settings drawer while commands wait, and the \
             review hint along the overview's foot",
        ),
    );
    put(
        Action::ToggleChoice,
        Control("the mark at the start of a row in a list to choose from"),
    );
    put(
        Action::ToggleAllChoices,
        Control("the switch all beside a list to choose from's count"),
    );
    put(
        Action::ReviewComment,
        Control("the comment line under the marked lines in the review"),
    );
    put(
        Action::ReviewAdd,
        Control("the add hint along the review's foot while a comment is written"),
    );
    put(
        Action::ReviewSend,
        Control("the send button in the comments drawer, which the bar's comment item opens"),
    );
    put(
        Action::ReviewViewed,
        Control("the viewed chip over the review's diff, and its hint"),
    );
    put(
        Action::ReviewOpenInCode,
        Control("the open in code hint along the review's foot"),
    );
    put(
        Action::ReviewNextThread,
        Control("the step on beside the threads' count over the review's diff"),
    );
    put(
        Action::ReviewPreviousThread,
        Control("the step back beside the threads' count over the review's diff"),
    );
    put(
        Action::ReviewResolve,
        Control("the resolve word on an answered comment's first line"),
    );
    put(
        Action::ReviewMarkDown,
        Control("a press on a line's number, and a drag down the numbers"),
    );
    put(
        Action::ReviewMarkUp,
        Control("a press on a line's number, and a drag up the numbers"),
    );
    for position in 1..=9u8 {
        put(Action::SelectTab(position), Control("clicking the tab"));
    }
    for position in 1..=6u8 {
        put(
            Action::SelectSection(position),
            Control("clicking the section in the overview's bar"),
        );
    }
    map
}

#[test]
fn every_action_says_where_its_pointer_lands() {
    let affordances = affordances();
    let missing: Vec<String> = ALL_ACTIONS
        .iter()
        .filter(|action| !affordances.contains_key(action))
        .map(|action| action.name())
        .collect();
    assert!(
        missing.is_empty(),
        "\n\nthese actions do not say how they are reached with a pointer:\n\n  {}\n\n\
         Add each to `affordances()` naming the control that performs it. If it \
         genuinely has none, say so with `KeyboardOnly` and the reason — the \
         keyboard is an accelerator here, never the way in.\n",
        missing.join("\n  ")
    );
    // A blank answer is no answer: whoever adds a row has to say what the
    // control is, or why there is none.
    for (action, affordance) in &affordances {
        let words = match affordance {
            Affordance::Control(control) => *control,
            Affordance::KeyboardOnly(reason) => *reason,
            Affordance::Index => continue,
        };
        assert!(
            words.len() > 4,
            "{action} names its affordance as {words:?}, which says nothing"
        );
    }
}

#[test]
fn a_bound_action_is_never_reachable_by_keyboard_alone_without_a_reason() {
    let affordances = affordances();
    let unreachable: std::collections::BTreeSet<String> = default_keymap()
        .bindings()
        .iter()
        .filter(|binding| binding.scope != Scope::Pane)
        .filter_map(|binding| match affordances.get(&binding.action) {
            Some(Affordance::KeyboardOnly(_)) => Some(binding.action.name()),
            _ => None,
        })
        .collect();
    // Each of these is a stated decision, not an oversight. The list is
    // short on purpose: it is the exact set of things the product asks
    // someone to know a key for, and it should stay embarrassing to add
    // to. Every entry's reason is in `affordances()` beside it.
    //
    // Typing a file grew it, and that is the one honest exception: a caret
    // is what a keyboard has. The pointer's way to reach a character is
    // clicking it, which places the caret there — so none of these is a
    // thing the pointer cannot *do*, only a thing it does differently.
    assert_eq!(
        unreachable,
        std::collections::BTreeSet::from_iter(
            [
                "caret-left",
                "caret-line-end",
                "caret-line-start",
                "caret-right",
                "erase-back",
                "erase-forward",
                "insert-indent",
                "insert-newline",
                "save-file",
            ]
            .map(str::to_owned)
        ),
        "\n\nAdding one means the product now has a thing you can only do if you \
         knew the key. Say why in `affordances()`, or give it a control.\n"
    );
}
