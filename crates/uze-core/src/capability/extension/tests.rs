use std::path::Path;

use serde_json::json;
use uze_contract::binding::{Path as DataPath, Scope};
use uze_contract::{
    Binding, CompiledView, Condition, Fill, Identity, Item, NodeName, Region, RegionSpec, Slot,
};
use uze_testkit::temp::TempDir;

use super::*;

const MANIFEST: &str = r#"// extension.kdl
protocol 1
id "gsd-band"
name "GSD band"
description "O milestone GSD do checkout"
surface "board" slot="view" view="board.uze" source="board"
surface "summary" slot="section" view="board.uze" source="board" title="GSD"
source "board" { fixture "fixtures/board.json"; }
"#;

const BOARD: &str = r#"template "phase-row" {
    Row gap=1 {
        Text "{number}" min-width=3
        Text "{name}" grow=#true truncate=#true
        Marks {
            Mark role="{d}"
            Mark role="{p}"
            Mark role="{e}"
        }
        Pips done="{summaries}" total="{plans}" when="active"
        Text "{summaries}/{plans}" role="muted" when="finished"
        Text "{status}" role="{tone:e}"
    }
}

lookup "tone" default="muted" {
    done "success"
    partial "warning"
}

lookup "t" locale="pt" { next "▶ executar fase"; }
lookup "t" locale="en" { next "▶ run phase"; }

Stack {
    Row align="center" {
        Activity agent="self"
        Text "GSD · {version} {name}" role="muted" grow=#true
        Tabs id="tab" {
            Tab "Fases" value="phases"
            Tab "Log" value="log"
        }
        Button "limpar" action="clear"
        Button "{t::next} {next.phase}" action="next" item="{next}" when="next"
    }
    Row gap=1 {
        Progress grow=#true {
            Segment each="phases" weight="{weight}" ratio="{ratio}" role="{e}"
        }
        Text "{percent}%"
        Text "· {done} de {total} fases" role="muted"
    }
    List each="phases" show="ui.tab=phases" {
        use "phase-row"
    }
    Log lines="{log}" show-any="ui.tab=log,ui.tab=phases"
}
"#;

fn identity(id: &str) -> Identity {
    Identity {
        marketplace: "market".into(),
        id: id.into(),
    }
}

/// A plugin directory holding `extensions/<id>/` with `files`.
fn plugin<T: AsRef<str>>(label: &str, extensions: &[(&str, &[(&str, T)])]) -> TempDir {
    let dir = TempDir::new(label);
    for (id, files) in extensions {
        for (file, text) in *files {
            let path = dir.join(EXTENSIONS_DIR).join(id).join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text.as_ref()).unwrap();
        }
    }
    dir
}

/// `view` as a component holding it alone.
fn as_view(view: &str) -> String {
    format!("<view>\n{view}\n</view>\n")
}

fn gsd_files(manifest: &str, board: &str) -> [(&'static str, String); 3] {
    [
        (MANIFEST_FILE, manifest.to_owned()),
        ("board.uze", as_view(board)),
        ("fixtures/board.json", "{}".to_owned()),
    ]
}

fn compile_in(dir: &Path, id: &str) -> Result<CompiledExtension, Vec<Diagnostic>> {
    compile(identity(id), &dir.join(EXTENSIONS_DIR).join(id))
}

/// A drawer over `board.uze`, with an action of each kind of key.
const DRAWER: &str = r#"protocol 1
id "gsd-band"
name "GSD band"
description "The milestone"
surface "board" slot="drawer" view="board.uze" source="board"
surface "other" slot="overlay" view="other.uze" source="board"
source "board" { fixture "fixtures/board.json"; }
action "refresh" label="Refresh" on="board" key="ctrl-r" { refresh "board"; }
action "keyless" label="Refresh" on="board" { refresh "board"; }
action "typed" label="Refresh" on="board" key="r" { refresh "board"; }
action "elsewhere" label="Refresh" on="other" key="ctrl-e" { refresh "board"; }
"#;

fn manifest_of(source: &str) -> uze_contract::Manifest {
    let mut report = Report::new(MANIFEST_FILE, source);
    let document = bounded::parse(&mut report).expect("the manifest parses");
    let decoded = manifest::decode(&document, "gsd-band", &mut report).expect("it decodes");
    assert_eq!(report.into_diagnostics(), []);
    decoded.manifest
}

/// Compiles `source` as a drawer's view, returning it or what is wrong
/// with it.
fn view(source: &str) -> Result<CompiledView, Vec<Diagnostic>> {
    view_in(source, DRAWER)
}

fn view_in(source: &str, manifest: &str) -> Result<CompiledView, Vec<Diagnostic>> {
    let manifest = manifest_of(manifest);
    let mut report = Report::new("board.uze", source);
    let compiled = bounded::parse(&mut report)
        .map(|document| view::compile(&document, "board.uze", &manifest, &mut report));
    match compiled {
        Some(view) if report.diagnostics().is_empty() => Ok(view),
        _ => Err(report.into_diagnostics()),
    }
}

/// [`view_in`], with `more` regions than the surfaces have.
fn view_with(
    more: &[RegionSpec],
    source: &str,
    manifest: &str,
) -> Result<CompiledView, Vec<Diagnostic>> {
    let regions: Vec<RegionSpec> = uze_contract::REGIONS.iter().chain(more).copied().collect();
    let manifest = manifest_of(manifest);
    let mut report = Report::new("board.uze", source);
    let document = bounded::parse(&mut report).expect("it parses");
    let view = view::compile_with(&regions, &document, "board.uze", &manifest, &mut report);
    match report.diagnostics() {
        [] => Ok(view),
        _ => Err(report.into_diagnostics()),
    }
}

fn refused(source: &str) -> Vec<Diagnostic> {
    match view(source) {
        Ok(_) => panic!("accepted:\n{source}"),
        Err(diagnostics) => diagnostics,
    }
}

fn the_one(source: &str) -> Diagnostic {
    let mut diagnostics = refused(source);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    diagnostics.remove(0)
}

fn first_node(view: &CompiledView) -> &uze_contract::Node {
    match &view.items[0] {
        Item::Node(node) => node,
        other => panic!("{other:?}"),
    }
}

fn path(scope: Scope, segments: &[&str]) -> DataPath {
    DataPath {
        scope,
        segments: segments.iter().map(|s| (*s).to_owned()).collect(),
    }
}

#[test]
fn a_drawer_surface_compiles() {
    let manifest = MANIFEST.replace(
        r#"surface "summary" slot="section""#,
        r#"surface "summary" slot="drawer""#,
    );
    let dir = plugin(
        "extension-gsd",
        &[("gsd-band", &gsd_files(&manifest, BOARD))],
    );
    let compiled = compile_in(dir.path(), "gsd-band").expect("a drawer compiles");
    assert_eq!(
        compiled.manifest.surface("summary").unwrap().slot,
        Slot::Drawer
    );
}

#[test]
fn the_gsd_band_compiles_into_both_surfaces() {
    let dir = plugin(
        "extension-gsd",
        &[("gsd-band", &gsd_files(MANIFEST, BOARD))],
    );
    let compiled = compile_in(dir.path(), "gsd-band").expect("the gsd band compiles");
    assert_eq!(compiled.identity, identity("gsd-band"));
    assert_eq!(compiled.manifest.surfaces.len(), 2);
    assert_eq!(
        compiled.views.len(),
        1,
        "one view file serves both surfaces"
    );
    let board = compiled.view_of("board").unwrap();
    assert_eq!(compiled.view_of("summary"), Some(board));
    assert_eq!(
        compiled.manifest.surface("summary").unwrap().slot,
        Slot::Section
    );

    assert_eq!(board.file, "board.uze");
    assert_eq!(board.templates.len(), 1);
    assert_eq!(board.lookups.len(), 3);
    let stack = first_node(board);
    assert_eq!(stack.name, NodeName::Stack);
    assert_eq!(stack.children.len(), 4);
    let Item::Node(list) = &stack.children[2] else {
        panic!()
    };
    assert_eq!(list.each, Some(path(Scope::Item, &["phases"])));
    assert_eq!(
        list.condition,
        Some(Condition::Show {
            id: "tab".into(),
            value: "phases".into()
        })
    );
    assert_eq!(
        list.children,
        vec![Item::Use {
            template: "phase-row".into(),
            span: match &list.children[0] {
                Item::Use { span, .. } => *span,
                Item::Node(_) => unreachable!(),
            }
        }]
    );
    let Item::Node(progress_row) = &stack.children[1] else {
        panic!()
    };
    let Item::Node(progress) = &progress_row.children[0] else {
        panic!()
    };
    let Item::Node(segment) = &progress.children[0] else {
        panic!()
    };
    assert_eq!(
        segment.props["weight"],
        Binding::Ref(path(Scope::Item, &["weight"])),
        "a lone reference keeps its type"
    );
    assert_eq!(progress_row.props["gap"], Binding::Literal(json!(1)));
    let Item::Node(log) = &stack.children[3] else {
        panic!()
    };
    assert_eq!(
        log.condition,
        Some(Condition::ShowAny(vec![
            ("tab".into(), "log".into()),
            ("tab".into(), "phases".into())
        ]))
    );
}

#[test]
fn spans_point_back_at_the_source() {
    let compiled = view(BOARD).unwrap();
    let stack = first_node(&compiled);
    assert_eq!(&BOARD[stack.span.offset..stack.span.offset + 5], "Stack");
}

#[test]
fn a_lone_reference_keeps_its_type_and_mixed_text_is_text() {
    let compiled = view(
        r#"Progress { Segment weight="{plans}" role="{tone:e}"; }
lookup "tone" { partial "warning"; }
Text "{plans} planos""#,
    )
    .unwrap();
    let Item::Node(segment) = &first_node(&compiled).children[0] else {
        panic!()
    };
    assert_eq!(
        segment.props["weight"],
        Binding::Ref(path(Scope::Item, &["plans"]))
    );
    assert!(matches!(segment.props["role"], Binding::Lookup { ref table, .. } if table == "tone"));
    let Item::Node(text) = &compiled.items[1] else {
        panic!()
    };
    assert!(matches!(&text.args[0], Binding::Text(parts) if parts.len() == 2));
}

#[test]
fn a_catalog_node_in_the_wrong_case_is_named() {
    let diagnostic = the_one("Text \"a\"\nstack {\n}");
    assert_eq!((diagnostic.line, diagnostic.column), (2, 1));
    assert!(diagnostic.message.contains("PascalCase"), "{diagnostic}");
    assert_eq!(diagnostic.suggestion.as_deref(), Some("write `Stack`"));
    assert_eq!(
        the_one("Template \"x\" { Text \"a\"; }")
            .suggestion
            .as_deref(),
        Some("write `template`")
    );
    let unknown = the_one("Heatmap { }");
    assert!(unknown.suggestion.unwrap().contains("Stack, Row"));
}

#[test]
fn a_brace_pasted_from_jsx_is_caught() {
    let diagnostic = the_one("Stack {\n    Text {id}\n}");
    assert_eq!((diagnostic.line, diagnostic.column), (2, 10));
    assert!(
        diagnostic.message.contains("`Text` takes a string"),
        "{diagnostic}"
    );
    assert_eq!(
        diagnostic.suggestion.as_deref(),
        Some("write `Text \"{id}\"`")
    );
}

#[test]
fn arguments_are_counted() {
    let missing = the_one("Badge role=\"info\"");
    assert!(
        missing
            .message
            .contains("takes one argument, and none is given"),
        "{missing}"
    );
    let extra = the_one("Text \"a\" \"b\"");
    assert_eq!((extra.line, extra.column), (1, 10));
    assert!(extra.message.contains("takes one argument"), "{extra}");
    let leaf = the_one("Text \"a\" {\n    Text \"b\"\n}");
    assert!(leaf.message.contains("holds no other nodes"), "{leaf}");
}

#[test]
fn a_repeated_property_is_refused_rather_than_resolved() {
    let diagnostic = the_one(r#"Button "Go" action="a" action="b""#);
    assert_eq!((diagnostic.line, diagnostic.column), (1, 24));
    assert!(
        diagnostic
            .message
            .contains("`action` is given more than once"),
        "{diagnostic}"
    );
}

#[test]
fn an_unknown_property_lists_what_the_node_takes() {
    let diagnostic = the_one(r#"Text "a" colour="red""#);
    assert!(
        diagnostic
            .message
            .contains("`Text` has no property `colour`")
    );
    assert!(diagnostic.suggestion.as_deref().unwrap().contains("`role`"));
    let case = the_one(r#"Text "a" Role="muted""#);
    assert_eq!(
        case.suggestion.as_deref(),
        Some("properties are kebab-case: write `role=`")
    );
}

#[test]
fn type_annotations_are_refused() {
    let diagnostics = refused(r#"(widget)Text "a" role=(name)"muted""#);
    assert_eq!(diagnostics.len(), 2, "{diagnostics:#?}");
    assert_eq!(diagnostics[0].column, 1);
    assert!(diagnostics[0].message.contains("`(widget)`"));
    assert_eq!(diagnostics[1].column, 23);
}

#[test]
fn a_v1_boolean_gets_its_v2_form() {
    let diagnostic = the_one(r#"Toggle "Compact" id="x" on=true"#);
    assert!(diagnostic.message.contains("#true"), "{diagnostic}");
    assert_eq!((diagnostic.line, diagnostic.column), (1, 28));
}

#[test]
fn a_colour_value_is_not_a_role() {
    let diagnostic = the_one(r##"Text "a" role="#ff0000""##);
    assert!(
        diagnostic.suggestion.unwrap().contains("muted"),
        "the roles are listed"
    );
    let mixed = the_one(r#"Text "a" role="tone-{e}""#);
    assert!(mixed.message.contains("one role"), "{mixed}");
}

#[test]
fn a_box_takes_roles_and_sizes_and_refuses_a_colour_or_a_share_past_whole() {
    let ground = the_one(r##"Box ground="#5b5bf7" { Text "a"; }"##);
    assert!(
        ground.suggestion.unwrap().contains("info"),
        "a ground is a role, and the roles are listed"
    );
    let border = the_one(r##"Box border="line" border-role="#5b5bf7" { Text "a"; }"##);
    assert!(border.message.contains("role"), "{border}");
    let share = the_one(r#"Box width="120%" { Text "a"; }"#);
    assert!(share.message.contains("percentage"), "{share}");
    for accepted in [
        r#"Box direction="row" wrap=#true width="20%" padding-x=1 ground="info" tone="soft" { Text "a"; }"#,
        r#"Box width=12 height=3 border="round" border-role="faint" { Progress ratio=1 style="line"; }"#,
    ] {
        assert!(
            view(accepted).is_ok(),
            "{accepted}: {:#?}",
            view(accepted).err()
        );
    }
}

#[test]
fn identity_is_never_interpolated() {
    let diagnostic = the_one(r#"Button "Go" action="{kind}""#);
    assert!(
        diagnostic.message.contains("`action` must be a literal"),
        "{diagnostic}"
    );
    assert!(
        the_one(r#"List each="{phases}" { Text "a"; }"#)
            .message
            .contains("must be a literal")
    );
    assert!(
        the_one(r#"Tabs id="my tab" { Tab "a" value="a"; }"#)
            .message
            .contains("`id`")
    );
}

#[test]
fn a_sticky_node_is_refused_where_it_could_not_stay() {
    view("Tabs id=\"t\" sticky=#true show=\"ui.t=a\" { Tab \"a\"; }\nList each=\"rows\" { Text \"{name}\"; }")
        .expect("a head over what scrolls");

    let after =
        the_one("List each=\"rows\" { Text \"{name}\"; }\nRow sticky=#true { Text \"x\"; }");
    assert_eq!((after.line, after.column), (2, 1), "{after}");
    assert!(after.message.contains("before everything that scrolls"));

    let deep = the_one("List each=\"rows\" {\n    Row sticky=#true { Text \"{name}\"; }\n}");
    assert_eq!((deep.line, deep.column), (2, 5), "{deep}");
    assert!(deep.message.contains("only what opens the view"));

    let repeated = the_one("Badge \"{name}\" each=\"rows\" sticky=#true\nText \"x\"");
    assert!(
        repeated
            .suggestion
            .unwrap()
            .contains("one `Row sticky=#true`")
    );

    let data = the_one("Text \"a\" sticky=\"{pinned}\"\nText \"b\"");
    assert!(data.message.contains("never depends on data"), "{data}");

    let broken = the_one("Text \"a\" sticky=#true\nText \"b\" colour=\"red\"");
    assert!(broken.message.contains("`colour`"), "{broken}");
}

#[test]
fn words_counts_and_flags_are_checked() {
    assert!(
        the_one(r#"Row align="middle" { }"#)
            .suggestion
            .unwrap()
            .contains("start, center, end")
    );
    assert!(
        the_one(r#"Row gap="2" { }"#)
            .suggestion
            .unwrap()
            .contains("write `2`")
    );
    assert!(
        the_one(r#"Row gap=-1 { }"#)
            .message
            .contains("a whole number")
    );
    assert!(
        the_one(r#"Text "a" strong="yes""#)
            .message
            .contains("`#true` or `#false`")
    );
    assert!(
        the_one(r#"Text "a" strong=1"#)
            .message
            .contains("`#true` or `#false`")
    );
    assert!(view(r#"Text "a" strong="{bold}" min-width="{w}""#).is_ok());
}

#[test]
fn an_expression_is_not_a_reference() {
    let diagnostic = the_one(r#"Text "{done > 0}""#);
    assert!(
        diagnostic.message.contains("computes nothing"),
        "{diagnostic}"
    );
    assert!(
        the_one(r#"Text "a" when="done > 0""#)
            .message
            .contains("is not a field")
    );
}

#[test]
fn conditions_are_one_per_node_and_name_declared_state() {
    assert!(
        the_one(r#"Text "a" when="x" unless="y""#)
            .message
            .contains("takes one of")
    );
    let parsed = view(
        r#"Tabs id="tab" { Tab "a" value="phases"; }
Text "a" show="ui.tab=phases""#,
    )
    .unwrap();
    let Item::Node(text) = &parsed.items[1] else {
        panic!()
    };
    assert_eq!(
        text.condition,
        Some(Condition::Show {
            id: "tab".into(),
            value: "phases".into()
        })
    );
    assert!(
        the_one(r#"Text "a" show="tab=phases""#)
            .message
            .contains("does not compare")
    );
    let undeclared = the_one(r#"Text "a" show="ui.tab=phases""#);
    assert!(undeclared.message.contains("never set"));
    assert!(undeclared.suggestion.unwrap().contains("`Table`"));
    let missing = the_one(
        r#"Tabs id="tab" { Tab "a" value="phases"; }
Text "a" show="ui.tab=log""#,
    );
    assert!(missing.message.contains("no choice `log`"), "{missing}");
    assert!(
        view(
            r#"Toggle "Compact" id="compact"
Text "a" show="ui.compact=true""#
        )
        .is_ok()
    );
}

#[test]
fn children_are_the_ones_a_node_holds() {
    let diagnostic = the_one(r#"Marks { Text "a"; }"#);
    assert!(diagnostic.message.contains("`Marks` does not hold `Text`"));
    assert_eq!(diagnostic.suggestion.as_deref(), Some("`Marks` holds Mark"));
    assert!(
        the_one(r#"Stack { lookup "t" { a "b"; }; }"#)
            .message
            .contains("only at the top")
    );
    let part = the_one(r#"Segment weight=1"#);
    assert_eq!(part.message, "`Segment` is drawn only inside Progress");
    assert!(
        view(
            r#"template "bar" { Segment weight=1; }
Progress { use "bar"; }"#
        )
        .is_ok()
    );
}

#[test]
fn each_nests_at_most_twice() {
    assert!(view(r#"List each="a" { List each="b" { Text "{c}"; }; }"#).is_ok());
    let deep = the_one(r#"List each="a" { List each="b" { List each="c" { Text "x"; }; }; }"#);
    assert!(deep.message.contains("deeper than the 2"), "{deep}");
    let through = the_one(
        r#"template "inner" { List each="b" { Text "x"; }; }
template "outer" { List each="a" { use "inner"; }; }
List each="top" { use "outer"; }"#,
    );
    assert!(
        through.message.contains("through the template `outer`"),
        "{through}"
    );
}

#[test]
fn templates_are_named_used_and_acyclic() {
    let cycle = the_one(
        r#"template "a" { Stack { use "b"; }; }
template "b" { Stack { use "a"; }; }
Stack { use "a"; }"#,
    );
    assert!(cycle.message.contains("`a` → `b` → `a`"), "{cycle}");
    let missing = the_one(
        r#"template "row" { Text "a"; }
Stack { use "rows"; }"#,
    );
    assert!(missing.message.contains("no template `rows`"));
    assert_eq!(missing.suggestion.as_deref(), Some("did you mean `row`?"));
    assert!(
        the_one(
            r#"template "a" { }
Text "x""#
        )
        .message
        .contains("holds nothing")
    );
    assert!(
        the_one(
            r#"Stack { use "x" when="y"; }
template "x" { Text "a"; }"#
        )
        .message
        .contains("no property `when`")
    );
}

#[test]
fn lookups_carry_defaults_and_locales() {
    let compiled = view(
        r#"lookup "tone" default="muted" { done "success"; }
lookup "t" locale="pt" { next "executar"; }
lookup "t" locale="en" { next "run"; }
Text "{t::next}" role="{tone:e}""#,
    )
    .unwrap();
    let tone = &compiled.lookups[0];
    assert_eq!(tone.default.as_deref(), Some("muted"));
    assert_eq!(tone.entries["done"], "success");
    assert_eq!(
        uze_contract::compiled::look_up(&compiled.lookups, "t", "next", "pt"),
        Some("executar")
    );
    assert!(
        the_one(r#"Text "{nope:x}""#)
            .message
            .contains("no lookup table `nope`")
    );
    assert!(
        the_one(
            r#"lookup "t" { a "x"; a "y"; }
Text "a""#
        )
        .message
        .contains("given twice")
    );
    assert!(
        the_one(
            r#"lookup "t" { a "x"; }
lookup "t" { b "y"; }
Text "a""#
        )
        .message
        .contains("declared twice")
    );
}

#[test]
fn every_problem_in_a_view_is_reported_not_only_the_first() {
    let diagnostics = refused(
        "stack {\n    Text \"a\" colour=\"red\"\n    Button \"Go\" action=\"{kind}\"\n}\nHeatmap",
    );
    assert_eq!(diagnostics.len(), 2, "{diagnostics:#?}");
    let inner = refused(
        "Stack {\n    Text \"a\" colour=\"red\"\n    Button \"Go\" action=\"{kind}\"\n    Heatmap\n}",
    );
    assert_eq!(inner.len(), 3, "{inner:#?}");
    assert_eq!(
        inner.iter().map(|d| d.line).collect::<Vec<_>>(),
        vec![2, 3, 4]
    );
}

#[test]
fn every_file_of_an_extension_is_reported() {
    let manifest = MANIFEST.replace("fixtures/board.json", "fixtures/missing.json");
    let dir = plugin(
        "extension-all-files",
        &[("gsd-band", &gsd_files(&manifest, "stack {\n}\nText {id}"))],
    );
    let diagnostics = compile_in(dir.path(), "gsd-band").unwrap_err();
    let files: Vec<&str> = diagnostics.iter().map(|d| d.file.as_str()).collect();
    assert_eq!(
        files,
        vec![MANIFEST_FILE, "board.uze", "board.uze"],
        "{diagnostics:#?}"
    );
    assert!(diagnostics[0].message.contains("fixtures/missing.json"));
    assert_eq!(diagnostics[0].line, 8);
}

#[test]
fn a_surface_naming_a_missing_view_or_one_outside_is_refused() {
    let manifest = MANIFEST.replace(
        "view=\"board.uze\" source=\"board\" title",
        "view=\"other.uze\" source=\"board\" title",
    );
    let dir = plugin(
        "extension-missing-view",
        &[("gsd-band", &gsd_files(&manifest, BOARD))],
    );
    let diagnostics = compile_in(dir.path(), "gsd-band").unwrap_err();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    assert!(
        diagnostics[0]
            .message
            .contains("`other.uze` does not exist")
    );
    assert_eq!(diagnostics[0].line, 7);
}

#[test]
fn a_script_must_be_a_file_inside_the_extension() {
    let manifest = format!(
        "{}action \"archive\" label=\"Archive\" on=\"board\" {{ call \"archive\" in=\"archive.uze\"; }}\n",
        MANIFEST.replace("fixture \"fixtures/board.json\"", "script \"board.uze\"")
    );
    let missing = plugin(
        "extension-missing-script",
        &[("gsd-band", &gsd_files(&manifest, BOARD))],
    );
    let diagnostics = compile_in(missing.path(), "gsd-band").unwrap_err();
    let messages: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        // `board.uze` is there, holding the view; whether it holds a
        // script is the check's to say, which compiles it.
        vec!["the script `archive.uze` does not exist in the extension's directory"]
    );
    let present = plugin(
        "extension-present-script",
        &[(
            "gsd-band",
            &[
                (MANIFEST_FILE, manifest.clone()),
                (
                    "board.uze",
                    format!(
                        "{}\n<script>\nfn answer(input, context) {{ #{{ data: #{{}} }} }}\n</script>\n",
                        as_view(BOARD)
                    ),
                ),
                (
                    "archive.uze",
                    "<script>\nfn answer(input, context) { #{ data: #{} } }\n</script>\n"
                        .to_owned(),
                ),
            ],
        )],
    );
    let compiled = compile_in(present.path(), "gsd-band").unwrap();
    assert_eq!(
        compiled.manifest.source("board").unwrap().script(),
        Some("board.uze")
    );
}

// A symbolic link needs a privilege on Windows that a test run may lack;
// Unix makes one freely.
#[cfg(unix)]
#[test]
fn a_view_linked_from_outside_the_extension_is_refused() {
    let dir = plugin(
        "extension-linked-view",
        &[("gsd-band", &gsd_files(MANIFEST, BOARD))],
    );
    let outside = dir.join("outside.uze");
    std::fs::write(&outside, as_view(BOARD)).unwrap();
    let view = dir.join(EXTENSIONS_DIR).join("gsd-band").join("board.uze");
    std::fs::remove_file(&view).unwrap();
    std::os::unix::fs::symlink(&outside, &view).unwrap();
    let diagnostics = compile_in(dir.path(), "gsd-band").unwrap_err();
    assert!(
        diagnostics[0].message.contains("leads outside"),
        "{diagnostics:#?}"
    );
}

#[test]
fn a_nesting_bomb_in_a_view_is_refused_before_parsing() {
    let bomb = "Stack {".repeat(400) + &"}".repeat(400);
    let dir = plugin(
        "extension-bomb",
        &[("gsd-band", &gsd_files(MANIFEST, &bomb))],
    );
    let diagnostics = compile_in(dir.path(), "gsd-band").unwrap_err();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].file, "board.uze");
    assert!(diagnostics[0].message.contains("deeper than the 32"));
}

#[test]
fn the_exponential_slashdash_input_is_refused_within_the_limit() {
    let started = std::time::Instant::now();
    let diagnostics = refused(&"a /-{\n".repeat(22));
    assert!(started.elapsed() < PARSE_LIMIT);
    assert!(diagnostics[0].message.contains("/-"));
}

#[test]
fn one_refused_extension_leaves_the_others_alone() {
    let reserved = MANIFEST.replace("\"gsd-band\"", "\"code\"");
    let newer = MANIFEST
        .replace("protocol 1", "protocol 2")
        .replace("\"gsd-band\"", "\"later\"");
    let dir = plugin(
        "extension-discovery",
        &[
            ("gsd-band", &gsd_files(MANIFEST, BOARD)),
            ("code", &gsd_files(&reserved, BOARD)),
            ("later", &gsd_files(&newer, BOARD)),
        ],
    );
    std::fs::create_dir_all(dir.join(EXTENSIONS_DIR).join("no-manifest")).unwrap();
    let found = discover(dir.path());
    let ids: Vec<&str> = found.iter().map(|found| found.id.as_str()).collect();
    assert_eq!(ids, vec!["code", "gsd-band", "later"]);
    let results: Vec<_> = found
        .iter()
        .map(|found| compile(identity(&found.id), &found.dir))
        .collect();
    let reserved = results[0].as_ref().unwrap_err();
    assert!(reserved[0].message.contains("reserved"), "{reserved:#?}");
    assert!(results[1].is_ok(), "{:#?}", results[1]);
    let later = results[2].as_ref().unwrap_err();
    assert!(later[0].message.contains("protocol 2") && later[0].message.contains("protocol 1"));
}

#[test]
fn a_plugin_without_extensions_has_none() {
    let dir = TempDir::new("extension-none");
    assert_eq!(discover(dir.path()), vec![]);
}

#[test]
fn a_diagnostic_reads_as_file_line_column() {
    let diagnostic = the_one("stack {\n}");
    assert_eq!(
        diagnostic.to_string(),
        "board.uze:1:1: `stack` is not a catalog node: catalog nodes are PascalCase (write `Stack`)"
    );
}

const A_TEST: &str = r##"test "the next step is offered" {
    surface "panel"
    given "session" fixture="fixtures/session.json"
    given "agents" json=#"{"busy": true}"#
    size 46 40
    theme "light"
    locale "pt"
    now 1761570125000
    expect-text "Fases"
    click "Activity"
    press "down"
    press-button "▶ next"
    scroll "down"
    scroll "up" 12
    expect-action "next" command="/gsd 43" count=2
    expect-absent "Button" because="next"
    expect-no-text "Deploy"
    snapshot "panel"
}
"##;

#[test]
fn a_test_file_decodes_its_world_and_steps_in_order() {
    let file = super::decode_test("tests/panel.test.kdl", A_TEST).expect("decodes");
    let test = &file.tests[0];
    assert_eq!(test.name, "the next step is offered");
    assert_eq!(test.world.surface, "panel");
    assert_eq!(test.world.size, Some((46, 40)));
    assert_eq!(test.world.theme, Some(uze_contract::ThemeName::Light));
    assert_eq!(test.world.locale.as_deref(), Some("pt"));
    assert_eq!(test.world.now_ms, Some(1_761_570_125_000));
    assert_eq!(test.world.given.len(), 2);
    assert_eq!(
        test.world.given[1].data,
        uze_contract::GivenData::Json(serde_json::json!({"busy": true}))
    );
    use uze_contract::StepKind::*;
    let kinds: Vec<_> = test.steps.iter().map(|step| step.kind.clone()).collect();
    assert_eq!(
        kinds,
        [
            ExpectText("Fases".into()),
            Click("Activity".into()),
            Press("down".into()),
            PressButton("▶ next".into()),
            Scroll {
                down: true,
                notches: 1,
            },
            Scroll {
                down: false,
                notches: 12,
            },
            ExpectAction {
                action: "next".into(),
                args: vec![
                    ("command".into(), serde_json::json!("/gsd 43")),
                    ("count".into(), serde_json::json!(2)),
                ],
            },
            ExpectAbsent {
                node: uze_contract::NodeName::Button,
                because: "next".into(),
            },
            ExpectNoText("Deploy".into()),
            Snapshot("panel".into()),
        ]
    );
}

#[test]
fn a_scroll_says_which_way_and_a_count_a_wheel_could_turn() {
    for wrong in [
        "scroll",
        "scroll \"left\"",
        "scroll 3",
        "scroll \"down\" 0",
        "scroll \"down\" 10001",
        "scroll \"down\" \"3\"",
    ] {
        let refused = super::decode_test(
            "tests/a.test.kdl",
            &format!("test \"a\" {{\n    surface \"x\"\n    {wrong}\n}}\n"),
        )
        .expect_err(wrong);
        assert_eq!(refused.len(), 1, "{wrong}: {refused:?}");
        let said = refused[0].to_string();
        assert!(
            said.starts_with("tests/a.test.kdl:3:5: `scroll` takes `\"down\"` or `\"up\"`"),
            "{wrong}: {said}"
        );
    }
}

#[test]
fn now_is_milliseconds_since_the_epoch_said_once() {
    let refused = super::decode_test(
        "tests/a.test.kdl",
        "test \"a\" {\n    surface \"x\"\n    now \"today\"\n}\ntest \"b\" {\n    surface \"x\"\n    now 1\n    now 2\n}\n",
    )
    .expect_err("refused");
    let said: Vec<String> = refused.iter().map(ToString::to_string).collect();
    assert!(
        said.iter()
            .any(|line| line.contains("`now` takes the milliseconds since the epoch")),
        "{said:?}"
    );
    assert!(
        said.iter().any(|line| line.contains("`now` is said twice")),
        "{said:?}"
    );
}

#[test]
fn a_misspelled_step_gets_the_nearest_and_a_test_needs_a_surface() {
    let refused = super::decode_test(
        "tests/a.test.kdl",
        "test \"a\" {\n    surface \"x\"\n    expect-txt \"Phases\"\n}\ntest \"b\" {\n    expect-text \"y\"\n}\n",
    )
    .expect_err("refused");
    let said: Vec<String> = refused.iter().map(ToString::to_string).collect();
    assert!(
        said.iter().any(|line| line
            .starts_with("tests/a.test.kdl:3:5: a test has no step `expect-txt`")
            && line.contains("did you mean `expect-text`?")),
        "{said:#?}"
    );
    assert!(
        said.iter().any(|line| line.contains("opens no surface")),
        "{said:#?}"
    );
}

#[test]
fn a_test_file_is_bounded_like_a_view() {
    let deep = format!(
        "test \"a\" {{ surface \"x\"; {}{} }}",
        "Stack {".repeat(400),
        "}".repeat(400)
    );
    let refused = super::decode_test("tests/deep.test.kdl", &deep).expect_err("refused");
    assert!(
        refused.iter().any(|d| d.message.contains("nest")),
        "{refused:?}"
    );
}

#[test]
fn test_files_are_found_under_tests_by_their_suffix() {
    let scratch = uze_testkit::temp::TempDir::new("test-files");
    let root = scratch.path();
    std::fs::create_dir_all(root.join("tests")).unwrap();
    for name in ["b.test.kdl", "a.test.kdl", "notes.md", "c.uze"] {
        std::fs::write(root.join("tests").join(name), "").unwrap();
    }
    assert_eq!(
        super::test_files(root),
        ["tests/a.test.kdl", "tests/b.test.kdl"]
    );
}

#[test]
fn a_misspelled_name_is_answered_with_the_nearest_one() {
    let view = |source: &str| -> Vec<String> {
        let mut report = Report::new("board.uze", source);
        let document = bounded::parse(&mut report).expect("parses");
        view::compile(&document, "board.uze", &manifest_of(DRAWER), &mut report);
        report
            .into_diagnostics()
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    let said = view("Tabel {\n}\n");
    assert!(
        said.iter()
            .any(|line| line.contains("`Tabel` is not a catalog node")
                && line.contains("did you mean `Table`?")),
        "{said:#?}"
    );
    let said = view("Text \"a\" rol=\"muted\"\n");
    assert!(
        said.iter()
            .any(|line| line.contains("did you mean `role=`?")),
        "{said:#?}"
    );
    let said = view("Text \"a\" role=\"mutd\"\n");
    assert!(
        said.iter()
            .any(|line| line.contains("did you mean `muted`?")),
        "{said:#?}"
    );
    let said = view("lookup \"tone\" { a \"success\"; }\nText \"a\" role=\"{tones:x}\"\n");
    assert!(
        said.iter()
            .any(|line| line.contains("did you mean `tone`?")),
        "{said:#?}"
    );
}

#[test]
fn a_template_reaching_a_cycle_it_is_not_on_is_refused_without_recursing() {
    let said = refused(
        r#"template "a" { Stack { use "b"; }; }
template "b" { Stack { use "c"; }; }
template "c" { Stack { use "b"; }; }
Stack { use "a"; }"#,
    );
    assert!(
        said.iter().any(|d| d.message.contains("`b` → `c` → `b`")),
        "{said:#?}"
    );
}

/// The audit's EXT-1 shape: `t0` holds one `Text`, each `tK` uses the one
/// below ten times, and the view uses the top one.
fn fan_out(levels: usize, fan: usize) -> String {
    let mut source = "template \"t0\" {\n    Text \"{t}\"\n}\n".to_owned();
    for level in 1..=levels {
        source.push_str(&format!("template \"t{level}\" {{\n"));
        for _ in 0..fan {
            source.push_str(&format!("    use \"t{}\"\n", level - 1));
        }
        source.push_str("}\n");
    }
    source + &format!("Row {{\n    use \"t{levels}\"\n}}\n")
}

#[test]
fn a_template_fan_out_past_the_bind_bound_is_refused_by_the_check() {
    let bomb = fan_out(12, 10);
    assert!(bomb.len() < 2048, "{}", bomb.len());
    let said = the_one(&bomb);
    assert!(said.message.contains("more than 20000 nodes"), "{said:?}");
    assert!(view(&fan_out(3, 10)).is_ok());
}

#[test]
fn a_block_on_a_leaf_whose_string_is_optional_is_said() {
    let said = the_one("Stack {\n    Rule {\n        Text \"hidden\"\n    }\n}");
    assert!(
        said.message.contains("`Rule` holds no other nodes"),
        "{said:?}"
    );
}

#[test]
fn a_part_node_placed_through_a_template_is_refused_like_one_written_there() {
    let said = the_one(
        r#"template "t" { Tab "x"; }
Row { use "t"; }"#,
    );
    assert!(
        said.message.contains("places a `Tab` in a `Row`"),
        "{said:?}"
    );
    let top = the_one(
        r#"template "t" { Mark; }
use "t""#,
    );
    assert!(top.message.contains("at the top of the view"), "{top:?}");
    assert!(
        view(
            r#"template "tabs" { Tab "a" value="a"; }
Tabs id="t" { use "tabs"; }"#
        )
        .is_ok()
    );
}

#[test]
fn a_lookups_locale_is_a_language_as_the_operators_is_read() {
    let said = the_one(
        r#"lookup "t" locale="pt-BR" { next "executar"; }
Text "{t::next}""#,
    );
    assert!(
        said.message.contains("`pt-BR` is not a language"),
        "{said:?}"
    );
    assert_eq!(said.suggestion.as_deref(), Some("write `locale=\"pt\"`"));
    assert!(view("lookup \"t\" locale=\"pt\" { next \"executar\"; }\nText \"{t::next}\"").is_ok());
}

#[test]
fn a_show_names_a_tab_by_its_label_and_a_template_leaves_the_choices_open() {
    assert!(
        view(
            r#"Tabs id="tab" { Tab "tasks"; Tab "Notes" value="notes"; }
Text "a" show="ui.tab=tasks""#
        )
        .is_ok()
    );
    assert!(
        view(
            r#"template "first" { Tab "Tasks" value="tasks"; }
Tabs id="tab" { use "first"; Tab "Notes" value="notes"; }
Text "a" show="ui.tab=tasks""#
        )
        .is_ok()
    );
    let refused = the_one(
        r#"Tabs id="tab" { Tab "tasks"; }
Text "a" show="ui.tab=task""#,
    );
    assert!(
        refused.message.contains("has no choice `task`"),
        "{refused:?}"
    );
}

/// What compiles from a load is what was read: a view swapped on disk
/// after the read changes nothing, and the same files compile alike from
/// either source.
#[test]
fn a_loaded_extension_compiles_from_its_bytes_alone() {
    let dir = plugin(
        "extension-loaded",
        &[("gsd-band", &gsd_files(MANIFEST, BOARD))],
    );
    let extension = dir.join(EXTENSIONS_DIR).join("gsd-band");
    let loaded = Loaded::read(&extension).expect("within the bounds");
    std::fs::write(extension.join("board.uze"), "Stack {").unwrap();
    std::fs::remove_file(extension.join("fixtures/board.json")).unwrap();

    let from_memory = compile_loaded(identity("gsd-band"), &loaded).expect("it compiles");
    assert!(
        compile_in(dir.path(), "gsd-band").is_err(),
        "the disk now holds a broken view and no fixture"
    );
    std::fs::write(extension.join("board.uze"), as_view(BOARD)).unwrap();
    std::fs::write(extension.join("fixtures/board.json"), "{}").unwrap();
    assert_eq!(Ok(from_memory), compile_in(dir.path(), "gsd-band"));
}

#[test]
fn a_loaded_extension_missing_a_file_says_so() {
    let mut files = std::collections::BTreeMap::new();
    files.insert(MANIFEST_FILE.to_owned(), MANIFEST.as_bytes().to_vec());
    files.insert("board.uze".to_owned(), as_view(BOARD).into_bytes());
    let errors = compile_loaded(identity("gsd-band"), &Loaded::from_files(files)).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("fixtures/board.json")),
        "{errors:?}"
    );
}

#[test]
fn a_packaged_script_needs_its_interpreters_grant_and_must_exist() {
    let manifest = |wants: &str| {
        MANIFEST.replace(
            "source \"board\" { fixture \"fixtures/board.json\"; }",
            &format!("{wants}\nsource \"board\" {{ run \"./bin/meter\"; }}"),
        )
    };
    let compile_with = |wants: &str, meter: &str| {
        let manifest = manifest(wants);
        let mut files = gsd_files(&manifest, BOARD).to_vec();
        if !meter.is_empty() {
            files.push(("bin/meter", meter.to_owned()));
        }
        let dir = plugin("extension-program", &[("gsd-band", &files)]);
        compile_in(dir.path(), "gsd-band")
    };
    let refused = compile_with("", "#!/usr/bin/env python3\nprint(1)\n").unwrap_err();
    assert!(
        refused[0]
            .message
            .contains("is a script run by `python3`, which needs `exec:python3`"),
        "{refused:?}"
    );
    compile_with(
        "wants \"exec:python3\"",
        "#!/usr/bin/env python3\nprint(1)\n",
    )
    .expect("granted interpreter");
    compile_with("", "\x7fELF").expect("a program of its own needs no grant");
    let missing = compile_with("", "").unwrap_err();
    assert!(
        missing[0].message.contains("the program `bin/meter`"),
        "{missing:?}"
    );
}

#[test]
fn a_select_holds_one_of_its_choices_and_show_names_one() {
    assert!(
        view(
            r#"Select "Sort" id="sort" { Choice "Newest" value="new"; Choice "Oldest" value="old"; }
Text "a" show="ui.sort=old""#
        )
        .is_ok()
    );
    let refused = the_one(
        r#"Select id="sort" { Choice "Newest" value="new"; }
Text "a" show="ui.sort=old""#,
    );
    assert!(refused.message.contains("no choice `old`"), "{refused}");
    let misplaced = refused_one_of(r#"Choice "Newest""#);
    assert!(misplaced.contains("Choice"), "{misplaced}");
}

fn refused_one_of(source: &str) -> String {
    refused(source)
        .iter()
        .map(|diagnostic| diagnostic.message.clone())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_list_filters_by_a_field_the_view_declares() {
    assert!(
        view(
            r#"Field "Filter" id="query" placeholder="name"
List each="rows" filter="ui.query" { Text "{name}"; }"#
        )
        .is_ok()
    );
    let undeclared = the_one(r#"List each="rows" filter="ui.query" { Text "{name}"; }"#);
    assert!(undeclared.message.contains("never set"), "{undeclared}");
    let not_ui = the_one(
        r#"Field id="query"
List each="rows" filter="query" { Text "{name}"; }"#,
    );
    assert!(
        not_ui.message.contains("names the UI value it filters by"),
        "{not_ui}"
    );
}

#[test]
fn a_form_holds_fields_and_names_its_action() {
    let compiled = view(
        r#"Form action="comment" submit="Comment" item="{.}" {
    Field "Comment" id="comment"
    Select "Tone" id="tone" { Choice "Kind"; Choice "Blunt"; }
}"#,
    )
    .expect("a form compiles");
    let form = first_node(&compiled);
    assert_eq!(form.name, NodeName::Form);
    assert_eq!(form.children.len(), 2);
    let interpolated = the_one(r#"Form action="{name}" { Field id="c"; }"#);
    assert!(
        interpolated.message.contains("action"),
        "an action is identity, never data: {interpolated}"
    );
}

#[test]
fn an_icon_glyph_written_loose_is_refused_and_named_with_icon_instead() {
    let loose = the_one("Text \"\u{f017} {total}\"");
    assert!(loose.message.contains("U+F017"), "{loose:?}");
    assert!(loose.suggestion.unwrap().contains("Icon"));
    assert!(the_one("Text \"⏱ today\"").message.contains("U+23F1"));
    let table = the_one("lookup \"state\" {\n    done \"🚀\"\n}\nText \"{state:phase}\"");
    assert!(table.message.contains("glyph written loose"), "{table:?}");

    view("Row {\n    Icon \"clock\" role=\"info\"\n    Text \"▶ ● ━ ↑ {total}\"\n}")
        .expect("text marks stay text");
}

#[test]
fn an_icon_names_the_hosts_or_one_the_manifest_declares() {
    let manifest = |icons: &str| {
        format!(
            "protocol 1\nid \"board\"\nname \"Board\"\ndescription \"A board.\"\n{icons}\nsurface \"board\" slot=\"view\" view=\"board.uze\" source=\"board\"\nsource \"board\" {{ fixture \"fixtures/board.json\"; }}\n"
        )
    };
    let board = "Row {\n    Icon \"clock\"\n    Icon \"kennel\"\n    Icon \"{state}\"\n}";

    let undeclared = manifest("");
    let dir = plugin(
        "icon-undeclared",
        &[("board", &gsd_files(&undeclared, board))],
    );
    let diagnostics = compile_in(dir.path(), "board").expect_err("kennel is no icon");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    assert!(
        diagnostics[0].message.contains("there is no icon `kennel`"),
        "{diagnostics:#?}"
    );

    let declared = manifest(r#"icon "kennel" nerd="\u{f0a43}" unicode="⌂" ascii="K""#);
    let dir = plugin("icon-declared", &[("board", &gsd_files(&declared, board))]);
    compile_in(dir.path(), "board").expect("a declared icon and one the data names both compile");
}

/// A board whose view is `view`, in a manifest declaring the icon `kennel`.
fn icon_files(view: &str) -> [(&'static str, String); 3] {
    gsd_files(
        "protocol 1\nid \"board\"\nname \"Board\"\ndescription \"A board.\"\nicon \"kennel\" nerd=\"\\u{f0a43}\" unicode=\"⌂\" ascii=\"K\"\nsurface \"board\" slot=\"view\" view=\"board.uze\" source=\"board\"\nsource \"board\" { fixture \"fixtures/board.json\"; }\n",
        view,
    )
}

/// What the check says of each icon `view` names, by the line of the view
/// it says it at.
fn icons_told(view: &str) -> Vec<(usize, String, String)> {
    let dir = plugin("icons-told", &[("board", &icon_files(view))]);
    compile_in(dir.path(), "board")
        .err()
        .unwrap_or_default()
        .into_iter()
        .map(|said| {
            let line = said.line - 1;
            (line, said.message, said.suggestion.unwrap_or_default())
        })
        .collect()
}

#[test]
fn an_unknown_icon_is_refused_with_what_it_is_close_to() {
    let long = "z".repeat(200);
    for (name, suggested) in [
        ("calender", "did you mean `calendar`?"),
        ("git-merge", "did you mean `merge` or `git-branch`?"),
        ("kennell", "did you mean `kennel`?"),
        ("zebra", "references/reference.md"),
        (&long, "references/reference.md"),
    ] {
        let told = icons_told(&format!("Icon \"{name}\""));
        let [(1, message, suggestion)] = told.as_slice() else {
            panic!("{told:#?}");
        };
        assert_eq!(*message, format!("there is no icon `{name}`"));
        assert!(suggestion.contains(suggested), "{name}: {suggestion}");
    }
}

#[test]
fn a_table_an_icon_reads_names_icons() {
    let lines = |view: &str| -> Vec<(usize, String)> {
        icons_told(view)
            .into_iter()
            .map(|(line, message, _)| (line, message.replace("there is no icon ", "")))
            .collect()
    };
    let at = |line: usize, name: &str| (line, format!("`{name}`"));

    let by_field = r#"Row { Icon "{mark:state}"; Text "{word:state}"; }
lookup "mark" {
    merged "git-merge"
    open ""
    done "check"
    home "kennel"
}
lookup "mark" locale="pt" default="zebra" {
    merged "merge"
}
lookup "word" { merged "git-merge"; }"#;
    assert_eq!(lines(by_field), [at(3, "git-merge"), at(8, "zebra")]);

    let by_key = r#"Icon "{mark::open}"
lookup "mark" default="zebra" {
    open "opened"
    merged "git-merge"
}
lookup "mark" locale="pt" default="zebra" {
    merged "git-merge"
}"#;
    assert_eq!(lines(by_key), [at(3, "opened"), at(6, "zebra")]);

    let in_template = r#"use "row"
template "row" { Icon "{mark:state}"; }
lookup "mark" { merged "git-merge"; }"#;
    assert_eq!(lines(in_template), [at(3, "git-merge")]);

    let installed: Vec<(String, Vec<u8>)> = icon_files(by_field)
        .into_iter()
        .map(|(file, text)| (file.to_owned(), text.into_bytes()))
        .collect();
    let loaded = Loaded::from_files(installed.into_iter().collect());
    compile_loaded(identity("board"), &loaded).expect("one installed still loads");
}

#[test]
fn a_default_given_twice_is_said_once() {
    let told = icons_told(
        r#"Icon "{mark:state}"
lookup "mark" default="check" default="merge" { open "check"; }"#,
    );
    let [(2, message, _)] = told.as_slice() else {
        panic!("{told:#?}");
    };
    assert!(message.contains("given more than once"), "{message}");
}

fn png_head(width: u32, height: u32) -> Vec<u8> {
    let mut head = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    head.extend(width.to_be_bytes());
    head.extend(height.to_be_bytes());
    head.extend([8, 6, 0, 0, 0]);
    head
}

/// `MANIFEST` with a 32x32 sprite of `columns` columns whose last state
/// plays `last` as its final frame, and a sheet of `sheet` bytes.
fn compile_sprite(
    label: &str,
    columns: u32,
    last: u32,
    sheet: &[u8],
) -> Result<(), Vec<Diagnostic>> {
    let manifest = format!(
        r#"{MANIFEST}sprite "pet" sheet="pet.png" frame="32x32" columns={columns} fallback="idle" {{
    state "idle" frames="0-1" fps=4
    state "working" frames="2,{last}" fps=12
}}
"#
    );
    let dir = plugin(label, &[("gsd-band", &gsd_files(&manifest, BOARD))]);
    let extension = dir.join(EXTENSIONS_DIR).join("gsd-band");
    std::fs::write(extension.join("pet.png"), sheet).unwrap();
    let from_disk = compile_in(dir.path(), "gsd-band").map(|_| ());
    let loaded = Loaded::read(&extension).expect("within the bounds");
    let from_memory = compile_loaded(identity("gsd-band"), &loaded).map(|_| ());
    assert_eq!(
        from_disk, from_memory,
        "the disk and the loaded bytes agree"
    );
    from_disk
}

fn sprite_refusal(label: &str, columns: u32, last: u32, sheet: &[u8]) -> String {
    let errors = compile_sprite(label, columns, last, sheet).expect_err("refused");
    assert_eq!(errors.len(), 1, "{errors:?}");
    errors[0].message.clone()
}

/// A 128x64 sheet of 32x32 frames holds four columns of two rows: frames
/// 0 to 7.
#[test]
fn a_sprite_plays_only_frames_its_sheet_holds() {
    assert_eq!(
        compile_sprite("sprite-fits", 4, 7, &png_head(128, 64)),
        Ok(())
    );
    assert_eq!(
        compile_sprite("sprite-narrow", 3, 5, &png_head(128, 64)),
        Ok(())
    );
    assert!(
        sprite_refusal("sprite-beyond", 4, 8, &png_head(128, 64))
            .contains("plays frame 8, and `pet.png` holds 8")
    );
    assert!(
        sprite_refusal("sprite-beyond-narrow", 3, 6, &png_head(128, 64))
            .contains("plays frame 6, and `pet.png` holds 6")
    );
}

#[test]
fn a_sprites_frames_divide_its_sheet_and_its_columns_fit_across() {
    for (width, height) in [(100, 64), (128, 50)] {
        let message = sprite_refusal("sprite-undivided", 3, 5, &png_head(width, height));
        assert!(
            message.contains(&format!(
                "is {width}x{height}, which 32x32 frames do not divide"
            )),
            "{message}"
        );
    }
    assert!(
        sprite_refusal("sprite-columns", 4, 5, &png_head(96, 64))
            .contains("holds 3 columns of frames, not 4")
    );
    assert!(sprite_refusal("sprite-gif", 4, 5, b"GIF89a").contains("is not a PNG"));
}

#[test]
fn a_diagnostic_about_the_whole_file_reads_as_file_and_message() {
    assert_eq!(
        Diagnostic::whole("board.uze", "holds no `<view>`", None).to_string(),
        "board.uze: holds no `<view>`"
    );
}

/// A component's `<view>` is held to the bound on its own, which a view of
/// exactly that size meets.
#[test]
fn a_view_of_exactly_the_bound_is_read_and_one_byte_more_is_not() {
    let component = |size: usize| format!("<view>\n{}\n</view>\n", "a".repeat(size - 1));
    assert!(super::view_text("board.uze", component(bounded::FILE_MAX)).is_ok());
    let refused = super::view_text("board.uze", component(bounded::FILE_MAX + 1)).unwrap_err();
    assert!(
        refused[0]
            .message
            .contains("larger than the 64 KiB a view may be"),
        "{refused:?}"
    );
}

#[test]
fn a_test_file_is_read_from_the_extension_or_the_editor_holding_it() {
    let scratch = TempDir::new("test-file-read");
    std::fs::create_dir_all(scratch.path().join("tests")).unwrap();
    std::fs::write(scratch.path().join("tests/panel.test.kdl"), A_TEST).unwrap();

    let read =
        compile_test(scratch.path(), "tests/panel.test.kdl", &Overlay::new()).expect("decodes");
    assert_eq!(read.tests[0].name, "the next step is offered");

    let held = Overlay::from([(
        "tests/panel.test.kdl".to_owned(),
        A_TEST.replace("the next step is offered", "held by the editor"),
    )]);
    let read = compile_test(scratch.path(), "tests/panel.test.kdl", &held).expect("decodes");
    assert_eq!(read.tests[0].name, "held by the editor");
}

#[test]
fn a_program_an_action_runs_must_exist() {
    let manifest = MANIFEST.replace(
        "source \"board\"",
        "action \"go\" label=\"Go\" on=\"board\" { run \"./bin/go\"; }\nsource \"board\"",
    );
    let dir = plugin(
        "extension-action-program",
        &[("gsd-band", &gsd_files(&manifest, BOARD))],
    );
    let missing = compile_in(dir.path(), "gsd-band").unwrap_err();
    assert!(
        missing
            .iter()
            .any(|diagnostic| diagnostic.message.contains("the program `bin/go`")),
        "{missing:?}"
    );
}

/// A failing test or step is reported where it is written.
#[test]
fn a_test_and_its_steps_point_back_at_the_file() {
    let file = super::decode_test("tests/panel.test.kdl", A_TEST).expect("decodes");
    let test = &file.tests[0];
    assert_eq!(test.span.offset, 0);
    assert_eq!(test.span.len, "test".len());
    let step = &test.steps[0];
    assert_eq!(step.span.offset, A_TEST.find("expect-text").unwrap());
    assert!(
        step.span.len >= "expect-text \"Fases\"".len(),
        "{:?}",
        step.span
    );
}

#[test]
fn a_snapshot_is_named_by_letters_digits_hyphens_and_underscores() {
    let with = |name: &str| A_TEST.replace("snapshot \"panel\"", &format!("snapshot \"{name}\""));
    let file = super::decode_test("tests/panel.test.kdl", &with("panel-2_dark")).expect("decodes");
    assert_eq!(
        file.tests[0].steps.last().map(|step| step.kind.clone()),
        Some(uze_contract::StepKind::Snapshot("panel-2_dark".into()))
    );
    for name in ["", "a/b", "a.b"] {
        let refused = super::decode_test("tests/panel.test.kdl", &with(name)).expect_err(name);
        assert!(
            refused
                .iter()
                .any(|diagnostic| diagnostic.message.contains("becomes a file name")),
            "{name:?}: {refused:?}"
        );
    }
}

#[test]
fn a_lookups_locale_is_two_or_three_lowercase_letters() {
    for locale in ["english", "p"] {
        let said = the_one(&format!(
            "lookup \"t\" locale=\"{locale}\" {{ next \"x\"; }}\nText \"{{t::next}}\""
        ));
        assert!(
            said.message.contains("is not a language"),
            "{locale}: {said:?}"
        );
    }
}

#[test]
fn a_view_of_declarations_alone_draws_nothing() {
    let said = the_one(r#"template "t" { Text "a"; }"#);
    assert!(said.message.contains("draws nothing"), "{said:?}");
}

#[test]
fn a_block_on_a_leaf_without_a_string_is_not_read_as_a_pasted_string() {
    let said = the_one(r#"Pips done=1 total=2 { Text "a"; }"#);
    assert!(
        said.message.contains("`Pips` holds no other nodes"),
        "{said:?}"
    );
    // A leaf whose required argument is a name, not a string.
    let said = refused(r#"Sprite { pet; }"#);
    assert!(
        said.iter()
            .all(|diagnostic| !diagnostic.message.contains("takes a string")),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|diagnostic| diagnostic.message.contains("`Sprite` takes one argument")),
        "{said:?}"
    );
}

#[test]
fn a_block_holding_more_than_a_bare_name_is_not_suggested_as_a_reference() {
    let said = the_one(r#"Text { id 1; }"#);
    assert!(said.message.contains("takes a string"), "{said:?}");
    assert_eq!(said.suggestion.as_deref(), Some("write `Text \"…\"`"));
}

#[test]
fn when_and_unless_are_told_apart() {
    for (prop, expected) in [
        ("when", Condition::When(path(Scope::Item, &["done"]))),
        ("unless", Condition::Unless(path(Scope::Item, &["done"]))),
    ] {
        let parsed = view(&format!("Text \"a\" {prop}=\"done\"")).unwrap();
        assert_eq!(first_node(&parsed).condition, Some(expected), "{prop}");
    }
}

#[test]
fn every_pair_a_show_any_names_is_a_declared_choice() {
    let refused = the_one(
        r#"Tabs id="tab" { Tab "a" value="phases"; Tab "b" value="log"; }
Text "a" show-any="ui.tab=phases,ui.tab=notes""#,
    );
    assert!(refused.message.contains("no choice `notes`"), "{refused:?}");
}

#[test]
fn a_size_or_number_that_is_neither_is_said_in_its_own_words() {
    let size = the_one(r#"Box width="wide" { Text "a"; }"#);
    assert!(
        size.message.contains("a number of cells or `N%`"),
        "{size:?}"
    );
    assert!(!size.message.contains("not a percentage"), "{size:?}");
    let number = the_one(r#"Progress ratio="half""#);
    assert!(number.message.contains("is a number:"), "{number:?}");
}

#[test]
fn a_flag_is_told_how_to_be_written() {
    assert_eq!(
        the_one(r#"Text "a" strong=1"#).suggestion.as_deref(),
        Some("write `#true`, `#false` or a lone reference")
    );
    assert_eq!(
        the_one(r#"Text "a" strong="yes""#).suggestion.as_deref(),
        Some("write `#true` or \"{field}\"")
    );
}

/// A tab whose label is bound to data names no choice that can be checked.
#[test]
fn a_tab_labelled_from_data_leaves_the_choices_open() {
    assert!(
        view(
            r#"Tabs id="tab" { Tab "{name}"; }
Text "a" show="ui.tab=phases""#
        )
        .is_ok()
    );
}

#[test]
fn a_template_is_named_like_a_field() {
    let said = the_one(
        r#"template "Bad Name" { Text "a"; }
Text "b""#,
    );
    assert!(said.message.contains("is not a template name"), "{said:?}");
}

#[test]
fn each_may_nest_exactly_twice_through_a_template() {
    assert!(
        view(
            r#"template "inner" { List each="b" { Text "x"; }; }
List each="a" { use "inner"; }"#
        )
        .is_ok()
    );
}

#[test]
fn a_view_expanding_to_exactly_the_bound_compiles() {
    let mut source = "template \"t0\" {\n    Text \"a\"\n}\ntemplate \"t1\" {\n".to_owned();
    source.push_str(&"    use \"t0\"\n".repeat(100));
    source.push_str("}\ntemplate \"t2\" {\n");
    source.push_str(&"    use \"t1\"\n".repeat(99));
    source.push_str("}\nRow {\n    use \"t2\"\n}\n");
    source.push_str(&"Text \"a\"\n".repeat(99));
    let compiled = view(&source).expect("at the bound");
    assert_eq!(compiled.expansion(), uze_contract::EXPANSION_MAX);
}

/// A template used inside another is placed where the outer one is used.
#[test]
fn a_part_reached_through_two_templates_is_judged_where_it_lands() {
    assert!(
        view(
            r#"template "seg" { Segment weight=1; }
template "parts" { use "seg"; }
Progress { use "parts"; }"#
        )
        .is_ok()
    );
}

#[test]
fn a_show_compares_with_a_value() {
    let said = the_one(
        r#"Tabs id="tab" { Tab "a" value="phases"; }
Text "a" show="ui.tab=""#,
    );
    assert!(
        said.message.contains("does not compare a UI value"),
        "{said:?}"
    );
}

fn region(view: &CompiledView, region: Region) -> &Fill {
    view.regions.get(&region).expect("the region is filled")
}

const HEADED: &str = r#"Text "body"
header {
    trailing {
        Badge "{waiting} waiting" when="waiting"
        use "state"
        Tabs id="tab" {
            Tab "phases" value="phases"
            Tab "log" value="log"
        }
        Button "refresh" action="refresh"
    }
    title "Milestone"
}
template "state" { Icon "clock"; }
Text "log" show="ui.tab=log"
"#;

#[test]
fn a_header_is_read_apart_from_the_body() {
    let headed = view(HEADED).expect("a header compiles");
    assert_eq!(headed.items.len(), 2, "the header is no item of the body");
    assert_eq!(
        region(&headed, Region::HeaderTitle),
        &Fill::Text("Milestone".into())
    );
    assert_eq!(region(&headed, Region::HeaderTrailing).items().len(), 4);

    let hidden = view("header { title #false; }\nText \"body\"\n").expect("no title");
    assert_eq!(region(&hidden, Region::HeaderTitle), &Fill::Hidden);
    assert!(!hidden.regions.contains_key(&Region::HeaderTrailing));

    let tabs = view(
        "header { title { Tabs id=\"tab\" { Tab each=\"names\" \"{.}\"; }; }; }\nText \"body\"\n",
    )
    .expect("tabs for a title");
    assert!(matches!(
        region(&tabs, Region::HeaderTitle).items(),
        [Item::Node(node)] if node.name == NodeName::Tabs
    ));

    let cleaned = view("header { title \"GSD\\u{7}\"; }\nText \"body\"\n").expect("cleaned");
    assert_eq!(
        region(&cleaned, Region::HeaderTitle),
        &Fill::Text("GSD".into())
    );

    let alone = the_one("header { title \"GSD\"; }\n");
    assert!(alone.message.contains("draws nothing"), "{alone}");
}

/// What a header holding `trailing` is refused with, at its one fault.
fn refused_in_trailing(trailing: &str) -> Diagnostic {
    the_one(&format!(
        "header {{\n    trailing {{\n        {trailing}\n    }}\n}}\nText \"body\"\ntemplate \"chart\" {{ Chart series=\"{{points}}\"; }}\n"
    ))
}

fn says(said: &Diagnostic, place: (usize, usize), message: &str, write: &str) {
    assert_eq!((said.line, said.column), place, "{said}");
    assert!(said.message.contains(message), "{said}");
    let suggestion = said.suggestion.as_deref().unwrap_or_default();
    assert!(suggestion.contains(write), "{said}");
}

#[test]
fn a_header_refuses_what_it_does_not_hold() {
    for (written, message, write) in [
        (
            r#"List each="rows" { Text "{n}"; }"#,
            "`trailing` does not hold `List`",
            "`trailing` holds Text, Badge",
        ),
        (
            r#"Toggle "on" id="on""#,
            "`trailing` does not hold `Toggle`",
            "`trailing` holds",
        ),
        (
            r#"Kbd "ctrl r""#,
            "`trailing` does not hold `Kbd`",
            "`trailing` holds",
        ),
        (
            r#"use "chart""#,
            "places a `Chart` in a `trailing`",
            "use the template where",
        ),
        (
            r#"Badge "{n}" each="rows""#,
            "`Badge` in a header takes no `each`",
            "write each node",
        ),
        (r#"Text "a" grow=#true"#, "takes no `grow`", "remove `grow`"),
        (
            r#"Text "a" sticky=#true"#,
            "takes no `sticky`",
            "remove `sticky`",
        ),
        (
            r#"Text "a" truncate=#true"#,
            "takes no `truncate`",
            "remove `truncate`",
        ),
        (
            r#"Text "a" marquee=#true"#,
            "takes no `marquee`",
            "remove `marquee`",
        ),
        (
            r#"Button "go" action="refresh" primary=#true"#,
            "takes no `primary`",
            "remove `primary`",
        ),
        (
            r#"Text "a" min-width=25"#,
            "at most 24 cells wide",
            "min-width=24",
        ),
        (
            r#"Tabs id="tab" min-width=8 { Tab "a"; }"#,
            "`Tabs` in a header takes no `min-width`",
            "remove `min-width`",
        ),
    ] {
        says(&refused_in_trailing(written), (3, 9), message, write);
    }
    assert!(
        view("header { trailing { Text \"a\" min-width=24; }; }\nText \"body\"\n").is_ok(),
        "the cap itself is allowed"
    );
    says(
        &the_one("header { title { Text \"GSD\"; }; }\nText \"body\"\n"),
        (1, 18),
        "one style",
        "write `title \"…\"`",
    );
}

#[test]
fn a_header_is_written_one_way() {
    for (written, place, message, write) in [
        (
            "header { title; }",
            (1, 10),
            "`title` says nothing",
            "`title \"…\"`, `title #false`, `title { Tabs … }`",
        ),
        (
            "header { title \"\"; }",
            (1, 10),
            "`title` says nothing",
            "`title \"…\"`",
        ),
        (
            "header { title \" \"; }",
            (1, 10),
            "`title` says nothing",
            "`title \"…\"`",
        ),
        (
            "header { title \"x\" { Tabs id=\"tab\" { Tab \"a\"; }; }; }",
            (1, 10),
            "both \"x\" and a block",
            "keep one",
        ),
        (
            "header { title \"GSD {version}\"; }",
            (1, 16),
            "fixed text",
            "`trailing`",
        ),
        (
            "header { title \"{pref.name}\"; }",
            (1, 16),
            "fixed text",
            "`trailing`",
        ),
        (
            "header { title #true; }",
            (1, 16),
            "`title` is not #true",
            "`title #false`",
        ),
        (
            "header { title \"x\" role=\"info\"; }",
            (1, 20),
            "no property `role`",
            "it takes no properties",
        ),
        (
            "header gap=1 { title \"x\"; }",
            (1, 8),
            "no property `gap`",
            "it takes no properties",
        ),
        (
            "header { trailing gap=1 { Text \"x\"; }; }",
            (1, 19),
            "no property `gap`",
            "it takes no properties",
        ),
        (
            "header { trailing #false; }",
            (1, 10),
            "empty unless the view fills it",
            "remove `trailing`",
        ),
        (
            "header { trailing { }; }",
            (1, 10),
            "`trailing` holds nothing",
            "`trailing { Text … }`",
        ),
        (
            "header { }",
            (1, 1),
            "`header` holds nothing",
            "write `title` or `trailing`",
        ),
        (
            "header { title { Tabs id=\"a\" { Tab \"a\"; }; }; trailing { Tabs id=\"b\" { Tab \"b\"; }; }; }",
            (1, 58),
            "one `Tabs`",
            "move the other to the body",
        ),
        (
            "header { trailing { Tabs id=\"a\" { Tab \"a\"; }; Tabs id=\"b\" { Tab \"b\"; }; }; }",
            (1, 47),
            "one `Tabs`",
            "move the other to the body",
        ),
        (
            "title \"GSD\"",
            (1, 1),
            "`title` is written inside the view's `header`",
            "write `header { title … }`",
        ),
        (
            "header { titel \"x\"; }",
            (1, 10),
            "`header` has no `titel`",
            "did you mean `title`?",
        ),
        (
            "header { leading { Text \"x\"; }; }",
            (1, 10),
            "`header` has no `leading`",
            "it takes `title`, `trailing`",
        ),
        (
            "header { title \"x\"; title \"y\"; }",
            (1, 21),
            "written twice",
            "keep one",
        ),
        (
            "header { title \"x\"; }; header { title \"y\"; }",
            (1, 24),
            "one `header`",
            "keep one",
        ),
        (
            "Header { title \"x\"; }",
            (1, 1),
            "directives are lowercase",
            "write `header`",
        ),
        (
            "Stack { header { title \"x\"; }; }",
            (1, 9),
            "only at the top of a view",
            "move it out",
        ),
    ] {
        let said = the_one(&format!("{written}\nText \"body\"\n"));
        says(&said, place, message, write);
    }
    let off = refused("header #false\nText \"body\"\n");
    assert!(
        off[0]
            .suggestion
            .as_deref()
            .unwrap()
            .contains("title #false"),
        "{off:#?}"
    );
}

#[test]
fn a_region_is_refused_unless_every_surface_of_the_view_has_it() {
    const SIMPLE: &str = "header { title \"GSD\"; }\nText \"body\"\n";
    let said = |manifest: &str| {
        let mut diagnostics = view_in(SIMPLE, manifest).expect_err("refused");
        assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
        diagnostics.remove(0)
    };
    assert!(view_in(SIMPLE, DRAWER).is_ok());

    let band = DRAWER.replace(
        "surface \"board\" slot=\"drawer\"",
        "surface \"board\" slot=\"band\" rows=1",
    );
    says(
        &said(&band),
        (1, 10),
        "a band has no `title`",
        "`slot=\"drawer\"`",
    );

    let shared = DRAWER.replace("other.uze", "board.uze");
    says(
        &said(&shared),
        (1, 10),
        "the surface `other`",
        "a view of its own",
    );

    let composed = DRAWER.replace(
        "source \"board\" { fixture \"fixtures/board.json\"; }",
        "wants \"exec:gh\"\nsource \"board\" { run \"gh\" \"api\"; output \"view\"; }",
    );
    says(
        &said(&composed),
        (1, 1),
        "the view its source `board` answers",
        "remove the `header`",
    );

    let resident = DRAWER.replace(
        "source \"board\" { fixture \"fixtures/board.json\"; }",
        "wants \"resident\"\nsource \"board\" { resident \"board.uze\"; }",
    );
    says(
        &said(&resident),
        (1, 1),
        "the view its source `board` answers",
        "remove the `header`",
    );
}

/// A kind of surface whose header takes less is judged by its own row, and
/// a view two kinds draw by what both take.
#[test]
fn a_region_is_judged_by_every_surface_that_draws_the_view() {
    const SECTIONS: &[RegionSpec] = &[
        RegionSpec {
            region: Region::HeaderTitle,
            slot: Slot::Section,
            text: true,
            hides: false,
            nodes: &[],
        },
        RegionSpec {
            region: Region::HeaderTrailing,
            slot: Slot::Section,
            text: false,
            hides: false,
            nodes: &[NodeName::Badge],
        },
    ];
    let section = DRAWER.replace(
        "surface \"board\" slot=\"drawer\"",
        "surface \"board\" slot=\"section\"",
    );
    let both = DRAWER.replace(
        "surface \"other\" slot=\"overlay\" view=\"other.uze\"",
        "surface \"other\" slot=\"section\" view=\"board.uze\"",
    );
    let header = |held: &str| format!("header {{ {held}; }}\nText \"body\"\n");
    for manifest in [&section, &both] {
        for held in ["title \"GSD\"", "trailing { Badge \"new\"; }"] {
            let read = view_with(SECTIONS, &header(held), manifest);
            assert!(read.is_ok(), "{held}: {read:?}");
        }
        for (held, message, write) in [
            (
                "title #false",
                "`title` is not #false",
                "write `title \"…\"`",
            ),
            (
                "title { Tabs id=\"tab\" { Tab \"a\"; }; }",
                "`title` holds no nodes",
                "write `title \"…\"`",
            ),
            (
                "title { Text \"GSD\"; }",
                "`title` holds no nodes",
                "write `title \"…\"`",
            ),
            ("title", "`title` says nothing", "write `title \"…\"`, or"),
            (
                "trailing { Text \"a\"; }",
                "`trailing` does not hold `Text`",
                "`trailing` holds Badge",
            ),
        ] {
            let told = view_with(SECTIONS, &header(held), manifest).expect_err(held);
            assert_eq!(told.len(), 1, "{told:#?}");
            assert!(told[0].message.contains(message), "{}", told[0]);
            let suggestion = told[0].suggestion.as_deref().unwrap_or_default();
            assert!(suggestion.contains(write), "{}", told[0]);
            assert!(!suggestion.contains("#false"), "{}", told[0]);
        }
    }
    assert!(view_with(SECTIONS, &header("title #false"), DRAWER).is_ok());
}

#[test]
fn a_header_holds_a_bounded_row() {
    let trailing = |held: &str| format!("header {{\n    trailing {{\n{held}    }}\n}}\n{BODY}");
    const BODY: &str = "Text \"body\"\ntemplate \"two\" { Icon \"clock\"; Icon \"clock\"; }\n";
    let icons = |count: usize| "        Icon \"clock\"\n".repeat(count);
    assert!(view(&trailing(&icons(8))).is_ok());
    let over = the_one(&trailing(&icons(12)));
    says(
        &over,
        (11, 9),
        "at most 8 nodes",
        "move the rest to the body",
    );
    let placed = the_one(&trailing(&format!("{}        use \"two\"\n", icons(7))));
    says(&placed, (10, 9), "at most 8 nodes", "move the rest");
}

/// What a drawer never answers is no key of a header's button.
#[test]
fn a_headers_button_needs_a_key_its_drawer_answers() {
    let keyed = |key: &str| DRAWER.replace("key=\"ctrl-r\"", &format!("key=\"{key}\""));
    let source = "header { trailing { Button \"go\" action=\"refresh\"; }; }\nText \"body\"\n";
    for free in ["ctrl-r", "f5", "alt-shift-r"] {
        assert!(view_in(source, &keyed(free)).is_ok(), "{free}");
    }
    for (key, why) in [
        ("r", "typed to the agent"),
        ("R", "typed to the agent"),
        ("shift-r", "typed to the agent"),
        ("space", "typed to the agent"),
        ("backspace", "typed to the agent"),
        ("delete", "typed to the agent"),
        ("esc", "moves in the surface"),
        ("shift-tab", "moves in the surface"),
        ("enter", "moves in the surface"),
        ("down", "moves in the surface"),
        ("pageup", "moves in the surface"),
        ("ctrl-m", "another key"),
        ("f1", "UZE answers itself"),
        ("alt-k", "UZE answers itself"),
    ] {
        let told = view_in(source, &keyed(key)).expect_err(key);
        assert_eq!(told.len(), 1, "{told:#?}");
        says(&told[0], (1, 21), why, "ctrl-");
    }
}

#[test]
fn a_headers_button_needs_an_action_with_a_key() {
    for (action, message, write) in [
        (r#"action="keyless""#, "has no key", r#"key="ctrl-r""#),
        (r#"action="typed""#, "typed to the agent", r#"key="ctrl-r""#),
        (
            r#"action="elsewhere""#,
            "on the surface `other`",
            r#"on="board""#,
        ),
        (
            r#"action="gone""#,
            "declares no action `gone`",
            "declare it with a key",
        ),
        ("", "names no action", "declares with a `key`"),
        (
            r#"action="refresh" item="{next}""#,
            "takes no `item`",
            "remove `item`",
        ),
    ] {
        let said = refused_in_trailing(&format!("Button \"go\" {action}"));
        says(&said, (3, 9), message, write);
    }
}

#[test]
fn ids_icons_and_lookups_of_a_header_are_the_views() {
    says(
        &refused_in_trailing(r#"Tabs { Tab "a"; }"#),
        (3, 9),
        "needs an `id`",
        "write `id=",
    );
    let tabs = r#"header { trailing { Tabs id="tab" { Tab "a" value="a"; }; }; }"#;
    let twice = the_one(&format!("{tabs}\nTabs id=\"tab\" {{ Tab \"b\"; }}\n"));
    assert_eq!(twice.line, 2, "{twice}");
    assert!(twice.message.contains("declared twice"), "{twice}");
    assert!(view(&format!("{tabs}\nText \"body\" show=\"ui.tab=a\"\n")).is_ok());
    let unknown = the_one(&format!("{tabs}\nText \"body\" show=\"ui.tab=b\"\n"));
    assert!(unknown.message.contains("no choice `b`"), "{unknown}");
    let table = refused_in_trailing(r#"Badge "a" role="{tone:state}""#);
    assert!(table.message.contains("no lookup table `tone`"), "{table}");

    let files = icon_files("header { trailing { Icon \"clokc\"; }; }\nText \"body\"\n")
        .map(|(file, text)| (file, text.replace("slot=\"view\"", "slot=\"drawer\"")));
    let dir = plugin("icon-in-a-header", &[("board", &files)]);
    let told = compile_in(dir.path(), "board").expect_err("refused");
    assert_eq!(told.len(), 1, "{told:#?}");
    says(
        &told[0],
        (2, 21),
        "there is no icon `clokc`",
        "did you mean `clock`?",
    );
}

#[test]
fn what_a_template_places_in_a_header_is_judged_where_it_is_used() {
    let said = the_one(
        "header {\n    trailing {\n        use \"go\"\n    }\n}\nText \"body\"\ntemplate \"go\" { Button \"go\" action=\"keyless\"; }\n",
    );
    says(
        &said,
        (3, 9),
        "through the template `go`, the action `keyless` has no key",
        "key=",
    );
}

/// [`DRAWER`] in `slot`, wanting `open-url:gitlab.com`.
fn linking(slot: &str) -> String {
    format!(
        r#"protocol 1
id "gsd-band"
name "GSD band"
description "The milestone"
wants "open-url:gitlab.com"
surface "board" slot="{slot}" view="board.uze" source="board"
source "board" {{ fixture "fixtures/board.json"; }}
"#
    )
}

#[test]
fn an_href_names_a_granted_host() {
    let inside = |href: &str| {
        [
            format!("Text \"a\" href=\"{href}\""),
            format!("List {{\n    Text \"a\" each=\"rows\" href=\"{href}\"\n}}"),
            format!(
                "template \"row\" {{\n    Text \"a\" href=\"{href}\"\n}}\n\
                 Stack {{\n    use \"row\"\n    use \"row\"\n}}"
            ),
        ]
    };
    for href in ["https://gitlab.com/{path}", "https://{host}/a", "{url}"] {
        for source in inside(href) {
            let found = view_in(&source, &linking("drawer"));
            assert!(found.is_ok(), "{source}: {found:?}");
        }
    }
    let wanted = linking("drawer");
    let unwanted = wanted.replace("wants \"open-url:gitlab.com\"", "wants \"net:gitlab.com\"");
    for (href, manifest, said) in [
        (
            "https://gitlab.com/a",
            &unwanted,
            "needs `open-url:gitlab.com`",
        ),
        (
            "https://github.com/a",
            &wanted,
            "needs `open-url:github.com`",
        ),
        ("{url}", &unwanted, "wants no `open-url:<host>`"),
        ("{scheme}://gitlab.com/", &wanted, "is not an address"),
        ("{base}/x", &wanted, "is not an address"),
        ("{url} ", &wanted, "is not an address"),
        ("http://gitlab.com/a", &wanted, "is not an address"),
        ("https://gitlab.com:8443/a", &wanted, "port"),
    ] {
        for source in inside(href) {
            let found = view_in(&source, manifest).expect_err(&source);
            assert_eq!(found.len(), 1, "{source}: {found:?}");
            let line = 1 + source.lines().position(|l| l.contains("href")).unwrap();
            assert_eq!(found[0].line, line, "{found:?}");
            assert!(found[0].message.contains(said), "{href}: {found:?}");
        }
    }
}

#[test]
fn an_href_stands_where_a_key_reaches_it() {
    const LINK: &str = "Text \"a\" href=\"https://gitlab.com/a\"";
    for slot in ["view", "drawer", "overlay"] {
        let found = view_in(LINK, &linking(slot));
        assert!(found.is_ok(), "{slot}: {found:?}");
    }
    for (slot, more) in [
        ("section", " title=\"Board\""),
        ("status", ""),
        ("band", " rows=2"),
        ("bar", ""),
    ] {
        let source = "source=\"board\"\n";
        let manifest = linking(slot).replace(source, &format!("source=\"board\"{more}\n"));
        let found = view_in(LINK, &manifest).expect_err(slot);
        assert_eq!(found.len(), 1, "{slot}: {found:?}");
        assert!(found[0].message.contains("has no link"), "{found:?}");
        let write = found[0].suggestion.as_deref().unwrap();
        assert!(write.contains("open-url"), "{write}");
    }
    let in_drawer = linking("drawer");
    for (node, write) in [
        ("Badge \"a\"", "a `Text`"),
        ("Button \"a\" action=\"go\"", "`action`"),
        ("List", "`action`"),
        ("Row", "a `Text`"),
        ("Icon \"merge\"", "a `Text`"),
    ] {
        let source = format!("{node} href=\"https://gitlab.com/a\"");
        let found = view_in(&source, &in_drawer).expect_err(node);
        let href = found
            .iter()
            .find(|said| said.message.contains("only a `Text` is a link"))
            .unwrap_or_else(|| panic!("{node}: {found:?}"));
        assert!(
            href.suggestion.as_deref().unwrap().contains(write),
            "{href:?}"
        );
    }
    let header = format!("header {{\n    trailing {{\n        {LINK}\n    }}\n}}\nText \"b\"");
    let found = view_in(&header, &in_drawer).expect_err("a header");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].line, 3);
    assert!(
        found[0]
            .suggestion
            .as_deref()
            .unwrap()
            .contains("`open-url`")
    );
}
