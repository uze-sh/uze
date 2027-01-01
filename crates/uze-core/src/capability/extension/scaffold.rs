//! Writing a new extension: a manifest declaring a view over a fixture and a
//! section over a script, the component both draw, and a test of it. What
//! this writes compiles and passes its own check.

use std::fs;
use std::path::Path;

use super::{MANIFEST_FILE, TESTS_DIR};
use crate::{Result, UzeError};

/// The file a marketplace says what a `.uze` component is in, for editors
/// and for the host that shows its code.
const GIT_ATTRIBUTES: &str = ".gitattributes";

/// Writes the extension `id` into `dir`. An id its manifest could not hold,
/// or one a built-in answers to, is refused before any file is written.
pub fn scaffold(dir: &Path, id: &str) -> Result<()> {
    refuse_an_id(id)?;
    let files = [
        (
            MANIFEST_FILE.to_owned(),
            include_str!("scaffold/extension.kdl.template").replace("{EXTENSION_ID}", id),
        ),
        (
            "board.uze".to_owned(),
            include_str!("scaffold/board.uze.template").to_owned(),
        ),
        (
            "fixtures/board.json".to_owned(),
            include_str!("scaffold/board.json").to_owned(),
        ),
        (
            format!("{TESTS_DIR}/board.test.kdl"),
            include_str!("scaffold/board.test.kdl.template").to_owned(),
        ),
    ];
    for (name, contents) in files {
        let path = dir.join(name);
        let parent = path.parent().unwrap_or(dir);
        fs::create_dir_all(parent).map_err(UzeError::write(parent))?;
        fs::write(&path, contents).map_err(UzeError::write(&path))?;
    }
    Ok(())
}

fn refuse_an_id(id: &str) -> Result<()> {
    if !uze_contract::is_valid_id(id) {
        return Err(UzeError::MarketplaceScaffold(format!(
            "`{id}` is not an extension id — lowercase letters, digits and single hyphens, \
             starting with a letter"
        )));
    }
    if uze_contract::RESERVED_IDS.contains(&id) {
        return Err(UzeError::MarketplaceScaffold(format!(
            "`{id}` is reserved by a built-in extension — choose another id"
        )));
    }
    Ok(())
}

/// Appends the `*.uze` attributes to the `.gitattributes` of the
/// marketplace at `root` unless a line already names `*.uze`: the file may
/// be the operator's project's, so what is there is never rewritten, only
/// added to.
pub fn describe_components(root: &Path) -> Result<()> {
    let path = root.join(GIT_ATTRIBUTES);
    let existing = match fs::read_to_string(&path) {
        Ok(existing) => existing,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(UzeError::read(&path)(error)),
    };
    let described = existing
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .any(|pattern| pattern.ends_with("*.uze"));
    if described {
        return Ok(());
    }
    let separator = match existing.as_str() {
        "" => "",
        text if text.ends_with('\n') => "\n",
        _ => "\n\n",
    };
    let attributes = include_str!("scaffold/gitattributes");
    fs::write(&path, format!("{existing}{separator}{attributes}")).map_err(UzeError::write(&path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::extension::{Identity, compile};

    #[test]
    fn a_scaffolded_extension_compiles() {
        let root = uze_testkit::temp::scratch("extension-scaffold");
        let dir = root.join("board");
        scaffold(&dir, "board").unwrap();

        let compiled = compile(Identity::parse("board@tools").unwrap(), &dir)
            .unwrap_or_else(|diagnostics| panic!("{diagnostics:#?}"));
        let surfaces: Vec<_> = compiled
            .manifest
            .surfaces
            .iter()
            .map(|surface| surface.id.as_str())
            .collect();
        assert_eq!(surfaces, ["board", "summary"]);
        assert!(dir.join("fixtures/board.json").is_file());
        assert!(dir.join("tests/board.test.kdl").is_file());
        let live = compiled.manifest.source("live").expect("a script source");
        assert_eq!(live.script(), Some("board.uze"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_reserved_or_malformed_id_is_refused_before_any_write() {
        let root = uze_testkit::temp::scratch("extension-scaffold-refused");
        for id in ["code", "uze", "timeline", "Board", "../board"] {
            let dir = root.join("board");
            let message = scaffold(&dir, id).expect_err(id).to_string();
            assert!(message.contains(&format!("`{id}`")), "{message}");
            assert!(!dir.exists(), "{id} wrote nothing");
        }
        fs::remove_dir_all(&root).unwrap();
    }

    /// The operator's own lines are added to, never rewritten, one blank
    /// line apart; a file that already names `*.uze` is their answer.
    #[test]
    fn a_projects_own_attributes_are_added_to_once() {
        let root = uze_testkit::temp::scratch("extension-attributes");
        let ours = include_str!("scaffold/gitattributes");
        for (name, existing, expected) in [
            ("none", None, ours.to_owned()),
            (
                "no-newline",
                Some("* text=auto"),
                format!("* text=auto\n\n{ours}"),
            ),
            (
                "newline",
                Some("* text=auto\n"),
                format!("* text=auto\n\n{ours}"),
            ),
            (
                "described",
                Some("*.uze linguist-language=Vue\n"),
                "*.uze linguist-language=Vue\n".to_owned(),
            ),
        ] {
            let project = root.join(name);
            fs::create_dir_all(&project).unwrap();
            let path = project.join(GIT_ATTRIBUTES);
            if let Some(existing) = existing {
                fs::write(&path, existing).unwrap();
            }
            for _ in 0..2 {
                describe_components(&project).unwrap();
                assert_eq!(fs::read_to_string(&path).unwrap(), expected, "{name}");
            }
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn attributes_that_are_not_text_are_left_as_they_are() {
        let root = uze_testkit::temp::scratch("extension-attributes-bytes");
        let path = root.join(GIT_ATTRIBUTES);
        let bytes = [0xff, 0xfe, b'\n'];
        fs::write(&path, bytes).unwrap();
        assert!(describe_components(&root).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        fs::remove_dir_all(&root).unwrap();
    }
}
