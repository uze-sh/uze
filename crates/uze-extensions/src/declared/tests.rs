//! The binder against compiled views built by hand, one rule at a time.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use uze_contract::binding::{binding_of, parse_text};
use uze_contract::compiled::{Lookup, Node, Span as SourceSpan};
use uze_contract::{
    Binding, CompiledExtension, CompiledView, Condition, EXPANSION_MAX, Fill, Identity, Item,
    Manifest, NodeName, Path, Region, Slot, SourceDecl, SourceKind, SurfaceDecl,
};

use super::*;
use crate::view::{self, Header, Heading, NodeKind};

pub(super) const VIEW: &str = "board";
pub(super) const SECTION: &str = "band";
pub(super) const SOURCE: &str = "board";

/// A compiled node, built the way the decoder would hand it over.
pub(super) struct N(Node);

pub(super) fn n(name: NodeName) -> N {
    N(Node {
        name,
        args: Vec::new(),
        props: BTreeMap::new(),
        each: None,
        condition: None,
        children: Vec::new(),
        span: SourceSpan::default(),
    })
}

fn bound(source: &str) -> Binding {
    binding_of(parse_text(source).expect("a view's text parses"))
}

fn path(source: &str) -> Path {
    Path::parse(source).expect("a reference parses")
}

impl N {
    pub fn arg(mut self, source: &str) -> Self {
        self.0.args.push(bound(source));
        self
    }

    pub fn prop(mut self, name: &str, source: &str) -> Self {
        self.0.props.insert(name.to_owned(), bound(source));
        self
    }

    pub fn literal(mut self, name: &str, value: Value) -> Self {
        self.0
            .props
            .insert(name.to_owned(), Binding::Literal(value));
        self
    }

    pub fn each(mut self, list: &str) -> Self {
        self.0.each = Some(path(list));
        self
    }

    pub fn when(mut self, field: &str) -> Self {
        self.0.condition = Some(Condition::When(path(field)));
        self
    }

    pub fn unless(mut self, field: &str) -> Self {
        self.0.condition = Some(Condition::Unless(path(field)));
        self
    }

    pub fn show(mut self, id: &str, value: &str) -> Self {
        self.0.condition = Some(Condition::Show {
            id: id.to_owned(),
            value: value.to_owned(),
        });
        self
    }

    pub fn show_any(mut self, pairs: &[(&str, &str)]) -> Self {
        let pairs = pairs
            .iter()
            .map(|(id, value)| ((*id).to_owned(), (*value).to_owned()))
            .collect();
        self.0.condition = Some(Condition::ShowAny(pairs));
        self
    }

    pub fn child(mut self, child: N) -> Self {
        self.0.children.push(child.item());
        self
    }

    pub fn uses(mut self, template: &str) -> Self {
        self.0.children.push(Item::Use {
            template: template.to_owned(),
            span: SourceSpan::default(),
        });
        self
    }

    pub fn item(self) -> Item {
        Item::Node(self.0)
    }
}

pub(super) fn lookup(
    name: &str,
    locale: Option<&str>,
    default: Option<&str>,
    entries: &[(&str, &str)],
) -> Lookup {
    Lookup {
        name: name.to_owned(),
        locale: locale.map(str::to_owned),
        default: default.map(str::to_owned),
        entries: entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect(),
    }
}

pub(super) fn compiled_view(
    items: Vec<Item>,
    templates: Vec<(&str, Vec<Item>)>,
    lookups: Vec<Lookup>,
) -> CompiledView {
    CompiledView {
        file: "board.uze".to_owned(),
        items,
        regions: BTreeMap::new(),
        templates: templates
            .into_iter()
            .map(|(name, items)| (name.to_owned(), items))
            .collect(),
        lookups,
    }
}

/// One extension with the view on a `view` surface and a `section`.
pub(super) fn extension(view: CompiledView) -> CompiledExtension {
    let surface = |id: &str, slot| SurfaceDecl {
        band: None,
        bar: None,
        drawer: None,
        id: id.to_owned(),
        slot,
        view: "board.uze".to_owned(),
        source: SOURCE.to_owned(),
        title: Some("GSD".to_owned()),
        applies_when: None,
    };
    CompiledExtension {
        identity: Identity {
            marketplace: "market".to_owned(),
            id: "gsd-band".to_owned(),
        },
        manifest: Manifest {
            protocol: uze_contract::PROTOCOL,
            id: "gsd-band".to_owned(),
            name: "GSD band".to_owned(),
            description: String::new(),
            surfaces: vec![surface(VIEW, Slot::View), surface(SECTION, Slot::Section)],
            needs: Vec::new(),
            wants: Vec::new(),
            sources: vec![SourceDecl::new(
                SOURCE,
                SourceKind::Fixture("fixtures/board.json".to_owned()),
            )],
            actions: Vec::new(),
            exec: Vec::new(),
            preferences: Vec::new(),
            sprites: Vec::new(),
            icons: Vec::new(),
            mcp: Vec::new(),
        },
        views: BTreeMap::from([("board.uze".to_owned(), view)]),
    }
}

pub(super) fn hosted(items: Vec<Item>, data: Value) -> DeclaredExtension {
    hosted_view(compiled_view(items, Vec::new(), Vec::new()), data, "pt")
}

pub(super) fn hosted_view(view: CompiledView, data: Value, locale: &str) -> DeclaredExtension {
    let mut extension = DeclaredExtension::new(extension(view), locale);
    extension.set_data(SOURCE, Ok(data));
    extension
}

pub(super) const SPACE: Size = Size {
    width: 100,
    height: 30,
};

/// A frame of the view, drawn by a host with room for all of it.
pub(super) fn tree(extension: &DeclaredExtension) -> view::Node {
    let drawn = |_: &view::Node| Some(true);
    frame(extension, drawn)
}

/// A frame in which each control is in sight, scrolled out of it, or has no
/// room, as `drawn` says.
pub(super) fn frame(
    extension: &DeclaredExtension,
    drawn: impl Fn(&view::Node) -> Option<bool>,
) -> view::Node {
    let root = match extension.view(VIEW, SPACE).expect("a view surface").content {
        Content::Tree { root, .. } => root,
        other => panic!("not a tree: {other:?}"),
    };
    let controls: Vec<view::ControlDrawn> = nodes(&root)
        .into_iter()
        .filter(|node| {
            matches!(
                node.kind,
                NodeKind::Button { .. }
                    | NodeKind::Toggle { .. }
                    | NodeKind::Select { .. }
                    | NodeKind::Field { .. }
                    | NodeKind::Form { .. }
                    | NodeKind::Text { link: Some(_), .. }
            )
        })
        .filter_map(|node| {
            let in_sight = drawn(node)?;
            Some(view::ControlDrawn {
                node: node.id,
                in_sight,
            })
        })
        .collect();
    extension.controls_drawn(VIEW, &controls);
    root
}

/// Every node, depth first.
pub(super) fn nodes(root: &view::Node) -> Vec<&view::Node> {
    let mut out = vec![root];
    for child in &root.children {
        out.extend(nodes(child));
    }
    out
}

/// The text of every `Text`, in the order drawn.
pub(super) fn texts(root: &view::Node) -> Vec<String> {
    nodes(root)
        .into_iter()
        .filter_map(|node| match &node.kind {
            NodeKind::Text { spans, .. } => {
                Some(spans.iter().map(|span| span.text.as_str()).collect())
            }
            _ => None,
        })
        .collect()
}

pub(super) fn first(root: &view::Node, kind: fn(&NodeKind) -> bool) -> view::Node {
    nodes(root)
        .into_iter()
        .find(|node| kind(&node.kind))
        .cloned()
        .expect("the tree holds a node of that kind")
}

pub(super) fn act(node: usize, act: NodeAct) -> ViewHit {
    ViewHit::Node { node, act }
}

#[test]
fn a_lone_reference_keeps_its_type_and_mixed_text_is_a_string() {
    let extension = hosted(
        vec![
            n(NodeName::Progress)
                .child(
                    n(NodeName::Segment)
                        .prop("weight", "{plans}")
                        .prop("ratio", "{ratio}"),
                )
                .item(),
            n(NodeName::Text).arg("{plans} planos").item(),
            n(NodeName::Pips)
                .prop("done", "{done}")
                .prop("total", "{plans}")
                .item(),
        ],
        json!({ "plans": 19, "ratio": 0.89, "done": "17" }),
    );
    let root = tree(&extension);
    let progress = first(&root, |kind| matches!(kind, NodeKind::Progress { .. }));
    assert_eq!(
        progress.kind,
        NodeKind::Progress {
            line: false,
            segments: vec![view::Segment {
                weight: 19,
                filled: 890,
                role: Role::Default
            }]
        }
    );
    assert_eq!(texts(&root), ["19 planos"]);
    let pips = first(&root, |kind| matches!(kind, NodeKind::Pips { .. }));
    assert_eq!(
        pips.kind,
        NodeKind::Pips {
            done: 17,
            total: 19
        }
    );
}

#[test]
fn mixed_text_interpolates_scalars_only() {
    let extension = hosted(
        vec![
            n(NodeName::Text)
                .arg("[{list}|{object}|{flag}|{none}|{gone}]")
                .item(),
        ],
        json!({ "list": [1, 2], "object": { "a": 1 }, "flag": true, "none": null }),
    );
    assert_eq!(texts(&tree(&extension)), ["[||true||]"]);
}

#[test]
fn a_missing_field_bound_whole_hides_its_node_and_says_so() {
    let extension = hosted(
        vec![
            n(NodeName::Text).arg("{gone}").item(),
            n(NodeName::Text).arg("kept {gone}").item(),
        ],
        json!({}),
    );
    assert_eq!(texts(&tree(&extension)), ["kept "]);
    let trace = extension.trace(VIEW).expect("a trace");
    assert_eq!(
        trace.items[0].absent,
        [Absence::Missing {
            field: "gone".into()
        }]
    );
    assert_eq!(trace.items[1].drawn, 1);
}

#[test]
fn when_and_unless_test_presence_only() {
    let items = ["absent", "null", "no", "empty", "zero", "none", "yes"]
        .iter()
        .flat_map(|field| {
            [
                n(NodeName::Text)
                    .arg(&format!("when {field}"))
                    .when(field)
                    .item(),
                n(NodeName::Text)
                    .arg(&format!("unless {field}"))
                    .unless(field)
                    .item(),
            ]
        })
        .collect();
    let extension = hosted(
        items,
        json!({ "null": null, "no": false, "empty": "", "zero": 0, "none": [], "yes": [0] }),
    );
    assert_eq!(
        texts(&tree(&extension)),
        [
            "unless absent",
            "unless null",
            "unless no",
            "unless empty",
            "unless zero",
            "unless none",
            "when yes"
        ]
    );
}

#[test]
fn show_compares_a_ui_value_and_the_first_tab_is_the_default() {
    let items = vec![
        n(NodeName::Tabs)
            .prop("id", "tab")
            .child(n(NodeName::Tab).arg("Fases").prop("value", "phases"))
            .child(n(NodeName::Tab).arg("Log").prop("value", "log"))
            .item(),
        n(NodeName::Text).arg("phases").show("tab", "phases").item(),
        n(NodeName::Text).arg("log").show("tab", "log").item(),
        n(NodeName::Text)
            .arg("either")
            .show_any(&[("tab", "log"), ("tab", "phases")])
            .item(),
        n(NodeName::Text)
            .arg("never")
            .show_any(&[("tab", "other")])
            .item(),
        n(NodeName::Text).arg("{ui.tab}").item(),
    ];
    let mut extension = hosted(items, json!({}));
    let root = tree(&extension);
    assert_eq!(texts(&root), ["phases", "either", "phases"]);
    let tabs = first(&root, |kind| matches!(kind, NodeKind::Tabs { .. }));
    let tab = |label: &str, active| view::Tab {
        label: label.into(),
        active,
    };
    assert_eq!(
        tabs.kind,
        NodeKind::Tabs {
            tabs: vec![tab("fases", true), tab("log", false)]
        }
    );

    assert_eq!(
        extension.hit(VIEW, act(tabs.id, NodeAct::Tab(1)), SPACE, None),
        Outcome::Stay
    );
    assert_eq!(texts(&tree(&extension)), ["log", "either", "log"]);
    let trace = extension.trace(VIEW).expect("a trace");
    assert_eq!(
        trace.items[1].absent,
        [Absence::Show {
            id: "tab".into(),
            value: "phases".into(),
            actual: Some("log".into())
        }]
    );
    assert_eq!(trace.items[4].absent, [Absence::ShowAny]);
}

#[test]
fn a_lookup_follows_the_locale_and_falls_back_to_its_default() {
    let view = |locale: &str| {
        let items = vec![
            n(NodeName::Text)
                .arg("{t::next} {phase}")
                .prop("role", "{tone:e}")
                .item(),
            n(NodeName::Badge)
                .arg("{t::clear}")
                .prop("role", "{tone:other}")
                .item(),
        ];
        let lookups = vec![
            lookup("tone", None, Some("muted"), &[("partial", "warning")]),
            lookup(
                "t",
                Some("pt"),
                None,
                &[("next", "executar fase"), ("clear", "limpar")],
            ),
            lookup(
                "t",
                Some("en"),
                None,
                &[("next", "run phase"), ("clear", "clear")],
            ),
        ];
        let data = json!({ "e": "partial", "other": "unheard-of", "phase": "12" });
        hosted_view(compiled_view(items, Vec::new(), lookups), data, locale)
    };
    let root = tree(&view("pt"));
    let text = first(&root, |kind| matches!(kind, NodeKind::Text { .. }));
    let NodeKind::Text { spans, .. } = &text.kind else {
        unreachable!()
    };
    assert_eq!(spans[0].text, "executar fase 12");
    assert_eq!(spans[0].role, Role::Warning);
    let badge = first(&root, |kind| matches!(kind, NodeKind::Badge { .. }));
    assert_eq!(
        badge.kind,
        NodeKind::Badge {
            text: "limpar".into(),
            role: Role::Muted
        }
    );
    assert_eq!(texts(&tree(&view("en"))), ["run phase 12"]);
    assert_eq!(texts(&tree(&view("fr"))), ["executar fase 12"]);
}

fn nested() -> (Vec<Item>, Vec<(&'static str, Vec<Item>)>) {
    let items = vec![
        n(NodeName::Stack)
            .each("groups")
            .child(n(NodeName::Text).arg("{name}"))
            .child(n(NodeName::Row).each("members").uses("member"))
            .item(),
    ];
    let templates = vec![(
        "member",
        vec![n(NodeName::Text).arg("{^.name}/{name}").item()],
    )];
    (items, templates)
}

#[test]
fn nested_each_and_a_template_reach_the_enclosing_item_with_a_caret() {
    let (items, templates) = nested();
    let data = json!({ "groups": [
        { "name": "a", "members": [{ "name": "x" }, { "name": "y" }] },
        { "name": "b", "members": [{ "name": "z" }] },
    ] });
    let extension = hosted_view(compiled_view(items, templates, Vec::new()), data, "pt");
    assert_eq!(texts(&tree(&extension)), ["a", "a/x", "a/y", "b", "b/z"]);
    let trace = extension.trace(VIEW).expect("a trace");
    assert_eq!(trace.items[0].drawn, 2);
    assert_eq!(trace.items[0].children[1].drawn, 3);
    assert_eq!(
        trace.items[0].children[1].children[0].entry,
        TraceEntry::Use("member".into())
    );
    assert_eq!(trace.templates["member"][0].drawn, 3);
}

#[test]
fn an_expansion_past_the_cap_is_folded_with_a_notice() {
    let (items, templates) = nested();
    let members: Vec<Value> = (0..100).map(|at| json!({ "name": at })).collect();
    let groups: Vec<Value> = (0..100)
        .map(|at| json!({ "name": at, "members": members }))
        .collect();
    let view = compiled_view(items, templates, Vec::new());
    let extension = hosted_view(view, json!({ "groups": groups }), "pt");
    let root = tree(&extension);
    assert!(nodes(&root).len() <= NODE_CAP + 2, "{}", nodes(&root).len());
    let notice = root.children.last().expect("a notice last");
    assert!(
        matches!(&notice.kind, NodeKind::Notice { text, role: Role::Warning } if text.contains("2000")),
        "{notice:?}"
    );
    let trace = extension.trace(VIEW).expect("a trace");
    assert!(trace.folded);
    fn capped(nodes: &[TraceNode]) -> bool {
        nodes
            .iter()
            .any(|node| node.absent.contains(&Absence::CapReached) || capped(&node.children))
    }
    assert!(capped(&trace.items));
}

/// The audit's EXT-1 view, compiled by hand as an older build or another
/// compiler could hand it over: `t0` one `Text`, each `tK` ten uses of
/// the one below, the view one use of `t12`. Ten to the twelfth uses.
fn fan_out(levels: usize) -> CompiledView {
    let mut templates = vec![("t0".to_owned(), vec![n(NodeName::Text).arg("{t}").item()])];
    for level in 1..=levels {
        let below = format!("t{}", level - 1);
        let uses = (0..10)
            .map(|_| Item::Use {
                template: below.clone(),
                span: SourceSpan::default(),
            })
            .collect();
        templates.push((format!("t{level}"), uses));
    }
    let mut view = compiled_view(
        vec![n(NodeName::Row).uses(&format!("t{levels}")).item()],
        Vec::new(),
        Vec::new(),
    );
    view.templates = templates.into_iter().collect();
    view
}

#[test]
fn a_template_fan_out_is_folded_once_the_build_spent_its_budget() {
    let started = std::time::Instant::now();
    let extension = hosted_view(fan_out(12), json!({ "t": "12:00" }), "pt");
    let root = tree(&extension);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "bounded by the budget, not the fan-out: {:?}",
        started.elapsed()
    );
    let notice = root.children.last().expect("a notice last");
    assert!(
        matches!(&notice.kind, NodeKind::Notice { text, role: Role::Warning }
            if text.contains(&format!("expands to more than {EXPANSION_MAX} nodes"))),
        "{notice:?}"
    );
    let trace = extension.trace(VIEW).expect("a trace");
    assert!(trace.folded);
    let walked: u32 = trace
        .templates
        .values()
        .flatten()
        .map(|node| node.reached)
        .sum();
    assert!(
        walked as usize <= EXPANSION_MAX + 2 * 12,
        "the walk stopped at the budget: {walked}"
    );
}

#[test]
fn an_each_over_its_own_parent_list_is_bounded_by_the_budget() {
    // Each row repeats over the list it is a row of: n² without the data
    // growing, which the node cap alone only stops drawing, not walking.
    let items = vec![
        n(NodeName::Stack)
            .each("rows")
            .child(n(NodeName::Text).each("^.rows").arg("{.}").when("missing"))
            .item(),
    ];
    let rows: Vec<Value> = (0..3_000).map(Value::from).collect();
    let started = std::time::Instant::now();
    let extension = hosted(items, json!({ "rows": rows }));
    let root = tree(&extension);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    let notice = root.children.last().expect("a notice last");
    assert!(
        matches!(&notice.kind, NodeKind::Notice { text, .. } if text.contains("expands")),
        "{notice:?}"
    );
}

#[test]
fn the_trace_says_why_each_node_is_absent() {
    let items = vec![
        n(NodeName::Button)
            .arg("go")
            .prop("action", "next")
            .when("next")
            .item(),
        n(NodeName::Text).arg("idle").unless("busy").item(),
        n(NodeName::Text).arg("{x}").each("missing").item(),
        n(NodeName::Text).arg("{x}").each("empty").item(),
        n(NodeName::Text).arg("{x}").each("scalar").item(),
        n(NodeName::Row)
            .when("off")
            .child(n(NodeName::Text).arg("inside"))
            .item(),
        n(NodeName::Stack).uses("nowhere").item(),
        n(NodeName::Mark).item(),
    ];
    let extension = hosted(
        items,
        json!({ "busy": true, "empty": [], "scalar": 3, "off": false }),
    );
    let trace = extension.trace(VIEW).expect("a trace");
    let reasons: Vec<&[Absence]> = trace.items.iter().map(|node| &node.absent[..]).collect();
    let field = |name: &str| name.to_owned();
    assert_eq!(
        reasons[..6],
        [
            &[Absence::When {
                field: field("next"),
                missing: true
            }][..],
            &[Absence::Unless {
                field: field("busy")
            }],
            &[Absence::EachMissing {
                field: field("missing")
            }],
            &[Absence::EachEmpty {
                field: field("empty")
            }],
            &[Absence::EachNotList {
                field: field("scalar")
            }],
            &[Absence::When {
                field: field("off"),
                missing: false
            }],
        ]
    );
    assert_eq!(trace.items[5].children[0].reached, 0, "inside a hidden row");
    assert_eq!(
        trace.items[6].children[0].absent,
        [Absence::UnknownTemplate]
    );
    assert_eq!(trace.items[7].absent, [Absence::Misplaced]);
    assert_eq!(trace.items[0].entry, TraceEntry::Node(NodeName::Button));
}

#[test]
fn a_pressed_button_records_its_action_with_the_item_and_runs_nothing() {
    let items = vec![
        n(NodeName::Button)
            .arg("run {next.phase}")
            .prop("action", "next")
            .prop("item", "{next}")
            .item(),
    ];
    let data = json!({ "next": { "phase": "12", "skill": "x" } });
    let mut extension = hosted(items, data.clone());
    let button = first(&tree(&extension), |kind| {
        matches!(kind, NodeKind::Button { .. })
    });
    assert_eq!(
        button.kind,
        NodeKind::Button {
            label: "run 12".into(),
            primary: false,
            focused: false,
        }
    );
    let outcome = extension.hit(VIEW, act(button.id, NodeAct::Press), SPACE, None);
    assert!(matches!(&outcome, Outcome::Notice(span) if span.text == "next recorded, not run"));
    let expected = RecordedAction {
        surface: VIEW.into(),
        action: "next".into(),
        item: json!({ "phase": "12", "skill": "x" }),
        declared: false,
        opens: None,
    };
    assert_eq!(extension.recorded(), std::slice::from_ref(&expected));
    assert_eq!(extension.trace(VIEW).expect("a trace").recorded, [expected]);
    assert_eq!(extension.trace(SECTION).expect("a trace").recorded, []);
    assert_eq!(extension.data(SOURCE), Some(&Ok(data)));
}

#[test]
fn a_key_on_a_declared_action_runs_it_where_it_is_offered() {
    let mut compiled = extension(compiled_view(Vec::new(), Vec::new(), Vec::new()));
    compiled.manifest.actions = vec![uze_contract::ActionDecl {
        id: "refresh".to_owned(),
        label: "Refresh".to_owned(),
        on: VIEW.to_owned(),
        key: None,
        confirm: None,
        does: uze_contract::Does::Refresh(vec![SOURCE.to_owned()]),
        with: Vec::new(),
        then: None,
    }];
    let mut extension = DeclaredExtension::new(compiled, "en");
    assert_eq!(
        extension.press(SECTION, "refresh", None),
        Outcome::Stay,
        "not offered there"
    );
    assert_eq!(
        extension.press(VIEW, "missing", None),
        Outcome::Stay,
        "not declared"
    );
    assert!(extension.recorded().is_empty());
    assert_eq!(extension.press(VIEW, "refresh", None), Outcome::Stay);
    assert_eq!(
        extension.recorded(),
        [RecordedAction {
            surface: VIEW.into(),
            action: "refresh".into(),
            item: Value::Null,
            declared: true,
            opens: None,
        }]
    );
}

#[test]
fn a_toggle_flips_its_ui_value_from_the_declared_default() {
    let items = vec![
        n(NodeName::Toggle)
            .arg("detail")
            .prop("id", "detail")
            .literal("on", json!(true))
            .item(),
        n(NodeName::Text)
            .arg("shown")
            .show("detail", "false")
            .item(),
    ];
    let mut extension = hosted(items, json!({}));
    let is_toggle = |kind: &NodeKind| matches!(kind, NodeKind::Toggle { .. });
    let toggle = first(&tree(&extension), is_toggle);
    assert_eq!(
        toggle.kind,
        NodeKind::Toggle {
            focused: false,
            label: "detail".into(),
            on: true
        }
    );
    extension.hit(VIEW, act(toggle.id, NodeAct::Toggle), SPACE, None);
    assert_eq!(extension.ui(VIEW).expect("ui state")["detail"], "false");
    let root = tree(&extension);
    assert_eq!(texts(&root), ["shown"]);
    assert!(matches!(
        first(&root, is_toggle).kind,
        NodeKind::Toggle { on: false, .. }
    ));
}

#[test]
fn a_list_repeats_its_rows_and_holds_its_selection() {
    let items = vec![
        n(NodeName::List)
            .prop("id", "phase")
            .prop("empty", "nothing")
            .each("phases")
            .child(n(NodeName::Text).arg("{name}"))
            .item(),
    ];
    let is_list = |kind: &NodeKind| matches!(kind, NodeKind::List { .. });
    let data = json!({ "phases": [{ "name": "a" }, { "name": "b" }] });
    let mut extension = hosted(items.clone(), data);
    let list = first(&tree(&extension), is_list);
    assert_eq!(list.children.len(), 2);
    assert_eq!(
        list.kind,
        NodeKind::List {
            selected: None,
            empty: Some("nothing".into()),
            gap: 0,
        }
    );
    extension.hit(VIEW, act(list.id, NodeAct::Row(1)), SPACE, None);
    assert!(matches!(
        first(&tree(&extension), is_list).kind,
        NodeKind::List {
            selected: Some(1),
            ..
        }
    ));
    extension.hit(VIEW, act(list.id, NodeAct::Row(2)), SPACE, None);
    extension.hit(VIEW, act(list.id, NodeAct::Row(7)), SPACE, None);
    assert_eq!(extension.ui(VIEW).expect("ui state")["phase"], "1");
    extension.command(VIEW, Command::SelectPrevious, SPACE, None);
    assert_eq!(extension.ui(VIEW).expect("ui state")["phase"], "0");

    let empty = hosted(items, json!({ "phases": [] }));
    assert!(first(&tree(&empty), is_list).children.is_empty());
    assert_eq!(
        empty.trace(VIEW).expect("a trace").items[0].absent,
        [Absence::EachEmpty {
            field: "phases".into()
        }]
    );
}

#[test]
fn a_table_with_an_action_hands_it_the_item_of_the_row() {
    let cells = || n(NodeName::Row).child(n(NodeName::Text).arg("{name}"));
    let table = |id: Option<&str>, action: Option<&str>| {
        let mut table = n(NodeName::Table).arg("Name").each("runs").child(cells());
        for (prop, value) in [("id", id), ("action", action)] {
            if let Some(value) = value {
                table = table.prop(prop, value);
            }
        }
        table.item()
    };
    let list = n(NodeName::List)
        .prop("id", "picked")
        .each("runs")
        .child(n(NodeName::Text).arg("{name}"))
        .item();
    let data = json!({ "runs": [{ "name": "a" }, { "name": "b" }, { "name": "c" }] });
    let is_table = |kind: &NodeKind| matches!(kind, NodeKind::Table { .. });
    let chosen = |extension: &DeclaredExtension| match first(&tree(extension), is_table).kind {
        NodeKind::Table {
            choosable,
            selected,
            ..
        } => (choosable, selected),
        other => panic!("{other:?}"),
    };

    let mut pressed = hosted(vec![table(Some("run"), Some("open"))], data.clone());
    let drawn = first(&tree(&pressed), is_table);
    assert_eq!(chosen(&pressed), (true, None));
    pressed.hit(VIEW, act(drawn.id, NodeAct::Row(2)), SPACE, None);
    assert_eq!(chosen(&pressed), (true, Some(2)));
    pressed.command(VIEW, Command::SelectPrevious, SPACE, None);
    pressed.command(VIEW, Command::Activate, SPACE, None);
    let recorded: Vec<(&str, &serde_json::Value)> = pressed
        .recorded()
        .iter()
        .map(|recorded| (recorded.action.as_str(), &recorded.item))
        .collect();
    assert_eq!(
        recorded,
        [
            ("open", &json!({ "name": "c" })),
            ("open", &json!({ "name": "b" }))
        ]
    );
    assert_eq!(pressed.ui(VIEW).expect("ui state")["run"], "1");

    // With an `id` alone its rows are chosen and nothing runs.
    let mut only_named = hosted(vec![table(Some("run"), None)], data.clone());
    only_named.command(VIEW, Command::SelectNext, SPACE, None);
    only_named.command(VIEW, Command::Activate, SPACE, None);
    assert_eq!(chosen(&only_named), (true, Some(0)));
    assert!(only_named.recorded().is_empty());

    // One that names neither takes no key from the list under it.
    let mut inert = hosted(vec![table(None, None), list], data);
    inert.command(VIEW, Command::SelectNext, SPACE, None);
    assert_eq!(chosen(&inert), (false, None));
    assert_eq!(inert.ui(VIEW).expect("ui state")["picked"], "0");
}

#[test]
fn a_head_is_asked_for_only_where_the_view_scrolls() {
    let items = vec![
        n(NodeName::Text)
            .arg("head")
            .literal("sticky", json!(true))
            .item(),
        n(NodeName::Text).arg("body").item(),
    ];
    for (slot, scrolls) in [
        (Slot::View, true),
        (Slot::Drawer, true),
        (Slot::Overlay, true),
        (Slot::Band, false),
        (Slot::Bar, false),
        (Slot::Status, false),
    ] {
        let mut compiled = extension(compiled_view(items.clone(), Vec::new(), Vec::new()));
        compiled.manifest.surfaces[0].slot = slot;
        let mut engine = DeclaredExtension::new(compiled, "en");
        engine.set_data(SOURCE, Ok(json!({})));
        let sticky: Vec<bool> = tree(&engine)
            .children
            .iter()
            .map(|child| child.sticky)
            .collect();
        assert_eq!(sticky, [scrolls, false], "{}", slot.name());
    }
}

#[test]
fn every_node_kind_reads_its_properties() {
    let items = vec![
        n(NodeName::Row)
            .prop("gap", "2")
            .prop("align", "end")
            .child(
                n(NodeName::Text)
                    .arg("{name}")
                    .literal("strong", json!(true))
                    .literal("truncate", json!(true))
                    .literal("grow", json!(1))
                    .literal("min-width", json!(3))
                    .prop("role", "accent"),
            )
            .child(
                n(NodeName::Marks)
                    .child(n(NodeName::Mark).prop("role", "success"))
                    .child(n(NodeName::Mark).prop("role", "{state}")),
            )
            .child(
                n(NodeName::Progress)
                    .prop("ratio", "{over}")
                    .prop("role", "info"),
            )
            .child(n(NodeName::Activity))
            .child(
                n(NodeName::Elapsed)
                    .prop("since", "{started}")
                    .prop("role", "dim"),
            )
            .child(n(NodeName::Elapsed).prop("since", "soon"))
            .child(
                n(NodeName::Elapsed)
                    .prop("until", "{started}")
                    .prop("role", "warning"),
            )
            .item(),
        n(NodeName::Table)
            .arg("Fase")
            .arg("{label}")
            .prop("empty", "none")
            .child(
                n(NodeName::Row)
                    .each("rows")
                    .child(n(NodeName::Text).arg("{n}")),
            )
            .item(),
        n(NodeName::Log).prop("lines", "{log}").item(),
    ];
    let data = json!({
        "name": "Fase 12", "state": "warning", "over": 1.7, "label": "Estado",
        "started": "2023-11-14T22:13:20Z", "rows": [{ "n": 1 }, { "n": 2 }],
        "log": ["one", { "text": "two\nthree", "role": "danger" }],
    });
    let root = tree(&hosted(items, data));
    let row = &root.children[0];
    assert_eq!(
        row.kind,
        NodeKind::Row {
            gap: 2,
            align: view::Align::End
        }
    );
    let text = &row.children[0];
    assert!(text.grow);
    assert_eq!(text.min_width, 3);
    let NodeKind::Text {
        spans, truncate, ..
    } = &text.kind
    else {
        panic!("{text:?}")
    };
    assert!(*truncate && spans[0].bold && spans[0].role == Role::Accent);
    assert_eq!(
        row.children[1].kind,
        NodeKind::Marks(vec![Role::Success, Role::Warning])
    );
    assert_eq!(
        row.children[2].kind,
        NodeKind::Progress {
            line: false,
            segments: vec![view::Segment {
                weight: 1,
                filled: 1000,
                role: Role::Info
            }]
        }
    );
    assert_eq!(row.children[3].kind, NodeKind::Activity { busy: false });
    assert_eq!(
        row.children[4].kind,
        NodeKind::Elapsed {
            since_ms: Some(1_700_000_000_000),
            until_ms: None,
            role: Role::Dim
        }
    );
    assert_eq!(
        row.children[5].kind,
        NodeKind::Elapsed {
            since_ms: None,
            until_ms: None,
            role: Role::Default
        }
    );
    assert_eq!(
        row.children[6].kind,
        NodeKind::Elapsed {
            since_ms: None,
            until_ms: Some(1_700_000_000_000),
            role: Role::Warning
        }
    );
    let table = &root.children[1];
    assert_eq!(
        table.kind,
        NodeKind::Table {
            columns: vec!["Fase".into(), "Estado".into()],
            empty: Some("none".into()),
            choosable: false,
            selected: None,
        }
    );
    assert_eq!(table.children.len(), 2);
    let NodeKind::Log { lines } = &root.children[2].kind else {
        panic!("{:?}", root.children[2])
    };
    let lines: Vec<(&str, Role)> = lines
        .iter()
        .map(|span| (span.text.as_str(), span.role))
        .collect();
    assert_eq!(
        lines,
        [
            ("one", Role::Default),
            ("two", Role::Danger),
            ("three", Role::Danger)
        ]
    );
}

#[test]
fn an_escape_sequence_in_data_is_drawn_inert() {
    let osc = "\u{1b}]52;c;ZXZpbA==\u{7}build";
    let items = vec![
        n(NodeName::Text).arg("{name}").item(),
        n(NodeName::Badge).arg("{name} \u{202e}x").item(),
        n(NodeName::Log).prop("lines", "{lines}").item(),
    ];
    let root = tree(&hosted(items, json!({ "name": osc, "lines": [osc] })));
    assert_eq!(texts(&root), ["build"]);
    assert_eq!(
        root.children[1].kind,
        NodeKind::Badge {
            text: "build x".into(),
            role: Role::Default
        }
    );
    assert_eq!(
        root.children[2].kind,
        NodeKind::Log {
            lines: vec![view::Span::new("build", Role::Default)]
        }
    );
}

#[test]
fn ids_are_unique_and_stable_for_the_same_view_and_data() {
    let (items, templates) = nested();
    let data = json!({ "groups": [{ "name": "a", "members": [{ "name": "x" }] }] });
    let ids = || -> Vec<usize> {
        let view = compiled_view(items.clone(), templates.clone(), Vec::new());
        let root = tree(&hosted_view(view, data.clone(), "pt"));
        nodes(&root).iter().map(|node| node.id).collect()
    };
    let mut unique = ids();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), ids().len());
    assert_eq!(ids(), ids());
}

#[test]
fn a_build_is_served_again_until_its_inputs_change() {
    let mut extension = hosted(vec![n(NodeName::Text).arg("{a}").item()], json!({ "a": 1 }));
    tree(&extension);
    tree(&extension);
    assert_eq!(extension.builds(), 1);
    extension.set_data(SOURCE, Ok(json!({ "a": 1 })));
    tree(&extension);
    assert_eq!(extension.builds(), 1, "the same data is the same digest");
    let narrow = Size {
        width: 40,
        height: 10,
    };
    extension.view(VIEW, narrow);
    assert_eq!(extension.builds(), 2, "another size is another build");
    extension.set_data(SOURCE, Ok(json!({ "a": 2 })));
    assert_eq!(texts(&tree(&extension)), ["2"]);
    assert_eq!(extension.builds(), 3);
}

#[test]
fn a_surface_waits_for_its_data_and_says_why_it_has_none() {
    let view = compiled_view(
        vec![n(NodeName::Text).arg("x").item()],
        Vec::new(),
        Vec::new(),
    );
    let mut extension = DeclaredExtension::new(extension(view), "pt");
    assert!(matches!(
        tree(&extension).kind,
        NodeKind::Notice {
            role: Role::Muted,
            ..
        }
    ));
    let trace = extension.trace(VIEW).expect("a trace");
    assert_eq!(trace.data, DataState::Waiting);
    assert_eq!(trace.items[0].reached, 0);
    extension.set_data(SOURCE, Err("board.json: \u{1b}[2Jno such file".into()));
    assert_eq!(
        tree(&extension).kind,
        NodeKind::Notice {
            text: "board.json: no such file".into(),
            role: Role::Danger
        }
    );
}

#[test]
fn each_slot_answers_only_as_itself() {
    let mut extension = hosted(vec![n(NodeName::Text).arg("x").item()], json!({}));
    assert!(extension.section(VIEW, false).is_none());
    assert!(extension.view(SECTION, SPACE).is_none());
    let section = extension.section(SECTION, true).expect("a section");
    assert_eq!(section.title, "GSD");
    assert!(section.collapsed && section.rows.is_empty());
    assert_eq!(texts(&section.tree.expect("a tree")), ["x"]);
    let view = extension.view(VIEW, SPACE).expect("a view");
    assert_eq!(view.footer, [Command::Close]);
    assert_eq!(view.title[0].text, "GSD");
    assert!(view.navigator.is_none());
    assert_eq!(
        extension.command(VIEW, Command::Close, SPACE, None),
        Outcome::Close
    );
    assert_eq!(
        extension.hit(VIEW, ViewHit::Close, SPACE, None),
        Outcome::Close
    );
    assert!(extension.view("nowhere", SPACE).is_none());
    assert!(extension.trace("nowhere").is_none());
}

#[test]
fn a_drawer_answers_a_tree_view_as_a_view_does() {
    let mut compiled = extension(compiled_view(
        vec![n(NodeName::Text).arg("x").item()],
        Vec::new(),
        Vec::new(),
    ));
    compiled.manifest.surfaces[1].slot = Slot::Drawer;
    let mut extension = DeclaredExtension::new(compiled, "pt");
    extension.set_data(SOURCE, Ok(json!({})));
    let drawer = &extension.surfaces()[1];
    assert!(matches!(drawer.slot, SurfaceSlot::Drawer(_)));
    assert!(extension.section(SECTION, false).is_none());
    let view = extension.view(SECTION, SPACE).expect("a drawer is a view");
    assert_eq!(view.title[0].text, "GSD");
    let Content::Tree { root, .. } = view.content else {
        panic!("a drawer is a tree");
    };
    assert_eq!(texts(&root), ["x"]);
}

#[test]
fn a_forgotten_surface_starts_over() {
    let mut extension = hosted(tabbed(), json!({}));
    extension.command(VIEW, Command::NextView, SPACE, None);
    assert!(extension.ui(VIEW).is_some_and(|ui| !ui.is_empty()));
    extension.forget(VIEW);
    assert!(extension.ui(VIEW).is_none());
}

#[test]
fn a_scrollbar_held_at_a_row_scrolls_there_and_no_further_than_the_last_page() {
    let lines = (0..6)
        .map(|line| n(NodeName::Text).arg(&format!("line {line}")).item())
        .collect();
    let mut extension = hosted(lines, json!({}));
    let scroll = |extension: &DeclaredExtension| match extension.view(VIEW, SPACE) {
        Some(View {
            content: Content::Tree { scroll, .. },
            ..
        }) => scroll,
        _ => panic!("a tree"),
    };
    assert_eq!(scroll(&extension), 0);
    extension.scroll_to(VIEW, 3, SPACE);
    assert_eq!(scroll(&extension), 0, "nowhere to go before it is drawn");
    // Drawn narrow, its six lines wrapped to forty rows.
    extension.measured(VIEW, rows(10, 40));
    extension.scroll_to(VIEW, 3, SPACE);
    assert_eq!(scroll(&extension), 3);
    extension.scroll_to(VIEW, 99, SPACE);
    assert_eq!(scroll(&extension), 30);
}

fn rows(visible: usize, total: usize) -> crate::view::ContentRows {
    crate::view::ContentRows {
        visible,
        total,
        ..Default::default()
    }
}

/// A page is what was shown less a row, a scroll stops at the last page,
/// and content redrawn shorter is scrolled from where it was drawn.
#[test]
fn the_page_keys_scroll_by_the_rows_drawn_and_stop_at_both_ends() {
    let mut extension = hosted(vec![n(NodeName::Text).arg("line").item()], json!({}));
    let mut after = |rows, command| {
        extension.measured(VIEW, rows);
        extension.command(VIEW, command, SPACE, None);
        match extension.view(VIEW, SPACE).expect("a view").content {
            Content::Tree { scroll, .. } => scroll,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(after(rows(10, 25), Command::ScrollPageDown), 9);
    assert_eq!(after(rows(10, 25), Command::ScrollPageDown), 15);
    assert_eq!(after(rows(10, 25), Command::ScrollPageDown), 15);
    assert_eq!(after(rows(10, 25), Command::ScrollPageUp), 6);
    assert_eq!(after(rows(10, 25), Command::ScrollPageDown), 15);
    assert_eq!(
        after(rows(10, 13), Command::ScrollPageUp),
        0,
        "from the third row, where thirteen rows end"
    );
    assert_eq!(after(rows(0, 0), Command::ScrollPageDown), 0, "all fits");
    assert_eq!(after(rows(1, 9), Command::ScrollPageDown), 1, "never still");
}

fn tabbed() -> Vec<Item> {
    vec![
        n(NodeName::Tabs)
            .prop("id", "tab")
            .child(n(NodeName::Tab).arg("A").prop("value", "a"))
            .child(n(NodeName::Tab).arg("B").prop("value", "b"))
            .child(n(NodeName::Tab).arg("C").prop("value", "c"))
            .item(),
        n(NodeName::Text).arg("{ui.tab}").item(),
    ]
}

#[test]
fn next_and_previous_view_cycle_the_first_tabs() {
    let mut extension = hosted(tabbed(), json!({}));
    extension.command(VIEW, Command::PreviousView, SPACE, None);
    assert_eq!(texts(&tree(&extension)), ["c"]);
    extension.command(VIEW, Command::NextView, SPACE, None);
    extension.command(VIEW, Command::NextView, SPACE, None);
    assert_eq!(texts(&tree(&extension)), ["b"]);
}

#[test]
fn a_place_carries_the_ui_state_and_a_newer_compile_keeps_the_ids_it_still_has() {
    let mut extension = hosted(tabbed(), json!({}));
    extension.command(VIEW, Command::NextView, SPACE, None);
    let place = extension.place(VIEW).expect("a place");
    let mut reopened = hosted(tabbed(), json!({}));
    reopened.resume(VIEW, place);
    assert_eq!(texts(&tree(&reopened)), ["b"]);

    reopened.replace(extension_of(tabbed()));
    assert_eq!(texts(&tree(&reopened)), ["b"]);
    reopened.replace(extension_of(vec![n(NodeName::Text).arg("{ui.tab}").item()]));
    assert!(reopened.ui(VIEW).expect("ui state").is_empty());
}

fn extension_of(items: Vec<Item>) -> CompiledExtension {
    extension(compiled_view(items, Vec::new(), Vec::new()))
}

#[test]
fn memory_carries_the_recorded_actions() {
    let items = vec![n(NodeName::Button).arg("go").prop("action", "go").item()];
    let mut extension = hosted(items.clone(), json!({}));
    let button = first(&tree(&extension), |kind| {
        matches!(kind, NodeKind::Button { .. })
    });
    extension.hit(VIEW, act(button.id, NodeAct::Press), SPACE, None);
    let memory = extension.memory().expect("memory");
    let mut again = hosted(items, json!({}));
    again.restore_memory(memory);
    assert_eq!(again.recorded().len(), 1);
}

#[test]
fn a_wrapping_text_is_a_paragraph_and_is_not_cut_at_a_labels_length() {
    let long = "word ".repeat(120).trim_end().to_owned();
    let extension = hosted(
        vec![
            n(NodeName::Text).arg("{note}").item(),
            n(NodeName::Text)
                .arg("{note}")
                .literal("truncate", json!(true))
                .item(),
        ],
        json!({ "note": long }),
    );
    let root = tree(&extension);
    let said: Vec<String> = root
        .children
        .iter()
        .map(|node| match &node.kind {
            NodeKind::Text { spans, .. } => spans.iter().map(|span| span.text.clone()).collect(),
            _ => String::new(),
        })
        .collect();
    assert_eq!(said[0], long, "a paragraph keeps every word");
    assert_eq!(
        said[1].chars().count(),
        uze_contract::clean::LABEL_MAX,
        "a label is cut at a label's length"
    );
}

#[test]
fn a_field_under_a_second_tab_is_found_missing_and_an_answered_when_is_not() {
    let view = compiled_view(
        vec![
            n(NodeName::Tabs)
                .prop("id", "tab")
                .child(n(NodeName::Tab).arg("Phases").prop("value", "phases"))
                .child(n(NodeName::Tab).arg("Log").prop("value", "log"))
                .item(),
            n(NodeName::Text)
                .arg("{phases}")
                .show("tab", "phases")
                .item(),
            n(NodeName::Log)
                .prop("lines", "{log}")
                .show("tab", "log")
                .item(),
            n(NodeName::List)
                .child(
                    n(NodeName::Text)
                        .each("servers")
                        .arg("{tools}")
                        .when("tools"),
                )
                .item(),
        ],
        Vec::new(),
        Vec::new(),
    );
    let fixtures = BTreeMap::from([(
        SOURCE.to_owned(),
        json!({"phases": 3, "servers": [{"tools": "6 tools"}, {"name": "sentry"}]}),
    )]);
    let missing = super::fixture_gaps(&extension(view), &fixtures, "en");
    let fields = fields_of(&missing);
    assert_eq!(fields, ["log"], "{missing:#?}");
    assert_eq!(missing[0].fixture, "fixtures/board.json");
}

fn fields_of(gaps: &[super::FixtureGap]) -> Vec<&str> {
    gaps.iter()
        .map(|found| match &found.gap {
            super::Gap::Field(field) => field.as_str(),
            icon => panic!("{icon:?}"),
        })
        .collect()
}

/// The author hears of a form whose item has nothing to be known by, which
/// is the one whose typing any change to it ends.
#[test]
fn a_form_for_an_item_with_no_id_is_a_gap_of_the_fixture() {
    let form = || {
        n(NodeName::Form)
            .literal("action", json!("say"))
            .child(n(NodeName::Field).arg("Text").literal("id", json!("body")))
    };
    let gaps = |form: N, item: Value| {
        let view = compiled_view(vec![form.item()], Vec::new(), Vec::new());
        let fixtures = BTreeMap::from([(SOURCE.to_owned(), json!({ "open": item }))]);
        let gaps = super::fixture_gaps(&extension(view), &fixtures, "en");
        gaps.into_iter().map(|found| found.gap).collect::<Vec<_>>()
    };
    let about = || form().prop("item", "{open}");
    assert_eq!(gaps(about(), json!({ "pr": 1 })), [super::Gap::FormItemId]);
    for known in [json!({ "id": 7, "pr": 1 }), json!("one"), json!(3)] {
        assert_eq!(gaps(about(), known.clone()), [], "{known}");
    }
    assert_eq!(gaps(form(), json!({ "pr": 1 })), [], "about nothing");
}

#[test]
fn a_name_no_icon_has_draws_nothing_and_says_so() {
    let items = vec![
        n(NodeName::Icon).arg("{state}").item(),
        n(NodeName::Icon).arg("{quiet}").item(),
        n(NodeName::Icon).arg("{known}").item(),
        n(NodeName::Text).arg("{title}").item(),
    ];
    let data = json!({"state": "git-merge", "quiet": "", "known": "merge", "title": "On"});
    let view = compiled_view(items, Vec::new(), Vec::new());
    let engine = hosted_view(view.clone(), data.clone(), "en");
    let drawn: Vec<view::NodeKind> = tree(&engine)
        .children
        .into_iter()
        .map(|child| child.kind)
        .collect();
    let glyph = |at: usize| match &drawn[at] {
        view::NodeKind::Icon { glyph, .. } => glyph.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(glyph(0), view::IconGlyph::Unknown);
    assert_eq!(glyph(1), view::IconGlyph::Unknown);
    assert_eq!(glyph(2), view::IconGlyph::Host("merge".to_owned()));
    assert!(matches!(drawn[3], view::NodeKind::Text { .. }));

    let trace = engine.trace(VIEW).expect("a trace");
    let absent: Vec<&[Absence]> = trace
        .items
        .iter()
        .map(|node| node.absent.as_slice())
        .collect();
    let unknown = [Absence::UnknownIcon {
        name: "git-merge".to_owned(),
    }];
    assert_eq!(absent, [&unknown[..], &[], &[], &[]]);

    let fixtures = BTreeMap::from([(SOURCE.to_owned(), data)]);
    let gaps = super::fixture_gaps(&extension(view), &fixtures, "en");
    let gaps: Vec<super::Gap> = gaps.into_iter().map(|found| found.gap).collect();
    assert_eq!(gaps, [super::Gap::Icon("git-merge".to_owned())]);
}

#[test]
fn too_many_tab_combinations_bind_each_tab_alone() {
    let tabs = |id: &str| {
        let mut tabs = n(NodeName::Tabs).prop("id", id);
        for value in ["a", "b", "c", "d", "e"] {
            tabs = tabs.child(n(NodeName::Tab).arg(value).prop("value", value));
        }
        tabs.item()
    };
    let mut items: Vec<Item> = ["one", "two", "three"].iter().map(|id| tabs(id)).collect();
    items.push(n(NodeName::Text).arg("{deep}").show("three", "e").item());
    let view = compiled_view(items, Vec::new(), Vec::new());
    let fixtures = BTreeMap::from([(SOURCE.to_owned(), json!({}))]);
    let missing = super::fixture_gaps(&extension(view), &fixtures, "en");
    assert!(
        missing
            .iter()
            .any(|field| field.gap == super::Gap::Field("deep".to_owned())),
        "{missing:#?}"
    );
}

#[test]
fn a_gauge_turns_at_its_thresholds_and_a_chart_scales_to_its_largest() {
    let gauge = |used: f64| {
        let extension = hosted(
            vec![
                n(NodeName::Gauge)
                    .arg("Context")
                    .prop("ratio", "{used}")
                    .prop("role", "info")
                    .literal("warning", json!(0.7))
                    .literal("danger", json!(0.9))
                    .item(),
            ],
            json!({ "used": used }),
        );
        tree(&extension).children[0].kind.clone()
    };
    assert!(matches!(
        gauge(0.5),
        NodeKind::Gauge {
            role: Role::Info,
            filled: 500,
            ..
        }
    ));
    assert!(matches!(
        gauge(0.75),
        NodeKind::Gauge {
            role: Role::Warning,
            ..
        }
    ));
    assert!(matches!(
        gauge(0.93),
        NodeKind::Gauge {
            role: Role::Danger,
            filled: 930,
            ..
        }
    ));

    let extension = hosted(
        vec![
            n(NodeName::Chart)
                .prop("series", "{history}")
                .prop("kind", "bar")
                .item(),
        ],
        json!({ "history": [1, 4, 8, -3, "0"] }),
    );
    let NodeKind::Chart {
        kind,
        levels,
        height,
        ..
    } = tree(&extension).children[0].kind.clone()
    else {
        panic!("a chart");
    };
    assert_eq!(kind, view::ChartKind::Bar);
    assert_eq!(levels, [125, 500, 1000, 0, 0]);
    assert_eq!(height, 4, "the default height of bars");
}

#[test]
fn a_chart_of_values_that_are_not_numbers_says_so() {
    let chart = |series| {
        let extension = hosted(
            vec![n(NodeName::Chart).prop("series", "{history}").item()],
            json!({ "history": series }),
        );
        tree(&extension).children[0].kind.clone()
    };
    let NodeKind::Notice { text, role } = chart(json!([1, "high", null, 3])) else {
        panic!("a notice, not a chart reading the strings as zero");
    };
    assert_eq!(text, "Chart: 2 of 4 values are not numbers");
    assert_eq!(role, Role::Warning);
    assert!(matches!(
        chart(json!("1,2,3")),
        NodeKind::Notice { ref text, .. } if text.contains("not a list")
    ));
    assert!(
        matches!(chart(json!(null)), NodeKind::Chart { ref levels, .. } if levels.is_empty()),
        "data that has not arrived is an empty chart, not a notice"
    );
}

#[test]
fn details_stats_digits_rules_blocks_and_keys_bind_their_arguments() {
    let extension = hosted(
        vec![
            n(NodeName::Details)
                .child(
                    n(NodeName::Entry)
                        .arg("Plan")
                        .arg("{plan}")
                        .prop("role", "info"),
                )
                .item(),
            n(NodeName::Stat)
                .arg("{cost}")
                .arg("Today")
                .prop("delta", "+12%")
                .prop("role", "success")
                .item(),
            n(NodeName::Rule).arg("Blockers").item(),
            n(NodeName::Rule).item(),
            n(NodeName::Markdown).arg("{plan_text}").item(),
            n(NodeName::Code)
                .arg("{snippet}")
                .prop("language", "rust")
                .item(),
            n(NodeName::Kbd).arg("alt+k").item(),
            n(NodeName::Grid)
                .prop("gap", "2")
                .child(n(NodeName::Text).arg("a"))
                .item(),
            n(NodeName::Digits)
                .arg("{minutes}:00")
                .prop("role", "info")
                .item(),
            n(NodeName::Digits)
                .prop("until", "{ends}")
                .prop("role", "warning")
                .item(),
        ],
        json!({ "minutes": 25, "ends": 1_761_571_500_000_u64, "plan": "Max 5x", "cost": "$15.48", "plan_text": "## Plan\n- one", "snippet": "fn main() {}\n" }),
    );
    let root = tree(&extension);
    let kinds: Vec<NodeKind> = root.children.iter().map(|node| node.kind.clone()).collect();
    assert_eq!(kinds[0], NodeKind::Details);
    assert_eq!(
        root.children[0].children[0].kind,
        NodeKind::Entry {
            key: "Plan".into(),
            value: "Max 5x".into(),
            role: Role::Info
        }
    );
    assert_eq!(
        kinds[1],
        NodeKind::Stat {
            value: "$15.48".into(),
            label: "Today".into(),
            delta: Some("+12%".into()),
            role: Role::Success
        }
    );
    assert_eq!(
        kinds[2],
        NodeKind::Rule {
            label: Some("Blockers".into()),
            role: Role::Default
        }
    );
    assert_eq!(
        kinds[3],
        NodeKind::Rule {
            label: None,
            role: Role::Default
        }
    );
    assert_eq!(
        kinds[4],
        NodeKind::Markdown {
            text: "## Plan\n- one".into()
        },
        "lines kept"
    );
    assert_eq!(
        kinds[5],
        NodeKind::Code {
            text: "fn main() {}\n".into(),
            language: "rust".into()
        }
    );
    assert_eq!(
        kinds[6],
        NodeKind::Kbd {
            key: "alt+k".into()
        }
    );
    assert_eq!(kinds[7], NodeKind::Grid { gap: 2 });
    assert_eq!(
        kinds[8],
        NodeKind::Digits {
            text: "25:00".into(),
            until_ms: None,
            role: Role::Info
        }
    );
    assert_eq!(
        kinds[9],
        NodeKind::Digits {
            text: String::new(),
            until_ms: Some(1_761_571_500_000),
            role: Role::Warning
        }
    );
}

#[test]
fn tabs_without_values_are_bound_by_their_labels_and_open_on_the_first() {
    let view = compiled_view(
        vec![
            n(NodeName::Tabs)
                .prop("id", "mode")
                .child(n(NodeName::Tab).arg("A"))
                .child(n(NodeName::Tab).arg("B").prop("value", "b"))
                .item(),
            n(NodeName::Text).arg("{titel}").show("mode", "A").item(),
            n(NodeName::Text).arg("{other}").show("mode", "b").item(),
        ],
        Vec::new(),
        Vec::new(),
    );
    let fixtures = BTreeMap::from([(SOURCE.to_owned(), json!({}))]);
    let missing = super::fixture_gaps(&extension(view.clone()), &fixtures, "en");
    let fields = fields_of(&missing);
    assert_eq!(fields, ["titel", "other"], "{missing:#?}");

    let extension = hosted_view(view, json!({"titel": "first", "other": "second"}), "en");
    assert_eq!(
        texts(&tree(&extension)),
        ["first"],
        "the first tab is the one drawn"
    );
}

#[test]
fn a_log_keeps_its_latest_lines_and_counts_them_against_the_cap() {
    let lines: Vec<String> = (0..10_000).map(|line| format!("line {line}")).collect();
    let extension = hosted(
        vec![n(NodeName::Log).prop("lines", "{log}").item()],
        json!({ "log": lines }),
    );
    let NodeKind::Log { lines } = tree(&extension).children[0].kind.clone() else {
        panic!("a log");
    };
    assert_eq!(lines.len(), 500);
    assert_eq!(
        lines.last().map(|span| span.text.as_str()),
        Some("line 9999")
    );

    let items: Vec<Value> = (0..100).map(|_| json!({})).collect();
    let log: Vec<String> = (0..500).map(|line| format!("{line}")).collect();
    let multiplied = hosted(
        vec![
            n(NodeName::Stack)
                .child(n(NodeName::Log).each("items").prop("lines", "{^.log}"))
                .item(),
        ],
        json!({ "items": items, "log": log }),
    );
    let drawn: usize = nodes(&tree(&multiplied))
        .iter()
        .map(|node| match &node.kind {
            NodeKind::Log { lines } => lines.len(),
            _ => 1,
        })
        .sum();
    assert!(drawn > 1_000, "the logs were drawn: {drawn}");
    assert!(
        drawn <= super::NODE_CAP + 500,
        "bounded by the cap: {drawn}"
    );
}

#[test]
fn a_template_brought_tab_leaves_the_others_checked() {
    let view = compiled_view(
        vec![
            n(NodeName::Tabs)
                .prop("id", "tab")
                .child(n(NodeName::Tab).arg("Tasks").prop("value", "tasks"))
                .child(n(NodeName::Tab).arg("Notes").prop("value", "notes"))
                .uses("more")
                .item(),
            n(NodeName::Text)
                .arg("{nosuchfield}")
                .show("tab", "notes")
                .item(),
        ],
        vec![(
            "more",
            vec![n(NodeName::Tab).arg("Extra").prop("value", "extra").item()],
        )],
        Vec::new(),
    );
    let fixtures = BTreeMap::from([(SOURCE.to_owned(), json!({}))]);
    let missing = super::fixture_gaps(&extension(view), &fixtures, "en");
    assert!(
        missing
            .iter()
            .any(|field| field.gap == super::Gap::Field("nosuchfield".to_owned())),
        "{missing:#?}"
    );
}

/// A composed source's answer is the surface: drawn in place of its view
/// file, which draws only while it has not answered; a click within 300 ms
/// of a new tree is held back, and one after it acts.
#[test]
fn a_composed_answer_draws_itself_and_holds_back_a_hasty_click() {
    let mut compiled = extension(compiled_view(
        vec![n(NodeName::Text).arg("Waiting for the board").item()],
        Vec::new(),
        Vec::new(),
    ));
    compiled.manifest.sources[0].output = uze_contract::Output::View;
    compiled.manifest.actions.push(uze_contract::ActionDecl {
        id: "archive".to_owned(),
        label: "Archive".to_owned(),
        on: VIEW.to_owned(),
        key: None,
        confirm: None,
        does: uze_contract::Does::Clipboard("{name}".to_owned()),
        with: Vec::new(),
        then: None,
    });
    let mut extension = DeclaredExtension::new(compiled, "en");
    let start = Instant::now();
    extension.pass(&Pass {
        now: start,
        visible: &[],
        happened: &[],
    });
    extension.set_data(
        SOURCE,
        Ok(json!({"type": "Stack", "children": [
            {"type": "Text", "args": ["3 open"]},
            {"type": "Button", "args": ["Archive"], "props": {"action": "archive"}, "item": {"name": "auth"}}
        ]})),
    );
    let root = tree(&extension);
    assert_eq!(texts(&root), ["3 open"]);
    let button = nodes(&root)
        .into_iter()
        .find(|node| matches!(node.kind, NodeKind::Button { .. }))
        .expect("the composed button is drawn")
        .id;
    assert_eq!(
        extension.hit(VIEW, act(button, NodeAct::Press), SPACE, None),
        Outcome::Stay,
        "a click as the tree lands is held back"
    );
    extension.pass(&Pass {
        now: start + RELAYOUT_GUARD,
        visible: &[],
        happened: &[],
    });
    let copied = extension.hit(VIEW, act(button, NodeAct::Press), SPACE, None);
    assert!(
        format!("{copied:?}").contains("auth"),
        "the action ran on its item: {copied:?}"
    );

    extension.set_data(SOURCE, Ok(json!({"type": "iframe"})));
    let NodeKind::Notice { text, .. } = tree(&extension).kind else {
        panic!("a refused tree draws a notice");
    };
    assert!(text.contains("a node the catalog does not have"), "{text}");
}

/// `marquee=#false` keeps a cut line still, and only it: a cut line slides
/// by default. `primary=#true` marks the one button meant to be pressed next.
#[test]
fn a_cut_line_is_still_only_when_asked_and_a_button_primary_only_when_marked() {
    let text = |marquee: Option<bool>| {
        let mut text = n(NodeName::Text)
            .arg("a long line")
            .literal("truncate", json!(true));
        if let Some(marquee) = marquee {
            text = text.literal("marquee", json!(marquee));
        }
        text.item()
    };
    let items = vec![
        text(None),
        text(Some(true)),
        text(Some(false)),
        n(NodeName::Button).arg("go").prop("action", "go").item(),
        n(NodeName::Button)
            .arg("go")
            .prop("action", "go")
            .literal("primary", json!(true))
            .item(),
    ];
    let root = tree(&hosted(items, json!({})));
    let still: Vec<bool> = root.children[..3]
        .iter()
        .map(|node| match &node.kind {
            NodeKind::Text { still, .. } => *still,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(still, [false, false, true]);
    let primary: Vec<bool> = root.children[3..]
        .iter()
        .map(|node| match &node.kind {
            NodeKind::Button { primary, .. } => *primary,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(primary, [false, true]);
}

#[test]
fn the_arrows_walk_a_list_from_its_first_row_and_stop_on_its_last() {
    let items = vec![
        n(NodeName::List)
            .prop("id", "phase")
            .each("phases")
            .child(n(NodeName::Text).arg("{name}"))
            .item(),
    ];
    let data = json!({ "phases": [{ "name": "a" }, { "name": "b" }, { "name": "c" }] });
    let mut extension = hosted(items, data);
    let selected = |extension: &mut DeclaredExtension| {
        extension.command(VIEW, Command::SelectNext, SPACE, None);
        extension.ui(VIEW).expect("ui state")["phase"].clone()
    };
    assert_eq!(
        selected(&mut extension),
        "0",
        "nothing selected starts at the top"
    );
    assert_eq!(selected(&mut extension), "1");
    assert_eq!(selected(&mut extension), "2");
    assert_eq!(selected(&mut extension), "2", "the last row holds");
}

#[test]
fn the_wheel_scrolls_the_content_and_leaves_the_rest() {
    let lines = (0..6)
        .map(|line| n(NodeName::Text).arg(&format!("line {line}")).item())
        .collect();
    let mut extension = hosted(lines, json!({}));
    let scroll = |extension: &DeclaredExtension| match extension.view(VIEW, SPACE) {
        Some(View {
            content: Content::Tree { scroll, .. },
            ..
        }) => scroll,
        _ => panic!("a tree"),
    };
    let wheel = |extension: &mut DeclaredExtension, target, direction| {
        extension.scroll(VIEW, target, direction, SPACE);
    };
    wheel(
        &mut extension,
        ScrollTarget::Navigator,
        ScrollDirection::Down,
    );
    assert_eq!(scroll(&extension), 0, "a tree has no navigator to scroll");
    extension.measured(VIEW, rows(3, 6));
    wheel(&mut extension, ScrollTarget::Content, ScrollDirection::Down);
    wheel(&mut extension, ScrollTarget::Content, ScrollDirection::Down);
    assert_eq!(scroll(&extension), 2, "a row a notch");
    wheel(&mut extension, ScrollTarget::Content, ScrollDirection::Up);
    assert_eq!(scroll(&extension), 1);
}

#[test]
fn a_click_is_read_against_the_room_its_view_was_drawn_in() {
    let mut compiled = extension(compiled_view(
        vec![
            n(NodeName::Button)
                .arg("Copy width")
                .literal("action", json!("width"))
                .prop("item", "{context.size}")
                .item(),
        ],
        Vec::new(),
        Vec::new(),
    ));
    compiled.manifest.actions.push(uze_contract::ActionDecl {
        id: "width".to_owned(),
        label: "Width".to_owned(),
        on: VIEW.to_owned(),
        key: None,
        confirm: None,
        does: uze_contract::Does::Clipboard("{width}".to_owned()),
        with: Vec::new(),
        then: None,
    });
    let mut extension = DeclaredExtension::new(compiled, "en");
    extension.set_data(SOURCE, Ok(json!({})));
    let button = first(&tree(&extension), |kind| {
        matches!(kind, NodeKind::Button { .. })
    });
    assert_eq!(
        extension.hit(VIEW, act(button.id, NodeAct::Press), SPACE, None),
        Outcome::Copy(SPACE.width.to_string())
    );
}

#[test]
fn a_view_reading_a_preference_is_drawn_again_when_it_changes() {
    let mut compiled = extension_of(vec![n(NodeName::Text).arg("{pref.detail}").item()]);
    compiled.manifest.preferences = vec![uze_contract::PreferenceDecl {
        name: "detail".to_owned(),
        label: "Detail".to_owned(),
        kind: uze_contract::PreferenceKind::Toggle,
        default: json!(true),
    }];
    let mut extension = DeclaredExtension::new(compiled, "en");
    extension.set_data(SOURCE, Ok(json!({})));
    assert_eq!(texts(&tree(&extension)), ["true"], "before any is read");
    extension.configure(&json!({}));
    assert_eq!(texts(&tree(&extension)), ["true"], "the default");
    extension.configure(&json!({ "detail": false }));
    assert_eq!(texts(&tree(&extension)), ["false"]);
}

#[test]
fn an_extension_names_itself_as_its_identity_and_speaks_its_locale() {
    let extension = hosted(Vec::new(), json!({}));
    assert_eq!(extension.identity(), "gsd-band@market");
    assert_eq!(extension.locale(), "pt");
}

#[test]
fn a_band_and_a_bar_item_stand_where_they_are_declared() {
    let mut compiled = extension_of(Vec::new());
    let band = |place| uze_contract::BandDecl { rows: 2, place };
    let bar = |align| uze_contract::BarDecl { align, opens: None };
    let mut surfaces = Vec::new();
    for (id, slot, place, align) in [
        (
            "top",
            Slot::Band,
            uze_contract::BandPlace::Top,
            uze_contract::BarAlign::Left,
        ),
        (
            "bottom",
            Slot::Band,
            uze_contract::BandPlace::Bottom,
            uze_contract::BarAlign::Left,
        ),
        (
            "left",
            Slot::Bar,
            uze_contract::BandPlace::Top,
            uze_contract::BarAlign::Left,
        ),
        (
            "right",
            Slot::Bar,
            uze_contract::BandPlace::Top,
            uze_contract::BarAlign::Right,
        ),
    ] {
        let mut decl = compiled.manifest.surfaces[0].clone();
        decl.id = id.to_owned();
        decl.slot = slot;
        decl.band = Some(band(place));
        decl.bar = Some(bar(align));
        surfaces.push(decl);
    }
    compiled.manifest.surfaces = surfaces;
    let slots: Vec<SurfaceSlot> = DeclaredExtension::new(compiled, "en")
        .surfaces()
        .into_iter()
        .map(|surface| surface.slot)
        .collect();
    assert_eq!(
        slots,
        [
            SurfaceSlot::Band {
                rows: 2,
                bottom: false
            },
            SurfaceSlot::Band {
                rows: 2,
                bottom: true
            },
            SurfaceSlot::Bar { right: false },
            SurfaceSlot::Bar { right: true },
        ]
    );
}

#[test]
fn a_composed_answer_is_checked_against_the_catalog() {
    let compiled = extension_of(Vec::new());
    assert_eq!(
        validate_composed(
            &json!({"type": "Text", "args": ["3 open"]}),
            &compiled.manifest
        ),
        Ok(())
    );
    let refused = validate_composed(&json!({"type": "iframe"}), &compiled.manifest)
        .expect_err("a node the catalog lacks is refused");
    assert!(
        refused.contains("a node the catalog does not have"),
        "{refused}"
    );
}

#[test]
fn a_when_no_item_answers_is_found_missing() {
    let view = compiled_view(
        vec![
            n(NodeName::List)
                .child(
                    n(NodeName::Text)
                        .each("servers")
                        .arg("{name}")
                        .when("tools"),
                )
                .item(),
        ],
        Vec::new(),
        Vec::new(),
    );
    let fixtures = BTreeMap::from([(
        SOURCE.to_owned(),
        json!({"servers": [{"name": "sentry"}, {"name": "github"}]}),
    )]);
    let missing = super::fixture_gaps(&extension(view), &fixtures, "en");
    let fields = fields_of(&missing);
    assert_eq!(fields, ["tools"], "{missing:#?}");
}

/// Two tabs of `choices` values each, and a field reached only once both
/// stand on their last value.
fn two_tabs_and_a_field_under_both(choices: usize) -> CompiledView {
    let tabs = |id: &str| {
        let mut tabs = n(NodeName::Tabs).prop("id", id);
        for value in 0..choices {
            let value = format!("v{value}");
            tabs = tabs.child(n(NodeName::Tab).arg(&value).prop("value", &value));
        }
        tabs.item()
    };
    let last = format!("v{}", choices - 1);
    compiled_view(
        vec![
            tabs("one"),
            tabs("two"),
            n(NodeName::Stack)
                .show("one", &last)
                .child(n(NodeName::Text).arg("{deep}").show("two", &last))
                .item(),
        ],
        Vec::new(),
        Vec::new(),
    )
}

#[test]
fn up_to_the_cap_every_combination_of_tab_choices_is_bound() {
    let fixtures = BTreeMap::from([(SOURCE.to_owned(), json!({}))]);
    for choices in [2, 8] {
        assert!(choices * choices <= TAB_COMBINATIONS_MAX);
        let view = two_tabs_and_a_field_under_both(choices);
        let missing = super::fixture_gaps(&extension(view), &fixtures, "en");
        assert!(
            missing
                .iter()
                .any(|field| field.gap == super::Gap::Field("deep".to_owned())),
            "{choices} choices: {missing:#?}"
        );
    }
}

#[test]
fn a_box_reads_its_layout_words_and_roles() {
    let items = vec![
        n(NodeName::Box)
            .literal("direction", json!("row"))
            .literal("justify", json!("center"))
            .literal("ground", json!("accent"))
            .literal("tone", json!("soft"))
            .literal("border", json!("round"))
            .literal("border-role", json!("danger"))
            .item(),
        n(NodeName::Box)
            .literal("justify", json!("end"))
            .literal("ground", json!(""))
            .literal("tone", json!("solid"))
            .literal("border", json!("line"))
            .item(),
        n(NodeName::Box)
            .literal("justify", json!("between"))
            .prop("ground", "{none}")
            .literal("border", json!("heavy"))
            .item(),
        n(NodeName::Box).item(),
    ];
    let root = tree(&hosted(items, json!({ "none": null })));
    let layouts: Vec<view::BoxLayout> = root
        .children
        .iter()
        .map(|node| match &node.kind {
            NodeKind::Box(layout) => *layout,
            other => panic!("{other:?}"),
        })
        .collect();
    assert!(layouts[0].row && !layouts[1].row);
    assert_eq!(
        layouts
            .iter()
            .map(|layout| layout.justify)
            .collect::<Vec<_>>(),
        [
            view::Justify::Center,
            view::Justify::End,
            view::Justify::Between,
            view::Justify::Start
        ]
    );
    assert_eq!(
        layouts[0].ground,
        Some(view::Ground {
            role: Role::Accent,
            soft: true
        })
    );
    assert_eq!(layouts[1].ground, None, "an empty ground is none");
    assert_eq!(layouts[2].ground, None, "nor is a null one");
    assert_eq!(
        layouts
            .iter()
            .map(|layout| layout.border)
            .collect::<Vec<_>>(),
        [
            Some(view::Border {
                style: view::BorderStyle::Round,
                role: Role::Danger
            }),
            Some(view::Border {
                style: view::BorderStyle::Line,
                role: Role::Faint
            }),
            Some(view::Border {
                style: view::BorderStyle::Heavy,
                role: Role::Faint
            }),
            None
        ]
    );
}

#[test]
fn an_icon_is_the_hosts_or_one_the_manifest_declares() {
    let mut compiled = extension_of(vec![
        n(NodeName::Icon).arg("cauldron").item(),
        n(NodeName::Icon).arg("ghost").item(),
    ]);
    compiled.manifest.icons = vec![uze_contract::IconDecl {
        name: "cauldron".to_owned(),
        nerd: "N".to_owned(),
        unicode: "U".to_owned(),
        ascii: "R".to_owned(),
    }];
    let mut extension = DeclaredExtension::new(compiled, "en");
    extension.set_data(SOURCE, Ok(json!({})));
    let glyphs: Vec<view::IconGlyph> = tree(&extension)
        .children
        .iter()
        .map(|node| match &node.kind {
            NodeKind::Icon { glyph, .. } => glyph.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        glyphs,
        [
            view::IconGlyph::Declared {
                nerd: "N".to_owned(),
                unicode: "U".to_owned(),
                ascii: "R".to_owned()
            },
            view::IconGlyph::Unknown
        ]
    );
}

#[test]
fn a_grid_takes_a_string_cell_and_keeps_out_a_wide_one_and_a_flat_region() {
    let regions = json!([
        { "x": 0, "y": 0, "w": 0, "h": 1, "action": "go" },
        { "x": 0, "y": 0, "w": 1, "h": 0, "action": "go" },
    ]);
    let items = vec![
        n(NodeName::Cells)
            .prop("rows", "{grid}")
            .prop("regions", "{regions}")
            .item(),
    ];
    let root = tree(&hosted(
        items,
        json!({ "grid": [["z", "\u{6f22}"]], "regions": regions }),
    ));
    let NodeKind::Cells { rows, regions } =
        first(&root, |kind| matches!(kind, NodeKind::Cells { .. })).kind
    else {
        unreachable!()
    };
    let chars: Vec<char> = rows[0].iter().map(|glyph| glyph.ch).collect();
    assert_eq!(
        chars,
        ['z', ' '],
        "a wide glyph would push its row out of line"
    );
    assert!(regions.is_empty(), "a region with no width or no height");
}

#[test]
fn a_row_aligns_its_children_to_the_center_and_a_log_splits_one_string() {
    let items = vec![
        n(NodeName::Row).literal("align", json!("center")).item(),
        n(NodeName::Log).prop("lines", "{log}").item(),
    ];
    let root = tree(&hosted(items, json!({ "log": "one\ntwo" })));
    assert_eq!(
        root.children[0].kind,
        NodeKind::Row {
            gap: 0,
            align: view::Align::Center
        }
    );
    let NodeKind::Log { lines } = &root.children[1].kind else {
        panic!("{:?}", root.children[1])
    };
    let lines: Vec<&str> = lines.iter().map(|span| span.text.as_str()).collect();
    assert_eq!(lines, ["one", "two"]);
}

#[test]
fn a_held_selection_past_the_rows_is_none_and_a_picker_opens_on_its_first() {
    let list = || {
        vec![
            n(NodeName::List)
                .prop("id", "pick")
                .each("rows")
                .child(n(NodeName::Text).arg("{name}"))
                .item(),
        ]
    };
    let is_list = |kind: &NodeKind| matches!(kind, NodeKind::List { .. });
    let selected = |extension: &DeclaredExtension| match first(&tree(extension), is_list).kind {
        NodeKind::List { selected, .. } => selected,
        _ => unreachable!(),
    };
    let two = json!({ "rows": [{ "name": "a" }, { "name": "b" }] });
    let mut held = hosted(list(), two.clone());
    held.set_ui(VIEW, "pick".to_owned(), "2".to_owned());
    assert_eq!(selected(&held), None);

    let picker = |data: Value| {
        let mut compiled = extension_of(list());
        compiled.manifest.surfaces[0].slot = Slot::Overlay;
        let mut extension = DeclaredExtension::new(compiled, "en");
        extension.set_data(SOURCE, Ok(data));
        extension
    };
    assert_eq!(selected(&picker(two)), Some(0));
    assert_eq!(selected(&picker(json!({ "rows": [] }))), None);
}

#[test]
fn a_row_whose_item_draws_nothing_is_no_row() {
    let items = vec![
        n(NodeName::List)
            .each("rows")
            .child(n(NodeName::Text).arg("{name}").when("shown"))
            .item(),
    ];
    let data = json!({ "rows": [
        { "name": "a", "shown": true },
        { "name": "b" },
        { "name": "c", "shown": true },
    ] });
    let root = tree(&hosted(items, data));
    let list = first(&root, |kind| matches!(kind, NodeKind::List { .. }));
    assert_eq!(list.children.len(), 2);
}

#[test]
fn a_filter_looks_into_an_items_text_and_numbers_three_levels_down() {
    let items = vec![
        n(NodeName::List)
            .each("rows")
            .literal("filter", json!("ui.q"))
            .child(n(NodeName::Text).arg("{name}"))
            .item(),
    ];
    let data = json!({ "rows": [
        { "name": "alpha", "meta": { "tags": ["deep"] } },
        { "name": "beta", "n": 42 },
        { "name": "gamma", "a": { "b": { "c": { "d": "buried" } } } },
        { "name": "delta", "x": { "y": { "z": ["sunk"] } } },
        { "name": "eps", "l": [{ "m": { "o": "lost" } }] },
    ] });
    let mut extension = hosted(items, data);
    let mut kept = |typed: &str| {
        extension.set_ui(VIEW, "q".to_owned(), typed.to_owned());
        texts(&tree(&extension))
    };
    assert_eq!(kept("deep"), ["alpha"]);
    assert_eq!(kept("42"), ["beta"]);
    for beyond in ["buried", "sunk", "lost"] {
        assert!(kept(beyond).is_empty(), "{beyond} is past the depth");
    }
}

#[test]
fn a_trace_counts_a_template_drawn_and_an_each_that_could_not_repeat() {
    let items = vec![
        n(NodeName::Stack).uses("shown").item(),
        n(NodeName::Stack).uses("hidden").item(),
        n(NodeName::Text).arg("x").each("nope").item(),
    ];
    let templates = vec![
        ("shown", vec![n(NodeName::Text).arg("a").item()]),
        (
            "hidden",
            vec![n(NodeName::Text).arg("b").when("nope").item()],
        ),
    ];
    let extension = hosted_view(compiled_view(items, templates, Vec::new()), json!({}), "en");
    let trace = extension.trace(VIEW).expect("a trace");
    let used: Vec<u32> = trace.items[..2]
        .iter()
        .map(|stack| stack.children[0].drawn)
        .collect();
    assert_eq!(used, [1, 0], "a use is drawn when its template draws");
    assert_eq!(trace.items[2].reached, 1);
    assert_eq!(
        trace.items[2].absent,
        [Absence::EachMissing {
            field: "nope".into()
        }]
    );
}

/// A list `id` of `rows`, a click on one of which archives it.
fn archives(id: &str, rows: &str) -> Item {
    n(NodeName::List)
        .prop("id", id)
        .prop("action", "archive")
        .each(rows)
        .child(n(NodeName::Text).arg("{name}"))
        .item()
}

fn sight(extension: &DeclaredExtension) -> Option<crate::view::Sight> {
    match extension.view(VIEW, SPACE).expect("a view").content {
        Content::Tree { sight, .. } => sight,
        other => panic!("{other:?}"),
    }
}

/// A wheel turned before the frame that would show the arrow's row is the
/// later word: the frame shows where it scrolled.
#[test]
fn a_scroll_gives_up_the_row_an_arrow_was_bringing_into_sight() {
    let data = json!({ "phases": [{ "name": "a" }, { "name": "b" }] });
    let mut extension = hosted(vec![archives("phase", "phases")], data);
    let bringing =
        |extension: &DeclaredExtension| sight(extension).is_some_and(|sight| sight.bring);
    extension.measured(VIEW, rows(1, 2));
    assert!(!bringing(&extension));
    extension.command(VIEW, Command::SelectNext, SPACE, None);
    assert!(bringing(&extension));
    extension.scroll(VIEW, ScrollTarget::Content, ScrollDirection::Down, SPACE);
    assert!(!bringing(&extension), "the wheel");
    extension.command(VIEW, Command::SelectNext, SPACE, None);
    extension.scroll_to(VIEW, 1, SPACE);
    assert!(!bringing(&extension), "the scrollbar");
    extension.command(VIEW, Command::SelectNext, SPACE, None);
    extension.measured(VIEW, rows(1, 2));
    assert!(!bringing(&extension), "and the frame that showed it");
}

/// Enter waits out a composed tree that just landed, as a click does.
#[test]
fn enter_as_a_composed_tree_lands_is_held_back() {
    let mut compiled = extension(compiled_view(
        vec![n(NodeName::Text).arg("a view").item()],
        Vec::new(),
        Vec::new(),
    ));
    compiled.manifest.sources[0].output = uze_contract::Output::View;
    compiled.manifest.actions.push(uze_contract::ActionDecl {
        id: "archive".to_owned(),
        label: "Archive".to_owned(),
        on: VIEW.to_owned(),
        key: None,
        confirm: None,
        does: uze_contract::Does::Clipboard("{name}".to_owned()),
        with: Vec::new(),
        then: None,
    });
    let mut extension = DeclaredExtension::new(compiled, "en");
    let start = Instant::now();
    let pass = |extension: &mut DeclaredExtension, now| {
        extension.pass(&Pass {
            now,
            visible: &[],
            happened: &[],
        });
    };
    let list = |name: &str| {
        Ok(json!({
            "type": "List",
            "props": { "id": "phase", "action": "archive" },
            "children": [{ "type": "Text", "args": [name] }],
        }))
    };
    pass(&mut extension, start);
    extension.set_data(SOURCE, list("old"));
    pass(&mut extension, start + RELAYOUT_GUARD);
    assert_eq!(texts(&tree(&extension)), ["old"], "the tree is drawn");
    extension.command(VIEW, Command::SelectNext, SPACE, None);
    extension.measured(VIEW, rows(0, 0));
    extension.set_data(SOURCE, list("new"));
    extension.command(VIEW, Command::Activate, SPACE, None);
    assert!(extension.recorded().is_empty(), "the row was just replaced");
    pass(&mut extension, start + RELAYOUT_GUARD * 2);
    extension.command(VIEW, Command::Activate, SPACE, None);
    assert_eq!(extension.recorded().len(), 1, "and then it runs, once");
}

/// The Enter that sends what is being typed sends the form on screen: one a
/// tree just landed under waits for the person to have seen it, and what
/// was typed waits with it.
#[test]
fn enter_in_a_form_waits_out_the_guard_of_the_tree_that_landed() {
    let mut compiled = extension(compiled_view(
        vec![n(NodeName::Text).arg("a view").item()],
        Vec::new(),
        Vec::new(),
    ));
    compiled.manifest.sources[0].output = uze_contract::Output::View;
    let mut say = uze_contract::ActionDecl::new(
        "say",
        "Say",
        VIEW,
        uze_contract::Does::Clipboard("said".to_owned()),
    );
    say.with = vec!["form.said".to_owned()];
    compiled.manifest.actions.push(say);
    let mut extension = DeclaredExtension::new(compiled, "en");
    let start = Instant::now();
    let pass = |extension: &mut DeclaredExtension, now| {
        extension.pass(&Pass {
            now,
            visible: &[],
            happened: &[],
        });
    };
    let form = |word: &str| {
        Ok(json!({
            "type": "Stack",
            "children": [
                { "type": "Text", "args": [word] },
                {
                    "type": "Form",
                    "props": { "action": "say" },
                    "children": [{ "type": "Field", "props": { "id": "said" } }],
                },
            ],
        }))
    };
    pass(&mut extension, start);
    extension.set_data(SOURCE, form("old"));
    pass(&mut extension, start + RELAYOUT_GUARD);
    // The field first, then the form's button.
    tree(&extension);
    extension.command(VIEW, Command::FocusNext, SPACE, None);
    tree(&extension);
    extension.command(VIEW, Command::Activate, SPACE, None);
    assert!(extension.typing(VIEW));
    extension.command(VIEW, Command::Type('x'), SPACE, None);

    extension.set_data(SOURCE, form("new"));
    tree(&extension);
    extension.command(VIEW, Command::Activate, SPACE, None);
    assert!(
        extension.recorded().is_empty(),
        "the form was just replaced"
    );
    assert!(extension.typing(VIEW));
    pass(&mut extension, start + RELAYOUT_GUARD * 2);
    extension.command(VIEW, Command::Activate, SPACE, None);
    assert_eq!(extension.recorded().len(), 1, "and then it is sent, once");
    assert!(!extension.typing(VIEW));
}

/// The list the keys act on ran out of rows: they act on the first that has
/// some, and on it again once it does.
#[test]
fn the_keys_leave_a_list_that_ran_out_of_rows() {
    let list = |each: &str| {
        n(NodeName::List)
            .literal("id", json!(each))
            .literal("action", json!("open"))
            .each(each)
            .child(n(NodeName::Text).arg("{name}"))
            .item()
    };
    let mut compiled = extension(compiled_view(
        vec![list("none"), list("first"), list("second")],
        Vec::new(),
        Vec::new(),
    ));
    compiled
        .manifest
        .actions
        .push(uze_contract::ActionDecl::new(
            "open",
            "Open",
            VIEW,
            uze_contract::Does::Clipboard("{name}".to_owned()),
        ));
    let mut extension = DeclaredExtension::new(compiled, "en");
    let data = |second: Value| {
        Ok(json!({
            "none": [],
            "first": [{ "name": "a" }, { "name": "b" }],
            "second": second,
        }))
    };
    extension.set_data(SOURCE, data(json!([{ "name": "c" }])));
    let chosen = |extension: &DeclaredExtension| -> Vec<Option<usize>> {
        nodes(&tree(extension))
            .into_iter()
            .filter_map(|node| match node.kind {
                NodeKind::List { selected, .. } => Some(selected),
                _ => None,
            })
            .collect()
    };
    extension.command(VIEW, Command::SelectNext, SPACE, None);
    assert_eq!(chosen(&extension), [None, Some(0), None], "past the empty");
    let second = nodes(&tree(&extension))
        .into_iter()
        .filter(|node| matches!(node.kind, NodeKind::List { .. }))
        .nth(2)
        .expect("three lists")
        .id;
    extension.hit(VIEW, act(second, NodeAct::Row(0)), SPACE, None);

    extension.set_data(SOURCE, data(json!([])));
    extension.command(VIEW, Command::SelectNext, SPACE, None);
    assert_eq!(chosen(&extension), [None, Some(1), None], "still walked");
    extension.command(VIEW, Command::Activate, SPACE, None);
    let opened: Vec<Value> = extension
        .recorded()
        .iter()
        .map(|recorded| recorded.item["name"].clone())
        .collect();
    assert_eq!(opened, [json!("c"), json!("b")]);
}

/// One extension whose view puts `regions` beside `items`.
pub(super) fn headed(regions: Vec<(Region, Fill)>, items: Vec<Item>) -> DeclaredExtension {
    let mut view = compiled_view(items, Vec::new(), Vec::new());
    view.regions = regions.into_iter().collect();
    DeclaredExtension::new(extension(view), "en")
}

pub(super) fn tabs(id: Option<&str>, labels: &[&str]) -> N {
    let tabs = match id {
        Some(id) => n(NodeName::Tabs).literal("id", json!(id)),
        None => n(NodeName::Tabs),
    };
    labels
        .iter()
        .fold(tabs, |tabs, label| tabs.child(n(NodeName::Tab).arg(label)))
}

fn trailing(nodes: Vec<N>) -> (Region, Fill) {
    let items = nodes.into_iter().map(N::item).collect();
    (Region::HeaderTrailing, Fill::Nodes(items))
}

fn header_of(extension: &DeclaredExtension) -> Option<Header> {
    match extension.view(VIEW, SPACE).expect("a view surface").content {
        Content::Tree { header, .. } => header,
        other => panic!("not a tree: {other:?}"),
    }
}

fn active_tab(node: &view::Node) -> String {
    let NodeKind::Tabs { tabs } = &node.kind else {
        panic!("not tabs: {node:?}")
    };
    let active = tabs.iter().find(|tab| tab.active).expect("one is active");
    active.label.clone()
}

#[test]
fn a_header_is_bound_before_its_body_in_one_id_space() {
    let mut extension = headed(
        vec![trailing(vec![
            n(NodeName::Badge).arg("{waiting} waiting").when("waiting"),
            n(NodeName::Text).arg("gone").when("gone"),
            tabs(Some("tab"), &["phases", "log"]),
        ])],
        vec![
            n(NodeName::Text).arg("phases").show("tab", "phases").item(),
            n(NodeName::Text).arg("log").show("tab", "log").item(),
        ],
    );
    extension.set_data(SOURCE, Ok(json!({ "waiting": 2 })));
    let header = header_of(&extension).expect("a row");
    assert_eq!(header.title, Heading::Surface);
    let ids: Vec<usize> = header.trailing.iter().map(|node| node.id).collect();
    assert_eq!(ids, [0, 1], "the header's nodes are numbered first");
    let body = tree(&extension);
    assert!(nodes(&body).iter().all(|node| node.id > 1), "{body:#?}");
    assert_eq!(texts(&body), ["phases"]);

    extension.hit(VIEW, act(1, NodeAct::Tab(1)), SPACE, None);
    assert_eq!(texts(&tree(&extension)), ["log"]);
    assert_eq!(
        active_tab(&header_of(&extension).unwrap().trailing[1]),
        "log"
    );

    let trace = extension.trace(VIEW).expect("a trace");
    let listed = &trace.regions[&Region::HeaderTrailing];
    assert_eq!(listed.len(), 3);
    assert_eq!(
        listed[1].absent,
        [Absence::When {
            field: "gone".into(),
            missing: true
        }]
    );
    extension.header_left_out(VIEW, &[0]);
    let trace = extension.trace(VIEW).expect("a trace");
    let listed = &trace.regions[&Region::HeaderTrailing];
    assert_eq!(listed[0].absent, [Absence::NoRoom]);
    assert_eq!(listed[2].absent, []);
    extension.header_left_out(VIEW, &[]);
    let trace = extension.trace(VIEW).expect("a trace");
    assert_eq!(trace.regions[&Region::HeaderTrailing][0].absent, []);
}

/// The check asks a header's `Tabs` for an `id`; a view it never saw still
/// keeps the two apart.
#[test]
fn an_idless_control_in_a_header_never_shares_state_with_the_bodys_first() {
    let mut extension = headed(
        vec![trailing(vec![tabs(None, &["a", "b"])])],
        vec![tabs(None, &["a", "b"]).item()],
    );
    extension.set_data(SOURCE, Ok(json!({})));
    extension.hit(VIEW, act(0, NodeAct::Tab(1)), SPACE, None);
    assert_eq!(active_tab(&header_of(&extension).unwrap().trailing[0]), "b");
    let body = first(&tree(&extension), |kind| {
        matches!(kind, NodeKind::Tabs { .. })
    });
    assert_eq!(active_tab(&body), "a", "the body's first is its own");
}

#[test]
fn a_written_title_never_reaches_the_surfaces_name() {
    let long = "x".repeat(4_000);
    for (title, drawn) in [
        (Fill::Text("Mine".into()), Some("Mine")),
        (Fill::Text("Mi\u{7}\u{1b}[31mne".into()), None),
        (Fill::Text(long), None),
        (Fill::Hidden, None),
        (Fill::Nodes(vec![tabs(Some("tab"), &["Mine"]).item()]), None),
    ] {
        let mut extension = headed(
            vec![(Region::HeaderTitle, title)],
            vec![n(NodeName::Text).arg("body").item()],
        );
        extension.set_data(SOURCE, Ok(json!({})));
        for surface in extension.surfaces() {
            assert_eq!(surface.title, "GSD");
        }
        let view = extension.view(VIEW, SPACE).expect("drawn");
        assert_eq!(view.title[0].text, "GSD");
        if let Some(Header {
            title: Heading::Text(text),
            ..
        }) = header_of(&extension)
        {
            assert!(!text.chars().any(char::is_control), "{text:?}");
            assert!(text.chars().count() < 1_000, "{} long", text.len());
            assert!(drawn.is_none_or(|drawn| drawn == text), "{text}");
        }
    }
}

#[test]
fn a_headers_rows_follow_the_view_and_its_state_and_never_the_data() {
    let body = || vec![n(NodeName::Text).arg("body").item()];
    let absent = || trailing(vec![n(NodeName::Badge).arg("{late}").when("late")]);
    let hidden = || (Region::HeaderTitle, Fill::Hidden);
    let rows = |extension: &DeclaredExtension| {
        let builds = extension.builds();
        let rows = extension.header_rows(VIEW);
        assert_eq!(extension.builds(), builds, "asking builds nothing");
        let drawn = header_of(extension);
        assert_eq!(rows, u16::from(drawn.is_some()), "as it is drawn");
        (rows, drawn)
    };
    for (regions, written) in [
        (vec![], 1),
        (vec![(Region::HeaderTitle, Fill::Text("Mine".into()))], 1),
        (vec![absent()], 1),
        (vec![hidden(), absent()], 1),
        (vec![hidden()], 0),
    ] {
        let mut extension = headed(regions, body());
        assert_eq!(rows(&extension).0, written, "waiting");
        for data in [json!({}), json!({ "late": 3 })] {
            extension.set_data(SOURCE, Ok(data));
            assert_eq!(rows(&extension).0, written, "bound");
        }

        let host_headed = Some(Header::default());
        extension.set_data(SOURCE, Err("the script failed".into()));
        assert_eq!(rows(&extension), (1, host_headed.clone()), "failed");
        extension.withhold(SOURCE.to_owned(), "needs review".into());
        assert_eq!(rows(&extension), (1, host_headed.clone()), "withheld");

        let mut elsewhere = DeclaredExtension::new(extension.compiled().clone(), "en");
        elsewhere.open(VIEW, &super::source_tests::checkout("/work/a"));
        let host = super::source_tests::Answering::with(uze_contract::Answer::not_here("no git"));
        for job in elsewhere.jobs() {
            let answer = (job.run)(&host);
            elsewhere.absorb(answer);
        }
        assert!(matches!(
            elsewhere.trace(VIEW).expect("a trace").data,
            DataState::NotHere(_)
        ));
        assert_eq!(rows(&elsewhere), (1, host_headed), "not here");
    }
}

#[test]
fn literal_tabs_draw_and_answer_before_the_first_answer() {
    let mut extension = headed(
        vec![trailing(vec![
            n(NodeName::Text).arg("now"),
            n(NodeName::Badge).arg("{late}"),
            tabs(Some("tab"), &["phases", "log"]),
            n(NodeName::Button)
                .arg("refresh")
                .literal("action", json!("refresh")),
        ])],
        vec![n(NodeName::Text).arg("log").show("tab", "log").item()],
    );
    let waiting = header_of(&extension).expect("a row");
    assert_eq!(waiting.trailing.len(), 1, "{waiting:#?}");
    assert_eq!(active_tab(&waiting.trailing[0]), "phases");
    assert!(matches!(tree(&extension).kind, NodeKind::Notice { .. }));
    extension.hit(
        VIEW,
        act(waiting.trailing[0].id, NodeAct::Tab(1)),
        SPACE,
        None,
    );
    extension.set_data(SOURCE, Ok(json!({ "late": 1 })));
    let bound = header_of(&extension).expect("a row");
    assert_eq!(bound.trailing.len(), 4);
    assert_eq!(active_tab(&bound.trailing[2]), "log", "the choice is kept");
    assert_eq!(texts(&tree(&extension)), ["log"]);

    let titled = |tabs: N| {
        headed(
            vec![(Region::HeaderTitle, Fill::Nodes(vec![tabs.item()]))],
            vec![n(NodeName::Text).arg("body").item()],
        )
    };
    let literal = titled(tabs(Some("tab"), &["phases", "log"]));
    assert!(matches!(
        header_of(&literal).unwrap().title,
        Heading::Node(_)
    ));
    for from_data in [
        n(NodeName::Tabs)
            .literal("id", json!("tab"))
            .child(n(NodeName::Tab).arg("all"))
            .child(n(NodeName::Tab).arg("{.}").each("names")),
        tabs(Some("tab"), &["all {n}", "log"]),
        tabs(Some("tab"), &["all", "log"]).unless("single"),
    ] {
        let mut extension = titled(from_data);
        assert_eq!(header_of(&extension).unwrap().title, Heading::Surface);
        extension.set_data(SOURCE, Ok(json!({ "names": ["a", "b"] })));
        assert!(matches!(
            header_of(&extension).unwrap().title,
            Heading::Node(_)
        ));
    }
}

/// A drawer stands beside the agent's prompt, so its keys do what it shows
/// a control for and no more; any other surface answers what it declares.
#[test]
fn a_drawer_answers_an_action_while_it_shows_a_control_for_it() {
    let button = |label: &str, action: &str| {
        n(NodeName::Button)
            .arg(label)
            .literal("action", json!(action))
    };
    let view = headed(
        vec![trailing(vec![
            button("sync", "sync"),
            button("stop", "stop").when("running"),
        ])],
        vec![
            button("start", "start").unless("running").item(),
            button("take", "take").prop("item", "{next}").item(),
            n(NodeName::List)
                .literal("id", json!("rows"))
                .literal("action", json!("read"))
                .each("rows")
                .child(n(NodeName::Text).arg("{.}"))
                .item(),
        ],
    );
    let all = [
        "sync", "stop", "start", "take", "read", "unshown", "copy", "call",
    ];
    let hosted = |slot: uze_contract::Slot| {
        let mut compiled = view.compiled().clone();
        compiled.manifest.surfaces[0].slot = slot;
        compiled.manifest.actions = all
            .iter()
            .map(|id| uze_contract::ActionDecl {
                id: (*id).to_owned(),
                label: (*id).to_owned(),
                on: VIEW.to_owned(),
                key: None,
                confirm: None,
                does: match *id {
                    "stop" | "copy" => uze_contract::Does::Clipboard("{.}".to_owned()),
                    "call" => uze_contract::Does::Call {
                        function: "call".to_owned(),
                        file: None,
                    },
                    _ => uze_contract::Does::Refresh(vec![SOURCE.to_owned()]),
                },
                with: Vec::new(),
                then: None,
            })
            .collect();
        DeclaredExtension::new(compiled, "en")
    };
    let answers = |extension: &mut DeclaredExtension| -> Vec<&str> {
        let said: Vec<&str> = all
            .into_iter()
            .filter(|action| extension.answers(VIEW, action))
            .collect();
        for action in all {
            let before = extension.recorded().len();
            extension.press(VIEW, action, None);
            let ran = extension.recorded().len() > before;
            assert_eq!(ran, said.contains(&action), "{action}");
        }
        said
    };

    let mut drawer = hosted(uze_contract::Slot::Drawer);
    assert_eq!(answers(&mut drawer), [""; 0], "waiting");
    drawer.set_data(
        SOURCE,
        Ok(json!({ "next": { "id": 1 }, "rows": ["a", "b"] })),
    );
    assert_eq!(answers(&mut drawer), ["sync", "start"]);
    drawer.command(VIEW, Command::SelectNext, SPACE, None);
    // `stop` acts on a row too, but the view has a control for it.
    let chosen = ["sync", "start", "take", "read", "copy", "call"];
    assert_eq!(answers(&mut drawer), chosen, "with a row to hand over");
    drawer.header_left_out(VIEW, &[0]);
    assert_eq!(answers(&mut drawer), chosen, "no room is no absence");
    drawer.set_data(SOURCE, Ok(json!({ "running": true })));
    assert_eq!(answers(&mut drawer), ["sync", "stop"]);
    drawer.set_data(SOURCE, Err("no answer".into()));
    assert_eq!(answers(&mut drawer), [""; 0], "failed");
    drawer.set_data(SOURCE, Ok(json!({})));
    drawer.withhold(SOURCE.to_owned(), "needs review".into());
    assert_eq!(answers(&mut drawer), [""; 0], "withheld");

    let mut view = hosted(uze_contract::Slot::View);
    assert_eq!(answers(&mut view), all);
}

#[test]
fn a_preference_decides_what_a_region_draws() {
    let extension = headed(
        vec![trailing(vec![
            n(NodeName::Text).arg("{pref.label}"),
            n(NodeName::Badge).arg("totals").when("pref.totals"),
        ])],
        vec![n(NodeName::Text).arg("body").item()],
    );
    let mut compiled = extension.compiled().clone();
    let preference = |name: &str, kind, default| uze_contract::PreferenceDecl {
        name: name.to_owned(),
        label: name.to_owned(),
        kind,
        default,
    };
    compiled.manifest.preferences = vec![
        preference("totals", uze_contract::PreferenceKind::Toggle, json!(true)),
        preference("label", uze_contract::PreferenceKind::Text, json!("open")),
    ];
    let mut extension = DeclaredExtension::new(compiled, "en");
    extension.set_data(SOURCE, Ok(json!({})));
    extension.configure(&json!({}));
    let drawn = |extension: &DeclaredExtension| -> Vec<String> {
        header_of(extension)
            .unwrap()
            .trailing
            .iter()
            .flat_map(|node| match &node.kind {
                NodeKind::Badge { text, .. } => vec![text.clone()],
                _ => texts(node),
            })
            .collect()
    };
    assert_eq!(drawn(&extension), ["open", "totals"]);
    extension.configure(&json!({ "totals": false, "label": "mine" }));
    assert_eq!(drawn(&extension), ["mine"]);
}

#[test]
fn a_fixtures_addresses_are_judged() {
    let link = n(NodeName::Text)
        .arg("{title}")
        .prop("href", "{url}")
        .item();
    let row = n(NodeName::List)
        .each("rows")
        .literal("action", json!("open"))
        .child(n(NodeName::Text).arg("{title}"))
        .item();
    let gaps = |url: &str| -> Vec<super::Gap> {
        let data = json!({"title": "On", "url": url, "rows": [
            {"title": "a", "url": url}, {"title": "no address"},
        ]});
        let mut compiled = extension(compiled_view(
            vec![link.clone(), row.clone()],
            Vec::new(),
            Vec::new(),
        ));
        compiled.manifest.wants = vec![uze_contract::Grant::OpenUrl("gitlab.com".to_owned())];
        compiled.manifest.actions = vec![uze_contract::ActionDecl {
            id: "open".to_owned(),
            label: "Open".to_owned(),
            on: VIEW.to_owned(),
            key: None,
            confirm: None,
            does: uze_contract::Does::OpenUrl("{url}".to_owned()),
            with: Vec::new(),
            then: None,
        }];
        let fixtures = BTreeMap::from([(SOURCE.to_owned(), data)]);
        super::fixture_gaps(&compiled, &fixtures, "en")
            .into_iter()
            .map(|found| found.gap)
            .collect()
    };
    assert_eq!(gaps("https://gitlab.com/a"), []);
    for (url, why) in [
        (
            "http://gitlab.com/a",
            uze_contract::AddressRefused::NotHttps,
        ),
        (
            "https://github.com/a",
            uze_contract::AddressRefused::NotAllowed("github.com".to_owned()),
        ),
    ] {
        let found = gaps(url);
        assert!(found.contains(&super::Gap::Link(why.clone())), "{found:?}");
        let page = super::Gap::Page {
            action: "open".to_owned(),
            why,
        };
        assert!(found.contains(&page), "{found:?}");
        assert_eq!(found.len(), 2, "each once: {found:?}");
    }
}

#[test]
fn a_text_whose_address_is_refused_or_missing_is_drawn_as_text() {
    let items =
        ["{url}", "{none}"].map(|href| n(NodeName::Text).arg("{title}").prop("href", href).item());
    let data = json!({"title": "On", "url": "http://gitlab.com/a"});
    let engine = hosted(items.to_vec(), data);
    assert_eq!(tree(&engine).children.len(), 2);
}
