use std::time::Duration;

use lsp_server::{Connection, Message, Notification, Request, RequestId};
use serde_json::{Value, json};

use super::*;

const MANIFEST: &str = r#"protocol 1
id "board"
name "Board"
description "A board"
surface "board" slot="view" view="board.uze" source="board"
source "board" { fixture "fixtures/board.json"; }
"#;

/// An extension on disk, and a server on the other end of `client`.
fn served(root: &Path) -> (Connection, std::thread::JoinHandle<()>, PathBuf) {
    let extension = root.join("greet/extensions/board");
    std::fs::create_dir_all(extension.join("fixtures")).unwrap();
    std::fs::write(extension.join("extension.kdl"), MANIFEST).unwrap();
    std::fs::write(
        extension.join("board.uze"),
        "<view>\nStack {\n    Text \"{title}\"\n}\n</view>\n",
    )
    .unwrap();
    std::fs::write(
        extension.join("fixtures/board.json"),
        r#"{"title": "Week", "current": {"name": "x"}}"#,
    )
    .unwrap();
    let (server, client) = Connection::memory();
    let home = uze_application::UzeHome::at(root.join("home"));
    let thread = std::thread::spawn(move || {
        let app = UzeApplication::new(home, Vec::new());
        run(&app, &server).expect("the server runs");
    });
    (client, thread, extension)
}

fn request(client: &Connection, id: i32, method: &str, params: Value) -> Value {
    client
        .sender
        .send(Message::Request(Request::new(
            RequestId::from(id),
            method.to_owned(),
            params,
        )))
        .unwrap();
    loop {
        match client
            .receiver
            .recv_timeout(Duration::from_secs(30))
            .expect("an answer")
        {
            Message::Response(response) if response.id == RequestId::from(id) => {
                return response.response_result.unwrap_or(Value::Null);
            }
            _ => {}
        }
    }
}

fn notify(client: &Connection, method: &str, params: Value) {
    client
        .sender
        .send(Message::Notification(Notification::new(
            method.to_owned(),
            params,
        )))
        .unwrap();
}

fn diagnostics_for(client: &Connection, uri: &str) -> Vec<Value> {
    loop {
        match client
            .receiver
            .recv_timeout(Duration::from_secs(60))
            .expect("diagnostics")
        {
            Message::Notification(notification)
                if notification.method == "textDocument/publishDiagnostics"
                    && notification.params["uri"] == uri =>
            {
                return notification.params["diagnostics"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
            }
            _ => {}
        }
    }
}

#[test]
fn an_editor_gets_the_checks_diagnostics_completion_and_hover() {
    let root = uze_testkit::temp::scratch("lsp-session");
    let (client, thread, extension) = served(&root);
    let capabilities = request(&client, 1, "initialize", json!({ "capabilities": {} }));
    assert_eq!(capabilities["capabilities"]["hoverProvider"], true);
    notify(&client, "initialized", json!({}));

    let view = extension.join("board.uze");
    let uri = uri_of(&view);
    notify(
        &client,
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri, "languageId": "uze", "version": 1, "text": "<view>\nTabel {\n}\n</view>\n" } }),
    );
    let said = diagnostics_for(&client, &uri);
    assert!(
        said.iter().any(|diagnostic| diagnostic["severity"] == 1
            && diagnostic["message"]
                .as_str()
                .unwrap()
                .contains("did you mean `Table`?")
            && diagnostic["range"]["start"]["line"] == 1),
        "{said:#?}"
    );

    notify(
        &client,
        "textDocument/didChange",
        json!({ "textDocument": { "uri": uri, "version": 2 }, "contentChanges": [{ "text": "<view>\nStack {\n    Progress ratio=0.5\n    Text \"{title}\"\n}\n</view>\n\n<script>\nfn prev(input, context) { #{ data: () } }\n</script>\n" }] }),
    );
    let fixed = diagnostics_for(&client, &uri);
    assert!(fixed.iter().all(|d| d["severity"] != 1), "{fixed:#?}");
    let offered = request(
        &client,
        2,
        "textDocument/completion",
        json!({ "textDocument": { "uri": uri }, "position": { "line": 2, "character": 18 } }),
    );
    let labels: Vec<&str> = offered
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["label"].as_str().unwrap())
        .collect();
    assert!(
        labels.contains(&"ratio") && !labels.contains(&"truncate"),
        "{labels:?}"
    );
    let fields = request(
        &client,
        3,
        "textDocument/completion",
        json!({ "textDocument": { "uri": uri }, "position": { "line": 3, "character": 11 } }),
    );
    let labels: Vec<&str> = fields
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["label"].as_str().unwrap())
        .collect();
    assert!(
        labels.contains(&"current") && labels.contains(&"title"),
        "{labels:?}"
    );

    let hovered = request(
        &client,
        4,
        "textDocument/hover",
        json!({ "textDocument": { "uri": uri }, "position": { "line": 2, "character": 7 } }),
    );
    assert!(
        hovered["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("Progress"),
        "{hovered}"
    );
    // Inside the `<script>` the server answers nothing yet: no view
    // completion where Rhai is written.
    let in_script = request(
        &client,
        5,
        "textDocument/completion",
        json!({ "textDocument": { "uri": uri }, "position": { "line": 8, "character": 4 } }),
    );
    assert_eq!(in_script, Value::Null, "{in_script}");

    request(&client, 6, "shutdown", Value::Null);
    notify(&client, "exit", Value::Null);
    thread.join().unwrap();
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_table_an_icon_reads_is_told_in_the_editor() {
    let root = uze_testkit::temp::scratch("lsp-icons");
    let (client, thread, extension) = served(&root);
    request(&client, 1, "initialize", json!({ "capabilities": {} }));
    notify(&client, "initialized", json!({}));
    let uri = uri_of(&extension.join("board.uze"));
    let text =
        "<view>\nIcon \"{mark:title}\"\nlookup \"mark\" {\n    merged \"git-merge\"\n}\n</view>\n";
    notify(
        &client,
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri, "languageId": "uze", "version": 1, "text": text } }),
    );
    let said = diagnostics_for(&client, &uri);
    assert_eq!(said.len(), 1, "{said:#?}");
    assert_eq!(said[0]["severity"], 1);
    assert_eq!(
        said[0]["range"]["start"]["line"], 3,
        "the entry's: {said:#?}"
    );
    let message = said[0]["message"].as_str().unwrap();
    assert!(
        message.contains("no icon `git-merge`") && message.contains("`merge`"),
        "{message}"
    );
    request(&client, 2, "shutdown", Value::Null);
    notify(&client, "exit", Value::Null);
    thread.join().unwrap();
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_head_a_gap_and_a_tables_action_are_offered_and_documented() {
    let root = uze_testkit::temp::scratch("lsp-layout");
    let (client, thread, extension) = served(&root);
    request(&client, 1, "initialize", json!({ "capabilities": {} }));
    notify(&client, "initialized", json!({}));
    let uri = uri_of(&extension.join("board.uze"));
    let text =
        "<view>\nText \"{title}\" \nList each=\"rows\" \nTable \"A\" each=\"rows\" \n</view>\n";
    notify(
        &client,
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri, "languageId": "uze", "version": 1, "text": text } }),
    );
    diagnostics_for(&client, &uri);
    let lines: Vec<&str> = text.lines().collect();
    for (at, (line, prop, node)) in [
        (1, "sticky", "Text"),
        (2, "sticky", "List"),
        (2, "gap", "List"),
        (3, "action", "Table"),
        (3, "id", "Table"),
    ]
    .into_iter()
    .enumerate()
    {
        let offered = request(
            &client,
            2 + i32::try_from(at).unwrap(),
            "textDocument/completion",
            json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": lines[line].len() } }),
        );
        let found = offered
            .as_array()
            .into_iter()
            .flatten()
            .find(|item| item["label"] == prop)
            .unwrap_or_else(|| panic!("`{prop}` on {node}: {offered}"));
        assert!(
            found.to_string().len() > json!({ "label": prop }).to_string().len() + 40,
            "documented: {found}"
        );
    }
    request(&client, 20, "shutdown", Value::Null);
    notify(&client, "exit", Value::Null);
    thread.join().unwrap();
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn inside_a_region_only_what_it_holds_is_offered() {
    let root = uze_testkit::temp::scratch("lsp-regions");
    let (client, thread, extension) = served(&root);
    request(&client, 1, "initialize", json!({ "capabilities": {} }));
    notify(&client, "initialized", json!({}));
    std::fs::write(
        extension.join("extension.kdl"),
        "protocol 1\nid \"board\"\nname \"Board\"\ndescription \"A board.\"\nsurface \"board\" slot=\"drawer\" view=\"board.uze\" source=\"board\" title=\"Board\"\nsource \"board\" { fixture \"fixtures/board.json\"; }\n",
    )
    .unwrap();
    let uri = uri_of(&extension.join("board.uze"));
    let text = "<view>\n\nheader {\n    \n    title {\n        \n        Tabs id=\"t\" { Tab \"a\"; }\n    }\n    trailing {\n        \n        List each=\"rows\" { Text \"x\"; }\n    }\n}\nText \"body\"\n</view>\n";
    notify(
        &client,
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri, "languageId": "uze", "version": 1, "text": text } }),
    );
    let said = diagnostics_for(&client, &uri);
    assert!(
        said.iter().any(|told| {
            let message = told["message"].as_str().unwrap();
            message.contains("`List`") && told["range"]["start"]["line"] == 10
        }),
        "{said:#?}"
    );

    let mut asked = 1;
    let mut ask = |method: &str, line: u32, character: u32| {
        asked += 1;
        let at = json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": character } });
        request(&client, asked, method, at)
    };
    let mut offered = |line: u32, character: u32| -> Vec<String> {
        let items = ask("textDocument/completion", line, character);
        let items = items.as_array().cloned().unwrap_or_default();
        items
            .iter()
            .map(|item| item["label"].as_str().unwrap().to_owned())
            .collect()
    };
    let has = |said: &[String], name: &str| said.iter().any(|label| label == name);
    let top = offered(1, 0);
    assert!(has(&top, "header") && has(&top, "List"), "{top:?}");
    assert_eq!(offered(3, 4), ["title", "trailing"]);
    assert_eq!(offered(5, 8), ["Tabs", "use"]);
    let trailing = offered(9, 8);
    assert!(has(&trailing, "Button") && has(&trailing, "Badge"));
    assert!(!has(&trailing, "List") && !has(&trailing, "header"));

    for (line, character, wanted) in [
        (2, 2, "header"),
        (4, 6, "start of the header"),
        (8, 6, "end of the header"),
    ] {
        let said = ask("textDocument/hover", line, character).to_string();
        assert!(said.contains(wanted), "{line}: {said}");
    }
    request(&client, 90, "shutdown", Value::Null);
    notify(&client, "exit", Value::Null);
    thread.join().unwrap();
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_uri_and_a_path_go_back_and_forth() {
    let path = PathBuf::from("/tmp/a b/extensions/x/board.uze");
    let uri = uri_of(&path);
    assert_eq!(uri, "file:///tmp/a%20b/extensions/x/board.uze");
    assert_eq!(path_of(&uri), Some(path));
    assert_eq!(
        path_of("file:///C:/x/y.uze"),
        Some(PathBuf::from("C:/x/y.uze"))
    );
}

#[test]
fn an_address_is_completed_from_the_hosts_wanted() {
    let root = uze_testkit::temp::scratch("lsp-addresses");
    let (client, thread, extension) = served(&root);
    request(&client, 1, "initialize", json!({ "capabilities": {} }));
    notify(&client, "initialized", json!({}));
    let manifest = MANIFEST.to_owned()
        + "wants \"net:api.gitlab.com\" \"open-url:gitlab.com\" \"open-url:github.com\"\n\
           action \"page\" label=\"Page\" on=\"board\" { open-url \"https://\"; }\n";
    let manifest_uri = uri_of(&extension.join("extension.kdl"));
    let uri = uri_of(&extension.join("board.uze"));
    let open = |uri: &str, text: &str| {
        notify(
            &client,
            "textDocument/didOpen",
            json!({ "textDocument": { "uri": uri, "languageId": "uze", "version": 1, "text": text } }),
        );
        diagnostics_for(&client, uri)
    };
    let mut asked = 1;
    let mut offered = |uri: &str, text: &str, after: &str| -> Vec<String> {
        let at = text.find(after).expect(after) + after.len();
        let line = text[..at].matches('\n').count();
        let character = at - text[..at].rfind('\n').map_or(0, |end| end + 1);
        asked += 1;
        request(
            &client,
            asked,
            "textDocument/completion",
            json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": character } }),
        )
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| item["label"].as_str().unwrap().to_owned())
        .collect()
    };
    let hosts = ["github.com", "gitlab.com"];
    let said = open(&manifest_uri, &manifest);
    assert!(said.iter().any(|told| told["severity"] == 1), "{said:#?}");
    assert_eq!(
        offered(&manifest_uri, &manifest, "open-url \"https://"),
        hosts
    );

    let text = "<view>\nText \"a\" href=\"https://\"\nText \"b\" \nBadge \"c\" \n</view>\n";
    open(&uri, text);
    assert_eq!(offered(&uri, text, "href=\"https://"), hosts);
    assert_eq!(offered(&uri, text, "href=\"http"), Vec::<String>::new());
    assert!(offered(&uri, text, "Text \"b\" ").contains(&"href".to_owned()));
    assert!(!offered(&uri, text, "Badge \"c\" ").contains(&"href".to_owned()));

    open(
        &manifest_uri,
        &manifest.replace("open-url \"https://\"", "open-url \"https://gitlab.com/a\""),
    );
    let said = open(
        &uri,
        "<view>\nText \"{title}\" href=\"{current.name}\"\n</view>\n",
    );
    assert!(
        said.iter().any(|told| told["severity"] == 2
            && told["range"]["start"]["line"] == 1
            && told["message"]
                .as_str()
                .unwrap()
                .contains("gives this address whole")),
        "{said:#?}"
    );
    let said = open(
        &uri,
        "<view>\nText \"{title}\" href=\"https://x.io/a\"\n</view>\n",
    );
    assert!(
        said.iter().any(|told| told["severity"] == 1
            && told["message"]
                .as_str()
                .unwrap()
                .contains("needs `open-url:x.io`")),
        "{said:#?}"
    );
    request(&client, 90, "shutdown", Value::Null);
    notify(&client, "exit", Value::Null);
    thread.join().unwrap();
    let _ = std::fs::remove_dir_all(root);
}
