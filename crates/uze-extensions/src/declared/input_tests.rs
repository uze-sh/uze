//! What a view takes from the operator: a select stepped, a field typed
//! into and filtering a list, a form sent to an action with the values its
//! `with` reads, and a two-step action whose answer fills a prompt.

use serde_json::{Value, json};
use uze_contract::{ActionDecl, Does, NodeName, Program, PromptText, Then};

use super::source_tests::{Answering, answered, checkout};
use super::tests::{
    SECTION, SPACE, VIEW, act, compiled_view, extension, first, n, nodes, texts, tree,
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
        engine.command(VIEW, Command::Type(character), SPACE);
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
    engine.hit(VIEW, act(select.id, NodeAct::Step { forward: true }), SPACE);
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
    engine.command(VIEW, Command::Activate, SPACE);
    assert_eq!(engine.ui(VIEW).unwrap()["sort"], "new");
    // `‹` steps back, around to the last.
    engine.hit(
        VIEW,
        act(select.id, NodeAct::Step { forward: false }),
        SPACE,
    );
    assert_eq!(engine.ui(VIEW).unwrap()["sort"], "old");
}

/// A press on one of a select's options chooses it outright, and focuses
/// the select; an index it does not have chooses nothing.
#[test]
fn a_select_option_is_chosen_outright() {
    let mut engine = inputs(Vec::new());
    let select = node_of(&engine, is_select, 0);
    engine.hit(VIEW, act(select.id, NodeAct::Choose(1)), SPACE);
    assert_eq!(engine.ui(VIEW).unwrap()["sort"], "old");
    assert!(matches!(
        node_of(&engine, is_select, 0).kind,
        NodeKind::Select {
            focused: true,
            chosen: 1,
            ..
        }
    ));
    engine.hit(VIEW, act(select.id, NodeAct::Choose(9)), SPACE);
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
    commands
        .iter()
        .map(|command| {
            engine.command(VIEW, *command, SPACE);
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
    engine.command(VIEW, Command::Activate, SPACE);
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
    engine.command(VIEW, Command::Activate, SPACE);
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
    engine.command(VIEW, Command::SelectNext, SPACE);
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
    engine.hit(VIEW, act(toggle.id, NodeAct::Toggle), SPACE);
    assert_eq!(focused(&engine).as_deref(), Some("regions"));

    let mut engine = controls(false);
    let button = node_of(&engine, |kind| matches!(kind, NodeKind::Button { .. }), 1);
    engine.hit(VIEW, act(button.id, NodeAct::Press), SPACE);
    assert_eq!(focused(&engine), None);
    engine.command(VIEW, Command::Activate, SPACE);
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
    engine.hit(SECTION, act(id, NodeAct::Toggle), SPACE);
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
    engine.command(VIEW, Command::FocusPrevious, SPACE);
    assert_eq!(footer(&engine), over, "something to press");
    let field = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE);
    assert_eq!(footer(&engine), over[..1], "the arrows are the field's");

    let plain = only(vec![n(NodeName::Text).arg("no control").item()]);
    assert_eq!(footer(&plain), over[..1]);
}

#[test]
fn a_field_takes_text_while_typed_into_and_filters_its_list() {
    let mut engine = inputs(Vec::new());
    assert!(!engine.typing(VIEW));
    let field = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE);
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

    engine.command(VIEW, Command::EraseBack, SPACE);
    engine.command(VIEW, Command::EraseBack, SPACE);
    engine.command(VIEW, Command::EraseBack, SPACE);
    assert!(texts(&tree(&engine)).contains(&"auth".to_owned()));

    // Esc stops typing and leaves the view open; the next Esc closes it.
    assert_eq!(engine.command(VIEW, Command::Close, SPACE), Outcome::Stay);
    assert!(!engine.typing(VIEW));
    assert_eq!(engine.command(VIEW, Command::Close, SPACE), Outcome::Close);
}

#[test]
fn what_is_typed_is_one_line_bounded_and_without_control_characters() {
    let mut engine = inputs(Vec::new());
    let field = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE);
    engine.paste(VIEW, "au\u{1b}[31mth\nsecond line", SPACE);
    assert_eq!(engine.ui(VIEW).unwrap()["query"], "au[31mth");
    engine.paste(VIEW, &"x".repeat(FIELD_MAX * 2), SPACE);
    assert_eq!(engine.ui(VIEW).unwrap()["query"].chars().count(), FIELD_MAX);
}

#[test]
fn a_press_elsewhere_ends_the_typing() {
    let mut engine = inputs(Vec::new());
    let field = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE);
    let select = node_of(&engine, is_select, 0);
    engine.hit(VIEW, act(select.id, NodeAct::Step { forward: true }), SPACE);
    assert!(!engine.typing(VIEW));

    let field = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(field.id, NodeAct::Edit), SPACE);
    assert!(engine.typing(VIEW));
    engine.missed(VIEW, SPACE);
    assert!(!engine.typing(VIEW), "a press on nothing ends it too");
}

#[test]
fn a_form_sends_the_fields_its_action_reads_cleaned() {
    let mut engine = inputs(vec![script("comment", &["form.*", "ui.sort"])]);
    let comment = node_of(&engine, is_field, 1);
    engine.hit(VIEW, act(comment.id, NodeAct::Edit), SPACE);
    type_text(&mut engine, "looks good");
    // Enter in a form's field sends the form.
    let sent = engine.command(VIEW, Command::Newline, SPACE);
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
    engine.press(VIEW, "comment");
    assert!(run_jobs(&mut engine, answered(Value::Null)).0.is_empty());

    let form = node_of(&engine, is_form, 0);
    engine.hit(VIEW, act(form.id, NodeAct::Press), SPACE);
    let (asked, _) = run_jobs(&mut engine, answered(Value::Null));
    assert_eq!(asked[0].input["form"]["tone"], "kind");
}

#[test]
fn a_form_sends_only_what_its_action_names() {
    let mut engine = inputs(vec![script("comment", &["form.tone"])]);
    let form = node_of(&engine, is_form, 0);
    engine.hit(VIEW, act(form.id, NodeAct::Press), SPACE);
    let (asked, _) = run_jobs(&mut engine, answered(Value::Null));
    assert_eq!(
        asked[0].input,
        json!({ "item": null, "form": { "tone": "kind" } })
    );

    // An action that reads none of the form is not run, and says why.
    let mut engine = inputs(vec![script("comment", &[])]);
    let form = node_of(&engine, is_form, 0);
    let said = engine.hit(VIEW, act(form.id, NodeAct::Press), SPACE);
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
    let ran = engine.press(VIEW, "review");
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
    engine.press(VIEW, "review");
    let (_, outcomes) = run_jobs(&mut engine, answered(json!({})));
    assert!(
        matches!(&outcomes[0], Outcome::Failed { detail, .. } if detail.contains("nothing to say")),
        "{outcomes:?}"
    );
}

#[test]
fn a_failed_first_step_sends_no_prompt() {
    let mut engine = two_step("Review {answer.file}");
    engine.press(VIEW, "review");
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
    );
    assert_eq!(engine.ui(VIEW).unwrap()["size"], "l");
}

#[test]
fn tab_while_typing_types_into_the_next_field_and_back() {
    let field = |id: &str| n(NodeName::Field).arg(id).literal("id", json!(id)).item();
    let mut engine = only(vec![field("first"), field("second")]);
    let first = node_of(&engine, is_field, 0);
    engine.hit(VIEW, act(first.id, NodeAct::Edit), SPACE);
    engine.command(VIEW, Command::FocusNext, SPACE);
    assert!(engine.typing(VIEW), "still typing");
    type_text(&mut engine, "x");
    assert_eq!(engine.ui(VIEW).unwrap().get("first"), None);
    assert_eq!(engine.ui(VIEW).unwrap()["second"], "x");

    engine.command(VIEW, Command::FocusPrevious, SPACE);
    assert!(engine.typing(VIEW), "and back, still typing");
    type_text(&mut engine, "y");
    assert_eq!(engine.ui(VIEW).unwrap()["first"], "y");
    assert_eq!(engine.ui(VIEW).unwrap()["second"], "x");
}

#[test]
fn enter_on_a_focused_form_sends_it() {
    let mut engine = inputs(vec![script("comment", &["form.*"])]);
    engine.command(VIEW, Command::FocusPrevious, SPACE);
    assert!(matches!(
        node_of(&engine, is_form, 0).kind,
        NodeKind::Form { focused: true, .. }
    ));
    let sent = engine.command(VIEW, Command::Activate, SPACE);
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
    engine.command(VIEW, Command::FocusNext, SPACE);
    engine.command(VIEW, Command::SelectNext, SPACE);
    assert!(matches!(
        node_of(&engine, is_field, 0).kind,
        NodeKind::Field { focused: false, .. }
    ));
    engine.command(VIEW, Command::SelectNext, SPACE);
    engine.command(VIEW, Command::Activate, SPACE);
    assert_eq!(opened(&engine), [json!("billing")]);
    assert!(
        !engine.typing(VIEW),
        "the filter was not taken to type into"
    );

    engine.command(VIEW, Command::FocusNext, SPACE);
    let list = node_of(&engine, |kind| matches!(kind, NodeKind::List { .. }), 0);
    engine.hit(VIEW, act(list.id, NodeAct::Row(0)), SPACE);
    engine.command(VIEW, Command::Activate, SPACE);
    assert_eq!(
        opened(&engine),
        [json!("billing"), json!("auth"), json!("auth")],
        "the click, then Enter on the row it chose"
    );

    // Focused again, the field is what Enter acts on.
    engine.command(VIEW, Command::FocusNext, SPACE);
    engine.command(VIEW, Command::Activate, SPACE);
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
        engine.command(VIEW, Command::NextView, SPACE);
        assert_eq!(chosen(&engine, "head").as_deref(), Some("b"));
        assert_eq!(chosen(&engine, "body"), None);
        engine.command(VIEW, Command::PreviousView, SPACE);
        assert_eq!(chosen(&engine, "head").as_deref(), Some("a"));
    }
    let mut engine = headed(Vec::new(), body());
    engine.set_data(super::tests::SOURCE, Ok(json!({})));
    engine.command(VIEW, Command::NextView, SPACE);
    assert_eq!(chosen(&engine, "body").as_deref(), Some("b"));
}
