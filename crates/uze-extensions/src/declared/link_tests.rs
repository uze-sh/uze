//! A page opened from a view: by a link or by an `open-url` action, only
//! from a press, and only of the sites the host handed over.

use std::time::Instant;

use serde_json::{Value, json};
use uze_contract::{ActionDecl, AddressRefused, Does, Envelope, Item, NodeName, WebAddress};

use super::source_tests::{Answering, checkout};
use super::tests::{SOURCE, SPACE, VIEW, act, compiled_view, extension, n, nodes, tree};
use super::*;
use crate::contract::Gesture;
use crate::view::{self, NodeKind};

const SITE: &str = "gitlab.com";

fn a_press() -> Option<Gesture> {
    Some(Gesture::of_a_press())
}

fn sites() -> BTreeSet<String> {
    BTreeSet::from([SITE.to_owned()])
}

fn address(path: &str) -> String {
    format!("https://{SITE}{path}")
}

/// A view of `items` over `data`, declaring `actions`, its site allowed.
fn opening(items: Vec<Item>, actions: Vec<ActionDecl>, data: Value) -> DeclaredExtension {
    let mut compiled = extension(compiled_view(items, Vec::new(), Vec::new()));
    compiled.manifest.actions = actions;
    let mut engine = DeclaredExtension::new(compiled, "en");
    engine.allow_sites(sites());
    engine.open(VIEW, &checkout("/work/a"));
    engine.set_data(SOURCE, Ok(data));
    engine
}

fn open_url(template: &str) -> ActionDecl {
    ActionDecl::new("go", "Go", VIEW, Does::OpenUrl(template.to_owned()))
}

fn link(words: &str) -> super::tests::N {
    n(NodeName::Text).arg(words).prop("href", "{url}")
}

fn opened(outcome: &Outcome) -> Option<&str> {
    match outcome {
        Outcome::OpenUrl(opening) => Some(opening.address().as_str()),
        _ => None,
    }
}

/// Each `Text` of the view, and the address of the one that is a link.
fn links(engine: &DeclaredExtension) -> Vec<(String, Option<String>)> {
    nodes(&tree(engine))
        .into_iter()
        .filter_map(|node| match &node.kind {
            NodeKind::Text { spans, link, .. } => Some((
                spans[0].text.clone(),
                link.as_ref().map(|link| link.address.as_str().to_owned()),
            )),
            _ => None,
        })
        .collect()
}

fn focused_link(engine: &DeclaredExtension) -> Option<String> {
    let root = tree(engine);
    nodes(&root).into_iter().find_map(|node| match &node.kind {
        NodeKind::Text {
            link: Some(link), ..
        } if link.focused => Some(link.address.as_str().to_owned()),
        _ => None,
    })
}

fn node(engine: &DeclaredExtension, is: impl Fn(&NodeKind) -> bool, nth: usize) -> view::Node {
    nodes(&tree(engine))
        .into_iter()
        .filter(|node| is(&node.kind))
        .nth(nth)
        .cloned()
        .expect("the view draws it")
}

fn is_link(kind: &NodeKind) -> bool {
    matches!(kind, NodeKind::Text { link: Some(_), .. })
}

fn is_button(kind: &NodeKind) -> bool {
    matches!(kind, NodeKind::Button { .. })
}

fn is_list(kind: &NodeKind) -> bool {
    matches!(kind, NodeKind::List { .. })
}

/// A list whose rows, and a button in each, run `go` on the row.
fn rows_and_buttons() -> Vec<Item> {
    vec![
        n(NodeName::List)
            .each("rows")
            .literal("action", json!("go"))
            .child(
                n(NodeName::Button)
                    .arg("{name}")
                    .literal("action", json!("go"))
                    .prop("item", "{.}"),
            )
            .item(),
    ]
}

fn rows() -> Value {
    json!({ "rows": [
        { "name": "one", "path": "/a/1", "url": address("/a/1") },
        { "name": "two", "path": "/a/2", "url": address("/a/2") },
    ] })
}

#[test]
fn an_open_url_opens_the_address_it_resolved() {
    for template in ["https://gitlab.com{path}", "{url}"] {
        let fresh = || opening(rows_and_buttons(), vec![open_url(template)], rows());

        let mut engine = fresh();
        let button = node(&engine, is_button, 1).id;
        let pressed = act(button, NodeAct::Press);
        let outcome = engine.hit(VIEW, pressed, SPACE, a_press());
        assert_eq!(opened(&outcome), Some(address("/a/2").as_str()));
        assert_eq!(
            engine.hit(VIEW, pressed, SPACE, None),
            Outcome::Stay,
            "the same target with no press behind it"
        );
        let recorded = engine.recorded()[0].opens.as_ref();
        assert_eq!(
            recorded.map(WebAddress::as_str),
            Some(address("/a/2").as_str())
        );

        let mut engine = fresh();
        let list = node(&engine, is_list, 0).id;
        let outcome = engine.hit(VIEW, act(list, NodeAct::Row(1)), SPACE, a_press());
        assert_eq!(opened(&outcome), Some(address("/a/2").as_str()), "a row");
        let outcome = engine.command(VIEW, Command::Activate, SPACE, a_press());
        assert_eq!(opened(&outcome), Some(address("/a/2").as_str()), "Enter");
        assert_eq!(
            engine.command(VIEW, Command::Activate, SPACE, None),
            Outcome::Stay
        );
        let outcome = engine.press(VIEW, "go", a_press());
        assert_eq!(opened(&outcome), Some(address("/a/2").as_str()), "its key");
    }
}

#[test]
fn an_open_url_that_asks_first_says_the_whole_address_and_opens_when_accepted() {
    let long = format!("/{}", "a/".repeat(400));
    let mut asks = open_url("{url}");
    asks.confirm = Some("Open it?".to_owned());
    let mut engine = opening(
        rows_and_buttons(),
        vec![asks],
        json!({ "rows": [{ "name": "one", "url": address(&long) }] }),
    );
    let button = act(node(&engine, is_button, 0).id, NodeAct::Press);
    assert_eq!(
        engine.hit(VIEW, button, SPACE, None),
        Outcome::Stay,
        "no press, no question"
    );
    assert!(engine.pending.is_none());

    assert_eq!(engine.hit(VIEW, button, SPACE, a_press()), Outcome::Stay);
    assert_eq!(
        engine.pending.as_ref().expect("it asks").confirm.body,
        address(&long),
        "every byte of it"
    );
    assert_eq!(
        engine.hit(VIEW, ViewHit::Answer(true), SPACE, None),
        Outcome::Stay
    );
    engine.hit(VIEW, button, SPACE, a_press());
    let accepted = engine.hit(VIEW, ViewHit::Answer(true), SPACE, a_press());
    assert_eq!(opened(&accepted), Some(address(&long).as_str()));
}

#[test]
fn an_address_that_is_refused_opens_nothing_and_says_why() {
    let refused = [
        (
            format!("https://{SITE}/{}", "a".repeat(5_000)),
            AddressRefused::TooLong,
        ),
        (address("/a b"), AddressRefused::Space),
        (address("/a\u{200b}"), AddressRefused::Invisible),
        (address("/a\\b"), AddressRefused::Backslash),
        ("http://gitlab.com/a".to_owned(), AddressRefused::NotHttps),
        (
            "https://me@gitlab.com/a".to_owned(),
            AddressRefused::Credentials,
        ),
        ("https://gitlab.com:8443/a".to_owned(), AddressRefused::Port),
        (
            "https://intranet/a".to_owned(),
            AddressRefused::Host("intranet".to_owned()),
        ),
        (
            "https://github.com/a".to_owned(),
            AddressRefused::NotAllowed("github.com".to_owned()),
        ),
    ];
    for (url, why) in refused {
        let mut engine = opening(
            rows_and_buttons(),
            vec![open_url("{url}")],
            json!({ "rows": [{ "name": "one", "url": url }] }),
        );
        assert!(engine.pages(VIEW).is_empty(), "{why:?} is named nowhere");
        let button = act(node(&engine, is_button, 0).id, NodeAct::Press);
        let outcome = engine.hit(VIEW, button, SPACE, a_press());
        let Outcome::Failed { title, detail } = &outcome else {
            panic!("{why:?}: {outcome:?}");
        };
        assert_eq!(title, "Go did not run");
        assert_eq!(*detail, why.to_string());
    }
}

/// What a field holds is never cut into an address that opens: a field
/// stops taking text, and what it holds is judged whole.
#[test]
fn a_page_named_by_a_form_is_judged_on_all_that_was_typed() {
    let mut search = open_url("https://gitlab.com/search?q={form.words}");
    search.with = vec!["form.words".to_owned()];
    let items = vec![
        n(NodeName::Form)
            .literal("action", json!("go"))
            .prop("submit", "Search")
            .child(
                n(NodeName::Field)
                    .arg("Words")
                    .literal("id", json!("words")),
            )
            .item(),
    ];
    let mut engine = opening(items, vec![search], json!({}));
    tree(&engine);
    engine.command(VIEW, Command::FocusNext, SPACE, None);
    tree(&engine);
    engine.command(VIEW, Command::Activate, SPACE, None);
    for typed in "ab".chars() {
        tree(&engine);
        engine.command(VIEW, Command::Type(typed), SPACE, None);
    }
    tree(&engine);
    assert_eq!(
        engine.pages(VIEW)[0].address.as_str(),
        address("/search?q=ab")
    );
    let sent = engine.command(VIEW, Command::Activate, SPACE, a_press());
    assert_eq!(opened(&sent), Some(address("/search?q=ab").as_str()));

    engine.set_ui(VIEW, "words".to_owned(), "a".repeat(5_000));
    tree(&engine);
    let form = node(&engine, |kind| matches!(kind, NodeKind::Form { .. }), 0).id;
    let sent = engine.hit(VIEW, act(form, NodeAct::Press), SPACE, a_press());
    assert!(
        matches!(&sent, Outcome::Failed { detail, .. } if *detail == AddressRefused::TooLong.to_string()),
        "{sent:?}"
    );
}

/// Whatever answers: a source, an action's script and its second step, an
/// agent, the clock.
#[test]
fn no_answer_opens_an_address() {
    let url = address("/a");
    let envelope: Envelope = serde_json::from_value(json!({
        "data": {
            "url": url, "href": url, "open": url, "open-url": url, "open_url": url,
            "rows": [{ "name": "one", "url": url }],
        },
        "toast": url,
        "notice": url,
    }))
    .expect("an envelope");
    // Every member an answer has: one more has to be looked at here.
    let Envelope {
        data: _,
        refresh: _,
        toast: _,
        notice: _,
        store: _,
        notify: _,
        sound: _,
        timer: _,
    } = &envelope;
    let answer = Answer::Answered {
        envelope,
        trace: Vec::new(),
    };
    let script = ActionDecl::new(
        "go",
        "Go",
        VIEW,
        Does::Call {
            function: "go".to_owned(),
            file: Some("go.uze".to_owned()),
        },
    );
    let mut items = rows_and_buttons();
    items.push(link("a link").item());
    let mut engine = opening(items, vec![script], json!({}));
    engine.asked.clear();
    let mut outcomes = Vec::new();
    let mut answer_all = |engine: &mut DeclaredExtension| {
        let host = Answering::with(answer.clone());
        for job in engine.jobs() {
            let answer = (job.run)(&host);
            outcomes.push(engine.absorb(answer));
        }
        outcomes.extend(engine.requests());
    };
    answer_all(&mut engine);
    let button = act(node(&engine, is_button, 0).id, NodeAct::Press);
    engine.hit(VIEW, button, SPACE, a_press());
    answer_all(&mut engine);
    engine.agents(&json!([{ "id": "a1", "checkout": "/work/a", "url": url }]));
    engine.agent_events(
        &[crate::contract::AgentHappened {
            event: uze_contract::AgentEvent::TurnFinished,
            agent: "a1".to_owned(),
            harness: "harness".to_owned(),
            checkout: "/work/a".into(),
            detail: json!({ "url": url, "open-url": url }),
        }],
        Instant::now(),
    );
    engine.pass(&Pass {
        now: Instant::now(),
        visible: &[VIEW.to_owned()],
        happened: &[],
    });
    answer_all(&mut engine);
    assert!(outcomes.len() >= 2, "{outcomes:?}");
    assert!(
        !outcomes
            .iter()
            .any(|outcome| matches!(outcome, Outcome::OpenUrl(_))),
        "{outcomes:?}"
    );
    assert_eq!(engine.recorded().len(), 1, "the one press");
    assert!(
        links(&engine).iter().any(|(_, link)| link.is_some()),
        "an answer draws one all the same"
    );
}

#[test]
fn a_text_with_an_address_is_a_link_and_a_refused_one_is_text() {
    let items = || vec![n(NodeName::List).each("rows").child(link("{name}")).item()];
    let data = json!({ "rows": [
        { "name": "one", "url": address("/1") },
        { "name": "other", "url": "https://github.com/2" },
        { "name": "none" },
        { "name": "four", "url": address("/4") },
    ] });
    let read = |name: &str, address: Option<&str>| (name.to_owned(), address.map(str::to_owned));
    let expected = [
        read("one", Some("https://gitlab.com/1")),
        read("other", None),
        read("none", None),
        read("four", Some("https://gitlab.com/4")),
    ];
    assert_eq!(links(&opening(items(), Vec::new(), data.clone())), expected);

    // A composed tree's addresses are finished text, judged the same.
    let composed = json!({ "type": "Stack", "children": [
        { "type": "Text", "args": ["one"], "props": { "href": address("/1") } },
        { "type": "Text", "args": ["other"], "props": { "href": "https://github.com/2" } },
    ] });
    let drawn = |resident: bool| {
        let mut compiled = extension(compiled_view(Vec::new(), Vec::new(), Vec::new()));
        compiled.manifest.sources[0].output = uze_contract::Output::View;
        if resident {
            compiled.manifest.sources[0].kind =
                uze_contract::SourceKind::Resident("game.uze".to_owned());
        }
        let mut engine = DeclaredExtension::new(compiled, "en");
        engine.allow_sites(sites());
        engine.set_data(SOURCE, Ok(composed.clone()));
        links(&engine)
    };
    assert_eq!(drawn(false), expected[..2]);
    // A resident reads the pointer and the keys itself.
    assert_eq!(drawn(true), [read("one", None), read("other", None)]);
}

#[test]
fn a_link_is_toned_by_its_author_and_secondary_otherwise() {
    let engine = opening(
        vec![
            link("plain").item(),
            link("toned").literal("role", json!("danger")).item(),
            n(NodeName::Text).arg("text").item(),
        ],
        Vec::new(),
        json!({ "url": address("/1") }),
    );
    let roles: Vec<Role> = nodes(&tree(&engine))
        .into_iter()
        .filter_map(|node| match &node.kind {
            NodeKind::Text { spans, .. } => Some(spans[0].role),
            _ => None,
        })
        .collect();
    assert_eq!(roles, [Role::Secondary, Role::Danger, Role::Default]);
}

#[test]
fn no_link_is_bound_before_its_hosts_are_handed_over() {
    let mut compiled = extension(compiled_view(
        vec![link("a link").item()],
        Vec::new(),
        Vec::new(),
    ));
    compiled.manifest.wants = vec![uze_contract::Grant::OpenUrl(SITE.to_owned())];
    compiled.manifest.sources[0].kind = uze_contract::SourceKind::Fixture("rows.json".to_owned());
    let mut engine = DeclaredExtension::new(compiled, "en");
    engine.set_data(SOURCE, Ok(json!({ "url": address("/1") })));
    let is_a_link = |engine: &DeclaredExtension| links(engine)[0].1.is_some();
    assert!(!is_a_link(&engine), "what it wants is not what it may");
    assert!(engine.pages(VIEW).is_empty());
    engine.allow_sites(sites());
    assert!(is_a_link(&engine));
    assert_eq!(engine.pages(VIEW).len(), 1);
    engine.allow_sites(BTreeSet::new());
    assert!(!is_a_link(&engine), "and no longer once it may not");
}

/// Two links in each row, and a button beside them.
fn ring() -> DeclaredExtension {
    let row = n(NodeName::Row)
        .child(n(NodeName::Text).arg("{name}").prop("href", "{url}"))
        .child(
            n(NodeName::Text)
                .arg("its pipeline")
                .prop("href", "{url}/pipelines"),
        )
        .child(
            n(NodeName::Button)
                .arg("Copy")
                .literal("action", json!("copy"))
                .prop("item", "{.}"),
        );
    opening(
        vec![n(NodeName::List).each("rows").child(row).item()],
        vec![ActionDecl::new(
            "copy",
            "Copy",
            VIEW,
            Does::Clipboard("{name}".to_owned()),
        )],
        rows(),
    )
}

#[test]
fn a_link_is_a_stop_of_the_ring_and_enter_presses_it() {
    let mut engine = ring();
    let mut walked = Vec::new();
    tree(&engine);
    for _ in 0..4 {
        engine.command(VIEW, Command::FocusNext, SPACE, None);
        let focused = focused_link(&engine);
        assert_eq!(
            engine
                .page_of_enter(VIEW)
                .map(|page| page.address.as_str().to_owned()),
            focused,
            "what Enter opens is what has the keys"
        );
        let pressed = engine.command(VIEW, Command::Activate, SPACE, a_press());
        assert_eq!(opened(&pressed), focused.as_deref());
        walked.push(focused);
        tree(&engine);
    }
    assert_eq!(
        walked,
        [
            Some(address("/a/1")),
            Some(address("/a/1/pipelines")),
            None,
            Some(address("/a/2")),
        ]
    );
}

#[test]
fn a_click_on_a_link_is_the_links_and_takes_the_keys_to_it() {
    let mut engine = ring();
    let second = node(&engine, is_link, 1).id;
    let outcome = engine.hit(VIEW, act(second, NodeAct::Press), SPACE, a_press());
    assert_eq!(opened(&outcome), Some(address("/a/1/pipelines").as_str()));
    assert_eq!(focused_link(&engine), Some(address("/a/1/pipelines")));
    assert!(
        engine.ui(VIEW).is_none_or(|ui| !ui.contains_key(LAST_LIST)),
        "its row was not chosen"
    );
    assert_eq!(
        engine.hit(VIEW, act(second, NodeAct::Press), SPACE, None),
        Outcome::Stay,
        "no press behind it"
    );
}

#[test]
fn a_link_whose_address_changed_is_another_link() {
    let mut engine = ring();
    // A row known by its `id` is the same row whatever else of it changes.
    let mut rows = rows();
    rows["rows"][0]["id"] = json!("first");
    engine.set_data(SOURCE, Ok(rows.clone()));
    tree(&engine);
    engine.command(VIEW, Command::FocusNext, SPACE, None);
    assert_eq!(focused_link(&engine), Some(address("/a/1")));
    let mut moved = rows;
    moved["rows"][0]["url"] = json!(address("/a/9"));
    engine.set_data(SOURCE, Ok(moved));
    assert_eq!(
        focused_link(&engine),
        None,
        "the one that had the keys went"
    );
    assert_eq!(
        engine.command(VIEW, Command::Activate, SPACE, a_press()),
        Outcome::Stay,
        "an Enter meant for it opens no other"
    );
}

/// What a link is known by stays while it is the same link, whatever comes
/// before it, and is no other's.
#[test]
fn a_link_is_known_by_the_same_name_from_one_frame_to_the_next() {
    let known = |engine: &DeclaredExtension| -> Vec<(String, u64)> {
        nodes(&tree(engine))
            .into_iter()
            .filter_map(|node| match &node.kind {
                NodeKind::Text {
                    link: Some(link), ..
                } => Some((link.address.as_str().to_owned(), link.known_by)),
                _ => None,
            })
            .collect()
    };
    let mut engine = ring();
    let before = known(&engine);
    let distinct: BTreeSet<u64> = before.iter().map(|(_, known_by)| *known_by).collect();
    assert_eq!(distinct.len(), 4, "{before:?}");
    let mut more = rows();
    more["rows"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!({ "name": "new", "url": address("/a/0") }));
    engine.set_data(SOURCE, Ok(more));
    assert_eq!(known(&engine)[2..], before);
}
