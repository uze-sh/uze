//! What the application does only because an earlier release left it,
//! and the door to the vocabulary that declares it (the `earlier-releases`
//! rule): the regions earlier releases wrote into a project's files
//! ([`regions`]).

pub use uze_core::document::earlier::{Earlier, FLOOR, Lasts, Release};
pub use uze_core::earlier::{holds_uncarried_records, remove_retired_files};

pub(crate) mod regions;

/// Brings the home to today's names and identities, and answers with what
/// the person is told could not be. See [`uze_core::earlier::carry_all`] for
/// when.
pub fn carry_all(home: &uze_core::UzeHome) -> Vec<String> {
    uze_core::earlier::carry_all(home);
    let left = uze_workspace::earlier::carry_all(home);
    let mut said = Vec::new();
    if left.secrets > 0 {
        let (secrets, them) = match left.secrets {
            1 => ("1 secret of an extension".to_owned(), "it"),
            several => (format!("{several} secrets of extensions"), "them"),
        };
        said.push(format!(
            "{secrets} could not be carried over; the workspace asks for {them} again"
        ));
    }
    if !left.extensions.is_empty() {
        said.push(format!(
            "what {} kept could not all be carried over; what stayed is in {}",
            left.extensions.join(", "),
            home.uncarried_extensions_dir().display()
        ));
    }
    said
}

/// This crate's entries. The AGENTS.md regions are declared where they are
/// named, in `uze-core`.
pub fn earlier() -> Vec<Earlier> {
    vec![
        Earlier {
            name: "the official packages that only carried extensions, still declared or installed",
            // A project's own file names them until somebody edits it, and a
            // machine keeps its copy until somebody removes it.
            lasts: Lasts::Unbounded,
            spelled: &[],
            site: file!(),
        },
        Earlier {
            name: "package copies in runtime/packages kept for beta.22's MCP servers",
            // beta.22 starts an installed package's server from its copy
            // there; once it is below the floor, `collect_package_copies`
            // keeps only what a receipt names.
            lasts: Lasts::Until(Release::beta(1, 0, 0, 22)),
            spelled: &[],
            site: file!(),
        },
    ]
}

/// The extensions `plugin` carried and nothing else, when it is one of the
/// built-in marketplace that left the catalogue for them.
pub(crate) fn extensions_once_in(
    plugin: &str,
    marketplace: &str,
) -> Option<&'static [&'static str]> {
    match plugin {
        _ if marketplace != uze_core::manifest::BUILT_IN_MARKETPLACE => None,
        "workspace" => Some(&["gsd", "focus", "contributions"]),
        "showcase" => Some(&["showcase", "surfaces"]),
        _ => None,
    }
}

/// Whether the installed package `id` is one of them.
pub(crate) fn only_carried_extensions(id: &str) -> bool {
    id.split_once('@')
        .is_some_and(|(plugin, marketplace)| extensions_once_in(plugin, marketplace).is_some())
}

/// The owned map's name for one of [`package_copies_dir`]'s copies, which
/// the delivered-packages collector claims.
pub(crate) const PACKAGE_COPIES: &str = "retired_package_dir";

/// Where an earlier release kept a copy of every installed package and
/// pointed every harness at it.
pub(crate) fn package_copies_dir(home: &uze_core::UzeHome) -> std::path::PathBuf {
    home.retired_packages_dir()
}

/// Whether an earlier release's package copies are still on this machine.
pub(crate) fn holds_package_copies(home: &uze_core::UzeHome) -> bool {
    package_copies_dir(home).is_dir()
}

/// Removes the package copies an earlier release made that no receipt
/// names any more (`named` is the ledger, serialized) and no installed
/// package serves MCP from (`serves`, by package id: the floor release,
/// running beside this one, starts its servers from here), then their
/// directory once it is empty. Called under the mutation lock.
pub(crate) fn collect_package_copies(
    home: &uze_core::UzeHome,
    named: &str,
    serves: &dyn Fn(&str) -> bool,
) -> Vec<std::path::PathBuf> {
    let root = package_copies_dir(home);
    let mut removed = Vec::new();
    for entry in std::fs::read_dir(&root).into_iter().flatten().flatten() {
        let path = entry.path();
        if named.contains(as_the_ledger_spells(&path).as_str())
            || serves(&entry.file_name().to_string_lossy())
        {
            continue;
        }
        let gone = if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        if gone.is_ok() {
            removed.push(path);
        }
    }
    let _ = std::fs::remove_dir(&root);
    removed
}

/// `path` as the serialized ledger spells it, without its quotes: JSON
/// escapes a backslash, which every Windows path holds.
fn as_the_ledger_spells(path: &std::path::Path) -> String {
    let quoted = serde_json::to_string(path).unwrap_or_default();
    quoted.trim_matches('"').to_owned()
}

/// Removes the compiled views an earlier release kept loose in the
/// extensions' corner (`loose_compiled_extension_path`), whose digest is
/// sixteen hex digits: the map's `{digest}` stands for any name, and
/// `costs.json` lives in the same corner.
pub(crate) fn remove_loose_compiled_views(home: &uze_core::UzeHome) -> Vec<std::path::PathBuf> {
    uze_core::earlier::remove_retired_files(
        home,
        &home.runtime_extensions_dir(),
        &["loose_compiled_extension_path"],
        |path| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .is_some_and(|digest| {
                    digest.len() == 16 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_loose_compiled_view_leaves_the_extensions_corner() {
        let home = uze_core::UzeHome::at(uze_testkit::temp::scratch("loose-compiled-views"));
        let corner = home.runtime_extensions_dir();
        std::fs::create_dir_all(home.compiled_extensions_dir()).unwrap();
        let loose = home.loose_compiled_extension_path("0123456789abcdef");
        std::fs::write(&loose, "{}").unwrap();
        std::fs::write(home.extension_costs_path(), "{}").unwrap();
        std::fs::write(home.compiled_extension_path("fedcba9876543210"), "{}").unwrap();

        assert_eq!(remove_loose_compiled_views(&home), vec![loose.clone()]);
        assert!(!loose.exists());
        assert!(home.extension_costs_path().exists());
        assert!(home.compiled_extension_path("fedcba9876543210").exists());
        assert!(corner.join("compiled").is_dir());
    }

    #[test]
    fn a_loose_file_whose_name_is_not_a_sixteen_digit_digest_stays() {
        let home = uze_core::UzeHome::at(uze_testkit::temp::scratch("loose-compiled-names"));
        std::fs::create_dir_all(home.runtime_extensions_dir()).unwrap();
        let short = home.loose_compiled_extension_path("abcdef");
        let not_hex = home.loose_compiled_extension_path("zzzzzzzzzzzzzzzz");
        std::fs::write(&short, "x").unwrap();
        std::fs::write(&not_hex, "x").unwrap();

        assert!(remove_loose_compiled_views(&home).is_empty());
        assert!(short.exists() && not_hex.exists());
    }

    #[test]
    fn package_copies_are_held_while_their_directory_is_there() {
        let home = uze_core::UzeHome::at(uze_testkit::temp::scratch("earlier-copies-held"));
        assert!(!holds_package_copies(&home));
        std::fs::create_dir_all(package_copies_dir(&home).join("flow@ai")).unwrap();
        assert!(holds_package_copies(&home));
    }

    #[test]
    fn this_crates_earlier_entries_are_declared_in_this_file() {
        let entries = earlier();
        assert!(!entries.is_empty());
        let source = include_str!("earlier.rs");
        for entry in entries {
            assert!(entry.site.ends_with("earlier.rs"), "{}", entry.site);
            assert!(source.contains(entry.name), "{}", entry.name);
        }
    }

    #[test]
    fn an_earlier_package_copy_goes_once_no_receipt_names_it() {
        let home = uze_core::UzeHome::at(uze_testkit::temp::scratch("earlier-package-copies"));
        let named = package_copies_dir(&home).join("flow@ai");
        let unnamed = package_copies_dir(&home).join("gone@ai");
        std::fs::create_dir_all(&named).unwrap();
        std::fs::create_dir_all(&unnamed).unwrap();
        let ledger =
            serde_json::to_string(&serde_json::json!({ "target": named.join("skills/x") }))
                .unwrap();

        assert_eq!(
            collect_package_copies(&home, &ledger, &|_| false),
            vec![unnamed.clone()]
        );
        assert!(named.is_dir() && !unnamed.exists());

        std::fs::remove_dir_all(&named).unwrap();
        assert!(collect_package_copies(&home, "", &|_| false).is_empty());
        assert!(
            !holds_package_copies(&home),
            "the emptied directory goes too"
        );
    }

    #[test]
    fn a_copy_is_found_in_the_ledger_as_the_ledger_spells_its_path() {
        let home = uze_core::UzeHome::at(
            uze_testkit::temp::scratch("earlier-package-copies-spelled").join("back\\slash"),
        );
        let named = package_copies_dir(&home).join("flow@ai");
        std::fs::create_dir_all(&named).unwrap();
        let ledger =
            serde_json::to_string(&serde_json::json!({ "target": named.join("skills/x") }))
                .unwrap();

        assert!(collect_package_copies(&home, &ledger, &|_| false).is_empty());
        assert!(named.is_dir());
    }

    #[test]
    fn an_earlier_copy_an_installed_server_may_run_from_is_kept() {
        let home = uze_core::UzeHome::at(uze_testkit::temp::scratch("earlier-server-copies"));
        let serving = package_copies_dir(&home).join("tracker@ai");
        std::fs::create_dir_all(&serving).unwrap();

        let removed = collect_package_copies(&home, "", &|id| id == "tracker@ai");

        assert!(removed.is_empty(), "{removed:?}");
        assert!(
            serving.is_dir(),
            "the floor release, running beside this one, starts its servers from here"
        );
    }
}
