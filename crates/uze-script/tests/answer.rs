//! A script answers inside its bounds, reaching only what it was granted.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use uze_script::{
    CheckoutPath, Entry, EntryKind, Grant, Grants, Limit, Reach, ReachError, Script, ScriptError,
    TraceKind,
};

/// A checkout of two files, and a clock fixed at one second past the epoch.
struct FakeCheckout {
    read_delay: Duration,
}

impl Reach for FakeCheckout {
    fn read_checkout(&self, path: &CheckoutPath) -> Result<String, ReachError> {
        std::thread::sleep(self.read_delay);
        match path.as_str() {
            "plan.md" => Ok("---\nstatus: done\n---\n# Plan\n".to_owned()),
            other => Err(ReachError::new(format!("`{other}` is not in the checkout"))),
        }
    }

    fn list_checkout(&self, _: &CheckoutPath) -> Result<Vec<Entry>, ReachError> {
        Ok(vec![
            Entry {
                name: "plan.md".to_owned(),
                kind: EntryKind::File,
            },
            Entry {
                name: "phases".to_owned(),
                kind: EntryKind::Directory,
            },
        ])
    }

    fn clock(&self) -> Duration {
        Duration::from_secs(1)
    }
}

fn checkout() -> Arc<dyn Reach> {
    Arc::new(FakeCheckout {
        read_delay: Duration::ZERO,
    })
}

fn granted() -> Grants {
    Grants::from([Grant::ReadCheckout])
}

fn answer(source: &str, grants: &Grants) -> Result<uze_script::Envelope, ScriptError> {
    Script::compile(source.as_bytes())?
        .answer(&json!({}), &json!({}), grants, checkout())
        .outcome
}

fn limit_of(outcome: Result<uze_script::Envelope, ScriptError>) -> Limit {
    match outcome {
        Err(ScriptError::Limit { limit, .. }) => limit,
        other => panic!("expected a bound to stop the script, got {other:?}"),
    }
}

#[test]
fn an_envelope_carries_data_and_its_requests() {
    let envelope = answer(
        r#"fn answer(input, context) {
            #{ data: [1, "two", #{ three: 3.5 }], refresh: ["board"], toast: "saved", notice: () }
        }"#,
        &Grants::new(),
    )
    .unwrap();
    assert_eq!(envelope.data, json!([1, "two", {"three": 3.5}]));
    assert_eq!(envelope.refresh, ["board"]);
    assert_eq!(envelope.toast.as_deref(), Some("saved"));
    assert_eq!(envelope.notice, None);
}

#[test]
fn the_input_and_the_context_reach_the_script() {
    let script = Script::compile(
        br#"fn answer(input, context) { #{ data: `${input.phase} on ${context.checkout}` } }"#,
    )
    .unwrap();
    let answered = script.answer(
        &json!({"phase": "02"}),
        &json!({"checkout": "main"}),
        &Grants::new(),
        checkout(),
    );
    assert_eq!(answered.outcome.unwrap().data, json!("02 on main"));
}

#[test]
fn an_unknown_envelope_member_fails_the_answer() {
    let outcome = answer(
        "fn answer(input, context) { #{ data: 1, notify: \"hi\" } }",
        &Grants::new(),
    );
    assert!(
        matches!(&outcome, Err(ScriptError::Envelope(why)) if why.contains("`notify`")),
        "{outcome:?}"
    );
}

#[test]
fn an_answer_without_data_fails() {
    let outcome = answer(
        "fn answer(input, context) { #{ toast: \"x\" } }",
        &Grants::new(),
    );
    assert!(
        matches!(outcome, Err(ScriptError::Envelope(_))),
        "{outcome:?}"
    );
}

#[test]
fn a_loop_without_end_is_stopped_by_the_operation_bound() {
    let outcome = answer("fn answer(input, context) { loop {} }", &Grants::new());
    assert_eq!(limit_of(outcome), Limit::Operations);
}

#[test]
fn a_slow_host_is_stopped_by_the_deadline() {
    let script =
        Script::compile(br#"fn answer(input, context) { loop { read_checkout("plan.md"); } }"#)
            .unwrap();
    let slow: Arc<dyn Reach> = Arc::new(FakeCheckout {
        read_delay: Duration::from_millis(1),
    });
    let started = Instant::now();
    let outcome = script
        .answer(&json!({}), &json!({}), &granted(), slow)
        .outcome;
    assert_eq!(limit_of(outcome), Limit::Deadline);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn deep_recursion_is_stopped() {
    let outcome = answer(
        "fn down(n) { down(n + 1) } fn answer(input, context) { #{ data: down(0) } }",
        &Grants::new(),
    );
    assert_eq!(limit_of(outcome), Limit::CallDepth);
}

#[test]
fn a_giant_string_is_stopped() {
    let outcome = answer(
        r#"fn answer(input, context) { let s = "x"; loop { s += s; } }"#,
        &Grants::new(),
    );
    assert_eq!(limit_of(outcome), Limit::StringSize);
}

#[test]
fn a_giant_array_is_stopped() {
    let outcome = answer(
        "fn answer(input, context) { let a = []; a.pad(20000, 0); #{ data: a } }",
        &Grants::new(),
    );
    assert_eq!(limit_of(outcome), Limit::ArraySize);
}

#[test]
fn eval_is_refused() {
    let outcome = answer(
        r#"fn answer(input, context) { #{ data: eval("40 + 2") } }"#,
        &Grants::new(),
    );
    assert!(
        matches!(&outcome, Err(ScriptError::Compile { message, .. }) if message.contains("eval")),
        "{outcome:?}"
    );
}

#[test]
fn import_is_refused() {
    let outcome = answer(
        r#"import "secrets" as s; fn answer(input, context) { #{ data: 1 } }"#,
        &Grants::new(),
    );
    assert!(
        matches!(&outcome, Err(ScriptError::Compile { message, .. }) if message.contains("import")),
        "{outcome:?}"
    );
}

#[test]
fn an_undeclared_variable_does_not_compile() {
    let outcome = Script::compile(b"fn answer(input, context) { #{ data: nowhere } }");
    assert!(
        matches!(outcome, Err(ScriptError::Compile { .. })),
        "{outcome:?}"
    );
}

#[test]
fn a_compile_error_says_where() {
    let outcome = Script::compile(b"fn answer(input, context) {\n  let = 1;\n}");
    match outcome {
        Err(ScriptError::Compile { at: Some(at), .. }) => assert_eq!(at.line, 2),
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_a_script_must_define_is_its_roles_to_ask() {
    let script = Script::compile(b"fn prev(input, context) { #{ data: 1 } }").unwrap();
    assert!(script.defines("prev", 2) && !script.defines("answer", 2));
    let asked = script.answer(
        &json!({}),
        &json!({}),
        &Grants::new(),
        Arc::new(FakeCheckout {
            read_delay: Duration::ZERO,
        }),
    );
    let refused = asked.outcome.unwrap_err().to_string();
    assert!(
        refused.contains("defines no `fn answer(input, context)`"),
        "{refused}"
    );
    let called = script.call(
        "prev",
        &json!({}),
        &json!({}),
        &Grants::new(),
        Arc::new(FakeCheckout {
            read_delay: Duration::ZERO,
        }),
    );
    assert_eq!(called.outcome.unwrap().data, json!(1));
    let wrong = Script::compile(b"fn bad(input, context) { 42 }")
        .unwrap()
        .call(
            "bad",
            &json!({}),
            &json!({}),
            &Grants::new(),
            Arc::new(FakeCheckout {
                read_delay: Duration::ZERO,
            }),
        )
        .outcome
        .unwrap_err()
        .to_string();
    assert!(
        wrong.contains("`bad` returned a"),
        "the function called is named: {wrong}"
    );
}

#[test]
fn a_components_script_is_read_where_it_stands() {
    let component = "<view>\nText \"a\"\n</view>\n\n<script>\nfn answer(input, context) {\n    oops(\n}\n</script>\n";
    let script = uze_script::script_of("board.uze", component.as_bytes()).unwrap();
    assert_eq!(script.len(), component.len());
    let Err(ScriptError::Compile { at: Some(at), .. }) = Script::compile(&script) else {
        panic!("a broken call does not compile");
    };
    assert_eq!(at.line, 8, "the line is the component's");
    let no_script =
        uze_script::script_of("board.uze", b"<view>\nText \"a\"\n</view>\n").unwrap_err();
    assert!(
        no_script.to_string().contains("holds no `<script>`"),
        "{no_script}"
    );
}

#[test]
fn read_checkout_without_its_grant_does_not_exist() {
    let outcome = answer(
        r#"fn answer(input, context) { #{ data: read_checkout("plan.md") } }"#,
        &Grants::new(),
    );
    assert!(
        matches!(&outcome, Err(ScriptError::MissingFunction { name, .. }) if name == "read_checkout"),
        "{outcome:?}"
    );
}

#[test]
fn with_its_grant_the_host_answers() {
    let envelope = answer(
        r#"fn answer(input, context) {
            let plan = front_matter(read_checkout("plan.md"));
            let names = list_checkout("").map(|entry| entry.name + ":" + entry.kind);
            #{ data: #{ status: plan.fields.status, entries: names, at: clock() } }
        }"#,
        &granted(),
    )
    .unwrap();
    assert_eq!(
        envelope.data,
        json!({"status": "done", "entries": ["plan.md:file", "phases:dir"], "at": 1000})
    );
}

#[test]
fn a_path_out_of_the_checkout_is_refused_before_the_host_is_asked() {
    for path in ["../secret", "/etc/passwd"] {
        let source =
            format!(r#"fn answer(input, context) {{ #{{ data: read_checkout("{path}") }} }}"#);
        let outcome = answer(&source, &granted());
        assert!(
            matches!(outcome, Err(ScriptError::Runtime { .. })),
            "{path}: {outcome:?}"
        );
    }
}

#[test]
fn a_thrown_error_reads_as_the_script_said_it() {
    let outcome = answer(
        r#"fn answer(input, context) { throw "no plan" }"#,
        &Grants::new(),
    );
    assert!(
        matches!(&outcome, Err(ScriptError::Runtime { message, .. }) if message == "no plan"),
        "{outcome:?}"
    );
}

#[test]
fn print_and_debug_reach_the_trace() {
    let script = Script::compile(
        b"fn answer(input, context) {\n  print(\"hello\");\n  debug(42);\n  #{ data: () }\n}",
    )
    .unwrap();
    let answered = script.answer(&json!({}), &json!({}), &Grants::new(), checkout());
    assert!(answered.outcome.is_ok());
    let lines: Vec<_> = answered
        .trace
        .lines
        .iter()
        .map(|line| (line.kind, line.text.as_str()))
        .collect();
    assert_eq!(
        lines,
        [(TraceKind::Print, "hello"), (TraceKind::Debug, "42")]
    );
}

#[test]
fn the_trace_survives_a_failed_answer() {
    let script =
        Script::compile(br#"fn answer(input, context) { print("before"); throw "after" }"#)
            .unwrap();
    let answered = script.answer(&json!({}), &json!({}), &Grants::new(), checkout());
    assert!(answered.outcome.is_err());
    assert_eq!(answered.trace.lines[0].text, "before");
}

#[test]
fn the_primitives_do_the_heavy_work() {
    let envelope = answer(
        r#"fn answer(input, context) {
            let text = "phase-01: auth\nphase-02: billing\nnotes";
            let named = lines(text).filter(|line| regex_match(line, "^phase-\\d+"));
            let pairs = regex(text, "phase-(\\d+): (\\w+)").map(|m| m[1] + "=" + m[2]);
            let kept = glob("**/*.md", ["a/plan.md", "b.txt", "c/d/e.md"]);
            let parsed = json_parse("{\"n\": [1, 2]}");
            #{ data: #{ named: named.len(), pairs: pairs, kept: kept,
                        n: parsed.n[1], back: json_stringify(#{ k: true }) } }
        }"#,
        &Grants::new(),
    )
    .unwrap();
    assert_eq!(
        envelope.data,
        json!({
            "named": 2,
            "pairs": ["01=auth", "02=billing"],
            "kept": ["a/plan.md", "c/d/e.md"],
            "n": 2,
            "back": "{\"k\":true}"
        })
    );
}

/// D28 measured 0.19 ms to build an engine and 0.45 ms for the gallery's
/// heaviest answer; the targets are an answer under 20 ms at p95. Bounds
/// here are loose enough for a debug build on a loaded machine, and tight
/// enough to catch an order of magnitude.
#[test]
fn an_answer_costs_what_d28_measured() {
    let source = br#"fn answer(input, context) {
        let rows = [];
        for i in 0..50 { rows.push(#{ id: i, name: `row ${i}` }); }
        #{ data: rows }
    }"#;
    let started = Instant::now();
    let script = Script::compile(source).unwrap();
    let compiled = started.elapsed();

    // The median, not the slowest: one answer descheduled on a shared
    // runner says nothing about what an answer costs.
    let mut costs: Vec<Duration> = (0..21)
        .map(|_| {
            let started = Instant::now();
            let answered = script.answer(&json!({}), &Value::Null, &Grants::new(), checkout());
            assert!(answered.outcome.is_ok());
            started.elapsed()
        })
        .collect();
    costs.sort();
    let median = costs[costs.len() / 2];
    assert!(
        compiled < Duration::from_millis(20),
        "compiled in {compiled:?}"
    );
    assert!(
        median < Duration::from_millis(20),
        "median answer {median:?}"
    );
}

/// Rhai 1.27.0's `pad` loops forever on an empty padding string (fixed
/// upstream in #1195, unreleased): a native loop the operation count never
/// sees, which would hold a pool lane for good.
#[test]
fn padding_with_nothing_fails_instead_of_hanging() {
    let (sent, received) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sent.send(answer(
            r#"fn answer(input, context) { let text = "ab"; text.pad(10, ""); #{ data: text } }"#,
            &Grants::new(),
        ));
    });
    let outcome = received
        .recv_timeout(Duration::from_secs(5))
        .expect("pad with an empty string hung");
    assert!(outcome.is_err(), "{outcome:?}");
}

#[test]
fn padding_still_pads() {
    let envelope = answer(
        r#"fn answer(input, context) { let text = "ab"; text.pad(5, "xy"); #{ data: text } }"#,
        &Grants::new(),
    )
    .unwrap();
    assert_eq!(envelope.data, json!("abxyx"));
}

/// A host whose store holds one key, and which answers nothing else.
struct Keeper;

impl Reach for Keeper {
    fn read_checkout(&self, _: &CheckoutPath) -> Result<String, ReachError> {
        Err(ReachError::new("no checkout"))
    }

    fn list_checkout(&self, _: &CheckoutPath) -> Result<Vec<Entry>, ReachError> {
        Ok(Vec::new())
    }

    fn store(&self) -> Result<Value, ReachError> {
        Ok(json!({"best": 3}))
    }
}

fn asked_of_the_keeper(body: &str, grants: &Grants) -> Result<uze_script::Envelope, ScriptError> {
    Script::compile(format!("fn answer(input, context) {{ #{{ data: {body} }} }}").as_bytes())?
        .answer(&json!({}), &json!({}), grants, Arc::new(Keeper))
        .outcome
}

#[test]
fn store_without_its_grant_does_not_exist() {
    let outcome = asked_of_the_keeper("store()", &Grants::new());
    assert!(
        matches!(&outcome, Err(ScriptError::MissingFunction { name, .. }) if name == "store"),
        "{outcome:?}"
    );
}

#[test]
fn store_global_is_a_store_and_grants_nothing_else() {
    for grant in [Grant::Store, Grant::StoreGlobal] {
        let grants = Grants::from([grant]);
        assert_eq!(
            asked_of_the_keeper("store()", &grants).unwrap().data,
            json!({"best": 3})
        );
        let outcome = asked_of_the_keeper(r#"read_checkout("plan.md")"#, &grants);
        assert!(
            matches!(&outcome, Err(ScriptError::MissingFunction { name, .. }) if name == "read_checkout"),
            "{outcome:?}"
        );
    }
}

/// Asked on a thread of its own, as `padding_with_nothing_fails_instead_of_hanging`
/// is: a matcher that never gets past its pattern fails here, not at a harness's
/// timeout.
#[test]
fn a_glob_pattern_starting_with_two_stars_matches_any_run() {
    let (sent, received) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sent.send(answer(
            r#"fn answer(input, context) {
                #{ data: [
                    glob_match("**", ""),
                    glob_match("**", "a/b/c"),
                    glob_match("**c", "c"),
                    glob_match("**c", "a/b/c"),
                    glob_match("**c", "a/b/d"),
                ] }
            }"#,
            &Grants::new(),
        ));
    });
    let outcome = received
        .recv_timeout(Duration::from_secs(5))
        .expect("the matcher answers");
    assert_eq!(
        outcome.unwrap().data,
        json!([true, true, true, true, false])
    );
}

/// A host that does not offer one of these says so: an empty answer would
/// read to the script as an empty store, a program that printed nothing, a
/// tool with no result or a blank reply.
#[test]
fn what_a_host_does_not_answer_is_refused_by_default() {
    let host = FakeCheckout {
        read_delay: Duration::ZERO,
    };
    let store = host.store().unwrap_err();
    assert!(store.to_string().contains("keeps no store"), "{store}");
    let program = host.run_program("gh", &[]).unwrap_err();
    assert!(program.to_string().contains("`gh`"), "{program}");
    let tool = host.mcp("forge", "search", &json!({})).unwrap_err();
    assert!(tool.to_string().contains("`forge/search`"), "{tool}");
    let request = uze_script::FetchRequest {
        url: "https://api.github.com/".to_owned(),
        host: "api.github.com".to_owned(),
        method: uze_script::FetchMethod::Get,
        headers: Vec::new(),
        body: None,
        secret: None,
    };
    let fetch = host.fetch(&request).unwrap_err();
    assert!(fetch.to_string().contains("`api.github.com`"), "{fetch}");
}

#[test]
fn lines_past_the_trace_bound_are_counted_not_kept() {
    let script = Script::compile(
        b"fn answer(input, context) { for i in 0..500 { print(`${i}`); } #{ data: () } }",
    )
    .unwrap();
    let trace = script
        .answer(&json!({}), &json!({}), &Grants::new(), checkout())
        .trace;
    assert_eq!(trace.lines.len(), 200);
    assert_eq!(trace.dropped, 300);
    assert_eq!(trace.lines[0].text, "0");
    assert_eq!(trace.lines[199].text, "199");
}

/// What the script printed of `text`, asked on a thread of its own: a cut
/// that never finds a boundary fails here, not at a harness's timeout.
fn printed(text: String) -> String {
    let (sent, received) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let answered =
            Script::compile(b"fn answer(input, context) { print(input); #{ data: () } }")
                .unwrap()
                .answer(&json!(text), &json!({}), &Grants::new(), checkout());
        let _ = sent.send(answered.trace);
    });
    let trace = received
        .recv_timeout(Duration::from_secs(5))
        .expect("the line is cut");
    trace.lines[0].text.clone()
}

#[test]
fn a_long_line_is_cut_at_a_character_boundary_within_the_byte_bound() {
    // Three bytes a character: byte 1024 falls inside the 342nd.
    assert_eq!(printed("€".repeat(500)), "€".repeat(341));
    assert_eq!(printed("a".repeat(2000)), "a".repeat(1024));
    assert_eq!(printed("a".repeat(1024)), "a".repeat(1024));
}

#[test]
fn front_matter_takes_quotes_off_only_as_a_matched_pair() {
    let text =
        "---\nsingle: 'kept'\ndouble: \"kept\"\nend: x\"\nstart: \"x\nlone: \"\nmixed: \"x'\n---\n";
    let answered =
        Script::compile(b"fn answer(input, context) { #{ data: front_matter(input).fields } }")
            .unwrap()
            .answer(&json!(text), &json!({}), &Grants::new(), checkout());
    assert_eq!(
        answered.outcome.unwrap().data,
        json!({
            "single": "kept",
            "double": "kept",
            "end": "x\"",
            "start": "\"x",
            "lone": "\"",
            "mixed": "\"x'",
        })
    );
}
