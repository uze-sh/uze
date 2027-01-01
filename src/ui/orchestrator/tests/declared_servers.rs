//! The MCP server a declared extension calls, as the workspace lives with
//! it: it goes with what it was started for, on the look the workspace
//! takes at what is installed, and with the workspace.

use super::support::*;
use super::{ExtensionJob, WorkspaceMemory, WorkspaceModel};
use std::path::Path;
use uze_application::{Asker, ExtensionIdentity, UzeApplication, UzeHome};
use uze_extensions::{Answer, Asking, Question};

/// Answers `initialize`, then every call with its own process id.
const SERVER: &str = r#"while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case "$line" in
    *'"initialize"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"capabilities":{}}}\n' "$id" ;;
    *'"tools/call"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"%s"}]}}\n' "$id" "$$" ;;
  esac
done
"#;

fn band() -> ExtensionIdentity {
    ExtensionIdentity {
        marketplace: "studio".to_owned(),
        id: "gsd-band".to_owned(),
    }
}

/// The `gsd-band` fixture calling a server an installed plugin delivers,
/// installed, consented to and enabled in `place`.
fn a_band_with_a_server(root: &Path, home: &UzeHome, place: &Path) {
    let tracker = root.join("tracker");
    std::fs::create_dir_all(&tracker).unwrap();
    let written = root.join("written/gsd-band");
    uze_testkit::fixtures::copy_tree(&uze_testkit::fixtures::extension("gsd-band"), &written);
    let manifest = written.join("extension.kdl");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let files = [
        (
            manifest,
            text.replace(
                "wants \"read:checkout\"",
                "wants \"mcp:rtc/sheet\"\nmcp \"rtc\" plugin=\"tracker@tools\"",
            ),
        ),
        (
            written.join("state.uze"),
            "<script>\nfn answer(input, context) { #{ data: mcp(\"rtc\", \"sheet\", #{}) } }\n</script>\n"
                .to_owned(),
        ),
        (
            tracker.join("plugin.json"),
            r#"{"name":"tracker"}"#.to_owned(),
        ),
        (
            tracker.join("mcp.json"),
            r#"{"mcpServers":{"rtc":{"command":"/bin/sh","args":["${PLUGIN_ROOT}/server.sh"]}}}"#
                .to_owned(),
        ),
        (tracker.join("server.sh"), SERVER.to_owned()),
    ];
    for (file, text) in files {
        std::fs::write(file, text).unwrap();
    }
    installed_from_a_market(root, home, &[&written]);
    let tools = root.join("tools");
    let listed = r#"{"name":"tools","plugins":[{"name":"tracker","source":"./plugins/tracker"}]}"#;
    uze_testkit::marketplace::stage(&tools, listed, &[("tracker".to_owned(), tracker)]);
    let app = UzeApplication::new(home.clone(), Vec::new());
    app.marketplace().add(&tools.display().to_string()).unwrap();
    app.marketplace()
        .install_plugin("tracker@tools", &uze_application::AlwaysTrust)
        .unwrap();
    let extensions = app.extensions();
    let shown = extensions.digest(&band()).unwrap();
    extensions
        .consent(&band(), &shown, Asker::Operator)
        .unwrap();
    extensions.enable(&band(), place, Asker::Operator).unwrap();
}

/// The process id of the server the band's source is answered by.
fn answered_by(model: &WorkspaceModel, home: &UzeHome, directory: &Path) -> u32 {
    let app = UzeApplication::new(home.clone(), Vec::new());
    let answer = model.remembered.declared.runner.answer(
        &app.extensions(),
        &Question {
            identity: band(),
            declaration: "state".to_owned(),
            asking: Asking::Refresh,
            input: serde_json::json!({}),
            directory: Some(directory.to_path_buf()),
        },
    );
    match answer {
        Answer::Answered { envelope, .. } => envelope.data.as_u64().unwrap() as u32,
        other => panic!("not answered: {other:?}"),
    }
}

#[test]
fn a_server_goes_when_its_extension_is_disabled_and_when_the_workspace_closes() {
    let root =
        uze_platform::path::canonical(&uze_testkit::temp::scratch("declared-servers")).unwrap();
    let home = UzeHome::at(root.join("uze"));
    let place = root.join("work");
    std::fs::create_dir_all(&place).unwrap();
    a_band_with_a_server(&root, &home, &place);
    let ended = |pid| uze_platform::process::alive(pid) == Some(false);
    let mut model = WorkspaceModel::default();
    let discover = |model: &mut WorkspaceModel| {
        answered(model, &home, ExtensionJob::Discover(Default::default()));
    };

    let first = answered_by(&model, &home, &place);
    discover(&mut model);
    assert!(!ended(first), "enabled still");

    // From a shell: nothing in this process says so.
    let shell = UzeApplication::new(home.clone(), Vec::new());
    shell.extensions().disable(&band(), &place).unwrap();
    discover(&mut model);
    assert!(ended(first), "its extension is disabled");

    shell
        .extensions()
        .enable(&band(), &place, Asker::Operator)
        .unwrap();
    let second = answered_by(&model, &home, &place);
    assert_ne!(second, first, "enabled again, it starts anew");

    // A read under way holds the runner past the memory it came from.
    let under_way = std::sync::Arc::clone(&model.remembered.declared.runner);
    let memory = WorkspaceMemory {
        remembered: model.remembered,
        ..WorkspaceMemory::default()
    };
    memory.close();
    assert!(ended(second), "the workspace closed");
    drop(under_way);
    let _ = std::fs::remove_dir_all(root);
}
