//! What `docs/extensions/` and the author Skill commit is what the contract
//! generates: the schema and the reference cannot drift from the types and
//! the catalog the workspace checks extensions against
//! (`extension-platform-closure` 2.1).

use uze_contract::docs;

use crate::layering::repository_root;

fn assert_current(path: &str, generated: &str) {
    let committed = std::fs::read_to_string(repository_root().join(path)).unwrap_or_default();
    assert!(
        committed.replace("\r\n", "\n") == generated,
        "{path} is not what the extension contract generates; run `{}` and commit it",
        docs::REGENERATE
    );
}

#[test]
fn the_extension_schema_is_generated_from_the_contract() {
    assert_current(docs::SCHEMA_PATH, &docs::schema());
}

#[test]
fn the_extension_reference_is_generated_from_the_catalog() {
    assert_current(docs::REFERENCE_PATH, &docs::reference());
}

#[test]
fn the_author_skill_carries_the_reference() {
    assert_current(docs::SKILL_REFERENCE_PATH, &docs::reference());
}

/// What a region holds is said once, in [`uze_contract::REGIONS`]: the check
/// takes and refuses what it says, node by node, and the reference lists
/// it. The editor's side is `cli::lsp::complete`'s own test over the same
/// table.
#[test]
fn the_check_the_editor_and_the_reference_read_one_table() {
    let root = uze_testkit::temp::scratch("regions-table");
    std::fs::create_dir_all(root.join("fixtures")).unwrap();
    std::fs::write(root.join("fixtures/board.json"), "{}").unwrap();
    let reference = docs::reference();
    for spec in uze_contract::REGIONS {
        let slot = spec.slot.name();
        std::fs::write(
            root.join("extension.kdl"),
            format!(
                "protocol 1\nid \"board\"\nname \"Board\"\ndescription \"A board.\"\n\
                 surface \"board\" slot=\"{slot}\" view=\"board.uze\" source=\"board\" title=\"Board\"\n\
                 source \"board\" {{ fixture \"fixtures/board.json\"; }}\n"
            ),
        )
        .unwrap();
        let (directive, region) = (spec.region.directive(), spec.region.name());
        let row = reference
            .lines()
            .find(|line| line.starts_with(&format!("| `{directive} {region}` | `{slot}` |")))
            .unwrap_or_else(|| panic!("{region} on {slot} is in the reference"));
        for node in uze_contract::catalog::CATALOG {
            let name = node.name.as_str();
            let held = spec.nodes.contains(&node.name);
            assert_eq!(row.contains(&format!("`{name}`")), held, "{name}: {row}");
            std::fs::write(
                root.join("board.uze"),
                format!(
                    "<view>\n{directive} {{ {region} {{ {name}; }} }}\nText \"body\"\n</view>\n"
                ),
            )
            .unwrap();
            let identity = uze_contract::Identity {
                marketplace: "m".to_owned(),
                plugin: "p".to_owned(),
                id: "board".to_owned(),
            };
            let told = uze_core::capability::extension::compile(identity, &root);
            let refused = told.is_err_and(|diagnostics| {
                diagnostics.iter().any(|told| {
                    // A title's text is the region's own argument.
                    let own = spec.text && name == "Text";
                    let named = own || told.message.contains(&format!("`{name}`"));
                    named && told.message.contains(&format!("`{region}`"))
                })
            });
            assert_eq!(refused, !held, "{name} in {region} on {slot}");
        }
    }
    let _ = std::fs::remove_dir_all(root);
}
