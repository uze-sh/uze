//! What a view takes from the operator: a select stepped, a field typed
//! into and filtering a list, a form sent to an action with the values its
//! `with` reads, and a two-step action whose answer fills a prompt.

use serde_json::{Value, json};
use uze_contract::{ActionDecl, Does, NodeName, Program, PromptText, Then};

use super::source_tests::{Answering, answered, checkout};
use super::tests::{
    SECTION, SPACE, VIEW, act, compiled_view, extension, first, frame, n, nodes, texts, tree,
};
use super::*;
use crate::contract::{AgentAsk, AgentRequest};
use crate::view::{self, NodeKind};

/// A view with a select, a field filtering a list, and a form sending a
/// comment and a tone to `comment`, its actions `actions`.
fn inputs(actions: Vec<ActionDecl>) -> DeclaredExtension {
    let view = compiled_view(
        vec![
            n(NodeName::Select)
                .arg("Sort")
                .literal("id", json!("sort"))
                .child(
                    n(NodeName::Choice)
                        .arg("Newest")
                        .literal("value", json!("new")),
                )
                .child(
                    n(NodeName::Choice)
                        .arg("Oldest")
                        .literal("value", json!("old")),
                )
                .item(),
            n(NodeName::Text)
                .arg("oldest first")
                .show("sort", "old")
                .item(),
            n(NodeName::Field)
                .arg("Filter")
                .literal("id", json!("query"))
                .prop("placeholder", "name")
                .item(),
            n(NodeName::List)
                .each("rows")
                .literal("filter", json!("ui.query"))
                .child(n(NodeName::Text).arg("{name}"))
                .item(),
            n(NodeName::Form)
                .literal("action", json!("comment"))
                .prop("submit", "Comment")
                .child(
                    n(NodeName::Field)
                        .arg("Comment")
                        .literal("id", json!("comment")),
                )
                .child(
                    n(NodeName::Select)
                        .literal("id", json!("tone"))
                        .child(n(NodeName::Choice).arg("kind"))
                        .child(n(NodeName::Choice).arg("blunt")),
                )
                .item(),
        ],
        Vec::new(),
        Vec::new(),
    );
    let mut compiled = extension(view);
    compiled.manifest.actions = actions;
    let mut engine = DeclaredExtension::new(compiled, "en");
    engine.open(VIEW, &checkout("/work/a"));
    let rows = json!({ "rows": [
        { "name": "auth", "path": "src/auth.rs" },
        { "name": "billing", "path": "src/billing.rs" },
    ] });
    let host = Answering::with(answered(rows));
    for job in engine.jobs() {
        let answer = (job.run)(&host);
        engine.absorb(answer);
    }
    engine
}

fn script(id: &str, with: &[&str]) -> ActionDecl {
    let mut action = ActionDecl::new(
        id,
        "Comment",
        VIEW,
        Does::Call {
            function: "comment".into(),
            file: Some("comment.uze".into()),
        },
    );
    action.with = with.iter().map(|read| (*read).to_owned()).collect();
    action
}

fn node_of(engine: &DeclaredExtension, kind: fn(&NodeKind) -> bool, nth: usize) -> view::Node {
    nodes(&tree(engine))
        .into_iter()
        .filter(|node| kind(&node.kind))
        .nth(nth)
        .cloned()
        .expect("the tree holds that node")
}

fn is_select(kind: &NodeKind) -> bool {
    matches!(kind, NodeKind::Select { .. })
}

fn is_field(kind: &NodeKind) -> bool {
    matches!(kind, NodeKind::Field { .. })
}

fn is_form(kind: &NodeKind) -> bool {
    matches!(kind, NodeKind::Form { .. })
}

fn type_text(engine: &mut DeclaredExtension, text: &str) {
    for character in text.chars() {
        engine.command(VIEW, Command::Type(character), SPACE, None);
    }
}

/// What the engine asks the host now, each answered with `answer`; the
/// questions and what each answer came to.
fn run_jobs(engine: &mut DeclaredExtension, answer: Answer) -> (Vec<Question>, Vec<Outcome>) {
    let host = Answering::with(answer);
    let outcomes = engine
        .jobs()
        .into_iter()
        .map(|job| {
            let answer = (job.run)(&host);
            engine.absorb(answer)
        })
        .collect();
    (host.asked.into_inner(), outcomes)
}

#[test]
fn a_select_starts_on_its_first_choice_and_steps_by_click_or_key() {
    let mut engine = inputs(Vec::new());
    let select = node_of(&engine, is_select, 0);
    assert_eq!(
        select.kind,
        NodeKind::Select {
            label: "Sort".into(),
            options: vec!["Newest".into(), "Oldest".into()],
            chosen: 0,
            focused: false,
        }
    );
    assert!(!texts(&tree(&engine)).contains(&"oldest first".to_owned()));

    // A click on `›` steps on, and focuses it.
    engine.hit(
        VIEW,
        act(select.id, NodeAct::Step { forward: true }),
        SPACE,
        None,
    );
    assert_eq!(engine.ui(VIEW).unwrap()["sort"], "old");
    assert!(texts(&tree(&engine)).contains(&"oldest first".to_owned()));
    assert!(matches!(
        node_of(&engine, is_select, 0).kind,
        NodeKind::Select {
            focused: true,
            chosen: 1,
            ..
        }
    ));

    // Enter on it steps on as the click does, around to the first.
    engine.command(VIEW, Command::Activate, SPACE, None);
    assert_eq!(engine.ui(VIEW).unwrap()["sort"], "new");
    // `‹` steps back, around to the last.
    engine.hit(
        VIEW,
        act(select.id, NodeAct::Step { forward: false }),
        SPACE,
        None,
    );
    assert_eq!(engine.ui(VIEW).unwrap()["sort"], "old");
}

/// A press on one of a select's options chooses it outright, and focuses
/// the select; an index it does not have chooses nothing.
#[test]
fn a_select_option_is_chosen_outright() {
    let mut engine = inputs(Vec::new());
    let select = node_of(&engine, is_select, 0);
    engine.hit(VIEW, act(select.id, NodeAct::Choose(1)), SPACE, None);
    assert_eq!(engine.ui(VIEW).unwrap()["sort"], "old");
    assert!(matches!(
        node_of(&engine, is_select, 0).kind,
        NodeKind::Select {
            focused: true,
            chosen: 1,
            ..
        }
    ));
    engine.hit(VIEW, act(select.id, NodeAct::Choose(9)), SPACE, None);
    assert_eq!(engine.ui(VIEW).unwrap()["sort"], "old");
}

/// What the control with focus says on it; `None` with focus on none.
fn focused(engine: &DeclaredExtension) -> Option<String> {
    let root = tree(engine);
    let said: Vec<String> = nodes(&root)
        .into_iter()
        .filter_map(|node| match &node.kind {
            NodeKind::Button { label, focused, .. }
            | NodeKind::Toggle { label, focused, .. }
            | NodeKind::Select { label, focused, .. }
            | NodeKind::Field { label, focused, .. }
            | NodeKind::Form {
                submit: label,
                focused,
            } => focused.then(|| label.clone()),
            _ => None,
        })
        .collect();
    assert!(said.len() <= 1, "one control at most has focus: {said:?}");
    said.into_iter().next()
}

/// Where focus stands after each of `commands`.
fn walked(engine: &mut DeclaredExtension, commands: &[Command]) -> Vec<String> {
    tree(engine);
    commands
        .iter()
        .map(|command| {
            engine.command(VIEW, *command, SPACE, None);
            focused(engine).unwrap_or_default()
        })
        .collect()
}

/// A form's button is drawn under its fields, and is reached after them.
#[test]
fn focus_moves_through_the_controls_in_the_order_drawn_and_back() {
    let mut engine = inputs(Vec::new());
    assert_eq!(focused(&engine), None);
    assert_eq!(
        walked(&mut engine, &[Command::FocusNext; 6]),
        ["Sort", "Filter", "Comment", "", "comment", "Sort"],
        "the form's unlabelled select fourth, then around to the first"
    );
    assert_eq!(
        walked(&mut engine, &[Command::FocusPrevious; 5]),
        ["comment", "", "Comment", "Filter", "Sort"]
    );
    // Enter on a field takes it to type into.
    walked(&mut engine, &[Command::FocusNext, Command::Activate]);
    assert!(engine.typing(VIEW));

    let mut engine = inputs(Vec::new());
    assert_eq!(
        walked(&mut engine, &[Command::FocusPrevious]),
        ["comment"],
        "going back with nothing focused starts at the last"
    );
}

/// A toggle, then a row of buttons for each of two services, in a list, on
/// a view of `tabs`.
fn controls(tabs: bool) -> DeclaredExtension {
    let button = |label: &str, action: &str| {
        n(NodeName::Button)
            .arg(label)
            .literal("action", json!(action))
            .prop("item", "{.}")
    };
    let mut items = vec![
        n(NodeName::Toggle)
            .arg("Regions")
            .literal("id", json!("regions"))
            .item(),
        n(NodeName::List)
            .each("rows")
            .child(
                n(NodeName::Row)
                    .child(button("Logs of {name}", "logs"))
                    .child(button("Deploy {name}", "deploy")),
            )
            .item(),
    ];
    if tabs {
        items.push(
            n(NodeName::Tabs)
                .literal("id", json!("shown"))
                .child(n(NodeName::Tab).arg("One"))
                .child(n(NodeName::Tab).arg("Two"))
                .item(),
        );
    }
    let mut engine = only(items);
    engine.set_data(
        super::tests::SOURCE,
        Ok(json!({ "rows": [{ "name": "auth" }, { "name": "billing" }] })),
    );
    engine
}

fn pressed(engine: &DeclaredExtension) -> Vec<(String, Value)> {
    engine
        .recorded()
        .iter()
        .map(|recorded| (recorded.action.clone(), recorded.item["name"].clone()))
        .collect()
}

#[test]
fn enter_on_a_focused_toggle_or_button_does_what_a_click_on_it_does() {
    let mut engine = controls(false);
    walked(&mut engine, &[Command::FocusNext, Command::Activate]);
    assert_eq!(engine.ui(VIEW).unwrap()["regions"], "true");
    engine.command(VIEW, Command::Activate, SPACE, None);
    assert_eq!(engine.ui(VIEW).unwrap()["regions"], "false");

    // The buttons of a list's rows are one each, though the view writes
    // them once.
    assert_eq!(
        walked(&mut engine, &[Command::FocusNext; 4]),
        [
            "logs of auth",
            "deploy auth",
            "logs of billing",
            "deploy billing"
        ]
    );
    engine.command(VIEW, Command::Activate, SPACE, None);
    assert_eq!(pressed(&engine), [("deploy".into(), json!("billing"))]);
}

/// The arrows choose a row and focus goes on from it: a long list's buttons
/// are a row away, not a walk over every row before.
#[test]
fn focus_starts_at_the_row_chosen_last() {
    let mut engine = controls(false);
    let rows = [Command::SelectNext, Command::SelectNext];
    assert_eq!(walked(&mut engine, &rows), ["", ""]);
    assert_eq!(
        walked(&mut engine, &[Command::FocusNext]),
        ["logs of billing"]
    );
    engine.command(VIEW, Command::SelectNext, SPACE, None);
    assert_eq!(focused(&engine), None, "a row takes the keys back");
    assert_eq!(
        walked(&mut engine, &[Command::FocusPrevious]),
        ["deploy auth"]
    );
}

/// Tab is the tabs' where a view has them, and moves focus where it has none.
#[test]
fn tab_moves_focus_only_where_there_are_no_tabs() {
    let keys = [Command::NextView, Command::NextView, Command::PreviousView];
    assert_eq!(
        walked(&mut controls(false), &keys),
        ["regions", "logs of auth", "regions"]
    );
    let mut tabbed = controls(true);
    assert_eq!(walked(&mut tabbed, &keys[..1]), [""]);
    assert_eq!(tabbed.ui(VIEW).unwrap()["shown"], "Two");
}

/// A click leaves the keys on a toggle, as on every input; never on a
/// button, which Enter typed for the agent would otherwise run again.
#[test]
fn a_click_focuses_a_toggle_and_never_a_button() {
    let mut engine = controls(false);
    let toggle = node_of(&engine, |kind| matches!(kind, NodeKind::Toggle { .. }), 0);
    engine.hit(VIEW, act(toggle.id, NodeAct::Toggle), SPACE, None);
    assert_eq!(focused(&engine).as_deref(), Some("regions"));

    let mut engine = controls(false);
    let button = node_of(&engine, |kind| matches!(kind, NodeKind::Button { .. }), 1);
    engine.hit(VIEW, act(button.id, NodeAct::Press), SPACE, None);
    assert_eq!(focused(&engine), None);
    engine.command(VIEW, Command::Activate, SPACE, None);
    assert_eq!(pressed(&engine).len(), 1, "the click alone");
}

/// The keys are never in a section, so nothing in it is drawn as if they
/// were.
#[test]
fn nothing_in_a_section_takes_focus() {
    let mut engine = controls(false);
    let toggle = |engine: &DeclaredExtension| {
        let root = engine.section(SECTION, false).unwrap().tree.unwrap();
        first(&root, |kind| matches!(kind, NodeKind::Toggle { .. }))
    };
    let id = toggle(&engine).id;
    engine.hit(SECTION, act(id, NodeAct::Toggle), SPACE, None);
    assert!(matches!(
        toggle(&engine).kind,
        NodeKind::Toggle {
            on: true,
            focused: false,
            ..
        }
    ));
}

#[test]
fn the_footer_names_the_keys_of_the_controls_while_they_answer() {
    let footer = |engine: &DeclaredExtension| engine.view(VIEW, SPACE).unwrap().footer;
    let over = [
        Command::Close,
        Command::FocusPrevious,
        Command::FocusNext,
        Command::Activate,
    ];
    let mut engine = inputs(Vec::new());
    assert_eq!(footer(&engine), over[..3]);
    walked(&mut engine, &[Command::FocusPrevious]);
    assert_eq!(footer(&engine), over, "something to press");
    let field = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE, None);
    assert_eq!(footer(&engine), over[..1], "the arrows are the field's");

    let plain = only(vec![n(NodeName::Text).arg("no control").item()]);
    assert_eq!(footer(&plain), over[..1]);
}

#[test]
fn a_field_takes_text_while_typed_into_and_filters_its_list() {
    let mut engine = inputs(Vec::new());
    assert!(!engine.typing(VIEW));
    let field = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE, None);
    assert!(engine.typing(VIEW), "a press on a field types into it");

    type_text(&mut engine, "BIL");
    assert_eq!(
        node_of(&engine, is_field, 0).kind,
        NodeKind::Field {
            label: "Filter".into(),
            value: "BIL".into(),
            placeholder: "name".into(),
            focused: true,
            editing: true,
        }
    );
    let shown = texts(&tree(&engine));
    assert!(shown.contains(&"billing".to_owned()), "{shown:?}");
    assert!(!shown.contains(&"auth".to_owned()), "{shown:?}");

    engine.command(VIEW, Command::EraseBack, SPACE, None);
    engine.command(VIEW, Command::EraseBack, SPACE, None);
    engine.command(VIEW, Command::EraseBack, SPACE, None);
    assert!(texts(&tree(&engine)).contains(&"auth".to_owned()));

    // Esc stops typing and leaves the view open; the next Esc closes it.
    assert_eq!(
        engine.command(VIEW, Command::Close, SPACE, None),
        Outcome::Stay
    );
    assert!(!engine.typing(VIEW));
    assert_eq!(
        engine.command(VIEW, Command::Close, SPACE, None),
        Outcome::Close
    );
}

#[test]
fn what_is_typed_is_one_line_bounded_and_without_control_characters() {
    let mut engine = inputs(Vec::new());
    let field = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE, None);
    for (pasted, held) in [
        ("au\u{1b}[31mth\nsecond line", "auth"),
        ("\rsecond", "auth"),
        ("or\rsecond\u{1b}[31mc", "author"),
        (
            "s\u{1b}]0;a title\u{7} a\u{8}\u{9b}2Jll\r\nx",
            "authors all",
        ),
    ] {
        engine.paste(VIEW, pasted, SPACE);
        assert_eq!(engine.ui(VIEW).unwrap()["query"], held);
    }
    engine.paste(VIEW, &"x".repeat(FIELD_MAX * 2), SPACE);
    assert_eq!(engine.ui(VIEW).unwrap()["query"].chars().count(), FIELD_MAX);
}

#[test]
fn a_press_elsewhere_ends_the_typing() {
    let mut engine = inputs(Vec::new());
    let field = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE, None);
    let select = node_of(&engine, is_select, 0);
    engine.hit(
        VIEW,
        act(select.id, NodeAct::Step { forward: true }),
        SPACE,
        None,
    );
    assert!(!engine.typing(VIEW));

    let field = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE, None);
    assert!(engine.typing(VIEW));
    engine.missed(VIEW, SPACE);
    assert!(!engine.typing(VIEW), "a press on nothing ends it too");
}

#[test]
fn a_form_sends_the_fields_its_action_reads_cleaned() {
    let mut engine = inputs(vec![script("comment", &["form.*", "ui.sort"])]);
    let comment = node_of(&engine, is_field, 1);
    engine.hit(VIEW, act(comment.id, NodeAct::Edit), SPACE, None);
    tree(&engine);
    type_text(&mut engine, "looks good");
    // Enter in a form's field sends the form.
    let sent = engine.command(VIEW, Command::Newline, SPACE, None);
    assert!(matches!(sent, Outcome::Notice(_)), "{sent:?}");
    assert!(!engine.typing(VIEW));
    let (asked, _) = run_jobs(&mut engine, answered(Value::Null));
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].asking, Asking::Action);
    assert_eq!(
        asked[0].input,
        json!({
            "item": null,
            "form": { "comment": "looks good", "tone": "kind" },
            "ui": { "sort": "new" },
        })
    );
}

/// A key has none of what the form holds: on a drawer it runs nothing, and
/// the form itself still sends its fields.
#[test]
fn a_form_is_no_control_for_its_actions_key() {
    let mut engine = inputs(vec![script("comment", &["form.*"])]);
    engine.compiled.manifest.surfaces[0].slot = uze_contract::Slot::Drawer;
    assert!(!engine.answers(VIEW, "comment"));
    engine.press(VIEW, "comment", None);
    assert!(run_jobs(&mut engine, answered(Value::Null)).0.is_empty());

    let form = node_of(&engine, is_form, 0);
    engine.hit(VIEW, act(form.id, NodeAct::Press), SPACE, None);
    let (asked, _) = run_jobs(&mut engine, answered(Value::Null));
    assert_eq!(asked[0].input["form"]["tone"], "kind");
}

#[test]
fn a_form_sends_only_what_its_action_names() {
    let mut engine = inputs(vec![script("comment", &["form.tone"])]);
    let form = node_of(&engine, is_form, 0);
    engine.hit(VIEW, act(form.id, NodeAct::Press), SPACE, None);
    let (asked, _) = run_jobs(&mut engine, answered(Value::Null));
    assert_eq!(
        asked[0].input,
        json!({ "item": null, "form": { "tone": "kind" } })
    );

    // An action that reads none of the form is not run, and says why.
    let mut engine = inputs(vec![script("comment", &[])]);
    let form = node_of(&engine, is_form, 0);
    let said = engine.hit(VIEW, act(form.id, NodeAct::Press), SPACE, None);
    assert!(
        matches!(&said, Outcome::Notice(span) if span.text.contains("reads none of the form")),
        "{said:?}"
    );
    assert!(run_jobs(&mut engine, answered(Value::Null)).0.is_empty());
}

#[test]
fn a_form_is_drawn_with_its_button() {
    let engine = inputs(Vec::new());
    let form = first(&tree(&engine), is_form);
    assert_eq!(
        form.kind,
        NodeKind::Form {
            submit: "comment".into(),
            focused: false,
        }
    );
    assert_eq!(form.children.len(), 2);
}

/// A `run` whose answer fills a prompt for the agent in front.
fn two_step(prompt: &str) -> DeclaredExtension {
    let mut action = ActionDecl::new(
        "review",
        "Review next",
        VIEW,
        Does::Run(Program::new(vec!["./bin/next.sh".into()])),
    );
    action.then = Some(Then {
        prompt: PromptText::Text(prompt.into()),
        target: uze_contract::AgentTarget::Own,
    });
    inputs(vec![action])
}

#[test]
fn a_two_step_action_fills_its_prompt_from_the_answer_on_the_gesture() {
    let mut engine = two_step("Review {answer.file}");
    assert!(engine.unattended.is_empty());
    let ran = engine.press(VIEW, "review", None);
    assert!(matches!(ran, Outcome::Notice(_)), "{ran:?}");
    let answer = answered(json!({ "file": "src/auth.rs\u{1b}[2J" }));
    let (asked, outcomes) = run_jobs(&mut engine, answer);
    assert_eq!(asked[0].declaration, "review");
    assert_eq!(
        outcomes,
        vec![Outcome::Agent(Box::new(AgentRequest {
            what: AgentAsk::Prompt {
                text: "Review src/auth.rs".into()
            },
            agent: None,
            action: "review".into(),
            label: "Review next".into(),
            unattended: false,
            summary: None,
        }))]
    );
    assert!(
        engine.requests().is_empty(),
        "nothing goes out on its own: the prompt stands on the gesture"
    );
}

#[test]
fn an_answer_that_leaves_the_prompt_empty_sends_nothing() {
    let mut engine = two_step("{answer.file}");
    engine.press(VIEW, "review", None);
    let (_, outcomes) = run_jobs(&mut engine, answered(json!({})));
    assert!(
        matches!(&outcomes[0], Outcome::Failed { detail, .. } if detail.contains("nothing to say")),
        "{outcomes:?}"
    );
}

#[test]
fn a_failed_first_step_sends_no_prompt() {
    let mut engine = two_step("Review {answer.file}");
    engine.press(VIEW, "review", None);
    let failed = Answer::Failed {
        reason: "exit 1".into(),
        trace: Vec::new(),
    };
    let (_, outcomes) = run_jobs(&mut engine, failed);
    assert!(
        matches!(outcomes[0], Outcome::Failed { .. }),
        "{outcomes:?}"
    );
}

/// A view of nothing but `items`, its source answered with no rows.
fn only(items: Vec<uze_contract::Item>) -> DeclaredExtension {
    let mut engine = DeclaredExtension::new(
        extension(compiled_view(items, Vec::new(), Vec::new())),
        "en",
    );
    engine.set_data(super::tests::SOURCE, Ok(json!({})));
    engine
}

#[test]
fn a_select_stepped_back_from_its_first_choice_lands_on_its_last() {
    let mut select = n(NodeName::Select).literal("id", json!("size"));
    for size in ["s", "m", "l"] {
        select = select.child(n(NodeName::Choice).arg(size).literal("value", json!(size)));
    }
    let mut engine = only(vec![select.item()]);
    let select = node_of(&engine, is_select, 0);
    engine.hit(
        VIEW,
        act(select.id, NodeAct::Step { forward: false }),
        SPACE,
        None,
    );
    assert_eq!(engine.ui(VIEW).unwrap()["size"], "l");
}

#[test]
fn tab_while_typing_types_into_the_next_field_and_back() {
    let field = |id: &str| n(NodeName::Field).arg(id).literal("id", json!(id)).item();
    let mut engine = only(vec![field("first"), field("second")]);
    let first = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(first.id, NodeAct::Edit), SPACE, None);
    engine.command(VIEW, Command::FocusNext, SPACE, None);
    assert!(engine.typing(VIEW), "still typing");
    type_text(&mut engine, "x");
    assert_eq!(engine.ui(VIEW).unwrap().get("first"), None);
    assert_eq!(engine.ui(VIEW).unwrap()["second"], "x");

    engine.command(VIEW, Command::FocusPrevious, SPACE, None);
    assert!(engine.typing(VIEW), "and back, still typing");
    type_text(&mut engine, "y");
    assert_eq!(engine.ui(VIEW).unwrap()["first"], "y");
    assert_eq!(engine.ui(VIEW).unwrap()["second"], "x");
}

#[test]
fn enter_on_a_focused_form_sends_it() {
    let mut engine = inputs(vec![script("comment", &["form.*"])]);
    walked(&mut engine, &[Command::FocusPrevious]);
    assert!(matches!(
        node_of(&engine, is_form, 0).kind,
        NodeKind::Form { focused: true, .. }
    ));
    let sent = engine.command(VIEW, Command::Activate, SPACE, None);
    assert!(matches!(sent, Outcome::Notice(_)), "{sent:?}");
}

/// What was chosen last has the keyboard: a row chosen after an input was
/// focused is what Enter acts on, by the arrows or by a click, and the
/// input is no longer drawn focused.
#[test]
fn enter_acts_on_the_row_chosen_after_an_input_was_focused() {
    let view = compiled_view(
        vec![
            n(NodeName::Field)
                .arg("Filter")
                .literal("id", json!("query"))
                .item(),
            n(NodeName::List)
                .literal("id", json!("rows"))
                .literal("action", json!("open"))
                .each("rows")
                .child(n(NodeName::Text).arg("{name}"))
                .item(),
        ],
        Vec::new(),
        Vec::new(),
    );
    let mut engine = DeclaredExtension::new(extension(view), "en");
    engine.set_data(
        super::tests::SOURCE,
        Ok(json!({ "rows": [{ "name": "auth" }, { "name": "billing" }] })),
    );
    let opened = |engine: &DeclaredExtension| -> Vec<Value> {
        engine
            .recorded()
            .iter()
            .map(|recorded| recorded.item["name"].clone())
            .collect()
    };
    engine.command(VIEW, Command::FocusNext, SPACE, None);
    engine.command(VIEW, Command::SelectNext, SPACE, None);
    assert!(matches!(
        node_of(&engine, is_field, 0).kind,
        NodeKind::Field { focused: false, .. }
    ));
    engine.command(VIEW, Command::SelectNext, SPACE, None);
    engine.command(VIEW, Command::Activate, SPACE, None);
    assert_eq!(opened(&engine), [json!("billing")]);
    assert!(
        !engine.typing(VIEW),
        "the filter was not taken to type into"
    );

    engine.command(VIEW, Command::FocusNext, SPACE, None);
    let list = node_of(&engine, |kind| matches!(kind, NodeKind::List { .. }), 0);
    engine.hit(VIEW, act(list.id, NodeAct::Row(0)), SPACE, None);
    engine.command(VIEW, Command::Activate, SPACE, None);
    assert_eq!(
        opened(&engine),
        [json!("billing"), json!("auth"), json!("auth")],
        "the click, then Enter on the row it chose"
    );

    // Focused again, the field is what Enter acts on.
    engine.command(VIEW, Command::FocusNext, SPACE, None);
    engine.command(VIEW, Command::Activate, SPACE, None);
    assert!(engine.typing(VIEW));
    assert_eq!(opened(&engine).len(), 3);
}

#[test]
fn the_tab_keys_move_the_headers_tabs_first() {
    use super::tests::{headed, tabs};
    use uze_contract::{Fill, Region};
    let chosen = |engine: &DeclaredExtension, id: &str| -> Option<String> {
        engine.ui(VIEW).and_then(|ui| ui.get(id)).cloned()
    };
    let body = || vec![tabs(Some("body"), &["a", "b"]).item()];
    let in_header = || Fill::Nodes(vec![tabs(Some("head"), &["a", "b"]).item()]);
    for region in [Region::HeaderTitle, Region::HeaderTrailing] {
        let mut engine = headed(vec![(region, in_header())], body());
        engine.set_data(super::tests::SOURCE, Ok(json!({})));
        engine.command(VIEW, Command::NextView, SPACE, None);
        assert_eq!(chosen(&engine, "head").as_deref(), Some("b"));
        assert_eq!(chosen(&engine, "body"), None);
        engine.command(VIEW, Command::PreviousView, SPACE, None);
        assert_eq!(chosen(&engine, "head").as_deref(), Some("a"));
    }
    let mut engine = headed(Vec::new(), body());
    engine.set_data(super::tests::SOURCE, Ok(json!({})));
    engine.command(VIEW, Command::NextView, SPACE, None);
    assert_eq!(chosen(&engine, "body").as_deref(), Some("b"));
}

/// What was sent is where the keys are left, so another Enter sends it
/// again rather than typing into the field it was sent from.
#[test]
fn enter_that_sends_a_form_from_its_field_leaves_focus_on_the_form() {
    let mut engine = inputs(vec![script("comment", &["form.*"])]);
    tree(&engine);
    let comment = node_of(&engine, is_field, 1);
    engine.hit(VIEW, act(comment.id, NodeAct::Edit), SPACE, None);
    tree(&engine);
    engine.command(VIEW, Command::Newline, SPACE, None);
    assert_eq!(focused(&engine).as_deref(), Some("comment"));
    assert!(!engine.typing(VIEW));
}

/// A form's button counts among the controls drawn ahead of a row, and a
/// view with only that one ahead starts after it.
#[test]
fn focus_from_a_row_passes_the_form_drawn_before_it() {
    let button = n(NodeName::Button)
        .arg("Open {name}")
        .literal("action", json!("open"))
        .prop("item", "{.}");
    let mut engine = only(vec![
        n(NodeName::Form)
            .literal("action", json!("comment"))
            .prop("submit", "Send")
            .item(),
        n(NodeName::List).each("rows").child(button).item(),
    ]);
    engine.set_data(
        super::tests::SOURCE,
        Ok(json!({ "rows": [{ "name": "auth" }, { "name": "billing" }] })),
    );
    walked(&mut engine, &[Command::SelectNext]);
    assert_eq!(
        walked(&mut engine, &[Command::FocusNext, Command::FocusPrevious]),
        ["open auth", "send"]
    );
}

/// The frame decides where focus stops: a control it had no room for is
/// passed over, and one it no longer has room for loses it.
#[test]
fn focus_stops_only_where_the_last_frame_drew_a_target() {
    let mut engine = controls(false);
    let roomy = |_: &view::Node| Some(true);
    let no_deploys = |node: &view::Node| match &node.kind {
        NodeKind::Button { label, .. } if label.starts_with("deploy") => None,
        _ => Some(true),
    };
    frame(&engine, no_deploys);
    let walk = |engine: &mut DeclaredExtension| {
        engine.command(VIEW, Command::FocusNext, SPACE, None);
        let root = frame(engine, no_deploys);
        nodes(&root).into_iter().find_map(|node| match &node.kind {
            NodeKind::Button { label, focused, .. } | NodeKind::Toggle { label, focused, .. } => {
                focused.then(|| label.clone())
            }
            _ => None,
        })
    };
    let stops: Vec<_> = (0..4).filter_map(|_| walk(&mut engine)).collect();
    assert_eq!(
        stops,
        ["regions", "logs of auth", "logs of billing", "regions"]
    );

    frame(&engine, roomy);
    engine.command(VIEW, Command::FocusNext, SPACE, None);
    engine.command(VIEW, Command::FocusNext, SPACE, None);
    frame(&engine, roomy);
    frame(&engine, no_deploys);
    engine.command(VIEW, Command::Activate, SPACE, None);
    assert!(
        pressed(&engine).is_empty(),
        "it lost its room, and the keys"
    );
}

/// Nothing is pressed that was not drawn as what Enter presses.
#[test]
fn enter_waits_for_the_frame_that_shows_what_it_presses() {
    let mut engine = controls(false);
    tree(&engine);
    for _ in 0..2 {
        engine.command(VIEW, Command::FocusNext, SPACE, None);
    }
    assert!(engine.keys_moved(VIEW));
    engine.command(VIEW, Command::Activate, SPACE, None);
    assert!(pressed(&engine).is_empty());
    tree(&engine);
    assert!(!engine.keys_moved(VIEW));
    engine.command(VIEW, Command::Activate, SPACE, None);
    assert_eq!(pressed(&engine), [("logs".into(), json!("auth"))]);
}

/// Rows an answer gives the same `id`, or none at all, are told apart by
/// what they hold; and two that hold the same are nobody's once there are
/// three.
#[test]
fn a_rows_control_is_known_by_what_its_row_holds() {
    let rows = |rows: Value| Ok(json!({ "rows": rows }));
    let on_the_second = |before: Value, after: Value| {
        let mut engine = controls(false);
        engine.set_data(super::tests::SOURCE, rows(before));
        // The toggle, the first row's two, then the second row's first.
        walked(&mut engine, &[Command::FocusNext; 4]);
        engine.set_data(super::tests::SOURCE, rows(after));
        tree(&engine);
        engine.command(VIEW, Command::Activate, SPACE, None);
        pressed(&engine)
            .first()
            .map(|(_, name)| name.as_str().unwrap().to_owned())
    };
    let (a, b) = (json!({ "name": "a" }), json!({ "name": "b" }));
    let moved = on_the_second(json!([a, b]), json!([b, a]));
    assert_eq!(moved.as_deref(), Some("b"), "where it went");
    assert_eq!(on_the_second(json!([a, b]), json!([a])), None);
    assert_eq!(
        on_the_second(json!([a, b]), json!([a, { "name": "c" }])),
        None,
        "another in its place"
    );
    let same = |name: &str| json!({ "id": 1, "name": name });
    let moved = on_the_second(
        json!([same("a"), same("b")]),
        json!([same("c"), same("b"), same("a")]),
    );
    assert_eq!(moved.as_deref(), Some("b"), "one id for all");
    assert_eq!(on_the_second(json!([b, b]), json!([b, b, b])), None);
    let renamed = on_the_second(
        json!([{ "id": "x", "name": "a" }, { "id": "y", "name": "b" }]),
        json!([{ "id": "y", "name": "renamed" }]),
    );
    assert_eq!(renamed.as_deref(), Some("renamed"), "the item of that id");
}

/// A tree its source composes has no `each` to know a button's row by: what
/// it runs and what it hands over say which it is.
#[test]
fn a_composed_button_is_known_by_what_it_runs_and_hands_over() {
    let mut compiled = extension(compiled_view(
        vec![n(NodeName::Text).arg("a view").item()],
        Vec::new(),
        Vec::new(),
    ));
    compiled.manifest.sources[0].output = uze_contract::Output::View;
    for action in ["keep", "wipe"] {
        let copies = Does::Clipboard(action.to_owned());
        let action = ActionDecl::new(action, action, VIEW, copies);
        compiled.manifest.actions.push(action);
    }
    let mut engine = DeclaredExtension::new(compiled, "en");
    let button = |action: &str, item: Value| json!({ "type": "Button", "args": [action], "props": { "action": action, "item": item } });
    let shown = |buttons: Vec<Value>| Ok(json!({ "type": "Stack", "children": buttons }));
    let (keep, wipe) = (button("keep", Value::Null), button("wipe", Value::Null));
    for (before, after) in [
        (vec![keep.clone()], vec![wipe, keep]),
        (
            vec![button("wipe", json!({ "id": "a" }))],
            vec![
                button("wipe", json!({ "id": "b" })),
                button("wipe", json!({ "id": "a" })),
            ],
        ),
    ] {
        engine.set_data(super::tests::SOURCE, shown(before));
        walked(&mut engine, &[Command::FocusNext]);
        assert!(focused(&engine).is_some());
        engine.set_data(super::tests::SOURCE, shown(after));
        assert_eq!(focused(&engine), None, "another stands where it was");
        engine.command(VIEW, Command::Activate, SPACE, None);
        assert!(engine.recorded().is_empty());
    }
}

/// Where the keys were is no part of where the viewer was: an opening
/// starts with them on nothing.
#[test]
fn a_surface_opened_again_has_nothing_focused_nor_typed_into() {
    let mut engine = inputs(Vec::new());
    tree(&engine);
    let field = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE, None);
    assert!(engine.typing(VIEW));
    let checkout = checkout("/work/a");
    engine.open(VIEW, &checkout);
    assert!(!engine.typing(VIEW));
    assert_eq!(focused(&engine), None);
}

/// Rows with a field each, in a form of no item of its own or `about` one.
fn fields_in_rows(about: Option<&str>) -> DeclaredExtension {
    let field = n(NodeName::Field)
        .arg("{name}")
        .literal("id", json!("note"));
    let form = n(NodeName::Form).literal("action", json!("say"));
    let form = match about {
        Some(item) => form.prop("item", item),
        None => form,
    };
    only(vec![
        n(NodeName::Stack)
            .each("rows")
            .child(form.child(field))
            .item(),
    ])
}

/// What is typed in the first row's field, and whether it still is, once
/// `after` is shown in the place of `before`.
fn typed_across(about: Option<&str>, before: &Value, after: &Value) -> (bool, String) {
    let rows = |rows: &Value| Ok(json!({ "rows": rows }));
    let mut engine = fields_in_rows(about);
    engine.set_data(super::tests::SOURCE, rows(before));
    let field = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE, None);
    type_text(&mut engine, "a");
    engine.set_data(super::tests::SOURCE, rows(after));
    type_text(&mut engine, "b");
    let held = engine.ui(VIEW).unwrap()["note"].clone();
    (engine.typing(VIEW), held)
}

/// A field is where its text is kept: what else its row says may change
/// under what is typed, and the row may move, with an `id` or without.
#[test]
fn a_field_is_typed_into_while_it_is_drawn_whatever_else_its_row_says() {
    let kept = (true, "ab".to_owned());
    for (before, after) in [
        (json!([{ "name": "a" }]), json!([{ "name": "b" }])),
        (
            json!([{ "name": "a" }, { "name": "z" }]),
            json!([{ "name": "b" }, { "name": "z" }]),
        ),
        (
            json!([{ "name": "a" }, { "name": "z" }]),
            json!([{ "name": "a" }]),
        ),
        (
            json!([{ "id": "x", "name": "a" }]),
            json!([{ "id": "x", "name": "b" }]),
        ),
        (
            json!([{ "id": "x", "name": "a" }]),
            json!([{ "id": "y", "name": "b" }, { "id": "x", "name": "a" }]),
        ),
    ] {
        let after_it = typed_across(None, &before, &after);
        assert_eq!(after_it, kept, "{before} {after}");
    }
    let of = |id: &str| json!([{ "id": id, "name": "a" }]);
    let (typing, held) = typed_across(None, &of("x"), &of("y"));
    assert!(!typing && held == "a", "another row's");
}

/// What is typed in a form about an item is for that item, known by its
/// `id`, or by all it holds when it has none. With another in its place the
/// typing is over.
#[test]
fn a_form_about_another_item_ends_the_typing_in_it() {
    let of = |id: Option<&str>, pr: &str| {
        let mut about = json!({ "pr": pr });
        if let Some(id) = id {
            about["id"] = json!(id);
        }
        json!([{ "name": "a", "about": about }])
    };
    for (before, after, still) in [
        (of(None, "one"), of(None, "one"), true),
        (of(None, "one"), of(None, "two"), false),
        (of(Some("x"), "one"), of(Some("x"), "two"), true),
        (of(Some("x"), "one"), of(Some("y"), "one"), false),
    ] {
        let (typing, held) = typed_across(Some("{about}"), &before, &after);
        let expected = if still { "ab" } else { "a" };
        assert_eq!((typing, held.as_str()), (still, expected), "{after}");
    }
}

/// A form's button is the same one as long as its fields are the same:
/// while the item is, whatever else the row around it says.
#[test]
fn a_forms_button_and_its_field_part_with_it_together() {
    let shown = |name: &str, about: &str| {
        Ok(json!({ "rows": [{ "name": name, "about": { "pr": about } }] }))
    };
    for (name, about, same) in [("b", "one", true), ("a", "two", false)] {
        let mut engine = fields_in_rows(Some("{about}"));
        engine.set_data(super::tests::SOURCE, shown("a", "one"));
        walked(&mut engine, &[Command::FocusNext, Command::FocusNext]);
        let on_the_button = |engine: &DeclaredExtension| {
            let button = node_of(engine, is_form, 0);
            matches!(button.kind, view::NodeKind::Form { focused: true, .. })
        };
        assert!(on_the_button(&engine));
        engine.set_data(super::tests::SOURCE, shown(name, about));
        assert_eq!(on_the_button(&engine), same, "{name}, {about}");

        let mut engine = fields_in_rows(Some("{about}"));
        engine.set_data(super::tests::SOURCE, shown("a", "one"));
        let field = node_of(&engine, is_field, 0);
        engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE, None);
        engine.set_data(super::tests::SOURCE, shown(name, about));
        assert_eq!(engine.typing(VIEW), same, "{name}, {about}");
    }
}

/// What is typed in a form is typed to be sent by it: with another action
/// it is another form, and nothing more goes into it.
#[test]
fn a_form_that_sends_to_another_action_ends_the_typing_in_it() {
    let under_a_row = |tree: Result<Value, String>| {
        let mut tree = tree?;
        let row = json!({ "type": "Text", "args": ["a row"] });
        let children = tree["children"].as_array_mut().unwrap();
        children.insert(0, row);
        Ok(tree)
    };
    let mut compiled = extension(compiled_view(
        vec![n(NodeName::Text).arg("a view").item()],
        Vec::new(),
        Vec::new(),
    ));
    compiled.manifest.sources[0].output = uze_contract::Output::View;
    for action in ["say", "shout"] {
        let copies = Does::Clipboard(action.to_owned());
        let action = ActionDecl::new(action, action, VIEW, copies);
        compiled.manifest.actions.push(action);
    }
    let mut engine = DeclaredExtension::new(compiled, "en");
    let shown = |action: &str, word: &str| {
        let field = json!({ "type": "Field", "args": [word], "props": { "id": "said" } });
        let form = json!({ "type": "Form", "props": { "action": action }, "children": [field] });
        Ok(json!({ "type": "Stack", "children": [form] }))
    };
    engine.set_data(super::tests::SOURCE, shown("say", "one"));
    let field = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE, None);
    engine.set_data(super::tests::SOURCE, shown("say", "two"));
    assert!(engine.typing(VIEW), "the same form");
    engine.set_data(super::tests::SOURCE, under_a_row(shown("say", "two")));
    assert!(engine.typing(VIEW), "the same form, lower");
    engine.set_data(super::tests::SOURCE, shown("shout", "two"));
    assert!(!engine.typing(VIEW));
}

fn brings(engine: &DeclaredExtension) -> bool {
    match engine.view(VIEW, SPACE).unwrap().content {
        view::Content::Tree { sight, .. } => sight.is_some_and(|sight| sight.bring),
        _ => false,
    }
}

/// The hint bar names the controls' keys only while there is one to move to.
#[test]
fn a_frame_that_left_no_control_a_target_asks_for_another() {
    let engine = inputs(Vec::new());
    frame(&engine, |_| Some(true));
    assert!(engine.drew(VIEW, &[]));
    assert!(!engine.drew(VIEW, &[]));
}

/// A press on what shows of a field cut at an edge opens it where its caret
/// is seen.
#[test]
fn a_press_on_a_field_asks_for_it_in_sight() {
    let mut engine = inputs(Vec::new());
    let comment = node_of(&engine, is_field, 1);
    frame(&engine, |_| Some(true));
    assert!(!brings(&engine));
    engine.hit(VIEW, act(comment.id, NodeAct::Edit), SPACE, None);
    assert!(brings(&engine));
}

/// Enter in a field sends the form the person sees: one out of sight, or not
/// drawn yet, is not it.
#[test]
fn enter_in_a_field_sends_no_form_the_frame_did_not_show() {
    let typing = || {
        let mut engine = inputs(vec![script("comment", &["form.*"])]);
        let comment = node_of(&engine, is_field, 1);
        engine.hit(VIEW, act(comment.id, NodeAct::Edit), SPACE, None);
        engine
    };
    let asked = |engine: &mut DeclaredExtension| run_jobs(engine, answered(Value::Null)).0.len();
    let but_the_form = |node: &view::Node| Some(!is_form(&node.kind));
    let mut engine = typing();
    frame(&engine, but_the_form);
    engine.command(VIEW, Command::Newline, SPACE, None);
    assert_eq!(asked(&mut engine), 0, "only brought into sight");
    assert_eq!(focused(&engine).as_deref(), Some("comment"));
    engine.command(VIEW, Command::Activate, SPACE, None);
    assert_eq!(asked(&mut engine), 1, "once it is seen");

    let mut engine = typing();
    engine.command(VIEW, Command::Newline, SPACE, None);
    assert_eq!(asked(&mut engine), 0, "no frame showed the typing");
    assert!(engine.typing(VIEW));

    let mut engine = typing();
    frame(&engine, |node| Some(!is_field(&node.kind)));
    let hidden = view::ContentRows {
        chosen_hidden: true,
        ..Default::default()
    };
    engine.measured(VIEW, hidden);
    engine.command(VIEW, Command::Newline, SPACE, None);
    assert_eq!(asked(&mut engine), 0, "its text is out of sight");
    assert!(brings(&engine) && engine.typing(VIEW));

    let mut engine = typing();
    frame(&engine, |node| (!is_form(&node.kind)).then_some(true));
    engine.command(VIEW, Command::Newline, SPACE, None);
    assert_eq!(asked(&mut engine), 0, "no room for its button");
}

/// The Enter on its way for a control that went is for nothing else; any
/// other key says the person has seen it go.
#[test]
fn any_other_key_ends_the_wait_for_an_enter_meant_for_what_went() {
    for other in [None, Some(())] {
        let mut engine = only(vec![
            n(NodeName::List)
                .literal("id", json!("rows"))
                .literal("action", json!("open"))
                .each("rows")
                .child(n(NodeName::Text).arg("{name}"))
                .item(),
            n(NodeName::Button)
                .arg("Go")
                .literal("action", json!("go"))
                .when("there")
                .item(),
        ]);
        let data = |there: bool| Ok(json!({ "rows": [{ "name": "a" }], "there": there }));
        engine.set_data(super::tests::SOURCE, data(true));
        walked(&mut engine, &[Command::SelectNext, Command::FocusNext]);
        assert_eq!(focused(&engine).as_deref(), Some("go"));
        engine.set_data(super::tests::SOURCE, data(false));
        tree(&engine);
        if other.is_some() {
            Extension::another_key(&mut engine, VIEW);
        }
        engine.command(VIEW, Command::Activate, SPACE, None);
        assert_eq!(pressed(&engine).len(), usize::from(other.is_some()));
        if other.is_none() {
            engine.command(VIEW, Command::Activate, SPACE, None);
            assert_eq!(pressed(&engine).len(), 1, "one Enter, no more");
        }
    }
}

/// Naming the controls of a view reads each item once, however many
/// controls it holds and however deep they stand.
#[test]
fn naming_the_controls_reads_each_item_once() {
    let button = || {
        n(NodeName::Button)
            .arg("{name}")
            .literal("action", json!("go"))
            .prop("item", "{.}")
    };
    let row = n(NodeName::Row)
        .each("rows")
        .child(button())
        .child(button());
    let mut engine = only(vec![n(NodeName::Stack).each("groups").child(row).item()]);
    let rows: Vec<Value> = (0..200).map(|row| json!({ "name": row })).collect();
    let data = json!({ "groups": [{ "rows": rows }] });
    let size = data.to_string().len();
    engine.set_data(super::tests::SOURCE, Ok(data));
    super::bind::DIGESTED.with(|digested| digested.set(0));
    tree(&engine);
    let read = super::bind::DIGESTED.with(std::cell::Cell::get);
    assert!(read > 0 && read <= size * 2, "{read} of {size}");
}
