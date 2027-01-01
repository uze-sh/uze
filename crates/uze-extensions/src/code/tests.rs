//! What the code surface must keep doing.
//!
//! Two kinds here, deliberately mixed: fixtures that build a surface in
//! memory and prove what it *describes*, and a handful that drive real
//! `git` in a scratch repository, because the history this reads is a
//! contract with a program nobody here controls.

use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use super::*;
use crate::{
    DirEntry, Host,
    shared::highlight::FALLBACK_SYNTAX_THEME,
    view::{Command, Content, NavigatorRow, Role, RowIcon, RowMark, Size, Span, ViewHit},
};

fn space() -> Size {
    Size {
        width: 80,
        height: 20,
    }
}

/// One command, the way the host hands one down.
fn press(view: &mut CodeView, command: Command) -> CodeOutcome {
    handle_command(view, command, space())
}

/// Types a string, one character at a time, the way `Resolution::Text`
/// reaches the surface.
fn type_text(view: &mut CodeView, text: &str) {
    for character in text.chars() {
        press(view, Command::Type(character));
    }
}

/// A tree with a directory open over one file and a file beside it —
/// `src`, `main.rs`, `README.md` — and the cursor on the file inside.
fn tree_fixture() -> (CodeView, FakeMachine) {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_file("/w/src/main.rs", "fn main() {}\n")
        .with_file("/w/README.md", "# hi\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    view.select(PathBuf::from("/w/src"));
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    view.select(PathBuf::from("/w/src/main.rs"));
    settle(&mut view, &machine);
    (view, machine)
}

/// The entries of the menu the view describes, and the row it is on.
fn menu_of(view: &CodeView) -> Option<(usize, Vec<String>, usize)> {
    navigator_of_tree(view)
        .menu
        .map(|menu| (menu.row, menu.entries, menu.highlighted))
}

/// Anything that is not a move or a pick shuts the menu and does nothing
/// else — a key or a click elsewhere alike.
#[test]
fn the_menu_shuts_on_anything_that_is_not_meant_for_it() {
    let (mut view, _machine) = tree_fixture();
    press(&mut view, Command::OpenMenu);
    press(&mut view, Command::Close);
    assert!(menu_of(&view).is_none());
    assert!(matches!(
        press(&mut view, Command::Close),
        CodeOutcome::Close
    ));

    let (mut view, _machine) = tree_fixture();
    press(&mut view, Command::OpenMenu);
    handle_mouse(&mut view, Some(ViewHit::SelectItem(0)), space());
    assert!(menu_of(&view).is_none());
    assert_eq!(
        view.selected.as_deref(),
        Some(Path::new("/w/src/main.rs")),
        "the click only shut it"
    );
}

/// The pointer over an entry highlights it, the way the arrows do, and
/// only a move onto another entry asks for a new frame.
#[test]
fn the_pointer_highlights_the_entry_it_is_over() {
    let (mut view, _machine) = tree_fixture();
    press(&mut view, Command::OpenMenu);

    assert!(handle_hover(&mut view, Some(ViewHit::MenuEntry(2))));
    assert_eq!(menu_of(&view).map(|(.., highlighted)| highlighted), Some(2));
    assert!(
        !handle_hover(&mut view, Some(ViewHit::MenuEntry(2))),
        "already there"
    );
    assert!(
        !handle_hover(&mut view, Some(ViewHit::SelectItem(0))),
        "off the menu"
    );
    assert_eq!(menu_of(&view).map(|(.., highlighted)| highlighted), Some(2));
}

/// "Copy path" hands the host's clipboard the path as the machine spells
/// it, for a tool outside the checkout.
#[test]
fn copying_a_path_hands_the_host_the_machines_spelling() {
    let (mut view, _machine) = tree_fixture();
    assert_eq!(
        pick_from_menu(&mut view, 0),
        CodeOutcome::Copy(spelled(Path::new("/w").join("src").join("main.rs")))
    );
    assert!(menu_of(&view).is_none());
}

/// And relative to the checkout, the way a reviewer pastes it into a
/// review or a prompt.
#[test]
fn copying_the_relative_path_hands_the_host_the_checkouts_own_spelling() {
    let (mut view, _machine) = tree_fixture();
    assert_eq!(
        pick_from_menu(&mut view, 1),
        CodeOutcome::Copy(spelled(Path::new("src").join("main.rs")))
    );
}

/// A row of the tree offers its own actions — its path both ways, a
/// rename, and a delete that asks first — a directory as much as a file.
#[test]
fn a_row_of_the_tree_offers_its_actions() {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_file("/w/src/main.rs", "fn main() {}\n")
        .with_file("/w/README.md", "# hi\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    view.select(PathBuf::from("/w/src"));
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);

    handle_mouse(&mut view, Some(ViewHit::OpenMenu(0)), space());
    let menu = navigator_of_tree(&view).menu.expect("a directory has one");
    assert_eq!(menu.row, 0);
    press(&mut view, Command::Close);

    handle_mouse(&mut view, Some(ViewHit::OpenMenu(1)), space());
    assert_eq!(view.selected.as_deref(), Some(Path::new("/w/src/main.rs")));
    let menu = navigator_of_tree(&view).menu.expect("the menu opened");
    assert_eq!(menu.row, 1, "drawn on the row it was opened on");
    assert_eq!(
        menu.entries,
        ["Copy path", "Copy relative path", "Rename…", "Delete…"]
    );
    assert_eq!(
        press(&mut view, Command::Activate),
        CodeOutcome::Copy(spelled(Path::new("/w").join("src").join("main.rs")))
    );

    pick_from_menu(&mut view, 1);
    // The pick above returned the copy; asked again to see it.
    press(&mut view, Command::OpenMenu);
    press(&mut view, Command::SelectNext);
    assert_eq!(
        press(&mut view, Command::Activate),
        CodeOutcome::Copy(spelled(Path::new("src").join("main.rs")))
    );

    pick_from_menu(&mut view, 3);
    let asked = super::view(&view, space()).confirm.expect("a question");
    assert_eq!(asked.title, "Delete file");
    assert!(
        view.peek_request().is_none(),
        "nothing is deleted before a yes"
    );
    handle_mouse(&mut view, Some(ViewHit::Answer(true)), space());
    assert_eq!(
        view.take_request(),
        Some(FileRequest::Delete {
            root: PathBuf::from("/w"),
            path: PathBuf::from("/w/src/main.rs"),
        })
    );
}

/// A path as the machine spells it, which is what reaches the clipboard:
/// the separator a join puts in is the platform's own.
fn spelled(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

/// Opens the selection's menu and picks its entry `index`.
fn pick_from_menu(view: &mut CodeView, index: usize) -> CodeOutcome {
    press(view, Command::OpenMenu);
    for _ in 0..index {
        press(view, Command::SelectNext);
    }
    press(view, Command::Activate)
}

/// A directory is deleted with everything in it, after a question that
/// says so, and the tree lets go of all of it.
#[test]
fn a_directory_is_deleted_whole_after_asking() {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_directory("/w/src/ui")
        .with_file("/w/src/ui/app.rs", "\n")
        .with_file("/w/src/main.rs", "\n")
        .with_file("/w/README.md", "# hi\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    view.select(PathBuf::from("/w/src"));
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);

    pick_from_menu(&mut view, 3);
    let asked = super::view(&view, space()).confirm.expect("a question");
    assert_eq!(asked.title, "Delete folder");
    assert!(asked.body.contains("everything in it"), "{}", asked.body);
    handle_mouse(&mut view, Some(ViewHit::Answer(true)), space());
    assert_eq!(
        view.peek_request(),
        Some(&FileRequest::DeleteDirectory {
            root: PathBuf::from("/w"),
            path: PathBuf::from("/w/src"),
        })
    );
    settle(&mut view, &machine);

    assert_eq!(item_names_of_tree(&view), ["README.md"]);
    assert!(!view.files.expanded.contains(Path::new("/w/src")));
    assert!(
        machine
            .files
            .borrow()
            .keys()
            .all(|file| !file.starts_with("/w/src"))
    );
}

/// A rename is typed in a dialog that starts from the current name, and
/// a renamed directory stays as open as it was, with the selection on it.
#[test]
fn renaming_a_directory_keeps_it_open_under_its_new_name() {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_directory("/w/src/ui")
        .with_file("/w/src/ui/app.rs", "\n")
        .with_file("/w/src/main.rs", "\n")
        .with_file("/w/README.md", "# hi\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    view.select(PathBuf::from("/w/src"));
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    view.select(PathBuf::from("/w/src/ui"));
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);

    pick_from_menu(&mut view, 2);
    assert!(view.typing(), "letters are text while the name is typed");
    let asked = super::view(&view, space()).confirm.expect("the dialog");
    assert!(view.asks(), "the host is told it stands");
    assert_eq!(asked.field.as_deref(), Some("ui"));
    press(&mut view, Command::EraseBack);
    press(&mut view, Command::EraseBack);
    for character in "view".chars() {
        press(&mut view, Command::Type(character));
    }
    press(&mut view, Command::Newline);
    assert!(!view.typing());
    assert_eq!(
        view.peek_request(),
        Some(&FileRequest::Rename {
            root: PathBuf::from("/w"),
            from: PathBuf::from("/w/src/ui"),
            to: PathBuf::from("/w/src/view"),
        })
    );
    settle(&mut view, &machine);

    assert_eq!(
        item_names_of_tree(&view),
        ["src", "view", "app.rs", "main.rs", "README.md"]
    );
    assert_eq!(view.selected.as_deref(), Some(Path::new("/w/src/view")));
}

/// A name that is no name, or a path, is refused where it is typed, and
/// the dialog stays open for it to be corrected; escape leaves it.
#[test]
fn a_rename_refuses_what_is_not_a_name() {
    let machine = FakeMachine::default().with_file("/w/main.rs", "\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    view.select(PathBuf::from("/w/main.rs"));

    pick_from_menu(&mut view, 2);
    press(&mut view, Command::Type('/'));
    press(&mut view, Command::Newline);
    assert!(view.typing(), "still open");
    assert_eq!(
        view.notice.as_ref().map(|notice| notice.role),
        Some(Role::Warning)
    );
    assert!(view.peek_request().is_none());

    press(&mut view, Command::Close);
    assert!(!view.typing());
    assert!(view.peek_request().is_none(), "escape renames nothing");
}

fn navigator_of_tree(view: &CodeView) -> crate::view::Navigator {
    super::view(view, space())
        .navigator
        .expect("the tree is beside the content")
}

/// The dialog's buttons answer it, and nothing else on the surface does.
#[test]
fn a_click_answers_the_question_only_on_its_buttons() {
    let (mut view, machine) = tree_fixture();
    pick_from_menu(&mut view, 3);

    handle_mouse(&mut view, Some(ViewHit::SelectItem(2)), space());
    assert!(view.confirming_delete.is_some());
    assert_eq!(
        view.selected.as_deref(),
        Some(Path::new("/w/src/main.rs")),
        "nothing behind it moved"
    );

    handle_mouse(&mut view, Some(ViewHit::Answer(true)), space());
    settle(&mut view, &machine);
    assert!(
        !machine
            .files
            .borrow()
            .contains_key(Path::new("/w/src/main.rs"))
    );
}

/// The view carries meaning, never appearance: a row's mark is a
/// [`Role`], not a colour, so the host's palette stays the only place
/// chrome colour is decided.
#[test]
fn the_view_names_meaning_rather_than_colour() {
    let (view, _machine) = tree_fixture();
    let navigator = navigator_of_tree(&view);
    assert_eq!(navigator.badge, "2", "the files listed, not the directory");
    assert!(navigator.focused);

    let marker = navigator
        .rows
        .iter()
        .find_map(|row| match row {
            NavigatorRow::Item { name, marker, .. } if name == "main.rs" => Some(marker),
            _ => None,
        })
        .expect("the file is listed");
    assert_eq!(marker.role, Role::Muted, "a role, not a colour");
    assert!(
        marker.color.is_none(),
        "chrome never carries its own colour"
    );
}

/// Syntax colour is the one thing that does travel as data: it comes
/// from a theme the extension ships, and a role would throw it away.
#[test]
fn syntax_colour_survives_as_the_extensions_own_data() {
    let machine =
        FakeMachine::default().with_file("/w/main.rs", "fn main() {\n    let x = 1;\n}\n");
    let view = reading(&machine, "/w/main.rs");
    let Content::Lines { lines, .. } = super::view(&view, space()).content else {
        panic!("an open file is lines");
    };
    assert!(
        lines
            .iter()
            .flat_map(|line| &line.spans)
            .any(|span| span.color.is_some()),
        "highlighting reaches the host"
    );
}

/// The wheel over the content scrolls the content and nothing else: the
/// selection is not a scroll position.
#[test]
fn the_wheel_scrolls_the_content_and_leaves_the_selection_alone() {
    let text: String = (1..=10).map(|n| format!("{n}\n")).collect();
    let machine = FakeMachine::default().with_file("/w/notes.txt", &text);
    let mut view = reading(&machine, "/w/notes.txt");

    handle_scroll(&mut view, ScrollDirection::Down, false);

    assert_eq!(view.scroll, 3);
    assert_eq!(view.selected.as_deref(), Some(Path::new("/w/notes.txt")));
    assert!(view.peek_request().is_none(), "and nothing is read for it");
}

/// The wheel stops once the last line is on screen: past it the content
/// would scroll off into blank rows, and each notch there is one more to
/// take back before anything moves on the way up.
#[test]
fn the_wheel_stops_once_the_last_line_is_on_screen() {
    let machine = FakeMachine::default().with_file("/w/notes.txt", "one\ntwo\nthree\nfour\n");
    let mut view = reading(&machine, "/w/notes.txt");
    handle_scroll(&mut view, ScrollDirection::Down, false);

    handle_scroll(&mut view, ScrollDirection::Down, true);
    assert_eq!(view.scroll, 3, "held where the end came into view");

    handle_scroll(&mut view, ScrollDirection::Up, true);
    assert_eq!(view.scroll, 0, "and the first notch back moves it");
}

/// The section names meaning, never colour — the same contract the
/// full-frame view is held to.
#[test]
fn the_timeline_section_names_meaning_rather_than_colour() {
    let timeline = Timeline {
        branch: "agent/x".to_owned(),
        commits: vec![
            Commit {
                hash: "a".to_owned(),
                subject: "feat: ahead".to_owned(),
                age: "3h".to_owned(),
                ahead: true,
            },
            Commit {
                hash: "b".to_owned(),
                subject: "chore: landed".to_owned(),
                age: "2d".to_owned(),
                ahead: false,
            },
        ],
    };

    let section = timeline_section(&timeline, false, 0);

    assert_eq!(section.title, "timeline");
    assert_eq!(section.caption.text, "agent/x");
    // HEAD is ringed; standing is the hue, and the hue is a role.
    assert_eq!(section.rows[0].mark, RowMark::Head);
    assert_eq!(section.rows[0].mark_role, Role::Info);
    assert_eq!(section.rows[1].mark, RowMark::Commit);
    assert_eq!(section.rows[1].mark_role, Role::Warning);
    assert_eq!(section.rows[0].trailing.text, "3h");

    let folded = timeline_section(&timeline, true, 0);
    assert!(folded.collapsed);
    assert_eq!(
        folded.rows.len(),
        section.rows.len(),
        "folding is the host's to draw; the section still holds what it holds"
    );
}

// --- the files half ----------------------------------------------------

/// A filesystem that only ever existed in memory, so these prove the
/// surface's own behaviour rather than a temp directory's.
#[derive(Default)]
struct FakeMachine {
    directories: RefCell<BTreeMap<PathBuf, Vec<DirEntry>>>,
    files: RefCell<BTreeMap<PathBuf, String>>,
    bytes: RefCell<BTreeMap<PathBuf, Vec<u8>>>,
}

impl FakeMachine {
    /// Takes `path` out of its parent's listing.
    fn unlist(&self, path: &Path) {
        let name = path.file_name().unwrap().to_string_lossy();
        if let Some(entries) = self
            .directories
            .borrow_mut()
            .get_mut(path.parent().unwrap())
        {
            entries.retain(|entry| entry.name != name);
        }
    }

    fn with_file(mut self, path: &str, contents: &str) -> Self {
        let path = PathBuf::from(path);
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let parent = path.parent().unwrap().to_path_buf();
        self.directories
            .get_mut()
            .entry(parent)
            .or_default()
            .push(DirEntry {
                directory: false,
                name,
            });
        self.files.borrow_mut().insert(path, contents.to_owned());
        self
    }

    fn with_directory(mut self, path: &str) -> Self {
        let path = PathBuf::from(path);
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let parent = path.parent().unwrap().to_path_buf();
        self.directories
            .get_mut()
            .entry(parent)
            .or_default()
            .push(DirEntry {
                directory: true,
                name,
            });
        self.directories.get_mut().entry(path).or_default();
        self
    }
}

impl Host for FakeMachine {
    /// `git grep` over the files in memory, as Git would print it for the
    /// search's flags; nothing else of Git is here.
    fn git(&self, root: &Path, args: &[&str], _answers: &[i32]) -> Result<String, String> {
        let ["grep", .., query] = args else {
            return Err("no git here".to_owned());
        };
        let query = query.to_lowercase();
        let mut output = String::new();
        for (path, text) in self.files.borrow().iter() {
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            for (index, line) in text.lines().enumerate() {
                if let Some(column) = line.to_lowercase().find(&query) {
                    output.push_str(&format!(
                        "{}\0{}\0{}\0{line}\n",
                        relative.display(),
                        index + 1,
                        column + 1
                    ));
                }
            }
        }
        Ok(output)
    }

    fn repository_root(&self, _path: &Path) -> Result<PathBuf, String> {
        Err("no git here".to_owned())
    }

    fn read_file(&self, path: &Path) -> Result<String, crate::Unreadable> {
        self.files
            .borrow()
            .get(path)
            .cloned()
            .ok_or(crate::Unreadable::NotText)
    }

    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, crate::Unreadable> {
        self.bytes
            .borrow()
            .get(path)
            .cloned()
            .ok_or(crate::Unreadable::NotText)
    }

    fn list_dir(&self, path: &Path) -> Result<Vec<DirEntry>, String> {
        self.directories
            .borrow()
            .get(path)
            .cloned()
            .ok_or_else(|| format!("no such directory: {}", path.display()))
    }

    fn write_file(&self, _root: &Path, path: &Path, contents: &str) -> Result<(), String> {
        self.files
            .borrow_mut()
            .insert(path.to_path_buf(), contents.to_owned());
        Ok(())
    }

    fn delete_file(&self, _root: &Path, path: &Path) -> Result<(), String> {
        self.files.borrow_mut().remove(path);
        Ok(())
    }

    fn delete_dir(&self, _root: &Path, path: &Path) -> Result<(), String> {
        self.directories
            .borrow_mut()
            .retain(|listed, _| !listed.starts_with(path));
        self.files
            .borrow_mut()
            .retain(|file, _| !file.starts_with(path));
        self.unlist(path);
        Ok(())
    }

    fn rename_path(&self, _root: &Path, from: &Path, to: &Path) -> Result<(), String> {
        let moved = |path: &Path| match path.strip_prefix(from) {
            Ok(rest) => to.join(rest),
            Err(_) => path.to_path_buf(),
        };
        let directories = std::mem::take(&mut *self.directories.borrow_mut());
        *self.directories.borrow_mut() = directories
            .into_iter()
            .map(|(path, entries)| (moved(&path), entries))
            .collect();
        let files = std::mem::take(&mut *self.files.borrow_mut());
        *self.files.borrow_mut() = files
            .into_iter()
            .map(|(path, text)| (moved(&path), text))
            .collect();
        let name = to.file_name().unwrap().to_string_lossy().into_owned();
        let old = from.file_name().unwrap().to_string_lossy();
        if let Some(entries) = self
            .directories
            .borrow_mut()
            .get_mut(from.parent().unwrap())
        {
            for entry in entries.iter_mut().filter(|entry| entry.name == old) {
                entry.name = name.clone();
            }
            entries.sort();
        }
        Ok(())
    }

    fn restore_to_head(&self, _root: &Path, _paths: &[PathBuf]) -> Result<(), String> {
        unreachable!("the code surface throws no change away")
    }

    fn syntax_theme(&self) -> String {
        FALLBACK_SYNTAX_THEME.to_owned()
    }
}

/// Drains the surface's file requests against `machine` until it stops
/// asking — what the host's background thread does, minus the thread.
fn settle(view: &mut CodeView, machine: &FakeMachine) {
    let mut guard = 0;
    while let Some(request) = view.take_request() {
        view.absorb(fulfill(machine, request));
        guard += 1;
        assert!(guard < 64, "the surface never stopped asking for things");
    }
}

fn files_at(root: &str) -> CodeView {
    CodeView::opening(PathBuf::from(root), root.to_owned(), ContentMode::Contents)
}

/// Opening a directory that holds only a directory carries on down the
/// chain in the one press, and the selection follows onto the row the
/// chain is drawn as.
#[test]
fn opening_a_chain_of_only_children_opens_all_of_it() {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_directory("/w/src/main")
        .with_directory("/w/src/main/java")
        .with_file("/w/src/main/java/App.java", "class App {}\n")
        .with_file("/w/README.md", "# hi\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    assert_eq!(view.selected.as_deref(), Some(Path::new("/w/src")));

    press(&mut view, Command::Activate);
    // One answer brings the whole chain: the tree draws between answers,
    // and a chain read a level per answer is seen folding into its row.
    let request = view.take_request().expect("the opened directory is read");
    view.absorb(fulfill(&machine, request));
    assert!(
        view.take_request().is_none(),
        "nothing further down the chain is left to read"
    );

    let rows = view.files.rows(&view.root);
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["src/main/java", "App.java", "README.md"]);
    assert_eq!(
        view.selected.as_deref(),
        Some(Path::new("/w/src/main/java")),
        "the selection is on a row that is drawn"
    );

    // Left on a file inside the chain steps out to the chain's row.
    press(&mut view, Command::SelectNext);
    press(&mut view, Command::Collapse);
    assert_eq!(
        view.selected.as_deref(),
        Some(Path::new("/w/src/main/java"))
    );
}

#[test]
fn a_directory_is_read_only_when_it_is_opened() {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_file("/w/src/main.rs", "fn main() {}\n")
        .with_file("/w/README.md", "# hi\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);

    assert_eq!(item_names_of_tree(&view), ["src", "README.md"]);

    press(&mut view, Command::Expand);
    settle(&mut view, &machine);
    assert_eq!(item_names_of_tree(&view), ["src", "main.rs", "README.md"]);
}

/// `.git` is the repository's own database, not the project — and in a
/// linked worktree it is a file rather than a directory, so both spellings
/// have to go. Every other dotfile is content and stays.
#[test]
fn the_tree_shows_every_dotfile_but_the_repository_itself() {
    let machine = FakeMachine::default()
        .with_directory("/w/.git")
        .with_file("/w/.git/HEAD", "ref: refs/heads/main\n")
        .with_directory("/w/.github")
        .with_file("/w/.gitignore", "target\n")
        .with_file("/w/README.md", "# hi\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);

    assert_eq!(
        item_names_of_tree(&view),
        [".github", ".gitignore", "README.md"]
    );

    let worktree = FakeMachine::default()
        .with_file("/w/.git", "gitdir: /repo/.git/worktrees/one\n")
        .with_file("/w/main.rs", "fn main() {}\n");
    let mut view = files_at("/w");
    settle(&mut view, &worktree);
    assert_eq!(item_names_of_tree(&view), ["main.rs"]);
}

/// What the project told its editor to hide, the tree hides too — from
/// the first frame, not after a flash of it — and editing the setting
/// from this surface brings back what it no longer hides.
#[test]
fn the_tree_hides_what_the_editor_settings_exclude() {
    let machine = FakeMachine::default()
        .with_directory("/w/.vscode")
        .with_file(
            "/w/.vscode/settings.json",
            r#"{ "files.exclude": { "**/node_modules": true, "target": true } }"#,
        )
        .with_directory("/w/node_modules")
        .with_directory("/w/target")
        .with_directory("/w/web")
        .with_directory("/w/web/node_modules")
        .with_file("/w/web/index.ts", "export {}\n")
        .with_file("/w/README.md", "# hi\n");
    let mut view = files_at("/w");

    let first = view.take_request().expect("the settings are asked for");
    assert!(matches!(first, FileRequest::Exclusions(_)));
    assert!(
        view.take_request().is_none(),
        "and nothing is listed before them"
    );
    view.absorb(fulfill(&machine, first));
    settle(&mut view, &machine);
    assert_eq!(item_names_of_tree(&view), [".vscode", "web", "README.md"]);
    assert_eq!(view.selected.as_deref(), Some(Path::new("/w/.vscode")));

    view.select(PathBuf::from("/w/web"));
    press(&mut view, Command::Expand);
    settle(&mut view, &machine);
    assert_eq!(
        item_names_of_tree(&view),
        [".vscode", "web", "index.ts", "README.md"]
    );

    let settings = PathBuf::from("/w/.vscode/settings.json");
    machine.files.borrow_mut().insert(
        settings.clone(),
        r#"{ "files.exclude": { "target": true } }"#.to_owned(),
    );
    view.absorb(FileAnswer::Saved {
        path: settings,
        outcome: Ok(()),
    });
    settle(&mut view, &machine);
    assert_eq!(
        item_names_of_tree(&view),
        [
            ".vscode",
            "node_modules",
            "web",
            "node_modules",
            "index.ts",
            "README.md"
        ]
    );
}

/// Settings that do not parse hide nothing — and say why, rather than
/// leaving the viewer to wonder why their exclusions stopped working.
#[test]
fn unreadable_editor_settings_hide_nothing_and_say_so() {
    let machine = FakeMachine::default()
        .with_directory("/w/.vscode")
        .with_file("/w/.vscode/settings.json", "{ not json")
        .with_directory("/w/node_modules");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    assert_eq!(item_names_of_tree(&view), [".vscode", "node_modules"]);
    let notice = view.notice.as_ref().expect("the failure is said");
    assert_eq!(notice.role, Role::Warning);
}

fn item_names_of_tree(view: &CodeView) -> Vec<String> {
    view.files
        .rows(&view.root)
        .into_iter()
        .map(|row| row.name)
        .collect()
}

/// A file is on screen before all of it is coloured, and colouring the
/// rest never changes a character of it.
///
/// The whole point of the two passes: colouring costs per line, a screen
/// does not, and a file that has to be coloured to the end before it can
/// be read is a file that opens in half a second.
#[test]
fn a_long_file_is_readable_before_all_of_it_is_coloured() {
    let long: String = (1..=900).map(|n| format!("fn line_{n}() {{}}\n")).collect();
    let machine = FakeMachine::default().with_file("/w/long.rs", &long);
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);

    // Everything up to, but not including, the pass that colours the
    // rest: this is the state the first frame draws.
    let mut asked = Vec::new();
    while let Some(request) = view.take_request() {
        asked.push(request.clone());
        if matches!(request, FileRequest::Colour(_)) {
            break;
        }
        view.absorb(fulfill(&machine, request));
    }
    assert_eq!(
        asked.last(),
        Some(&FileRequest::Colour(PathBuf::from("/w/long.rs"))),
        "the rest of the colour is asked for once the file is shown"
    );

    let open = view.open.as_ref().expect("the first row is read");
    assert_eq!(open.lines.len(), 900, "every line is there to read");
    assert!(
        !open.highlighted[0].is_empty(),
        "what the viewer is looking at is coloured"
    );
    assert!(
        open.highlighted[899].is_empty(),
        "the far end of the file is not, yet"
    );
    let Content::Lines { lines, .. } = super::view(&view, space()).content else {
        panic!("an open file is lines");
    };
    assert!(
        lines.iter().all(|line| !line.spans.is_empty()),
        "an uncoloured line is still drawn as the text it is"
    );

    view.absorb(fulfill(
        &machine,
        FileRequest::Colour(PathBuf::from("/w/long.rs")),
    ));
    let open = view.open.as_ref().expect("still open");
    assert!(
        open.highlighted.iter().all(|spans| !spans.is_empty()),
        "the second pass colours the whole file"
    );
    assert_eq!(open.lines.len(), 900, "and changes none of its text");
    assert_eq!(open.lines[899], "fn line_900() {}");
}

/// A document opens as the document it is, and its markup is never
/// coloured for a screen nobody asked for — until somebody asks for the
/// source, which is when that work becomes worth doing.
#[test]
fn a_documents_markup_is_coloured_only_once_the_source_is_asked_for() {
    let machine = FakeMachine::default().with_file("/w/README.md", "# hi\n\n`code`\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);

    assert_eq!(
        view.content,
        ContentMode::Preview,
        "a document reads as one"
    );
    let open = view.open.as_ref().expect("the document is read");
    assert!(
        open.highlighted.iter().all(|spans| spans.is_empty()),
        "nothing coloured the markup"
    );

    view.show(ContentMode::Contents);
    settle(&mut view, &machine);
    let open = view.open.as_ref().expect("still open");
    assert!(
        open.highlighted.iter().any(|spans| !spans.is_empty()),
        "asking for the source is what pays for colouring it"
    );
}

/// The content the host is handed is a window that starts where the
/// viewer is, and says where that is — so drawing the end of a long file
/// costs the end of it rather than all of it.
#[test]
fn the_content_window_starts_where_the_viewer_is() {
    let long: String = (1..=900).map(|n| format!("line {n}\n")).collect();
    let machine = FakeMachine::default().with_file("/w/long.rs", &long);
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    scroll_to(&mut view, 500);

    let Content::Lines {
        first,
        lines,
        total,
        scroll,
        ..
    } = super::view(&view, space()).content
    else {
        panic!("an open file is lines");
    };
    assert_eq!(total, 900, "the whole file is still what it is");
    assert_eq!(first, 500);
    assert_eq!(scroll, 500, "and the host still applies it");
    assert_eq!(lines.first().map(|line| line.number.as_str()), Some("501"));
    assert!(
        lines.len() <= usize::from(space().height) * 2,
        "a window, not a file: {} lines",
        lines.len()
    );
}

#[test]
fn editing_a_file_and_saving_it_writes_what_was_typed() {
    let machine = FakeMachine::default().with_file("/w/notes.txt", "one\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);

    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    press(&mut view, Command::Edit);
    press(&mut view, Command::CaretLineEnd);
    type_text(&mut view, "!");
    assert!(
        view.open.as_ref().is_some_and(|open| open.modified),
        "typing marks the buffer unsaved"
    );

    press(&mut view, Command::Save);
    settle(&mut view, &machine);

    assert_eq!(machine.files.borrow()[Path::new("/w/notes.txt")], "one!\n");
    assert!(
        view.open.as_ref().is_some_and(|open| !open.modified),
        "a saved buffer is no longer unsaved"
    );
}

/// Opens `path` from `machine` to read.
fn reading(machine: &FakeMachine, path: &str) -> CodeView {
    let mut view = files_at("/w");
    settle(&mut view, machine);
    view.select(PathBuf::from(path));
    view.load_selection(None);
    settle(&mut view, machine);
    view
}

/// Opens `path` from `machine` and starts typing into it.
fn editing(machine: &FakeMachine, path: &str) -> CodeView {
    let mut view = reading(machine, path);
    press(&mut view, Command::Edit);
    assert!(view.editing(), "{path} opened for typing");
    view
}

fn buffer(view: &CodeView) -> String {
    view.open.as_ref().expect("a file is open").contents()
}

#[test]
fn indenting_uses_the_files_own_kind_of_indentation() {
    let machine = FakeMachine::default()
        .with_file("/w/Makefile", "all:\n\techo hi\n")
        .with_file("/w/app.yaml", "a:\n  b: 1\n");

    let mut makefile = editing(&machine, "/w/Makefile");
    press(&mut makefile, Command::Indent);
    assert_eq!(buffer(&makefile), "\tall:\n\techo hi\n");

    let mut yaml = editing(&machine, "/w/app.yaml");
    type_text(&mut yaml, "x");
    press(&mut yaml, Command::Indent);
    assert_eq!(
        buffer(&yaml),
        "x a:\n  b: 1\n",
        "a two-space file indents to its next two-space step"
    );
}

#[test]
fn a_paste_lands_at_the_caret_as_one_edit() {
    let machine = FakeMachine::default().with_file("/w/notes.txt", "head tail\n");
    let mut view = editing(&machine, "/w/notes.txt");
    for _ in 0.."head ".len() {
        press(&mut view, Command::CaretRight);
    }

    view.paste("one\r\ntwo ", space());

    assert_eq!(buffer(&view), "head one\ntwo tail\n");
    let open = view.open.as_ref().expect("open");
    assert_eq!((open.caret.line, open.caret.column), (1, 4));
    assert_eq!(open.highlighted.len(), open.lines.len());
    assert!(open.modified);
}

#[test]
fn a_paste_reaches_nothing_that_is_only_being_read() {
    let machine = FakeMachine::default().with_file("/w/notes.txt", "x\n");
    let mut view = editing(&machine, "/w/notes.txt");
    press(&mut view, Command::Close);

    view.paste("pasted", space());

    assert_eq!(buffer(&view), "x\n");
}

#[test]
fn page_keys_move_the_caret_a_screen_at_a_time() {
    let text: String = (1..=100).map(|n| format!("{n}\n")).collect();
    let machine = FakeMachine::default().with_file("/w/long.txt", &text);
    let mut view = editing(&machine, "/w/long.txt");

    // A screen is the rows text is drawn in, not the room the surface
    // was given: the heading and the padding take the rest.
    let screen = crate::view::text_height(space());
    press(&mut view, Command::ScrollPageDown);
    press(&mut view, Command::ScrollPageDown);
    let line = view.open.as_ref().expect("open").caret.line;
    assert_eq!(line, usize::from(screen) * 2);
    assert!(
        (view.scroll..view.scroll + usize::from(screen)).contains(&line),
        "the caret stays on screen"
    );

    press(&mut view, Command::ScrollPageUp);
    assert_eq!(
        view.open.as_ref().expect("open").caret.line,
        usize::from(screen)
    );
}

/// One sample per language the editor colours, from
/// `tests/_fixtures/highlight/`, with the grammar it must be read as.
/// Compiled in rather than read, since this crate reaches no filesystem.
macro_rules! highlight_fixtures {
    ($(($name:literal, $grammar:literal),)*) => {
        [$(($name, $grammar, include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/_fixtures/highlight/",
            $name
        )))),*]
    };
}

/// Each fixture is read as its own language, and coloured.
///
/// The grammar is asserted, not only the colour: a file read as the wrong
/// language still gets a number or a string coloured here and there, and
/// that is how `.fs` passed as a GLSL shader while an F# file drew plain.
#[test]
fn every_language_fixture_is_read_as_its_own_language() {
    use crate::shared::highlight;
    let wrong: Vec<String> = highlight_fixtures![
        ("batch.bat", "Batch File"),
        ("c.c", "C"),
        ("Cargo.lock", "TOML"),
        ("clojure.clj", "Clojure"),
        ("CMakeLists.txt", "CMake"),
        ("composer.lock", "JSON"),
        ("cpp.cpp", "C++"),
        ("crystal.cr", "Crystal"),
        ("csharp.cs", "C#"),
        ("css.css", "CSS"),
        ("d.d", "D"),
        ("dart.dart", "Dart"),
        ("diff.diff", "Diff"),
        ("Dockerfile", "Dockerfile"),
        ("elisp.el", "Lisp"),
        ("elixir.ex", "Elixir"),
        ("elm.elm", "Elm"),
        ("erlang.erl", "Erlang"),
        ("fish.fish", "Fish"),
        ("flake.lock", "JSON"),
        ("fsharp.fs", "F#"),
        ("glsl.glsl", "GLSL"),
        ("go.go", "Go"),
        ("graphql.graphql", "GraphQL"),
        ("groovy.gradle", "Groovy"),
        ("haskell.hs", "Haskell"),
        ("header.h", "C++"),
        ("html.html", "HTML"),
        ("ini.ini", "INI"),
        ("java.java", "Java"),
        ("javascript-commonjs.cjs", "JavaScript"),
        ("javascript-module.mjs", "JavaScript"),
        ("javascript-react.jsx", "TypeScriptReact"),
        ("javascript.js", "JavaScript"),
        ("json-with-comments.jsonc", "JSON"),
        ("json.json", "JSON"),
        ("julia.jl", "Julia"),
        ("kotlin.kt", "Kotlin"),
        ("latex.tex", "LaTeX"),
        ("less.less", "Less"),
        ("lua.lua", "Lua"),
        ("Makefile", "Makefile"),
        ("markdown-jsx.mdx", "Markdown"),
        ("markdown.md", "Markdown"),
        ("mix.lock", "Elixir"),
        ("nim.nim", "Nim"),
        ("nix.nix", "Nix"),
        ("ocaml.ml", "OCaml"),
        ("perl.pl", "Perl"),
        ("php.php", "PHP"),
        ("powershell.ps1", "PowerShell"),
        ("protobuf.proto", "Protocol Buffer"),
        ("python.py", "Python"),
        ("r.r", "R"),
        ("rhai.rhai", "Rhai"),
        ("ruby.rb", "Ruby"),
        ("rust.rs", "Rust"),
        ("scala.scala", "Scala"),
        ("scss.scss", "SCSS"),
        ("shell-shebang", "Bourne Again Shell (bash)"),
        ("shell.sh", "Bourne Again Shell (bash)"),
        ("solidity.sol", "Solidity"),
        ("sql.sql", "SQL"),
        ("svelte.svelte", "Svelte"),
        ("swift.swift", "Swift"),
        ("terraform.tf", "Terraform"),
        ("toml.toml", "TOML"),
        ("typescript-module.mts", "TypeScript"),
        ("typescript-react.tsx", "TypeScriptReact"),
        ("typescript.ts", "TypeScript"),
        ("unknown-json.lock", "JSON"),
        ("unknown-toml.lock", "TOML"),
        ("vim.vim", "VimL"),
        ("vue.vue", "Vue Component"),
        ("xml.xml", "XML"),
        ("yaml.yaml", "YAML"),
        ("yarn.lock", "YAML"),
        ("zig.zig", "Zig"),
    ]
    .into_iter()
    .filter_map(|(name, grammar, text)| {
        let path = Path::new(name);
        let read_as = highlight::syntax_for(path, text.lines().next())
            .name
            .as_str();
        let lines = highlight::lines(text, path, FALLBACK_SYNTAX_THEME, usize::MAX);
        let coloured = lines.concat().windows(2).any(|pair| pair[0].0 != pair[1].0);
        (read_as != grammar || !coloured)
            .then(|| format!("{name}: read as {read_as}, coloured: {coloured}"))
    })
    .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The one irreversible gesture, so it is the one that must never happen
/// on a single keystroke.
#[test]
fn deleting_asks_before_it_deletes() {
    let machine = FakeMachine::default().with_file("/w/scratch.txt", "x\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);

    press(&mut view, Command::Delete);
    assert!(view.queue.is_empty(), "asking is not deleting");
    press(&mut view, Command::Close);
    settle(&mut view, &machine);
    assert!(
        machine
            .files
            .borrow()
            .contains_key(Path::new("/w/scratch.txt"))
    );

    press(&mut view, Command::Delete);
    // The answer the keyboard starts on is the way out.
    press(&mut view, Command::Expand);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    assert!(
        !machine
            .files
            .borrow()
            .contains_key(Path::new("/w/scratch.txt"))
    );
}

/// The question is asked in the dialog every other one is, and answered
/// the way every question is: by its buttons, or by moving the
/// keyboard between them and activating one.
#[test]
fn deleting_is_asked_in_the_confirm_dialog() {
    let machine = FakeMachine::default().with_file("/w/scratch.txt", "x\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);

    press(&mut view, Command::Delete);
    let confirm = super::view(&view, space())
        .confirm
        .expect("deleting asks first");
    assert_eq!(confirm.subject, "scratch.txt");
    assert!(
        !confirm.on_confirm,
        "the way out is where the keyboard starts"
    );
    assert!(view.asks(), "and the host is told it stands");

    handle_mouse(&mut view, Some(ViewHit::SelectItem(0)), space());
    assert!(
        super::view(&view, space()).confirm.is_some(),
        "only an answer closes it"
    );
    press(&mut view, Command::Activate);
    assert!(
        view.queue
            .iter()
            .all(|request| !matches!(request, FileRequest::Delete { .. }))
    );
    assert!(super::view(&view, space()).confirm.is_none());

    press(&mut view, Command::Delete);
    press(&mut view, Command::FocusNext);
    assert!(
        super::view(&view, space())
            .confirm
            .is_some_and(|confirm| confirm.on_confirm)
    );
    press(&mut view, Command::FocusPrevious);
    assert!(
        super::view(&view, space())
            .confirm
            .is_some_and(|confirm| !confirm.on_confirm),
        "and back"
    );
    press(&mut view, Command::Close);

    press(&mut view, Command::Delete);
    handle_mouse(&mut view, Some(ViewHit::Answer(true)), space());
    settle(&mut view, &machine);
    assert!(
        !machine
            .files
            .borrow()
            .contains_key(Path::new("/w/scratch.txt"))
    );
}

/// The delete key asks about a directory too, and says it is one: what
/// goes is everything in it.
#[test]
fn the_delete_key_asks_about_a_directory_as_a_folder() {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_file("/w/README.md", "# hi\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);

    press(&mut view, Command::Delete);
    let asked = super::view(&view, space()).confirm.expect("a question");
    assert_eq!(asked.title, "Delete folder");
    press(&mut view, Command::Close);
    assert!(view.peek_request().is_none(), "no is no");
}

#[test]
fn closing_with_unsaved_changes_asks_once() {
    let machine = FakeMachine::default().with_file("/w/notes.txt", "one\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    press(&mut view, Command::Edit);
    type_text(&mut view, "x");
    press(&mut view, Command::Close);

    assert!(
        matches!(press(&mut view, Command::Close), CodeOutcome::Stay),
        "the first esc asks rather than closing"
    );
    assert!(
        matches!(press(&mut view, Command::Close), CodeOutcome::Close),
        "the second is the answer"
    );
}

/// The question a second Esc answers is asked on screen, with the one key
/// that answers it — and any other gesture withdraws it.
#[test]
fn closing_with_unsaved_changes_says_what_the_second_press_does() {
    let machine = FakeMachine::default().with_file("/w/notes.txt", "one\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    press(&mut view, Command::Edit);
    type_text(&mut view, "x");
    press(&mut view, Command::Close);
    press(&mut view, Command::Close);

    let asked = super::view(&view, space());
    assert_eq!(
        asked.notice.map(|notice| notice.text),
        Some("notes.txt has unsaved changes · close again to discard them".to_owned())
    );
    assert_eq!(asked.footer, [Command::Close]);

    press(&mut view, Command::FocusNext);
    assert_eq!(super::view(&view, space()).notice, None, "withdrawn");
}

/// A file with no trailing newline gains one on the way through
/// `str::lines`; one that had it must not gain a second.
#[test]
fn saving_a_file_nobody_edited_a_newline_into_keeps_its_ending() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "one\ntwo\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);

    assert_eq!(
        view.open.as_ref().expect("a file is open").contents(),
        "one\ntwo\n"
    );
}

/// Opening a file and saving it unedited writes back the bytes it was
/// given — whatever those bytes were. The buffer is not the place a
/// project's line endings get an opinion held about them.
#[test]
fn a_file_opened_and_saved_unedited_is_byte_for_byte_what_it_was() {
    for original in [
        "one\r\ntwo\r\n",
        "one\r\ntwo",
        "one\ntwo",
        "one\ntwo\n",
        "",
        "\n",
        "one",
    ] {
        let machine = FakeMachine::default().with_file("/w/a.txt", original);
        let mut view = files_at("/w");
        settle(&mut view, &machine);
        press(&mut view, Command::Activate);
        settle(&mut view, &machine);

        assert_eq!(
            view.open.as_ref().expect("a file is open").contents(),
            original,
            "opening and saving rewrote {original:?}"
        );
    }
}

/// Editing a CRLF file leaves the lines nobody touched as they were: a
/// one-character change must not arrive as a whole-file diff.
#[test]
fn editing_a_crlf_file_keeps_every_other_line_crlf() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "one\r\ntwo\r\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    press(&mut view, Command::Edit);
    type_text(&mut view, "x");

    assert_eq!(
        view.open.as_ref().expect("a file is open").contents(),
        "xone\r\ntwo\r\n"
    );
}

/// An image or an archive is a file the tree is right to list and the
/// text view has nothing to draw for. That is a state of the file, not a
/// failure, so it reads as an empty state rather than in red.
#[test]
fn a_file_that_is_not_text_is_an_empty_state_where_its_contents_would_be() {
    let mut machine = FakeMachine::default();
    machine.directories.get_mut().insert(
        PathBuf::from("/w"),
        vec![DirEntry {
            directory: false,
            name: "logo.png".to_owned(),
        }],
    );
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);

    let Content::Message { text, hint, role } = super::view(&view, space()).content else {
        panic!("there are no lines to show");
    };
    assert_eq!(role, Role::Muted, "nothing failed");
    assert!(text.contains("logo.png"), "it names the file: {text}");
    assert!(hint.is_some(), "and says why there is nothing to read");
}

/// An image is the one file that is not text and still has something to
/// show: where its contents would be, the surface hands over its pixels.
/// It stays a file that is not text, so nothing offers to edit it — a
/// save from an empty buffer would write over the image.
#[test]
fn an_image_is_shown_where_its_contents_would_be_and_is_never_edited() {
    let mut encoded = Vec::new();
    let mut encoder = png::Encoder::new(&mut encoded, 2, 1);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[255, 0, 0, 0, 0, 255]).unwrap();
    writer.finish().unwrap();

    let mut machine = FakeMachine::default();
    machine.directories.get_mut().insert(
        PathBuf::from("/w"),
        vec![DirEntry {
            directory: false,
            name: "logo.png".to_owned(),
        }],
    );
    machine
        .bytes
        .get_mut()
        .insert(PathBuf::from("/w/logo.png"), encoded);
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);

    let Content::Picture { heading, picture } = super::view(&view, space()).content else {
        panic!("the image is drawn");
    };
    assert_eq!(heading, "logo.png");
    assert_eq!((picture.width, picture.height), (2, 1));
    assert_eq!(*picture.pixels, [[255, 0, 0, 255], [0, 0, 255, 255]]);

    press(&mut view, Command::Edit);
    assert!(
        !view.open.as_ref().is_some_and(|open| open.editing),
        "an image is never opened for editing"
    );
}

/// A click says "this many cells into that line"; the caret has to end
/// up on the character those cells actually reach. A double-width glyph
/// is where the two counts come apart.
#[test]
fn a_click_lands_on_the_character_its_cells_reach() {
    let machine = FakeMachine::default().with_file("/w/wide.txt", "a漢b\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);

    for (cell, expected, why) in [
        (0, 0, "the first cell is the first character"),
        (1, 1, "the wide glyph's first cell is the wide glyph"),
        (2, 1, "and so is its second"),
        (
            3,
            2,
            "the character after it starts a cell later than its index",
        ),
        (99, 3, "past the end is the end"),
    ] {
        handle_mouse(
            &mut view,
            Some(ViewHit::PlaceCaret { line: 0, cell }),
            space(),
        );
        assert_eq!(
            view.open.as_ref().expect("a file is open").caret.column,
            expected,
            "{why}"
        );
    }
}

/// A click in a file's text is where typing starts, with no key first —
/// what every editor a person has used does — and its lines say so, so
/// the host lights the one under the pointer.
#[test]
fn a_click_on_a_line_starts_typing_there() {
    let machine = FakeMachine::default().with_file("/w/notes.txt", "one\ntwo\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    assert!(!view.editing(), "opening a file only reads it");
    let Content::Lines { editable, .. } = render::view(&view, space()).content else {
        panic!("the file is drawn as lines");
    };
    assert!(editable, "its lines answer a click");

    handle_mouse(
        &mut view,
        Some(ViewHit::PlaceCaret { line: 1, cell: 2 }),
        space(),
    );
    assert!(view.editing(), "the click opened it for typing");
    press(&mut view, Command::Type('x'));
    assert_eq!(
        view.open.as_ref().expect("a file is open").lines,
        ["one", "twxo"],
        "typed where the click landed"
    );

    press(&mut view, Command::Close);
    assert!(!view.editing(), "Esc still leaves typing");
}

/// A file still being read has no text to type into, so a click on it
/// places nothing, and nothing lights to say it would.
#[test]
fn a_click_on_a_file_still_reading_does_not_start_typing() {
    let machine = FakeMachine::default().with_file("/w/notes.txt", "one\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    handle_mouse(
        &mut view,
        Some(ViewHit::PlaceCaret { line: 0, cell: 0 }),
        space(),
    );
    assert!(!view.editing());
}

/// A file that opens is a file that scrolls to its end, however long:
/// the scroll stopped at line 65,536 once, and everything past it was
/// out of reach.
#[test]
fn a_long_file_scrolls_past_what_sixteen_bits_count() {
    let machine = FakeMachine::default().with_file("/w/long.txt", &"x\n".repeat(70_000));
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);

    scroll_to(&mut view, 69_000);
    let Content::Lines { scroll, lines, .. } = super::view(&view, space()).content else {
        panic!("an open file is lines");
    };
    assert_eq!(scroll, 69_000);
    assert_eq!(lines[0].number, "69001");
}

/// The save's own re-read arrives a beat later. Anything typed in that
/// beat must survive it.
#[test]
fn a_reread_never_overwrites_keystrokes_typed_while_it_was_out() {
    let machine = FakeMachine::default().with_file("/w/notes.txt", "one\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    press(&mut view, Command::Edit);
    press(&mut view, Command::CaretLineEnd);
    type_text(&mut view, "!");

    view.absorb(FileAnswer::Read {
        path: PathBuf::from("/w/notes.txt"),
        file: Ok(LoadedFile::of("one\n")),
    });
    assert_eq!(
        view.open.as_ref().map(|open| open.lines.clone()),
        Some(vec!["one!".to_owned()]),
        "what was typed is still what is on screen"
    );
}

/// A save is answered after the write lands, and typing does not wait
/// for it. What was typed in between is not what was written, so the
/// answer may neither call it saved nor re-read the file over it.
#[test]
fn keystrokes_typed_while_a_save_is_out_survive_its_answer() {
    let machine = FakeMachine::default().with_file("/w/notes.txt", "one\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    press(&mut view, Command::Edit);
    press(&mut view, Command::CaretLineEnd);
    type_text(&mut view, "!");
    press(&mut view, Command::Save);

    let save = view.take_request().expect("the save is asked for");
    type_text(&mut view, "?");
    view.absorb(fulfill(&machine, save));
    settle(&mut view, &machine);

    assert_eq!(machine.files.borrow()[Path::new("/w/notes.txt")], "one!\n");
    let open = view.open.as_ref().expect("still open");
    assert_eq!(open.lines, ["one!?"], "what was typed after is still there");
    assert!(open.modified, "and is still unsaved");

    press(&mut view, Command::Save);
    settle(&mut view, &machine);
    assert_eq!(machine.files.borrow()[Path::new("/w/notes.txt")], "one!?\n");
    assert!(!view.open.as_ref().expect("still open").modified);
}

/// Moving the cursor is not a request to throw away what was typed, nor a
/// wall: the changed buffer is kept while another file is shown, as an
/// editor keeps a changed file open, and going back picks it up again.
#[test]
fn moving_away_from_unsaved_work_keeps_it() {
    let machine = FakeMachine::default()
        .with_file("/w/a.txt", "aaa\n")
        .with_file("/w/b.txt", "bbb\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    press(&mut view, Command::Edit);
    type_text(&mut view, "x");
    press(&mut view, Command::Close);
    press(&mut view, Command::FocusNext);

    handle_mouse(&mut view, Some(ViewHit::SelectItem(1)), space());
    settle(&mut view, &machine);
    assert_eq!(
        view.selected.as_deref(),
        Some(Path::new("/w/b.txt")),
        "the cursor moves"
    );
    assert_eq!(view.open.as_ref().expect("b is open").lines, ["bbb"]);
    assert_eq!(view.unsaved(), [Path::new("/w/a.txt")], "a is kept");
    let Some(crate::view::Navigator { rows, .. }) = super::view(&view, space()).navigator else {
        panic!("the tree is drawn");
    };
    let details: Vec<&str> = rows
        .iter()
        .filter_map(|row| match row {
            NavigatorRow::Item { detail, .. } => Some(detail.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(details, ["unsaved", ""], "and the tree says which file is");

    handle_mouse(&mut view, Some(ViewHit::SelectItem(0)), space());
    settle(&mut view, &machine);
    let open = view.open.as_ref().expect("a is open again");
    assert_eq!(open.lines, ["xaaa"], "from the buffer, not the disk");
    assert!(open.modified);

    press(&mut view, Command::Edit);
    press(&mut view, Command::Save);
    settle(&mut view, &machine);
    assert!(view.unsaved().is_empty());
    assert_eq!(
        machine
            .files
            .borrow()
            .get(Path::new("/w/a.txt"))
            .map(String::as_str),
        Some("xaaa\n")
    );
}

/// A change typed and then taken back is no change: the buffer is
/// measured against the file, not against whether a key was pressed.
#[test]
fn typing_a_character_and_erasing_it_leaves_nothing_unsaved() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "end.\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    press(&mut view, Command::Edit);
    press(&mut view, Command::CaretLineEnd);
    press(&mut view, Command::EraseBack);
    assert!(view.open.as_ref().unwrap().modified, "the dot is gone");
    type_text(&mut view, ".");
    assert!(
        !view.open.as_ref().unwrap().modified,
        "and back again, which is the file as it was"
    );
    press(&mut view, Command::Close);
    assert_eq!(
        press(&mut view, Command::Close),
        CodeOutcome::Close,
        "nothing to ask about"
    );
}

/// Closing asks about every changed buffer, the ones moved away from too.
#[test]
fn closing_asks_about_every_unsaved_file() {
    let machine = FakeMachine::default()
        .with_file("/w/a.txt", "aaa\n")
        .with_file("/w/b.txt", "bbb\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    for index in [0, 1] {
        handle_mouse(&mut view, Some(ViewHit::SelectItem(index)), space());
        settle(&mut view, &machine);
        handle_mouse(
            &mut view,
            Some(ViewHit::PlaceCaret { line: 0, cell: 0 }),
            space(),
        );
        type_text(&mut view, "x");
        press(&mut view, Command::Close);
    }
    assert_eq!(press(&mut view, Command::Close), CodeOutcome::Stay);
    assert_eq!(
        super::view(&view, space()).notice.map(|notice| notice.text),
        Some("2 files have unsaved changes · close again to discard them".to_owned())
    );
    assert_eq!(press(&mut view, Command::Close), CodeOutcome::Close);
}

/// A caret past what a `u16` counts is reached exactly, rather than
/// clamped to the last row sixteen bits can name.
#[test]
fn a_position_past_sixteen_bits_is_reached_exactly() {
    let mut view = files_at("/repo");
    let far = usize::from(u16::MAX) + 10;
    let mut open = OpenFile::opening(PathBuf::from("/repo/long.rs"));
    open.editing = true;
    open.caret.line = far;
    view.open = Some(open);
    view.scroll = 0;
    view.follow_caret(20);
    assert_eq!(view.scroll, far - 19);
}

/// The second colouring pass runs beside the reads rather than behind
/// them, so it can land after a save and its re-read of the same file.
/// Colour read from the text before is colour for text nobody holds.
#[test]
fn colour_read_from_an_older_text_is_not_installed() {
    let machine = FakeMachine::default().with_file("/w/notes.txt", "two\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);

    view.absorb(FileAnswer::Coloured {
        path: PathBuf::from("/w/notes.txt"),
        file: Ok(LoadedFile::of("one\n")),
    });
    assert_eq!(
        view.open.as_ref().map(|open| open.lines.clone()),
        Some(vec!["two".to_owned()]),
        "the text on screen is the newer one"
    );

    view.absorb(FileAnswer::Coloured {
        path: PathBuf::from("/w/notes.txt"),
        file: Ok(LoadedFile::of("two\n")),
    });
    assert!(
        view.open.as_ref().is_some_and(|open| !open.partial),
        "colour for the same text is taken"
    );
}

/// An answer names the file it is about, so one that lands after the
/// viewer opened something else is dropped.
#[test]
fn a_read_that_arrives_late_does_not_replace_a_different_file() {
    let machine = FakeMachine::default()
        .with_file("/w/a.txt", "aaa\n")
        .with_file("/w/b.txt", "bbb\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::SelectNext);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);

    view.absorb(FileAnswer::Read {
        path: PathBuf::from("/w/a.txt"),
        file: Ok(LoadedFile::of("aaa\n")),
    });
    assert_eq!(
        view.open.as_ref().map(|open| open.lines.clone()),
        Some(vec!["bbb".to_owned()]),
        "the file on screen is still the one that was asked for"
    );
}

// --- the switch between the halves --------------------------------------

/// The selection is authoritative and the tree catches up to it: a file
/// reached another way — a tile followed on the map — may sit under
/// directories nobody has opened.
#[test]
fn returning_to_a_file_the_tree_has_not_listed_opens_its_ancestors() {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_directory("/w/src/ui")
        .with_file("/w/src/ui/deep.rs", "fn deep() {}\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::ToggleMap);
    view.select(PathBuf::from("/w/src/ui/deep.rs"));

    press(&mut view, Command::ToggleMap);
    settle(&mut view, &machine);

    assert!(
        item_names_of_tree(&view).contains(&"deep.rs".to_owned()),
        "the tree opened down to the file: {:?}",
        item_names_of_tree(&view)
    );
}

/// Once the surface is open, showing another mode switches to it, and the
/// list beside the content is the one that mode reads from: the search
/// stands aside for the map and is back when the map is left.
#[test]
fn showing_another_mode_switches_to_it_and_the_navigator_follows() {
    let mut view = files_at("/w");
    view.list = NavigatorMode::Search;
    assert_eq!(view.navigator(), NavigatorMode::Search);

    view.show(ContentMode::Map);
    assert_eq!(view.content, ContentMode::Map);
    assert_eq!(
        view.navigator(),
        NavigatorMode::Files,
        "the navigator follows the content"
    );

    view.show(ContentMode::Contents);
    assert_eq!(view.content, ContentMode::Contents);
    assert_eq!(view.navigator(), NavigatorMode::Search);
}

/// The frame's two edges: what the surface is on top, where it is open
/// at the foot — and each part of the second told apart by weight, since
/// one run of text gives them all the same and that is how a line stops
/// being read.
#[test]
fn the_frame_says_what_this_is_on_top_and_where_it_is_at_the_foot() {
    let mut view = files_at("/w");
    view.branch = "feat/thing".to_owned();
    view.display_root = "~/uze/.worktrees/joipv0".to_owned();

    let drawn = super::view(&view, space());
    let said = |spans: &[Span]| {
        spans
            .iter()
            .map(|span| span.text.as_str())
            .collect::<String>()
    };
    assert_eq!(
        said(&drawn.title),
        CATALOG.name,
        "the name it is registered under"
    );
    assert_eq!(said(&drawn.caption), "~/uze/.worktrees/joipv0 · feat/thing");

    let weight = |spans: &[Span], text: &str| {
        spans
            .iter()
            .find(|span| span.text == text)
            .map(|span| (span.role, span.bold))
    };
    assert_eq!(
        weight(&drawn.title, CATALOG.name),
        Some((Role::Muted, false)),
        "the surface's name is a label, said once and quietly"
    );
    assert_eq!(
        weight(&drawn.caption, "~/uze/.worktrees/"),
        Some((Role::Dim, false)),
        "the directories leading to it are context"
    );
    assert_eq!(
        weight(&drawn.caption, "joipv0"),
        Some((Role::Bright, true)),
        "the checkout's own name identifies it"
    );
    assert_eq!(
        weight(&drawn.caption, "feat/thing"),
        Some((Role::Accent, true)),
        "and so does the branch, which is what changes"
    );
}

/// The control is offered only where it means something, and clicking a
/// segment shows that mode — the pointer's way to the same place the key
/// reaches.
#[test]
fn a_document_offers_its_two_modes_and_a_click_picks_one() {
    let machine = FakeMachine::default()
        .with_file("/w/README.md", "# Title\n")
        .with_file("/w/main.rs", "fn main() {}\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);

    // The tree lists directories first, then files by name: README.md
    // before main.rs.
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    let offered = super::view(&view, space()).modes;
    assert_eq!(
        offered
            .iter()
            .map(|mode| mode.label.as_str())
            .collect::<Vec<_>>(),
        ["Preview", "Source"],
        "a document offers both ways of reading it"
    );
    assert!(
        offered[0].active,
        "and opens as the document it is, not as the markup describing it"
    );

    handle_mouse(&mut view, Some(ViewHit::SelectMode(1)), space());
    assert_eq!(view.content, ContentMode::Contents);
    assert!(super::view(&view, space()).modes[1].active);

    // A file that is not a document has one way of being read. Picked by
    // pointing at it: the focus is on the content now, so an arrow would
    // scroll rather than move the selection.
    handle_mouse(&mut view, Some(ViewHit::SelectItem(1)), space());
    settle(&mut view, &machine);
    assert!(
        super::view(&view, space()).modes.is_empty(),
        "nothing to choose between for a file that is not a document"
    );
}

/// Every way into a document lands on the document. The rule is the
/// selection's, not one entry point's, so it holds for the row the tree
/// opens on, for the next row, and after the reader has asked to see the
/// markup of the file before.
#[test]
fn a_document_is_read_as_one_however_it_was_reached() {
    let machine = FakeMachine::default()
        .with_file("/w/README.md", "# Title\n")
        .with_file("/w/main.rs", "fn main() {}\n")
        .with_file("/w/NOTES.markdown", "# Notes\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);

    assert_eq!(
        view.selected,
        Some(PathBuf::from("/w/README.md")),
        "the tree opens on its first row"
    );
    assert_eq!(
        view.content,
        ContentMode::Preview,
        "and a README is a document before it is a file"
    );

    // Asking for the markup lasts as long as the file it was asked about.
    press(&mut view, Command::TogglePreview);
    assert_eq!(view.content, ContentMode::Contents);

    press(&mut view, Command::SelectNext);
    settle(&mut view, &machine);
    assert_eq!(view.selected, Some(PathBuf::from("/w/main.rs")));
    assert_eq!(
        view.content,
        ContentMode::Contents,
        "a file that is not a document is read as a file"
    );

    press(&mut view, Command::SelectNext);
    settle(&mut view, &machine);
    assert_eq!(view.selected, Some(PathBuf::from("/w/NOTES.markdown")));
    assert_eq!(
        view.content,
        ContentMode::Preview,
        "`.markdown` is the same document `.md` is, and the source asked \
         for on another file was about that file"
    );
}

/// Closing the surface and opening it again is returning to it: the file
/// being read, the directories opened to reach it, and how far down it.
/// Without this the commonest gesture in the product — glance at a file,
/// close, come back — costs the whole walk down the tree again.
#[test]
fn reopening_a_checkout_returns_to_where_the_viewer_was() {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_file("/w/src/deep.rs", "one\ntwo\nthree\n")
        .with_file("/w/README.md", "# hi\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);

    press(&mut view, Command::Expand);
    settle(&mut view, &machine);
    press(&mut view, Command::SelectNext);
    settle(&mut view, &machine);
    assert_eq!(view.selected, Some(PathBuf::from("/w/src/deep.rs")));
    view.scroll = 2;

    // What the host keeps when the surface closes.
    let place = view.place();
    drop(view);

    let mut view = files_at("/w").resuming(place);
    settle(&mut view, &machine);

    assert_eq!(
        view.selected,
        Some(PathBuf::from("/w/src/deep.rs")),
        "the file being read is the file being read"
    );
    assert_eq!(
        item_names_of_tree(&view),
        ["src", "deep.rs", "README.md"],
        "and the directory opened to reach it is still open"
    );
    assert_eq!(view.scroll, 2, "at the line it was left at");
    assert_eq!(
        view.open.as_ref().map(|open| open.lines.len()),
        Some(3),
        "the contents were read again rather than assumed"
    );
}

/// The door still decides what the surface is showing. A place that
/// carried the mode would make the files' door mean "wherever I was last
/// time" — the map, say — which is the one thing a door must not mean.
#[test]
fn a_restored_place_does_not_outrank_the_door_it_came_through() {
    let machine = FakeMachine::default().with_file("/w/a.rs", "one\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::ToggleMap);
    assert_eq!(view.content, ContentMode::Map);

    let place = view.place();
    let view = files_at("/w").resuming(place);

    assert_eq!(view.content, ContentMode::Contents);
    assert_eq!(
        view.selected,
        Some(PathBuf::from("/w/a.rs")),
        "the file came with it, which is what makes the switch worth having"
    );
    assert!(
        view.queue
            .iter()
            .any(|request| *request == FileRequest::Read(PathBuf::from("/w/a.rs"))),
        "and its contents are what the surface is now waiting for"
    );
}

/// A file tree's rows say what they *are*, so the host can mark them.
/// Classified by whole name as well as by extension, because the files at
/// the root of a repository carry their meaning without one.
#[test]
fn a_row_is_classified_by_what_it_is_rather_than_by_its_language() {
    use crate::code::files::icon_for;
    use crate::view::RowIcon;

    assert_eq!(icon_for("src", true, false), RowIcon::Directory);
    assert_eq!(icon_for("src", true, true), RowIcon::DirectoryOpen);

    // A whole name, where an extension would say nothing.
    assert_eq!(icon_for("Makefile", false, false), RowIcon::Code);
    assert_eq!(icon_for("LICENSE", false, false), RowIcon::Legal);
    assert_eq!(icon_for(".gitignore", false, false), RowIcon::Git);

    // And by extension, across the kinds this repository's own tree has.
    assert_eq!(icon_for("main.rs", false, false), RowIcon::Code);
    assert_eq!(icon_for("AGENTS.md", false, false), RowIcon::Markup);
    assert_eq!(icon_for("Cargo.toml", false, false), RowIcon::Config);
    assert_eq!(icon_for("Cargo.lock", false, false), RowIcon::Lock);
    assert_eq!(icon_for("logo.svg", false, false), RowIcon::Image);
    assert_eq!(icon_for("bundle.tar", false, false), RowIcon::Archive);

    // Case is not a classification, and an unknown extension is a file.
    assert_eq!(icon_for("README.MD", false, false), RowIcon::Markup);
    assert_eq!(icon_for("notes.qqq", false, false), RowIcon::File);
    assert_eq!(icon_for("noextension", false, false), RowIcon::File);
}

#[test]
fn a_place_somebody_was_sent_to_opens_every_directory_on_the_way() {
    let root = Path::new("/project");
    let file = CodePlace::at(root, Path::new("/project/crates/core/src/store.rs"), false);
    assert_eq!(
        file.selected.as_deref(),
        Some(Path::new("/project/crates/core/src/store.rs"))
    );
    let opened: Vec<&Path> = file.expanded.iter().map(PathBuf::as_path).collect();
    assert_eq!(
        opened,
        [
            Path::new("/project"),
            Path::new("/project/crates"),
            Path::new("/project/crates/core"),
            Path::new("/project/crates/core/src"),
        ],
        "and nothing above the project"
    );

    let directory = CodePlace::at(root, Path::new("/project/crates"), true);
    assert_eq!(directory.selected, None, "a directory is opened, not read");
    assert!(directory.expanded.contains(Path::new("/project/crates")));
}

/// A checkout measured into two directories and a file at the root.
fn measured() -> map::Measure {
    let file = |path: &str, lines: u32, commits: u32| map::FileMeasure {
        path: path.to_owned(),
        lines,
        commits,
        changed: false,
    };
    map::Measure {
        root: PathBuf::from("/repo"),
        files: vec![
            file("src/ui/render.rs", 900, 12),
            file("src/ui/input.rs", 700, 3),
            file("src/main.rs", 600, 4),
            file("docs/guide.md", 800, 1),
        ],
    }
}

/// A directory is a place the cursor can be, and no file to read.
///
/// Coming back to one asked the host to read it: the answer is "not
/// readable as text", drawn in the colour of a failure, where what is
/// true is that nothing is open. The same surface says exactly that
/// when it opens on an empty selection, and it is what a reader who has
/// selected nothing needs to be told.
#[test]
fn coming_back_to_a_directory_row_reads_nothing_and_says_nothing_is_open() {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_file("/w/src/main.rs", "fn main() {}\n")
        .with_file("/w/notes.txt", "one\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    assert_eq!(
        view.selected.as_deref(),
        Some(Path::new("/w/src")),
        "the tree opens on its first row, which is a directory"
    );

    let mut again = files_at("/w").resuming(view.place());
    settle(&mut again, &machine);

    assert!(again.open.is_none(), "a directory was never a file to open");
    let Content::Message { role, hint, .. } = super::view(&again, space()).content else {
        panic!("nothing is open, so the content is what to do about it");
    };
    assert_eq!(role, Role::Muted, "nothing failed");
    assert!(hint.is_some(), "and there is something to do about it");

    // The other way to the same read: leave the files half with the
    // cursor on a directory, and come back to it.
    again.show(ContentMode::Map);
    again.show(ContentMode::Contents);
    settle(&mut again, &machine);
    assert!(
        again.open.is_none(),
        "the half is the same one, and so is the row it was left on"
    );
}

/// The map is a fourth way of looking at the same checkout, and the
/// selection is what survives the switch: a tile followed is the file
/// selected, read by whichever half was on show before the map.
/// Selecting a tile marks it without recolouring it.
///
/// Every tile on the map is coloured by how hot its file is, so a
/// selection that repainted one answered "which is selected" by erasing
/// the only thing the map is drawn to show. The mark is the ground under
/// it — the tile's own hue — and the border and the name go on saying
/// what they said.
#[test]
fn a_selected_tile_keeps_the_colour_that_says_how_hot_it_is() {
    let mut view = files_at("/repo");
    view.absorb_measure(measured());
    press(&mut view, Command::ToggleMap);
    assert_eq!(view.showing(), ContentMode::Map);

    let space = (80, 20);
    let roles = |view: &CodeView| -> Vec<Role> {
        let map = view.map_view().expect("measured");
        map.paint(
            &map.tiles(space),
            space,
            crate::shared::canvas::Glyphs::Unicode,
        )
        .lines()
        .into_iter()
        .flat_map(|line| line.spans)
        .map(|span| span.role)
        .collect()
    };
    let before = roles(&view);

    let frame = view
        .map_view()
        .expect("measured")
        .tiles(space)
        .into_iter()
        .find(|tile| tile.path == "src")
        .expect("a tile for src")
        .frame;
    let (x, y) = frame.center();
    handle_mouse(
        &mut view,
        Some(ViewHit::PlaceCaret {
            line: y as usize,
            cell: x as usize,
        }),
        Size {
            width: space.0 as u16,
            height: space.1 as u16,
        },
    );

    let map = view.map_view().expect("measured");
    let painted = map.paint(
        &map.tiles(space),
        space,
        crate::shared::canvas::Glyphs::Unicode,
    );
    let spans: Vec<_> = painted
        .lines()
        .into_iter()
        .flat_map(|line| line.spans)
        .collect();

    // The ground is the tile's *own* hue, so what marks a cold file and
    // what marks a hot one are different colours — the map goes on being
    // readable while one of its tiles is picked.
    let picked_heat = view
        .map_view()
        .expect("measured")
        .tiles(space)
        .into_iter()
        .find(|tile| tile.path == "src")
        .expect("a tile for src")
        .heat;
    let grounds: Vec<Role> = spans.iter().filter_map(|span| span.ground).collect();
    assert!(!grounds.is_empty(), "the selection is a ground");
    assert!(
        grounds.iter().all(|role| *role == picked_heat.role()),
        "and it is the tile's own hue, not one of its own: {grounds:?}"
    );
    assert!(
        spans.iter().all(|span| span.role != Role::Accent),
        "and never a colour of its own: {:?}",
        spans
            .iter()
            .filter(|span| span.role == Role::Accent)
            .map(|span| &span.text)
            .collect::<Vec<_>>()
    );
    let named = |roles: &[Role]| {
        let mut seen: Vec<String> = roles.iter().map(|role| format!("{role:?}")).collect();
        seen.sort();
        seen.dedup();
        seen
    };
    let after: Vec<Role> = spans.iter().map(|span| span.role).collect();
    assert_eq!(
        named(&before),
        named(&after),
        "selecting changes no tile's colour"
    );
}

#[test]
fn a_tile_followed_on_the_map_is_the_file_the_surface_goes_back_to() {
    let mut view = files_at("/repo");
    assert!(!view.has_map(), "nothing measured yet");
    press(&mut view, Command::ToggleMap);
    assert_eq!(view.showing(), ContentMode::Map, "entered all the same");
    assert!(
        view.wants_measure(),
        "which is what asks for the measurement"
    );

    view.absorb_measure(measured());

    let tile = |view: &CodeView, path: &str| {
        view.map_view()
            .expect("measured")
            .tiles((80, 20))
            .into_iter()
            .find(|tile| tile.path == path)
            .unwrap_or_else(|| panic!("no tile for {path}"))
            .frame
    };
    // Into `src`, then onto the file: a click selects, a second follows.
    for path in ["src", "src", "src/main.rs", "src/main.rs"] {
        let (x, y) = tile(&view, path).center();
        handle_mouse(
            &mut view,
            Some(ViewHit::PlaceCaret {
                line: y as usize,
                cell: x as usize,
            }),
            space(),
        );
    }
    assert_eq!(
        view.selected.as_deref(),
        Some(Path::new("/repo/src/main.rs")),
        "the tile is the selection every other half answers about"
    );
    assert_eq!(
        view.showing(),
        ContentMode::Contents,
        "and the map hands back to whatever it was opened over"
    );
}

fn chips(modes: &[crate::view::Mode]) -> Vec<(&str, bool)> {
    modes
        .iter()
        .map(|mode| (mode.label.as_str(), mode.active))
        .collect()
}

/// The two ends of the header row answer two questions: what the surface
/// is about, over the half that does the finding, and how what was found
/// is shown, over the half that shows it.
#[test]
fn the_header_offers_the_halves_on_one_side_and_the_renderings_on_the_other() {
    let machine = FakeMachine::default()
        .with_file("/w/README.md", "# hi\n")
        .with_file("/w/main.rs", "fn main() {}\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    view.absorb_measure(crate::code::Measure {
        root: PathBuf::from("/w"),
        files: vec![crate::code::FileMeasure {
            path: "main.rs".to_owned(),
            lines: 1,
            commits: 1,
            changed: false,
        }],
    });

    // On a document: the two ways of reading it, and the two halves.
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    let drawn = render::view(&view, space());
    assert_eq!(
        chips(&drawn.subjects),
        [("Files", true), ("Search", false), ("Map", false)]
    );
    assert_eq!(chips(&drawn.modes), [("Preview", true), ("Source", false)]);
    // Each half is a thing, and says which. A way of *drawing* one is
    // not a thing, and carries no mark at all.
    assert_eq!(
        drawn
            .subjects
            .iter()
            .map(|mode| mode.icon)
            .collect::<Vec<_>>(),
        [RowIcon::Directory, RowIcon::Search, RowIcon::Map]
    );
    assert!(
        drawn.modes.iter().all(|mode| mode.icon == RowIcon::None),
        "a rendering has nothing to be a picture of"
    );

    // On anything else there is one way to read it, and a control with
    // one option is a label that can be clicked. Back to the tree first:
    // activating a file puts the keyboard in what it opened.
    press(&mut view, Command::FocusNext);
    press(&mut view, Command::SelectNext);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    let drawn = render::view(&view, space());
    assert_eq!(
        chips(&drawn.subjects),
        [("Files", true), ("Search", false), ("Map", false)],
        "the halves never come and go — the row that says where you are \
         is the one thing that may not move when it is used"
    );
    assert!(drawn.modes.is_empty(), "nothing to choose between");
}

/// The map takes the frame, and its levels are the breadcrumb: an
/// either/or with the tree, not a column beside it.
#[test]
fn the_map_takes_the_frame_and_says_which_level_it_is_on() {
    let mut view = files_at("/repo");
    view.absorb_measure(measured());

    // One of the halves, so it is reachable from the other.
    assert!(
        render::view(&view, space())
            .footer
            .contains(&Command::ToggleMap),
        "a measured checkout offers it wherever you are in it"
    );
    press(&mut view, Command::ToggleMap);
    assert_eq!(view.showing(), ContentMode::Map, "from the files");
    press(&mut view, Command::ToggleMap);
    assert_eq!(
        view.showing(),
        ContentMode::Contents,
        "and back to the half it was opened over"
    );

    press(&mut view, Command::ToggleMap);

    let drawn = render::view(&view, space());
    assert!(drawn.navigator.is_none(), "the map is the navigator");
    assert_eq!(drawn.layout, crate::view::Layout::Board);
    let steps: Vec<&str> = drawn.trail.iter().map(|step| step.name.as_str()).collect();
    assert_eq!(steps, ["repo"], "the checkout, and nothing entered yet");
    assert_eq!(
        chips(&drawn.subjects),
        [("Files", false), ("Search", false), ("Map", true)],
        "which half you are in, and the way to the others as chips \
         somebody can point at rather than keys they have to know"
    );
    assert_eq!(
        chips(&drawn.modes),
        [("Unicode", true), ("ASCII", false), ("Ranking", false)],
        "and beside the content, only the ways of drawing it — named as \
         what they are, since the nav above already says Map"
    );

    // Down a level, and the key that closes comes back up before it
    // leaves the map. Entered the way a viewer does: a click selects the
    // tile, a second one goes in.
    let frame = view
        .map_view()
        .expect("measured")
        .tiles((80, 20))
        .into_iter()
        .find(|tile| tile.path == "src")
        .expect("src is a tile")
        .frame;
    let (x, y) = frame.center();
    for _ in 0..2 {
        handle_mouse(
            &mut view,
            Some(ViewHit::PlaceCaret {
                line: y as usize,
                cell: x as usize,
            }),
            space(),
        );
    }
    let steps: Vec<String> = render::view(&view, space())
        .trail
        .into_iter()
        .map(|step| step.name)
        .collect();
    assert_eq!(steps, ["repo", "src"]);

    press(&mut view, Command::Close);
    let steps: Vec<String> = render::view(&view, space())
        .trail
        .into_iter()
        .map(|step| step.name)
        .collect();
    assert_eq!(steps, ["repo"], "back up a level, not out of the map");
    // Coming back selects the directory that was entered, which is a
    // level of its own: the next press lets go of it.
    press(&mut view, Command::Close);
    assert_eq!(view.showing(), ContentMode::Map, "still on the map");
    press(&mut view, Command::Close);
    assert_eq!(
        view.showing(),
        ContentMode::Contents,
        "and only then out of it"
    );
}

/// A range that runs past the end gives back the lines there are.
#[test]
fn text_past_the_end_is_only_the_lines_there_are() {
    let machine = FakeMachine::default().with_file("/w/notes.txt", "one\ntwo\nthree\n");
    let view = reading(&machine, "/w/notes.txt");

    assert_eq!(text(&view, 2..9), ["three".to_owned()]);
}

/// A file being read or edited reads as it is in the file; the map is a
/// drawing and has no text.
#[test]
fn a_file_reads_as_it_is_and_the_map_as_nothing() {
    let machine = FakeMachine::default().with_file("/w/notes.txt", "one\ttwo\nthree\n");
    let mut view = editing(&machine, "/w/notes.txt");

    assert_eq!(
        text(&view, 0..2),
        ["one\ttwo".to_owned(), "three".to_owned()]
    );
    view.content = ContentMode::Map;
    assert!(text(&view, 0..2).is_empty());
}

/// What the viewer folded stays folded when they come back — a compact
/// row included, which used to reopen because only its deepest directory
/// was folded and the chain's head carried the opening down again.
#[test]
fn a_folded_directory_stays_folded_when_the_surface_is_opened_again() {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_file("/w/src/main.rs", "fn main() {}\n")
        .with_directory("/w/deep")
        .with_directory("/w/deep/er")
        .with_file("/w/deep/er/x.rs", "\n")
        .with_file("/w/README.md", "# hi\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    for path in ["/w/src", "/w/deep"] {
        view.select(PathBuf::from(path));
        press(&mut view, Command::Activate);
        settle(&mut view, &machine);
    }
    assert_eq!(
        item_names_of_tree(&view),
        ["src", "main.rs", "deep/er", "x.rs", "README.md"]
    );
    for path in ["/w/src", "/w/deep/er"] {
        view.select(PathBuf::from(path));
        press(&mut view, Command::Activate);
        settle(&mut view, &machine);
    }
    let folded = ["src", "deep", "README.md"];
    assert_eq!(item_names_of_tree(&view), folded);

    let mut back = files_at("/w").resuming(view.place());
    settle(&mut back, &machine);
    assert_eq!(item_names_of_tree(&back), folded);

    // And opening the chain again is still one press.
    back.select(PathBuf::from("/w/deep"));
    press(&mut back, Command::Activate);
    settle(&mut back, &machine);
    assert_eq!(
        item_names_of_tree(&back),
        ["src", "deep/er", "x.rs", "README.md"]
    );
}

mod hosted {
    use super::*;
    use crate::contract::{Checkout, Entry, Extension, Lanes, Opaque, Outcome, SurfaceSlot};
    use crate::view::{Layout, ScrollTarget};

    fn checkout(root: &str) -> Checkout {
        Checkout {
            root: PathBuf::from(root),
            display: root.to_owned(),
            target: None,
            agent: None,
        }
    }

    fn opened(door: &str, root: &str) -> CodeExtension {
        let mut extension = CodeExtension::default();
        extension.enter(SURFACE, Entry::Door(door.to_owned()));
        extension.open(SURFACE, &checkout(root));
        extension
    }

    /// Runs every job the extension hands over and gives it the answers,
    /// until it has nothing left to ask.
    fn settle_hosted(extension: &mut CodeExtension, host: &dyn Host) -> Vec<Outcome> {
        let mut outcomes = Vec::new();
        loop {
            let answers: Vec<Opaque> = extension
                .jobs()
                .into_iter()
                .map(|job| (job.run)(host))
                .collect();
            if answers.is_empty() {
                return outcomes;
            }
            outcomes.extend(answers.into_iter().map(|answer| extension.absorb(answer)));
        }
    }

    /// The files' door pressed over the map switches back to the files,
    /// and pressed over the files shuts them.
    #[test]
    fn a_door_opens_its_half_shuts_itself_and_switches_to_the_other() {
        let mut extension = opened(FILES, "/w");
        let showing = |extension: &CodeExtension| extension.code_view().map(CodeView::showing);
        assert_eq!(showing(&extension), Some(ContentMode::Contents));
        extension.code_view_mut().unwrap().show(ContentMode::Map);
        assert_eq!(
            extension.enter(SURFACE, Entry::Door(FILES.to_owned())),
            Outcome::Stay
        );
        assert_eq!(showing(&extension), Some(ContentMode::Contents), "switched");
        assert_eq!(
            extension.enter(SURFACE, Entry::Door(FILES.to_owned())),
            Outcome::Close,
            "the door already open shuts it"
        );

        let mut preview = opened(FILES, "/w");
        preview.code_view_mut().unwrap().content = ContentMode::Preview;
        assert_eq!(
            preview.enter(SURFACE, Entry::Door(FILES.to_owned())),
            Outcome::Close,
            "a preview is still the files half"
        );
    }

    /// Outside a git repository the branch has nothing to say. The
    /// surface does: the tree still works, and nothing on it is a failure.
    #[test]
    fn a_checkout_that_is_no_repository_still_has_a_tree() {
        let machine = FakeMachine::default().with_file("/nope/a.rs", "fn a() {}\n");
        let mut extension = opened(FILES, "/nope");
        settle_hosted(&mut extension, &machine);

        let view = extension.code_view().unwrap();
        assert_eq!(
            item_names_of_tree(view),
            ["a.rs"],
            "the file tree is unaffected by git being absent"
        );
        let rendered = render::view(view, space());
        assert!(rendered.navigator.is_some());
        assert!(
            !matches!(
                rendered.content,
                Content::Message {
                    role: Role::Danger,
                    ..
                }
            ),
            "and no failure stands where the contents are"
        );
    }

    fn on_show(extension: &CodeExtension) -> String {
        super::tab_on_show(extension.code_view().unwrap())
    }

    /// Their door shows the tree from the search and from a map over it,
    /// rather than shutting the surface or standing on the search.
    #[test]
    fn the_files_door_goes_to_the_tree_from_the_search() {
        let machine = FakeMachine::default().with_file("/w/a.txt", "fog\n");
        let mut extension = opened(FILES, "/w");
        settle_hosted(&mut extension, &machine);
        let view = extension.code_view_mut().unwrap();
        press(view, Command::Find);
        assert_eq!(on_show(&extension), "Search");

        assert!(matches!(
            extension.enter(SURFACE, Entry::Door(FILES.to_owned())),
            Outcome::Stay
        ));
        assert_eq!(on_show(&extension), "Files");
        assert!(!extension.code_view().unwrap().typing());

        let view = extension.code_view_mut().unwrap();
        press(view, Command::Find);
        view.absorb_measure(measured());
        press(view, Command::ToggleMap);
        extension.enter(SURFACE, Entry::Door(FILES.to_owned()));
        assert_eq!(on_show(&extension), "Files");
    }

    /// A surface kept for its unsaved work and left on its search: a path
    /// sent opens in the files with the keys out of the field, its door shows
    /// the tree, and a search left unanswered is asked again.
    #[test]
    fn a_kept_surface_left_on_its_search_answers_a_path_a_door_and_the_search() {
        let machine = FakeMachine::default().with_file("/w/a.txt", "fog\n");
        let keep_on_search = |extension: &mut CodeExtension| {
            let view = extension.code_view_mut().unwrap();
            press(view, Command::Find);
            view.search.query.clear();
            type_text(view, "fog");
            extension.close(SURFACE);
        };

        let mut sent = opened(FILES, "/w");
        typed_then_put_away(&mut sent, &machine);
        sent.enter(SURFACE, Entry::Door(FILES.to_owned()));
        sent.open(SURFACE, &checkout("/w"));
        settle_hosted(&mut sent, &machine);
        keep_on_search(&mut sent);
        sent.enter(
            SURFACE,
            Entry::Path {
                target: PathBuf::from("/w/a.txt"),
                directory: false,
                line: Some(1),
            },
        );
        sent.open(SURFACE, &checkout("/w"));
        assert_eq!(on_show(&sent), "Files");
        assert!(!sent.code_view().unwrap().typing());
        settle_hosted(&mut sent, &machine);

        keep_on_search(&mut sent);
        sent.enter(SURFACE, Entry::Door(FILES.to_owned()));
        sent.open(SURFACE, &checkout("/w"));
        assert_eq!(on_show(&sent), "Files", "a door decides afresh");
        settle_hosted(&mut sent, &machine);
        press(sent.code_view_mut().unwrap(), Command::Find);
        settle_hosted(&mut sent, &machine);
        let view = sent.code_view().unwrap();
        assert!(!view.search.pending(), "the search was asked again");
        assert_eq!(view.search.files().len(), 1);
    }

    /// A path sent to a surface kept for its unsaved work takes the viewer to
    /// that file in the files, from the map too, and the work stays.
    #[test]
    fn a_path_sent_to_a_kept_surface_keeps_its_work_and_opens_in_the_files() {
        let machine = FakeMachine::default()
            .with_file("/w/a.txt", "one\n")
            .with_file("/w/b.txt", "two\n");
        let mut extension = opened(FILES, "/w");
        typed_then_put_away(&mut extension, &machine);
        extension.enter(SURFACE, Entry::Door(FILES.to_owned()));
        extension.open(SURFACE, &checkout("/w"));
        let view = extension.code_view_mut().unwrap();
        assert!(view.has_unsaved());
        view.absorb_measure(measured());
        press(view, Command::Close);
        press(view, Command::ToggleMap);
        assert_eq!(view.showing(), ContentMode::Map);
        extension.close(SURFACE);

        extension.enter(
            SURFACE,
            Entry::Path {
                target: PathBuf::from("/w/b.txt"),
                directory: false,
                line: None,
            },
        );
        extension.open(SURFACE, &checkout("/w"));
        settle_hosted(&mut extension, &machine);
        let view = extension.code_view().unwrap();
        assert_eq!(view.selected(), Some(Path::new("/w/b.txt")));
        assert_eq!(view.showing(), ContentMode::Contents);
        assert!(view.has_unsaved(), "the work on a.txt stays");
    }

    /// A line is a line of the source, so a document sent with one opens as
    /// its source at that line rather than as a blank preview.
    #[test]
    fn a_document_sent_with_a_line_opens_in_its_source_at_it() {
        let long = format!("{}fog\n", "line\n".repeat(300));
        let machine = FakeMachine::default().with_file("/w/long.md", &long);
        let mut extension = CodeExtension::default();
        extension.enter(
            SURFACE,
            Entry::Path {
                target: PathBuf::from("/w/long.md"),
                directory: false,
                line: Some(290),
            },
        );
        extension.open(SURFACE, &checkout("/w"));
        settle_hosted(&mut extension, &machine);
        let view = extension.code_view().unwrap();
        assert_eq!(view.showing(), ContentMode::Contents);
        assert!(view.scroll > 0);
        let drawn = render::view(view, space());
        let crate::view::Content::Lines { lines, .. } = drawn.content else {
            panic!("the file's lines");
        };
        assert!(!lines.is_empty());
    }

    /// Typing in `extension`'s open file, then put away the way the host
    /// puts it away when another agent comes to the front.
    fn typed_then_put_away(extension: &mut CodeExtension, machine: &FakeMachine) {
        settle_hosted(extension, machine);
        let view = extension.code_view_mut().unwrap();
        press(view, Command::Activate);
        settle_hosted(extension, machine);
        let view = extension.code_view_mut().unwrap();
        handle_mouse(
            view,
            Some(ViewHit::PlaceCaret { line: 0, cell: 0 }),
            space(),
        );
        type_text(view, "x");
        extension.close(SURFACE);
    }

    /// An editor never loses typing to a change of window: put away by
    /// the host with work unsaved, the surface comes back whole on its
    /// checkout — the buffer, its tab — however it is opened again.
    #[test]
    fn unsaved_work_survives_the_surface_being_put_away() {
        let machine = FakeMachine::default().with_file("/w/a.txt", "aaa\n");
        let mut extension = opened(FILES, "/w");
        typed_then_put_away(&mut extension, &machine);

        extension.enter(SURFACE, Entry::Return);
        extension.open(SURFACE, &checkout("/w"));
        let view = extension.code_view().expect("open again");
        let open = view.open.as_ref().expect("the buffer");
        assert_eq!(open.lines, ["xaaa"]);
        assert!(view.has_unsaved());
        assert_eq!(view.file_tabs().len(), 1, "its tab");

        // Another checkout opens fresh; this one's work waits for it.
        extension.close(SURFACE);
        let mut elsewhere = CodeExtension::default();
        std::mem::swap(&mut elsewhere, &mut extension);
        elsewhere.enter(SURFACE, Entry::Door(FILES.to_owned()));
        elsewhere.open(SURFACE, &checkout("/v"));
        assert!(!elsewhere.code_view().unwrap().has_unsaved());
        elsewhere.close(SURFACE);
        elsewhere.enter(SURFACE, Entry::Door(FILES.to_owned()));
        elsewhere.open(SURFACE, &checkout("/w"));
        let view = elsewhere.code_view().unwrap();
        assert_eq!(
            view.showing(),
            ContentMode::Contents,
            "the door still says which half"
        );
        assert!(view.has_unsaved(), "and the work is still there");
    }

    /// The door that shuts the surface asks over unsaved work, as Esc
    /// does; answered, the work is gone and does not come back.
    #[test]
    fn the_door_asks_before_shutting_over_unsaved_work() {
        let machine = FakeMachine::default().with_file("/w/a.txt", "aaa\n");
        let mut extension = opened(FILES, "/w");
        settle_hosted(&mut extension, &machine);
        let view = extension.code_view_mut().unwrap();
        press(view, Command::Activate);
        settle_hosted(&mut extension, &machine);
        let view = extension.code_view_mut().unwrap();
        handle_mouse(
            view,
            Some(ViewHit::PlaceCaret { line: 0, cell: 0 }),
            space(),
        );
        type_text(view, "x");
        press(view, Command::Close);

        assert_eq!(
            extension.enter(SURFACE, Entry::Door(FILES.to_owned())),
            Outcome::Stay,
            "asked, not shut"
        );
        assert_eq!(
            extension.enter(SURFACE, Entry::Door(FILES.to_owned())),
            Outcome::Close
        );
        extension.close(SURFACE);
        extension.enter(SURFACE, Entry::Door(FILES.to_owned()));
        extension.open(SURFACE, &checkout("/w"));
        assert!(!extension.code_view().unwrap().has_unsaved(), "discarded");
    }

    #[test]
    fn a_path_sent_with_a_line_opens_the_file_at_it() {
        let mut extension = CodeExtension::default();
        extension.enter(
            SURFACE,
            Entry::Path {
                target: PathBuf::from("/w/src/main.rs"),
                directory: false,
                line: Some(53),
            },
        );
        extension.open(SURFACE, &checkout("/w"));
        let view = extension.code_view().unwrap();
        assert_eq!(view.showing(), ContentMode::Contents);
        assert_eq!(view.selected(), Some(Path::new("/w/src/main.rs")));
        let open = view.open.as_ref().expect("the file is asked for");
        assert_eq!(open.caret.line, 52, "the caret is on line 53");
        assert!(
            view.scroll <= 52 && view.scroll + 10 > 52,
            "and it is in view: {}",
            view.scroll
        );
    }

    #[test]
    fn a_path_sent_from_another_surface_wins_over_the_last_place() {
        let mut extension = CodeExtension::default();
        extension.enter(
            SURFACE,
            Entry::Path {
                target: PathBuf::from("/w/src/main.rs"),
                directory: false,
                line: None,
            },
        );
        extension.open(SURFACE, &checkout("/w"));
        extension.resume(
            SURFACE,
            Opaque::new(CodePlace::at(
                Path::new("/w"),
                Path::new("/w/README.md"),
                false,
            )),
        );
        let view = extension.code_view().unwrap();
        assert_eq!(view.showing(), ContentMode::Contents);
        assert_eq!(view.selected(), Some(Path::new("/w/src/main.rs")));

        extension.close(SURFACE);
        extension.enter(SURFACE, Entry::Door(FILES.to_owned()));
        extension.open(SURFACE, &checkout("/w"));
        extension.resume(
            SURFACE,
            Opaque::new(CodePlace::at(
                Path::new("/w"),
                Path::new("/w/README.md"),
                false,
            )),
        );
        assert_eq!(
            extension.code_view().unwrap().selected(),
            Some(Path::new("/w/README.md")),
            "a door goes back where the viewer was"
        );
    }

    /// A return is not a door: the surface stands again on the half it
    /// was put away on, the map with the rendering it had, and a door
    /// pressed afterwards still decides.
    #[test]
    fn a_return_puts_back_the_half_it_was_left_on_and_a_door_still_decides() {
        let mut extension = opened(FILES, "/w");
        let view = extension.code_view_mut().unwrap();
        view.selected = Some(PathBuf::from("/w/README.md"));
        view.content = ContentMode::Map;
        view.before_map = ContentMode::Contents;
        view.map_showing = MapShowing::Ranking;
        let held = extension.hold(SURFACE).expect("an open surface holds");
        extension.close(SURFACE);

        extension.enter(SURFACE, Entry::Return);
        extension.open(SURFACE, &checkout("/w"));
        extension.resume(SURFACE, held);
        let view = extension.code_view().unwrap();
        assert_eq!(view.showing(), ContentMode::Map);
        assert_eq!(view.before_map, ContentMode::Contents);
        assert_eq!(view.map_showing, MapShowing::Ranking);
        assert_eq!(view.selected(), Some(Path::new("/w/README.md")));

        assert_eq!(
            extension.enter(SURFACE, Entry::Door(FILES.to_owned())),
            Outcome::Stay
        );
        assert_eq!(
            extension.code_view().unwrap().showing(),
            ContentMode::Contents,
            "the door switched the half"
        );
    }

    /// What is held for a tab never reaches an arrival through a door:
    /// the door opens its own half, on the checkout's place.
    #[test]
    fn a_door_after_a_return_is_handed_the_place_not_what_was_held() {
        let mut extension = opened(FILES, "/w");
        extension.code_view_mut().unwrap().show(ContentMode::Map);
        let place = extension
            .place(SURFACE)
            .expect("an open surface has a place");
        extension.close(SURFACE);

        extension.enter(SURFACE, Entry::Door(FILES.to_owned()));
        extension.open(SURFACE, &checkout("/w"));
        extension.resume(SURFACE, place);
        assert_eq!(
            extension.code_view().unwrap().showing(),
            ContentMode::Contents,
            "the map it was put away on is not what the door opens"
        );
    }

    #[test]
    fn a_save_waits_for_the_read_before_it_while_listings_go_alongside() {
        let mut extension = opened(FILES, "/w");
        let first = extension.jobs();
        assert_eq!(first.len(), 2, "the exclusions and the root's listing");
        let view = extension.code_view_mut().unwrap();
        view.queue
            .push_back(FileRequest::Read(PathBuf::from("/w/a.rs")));
        view.queue.push_back(FileRequest::Save {
            root: PathBuf::from("/w"),
            path: PathBuf::from("/w/a.rs"),
            contents: String::new(),
        });
        view.queue
            .push_back(FileRequest::List(PathBuf::from("/w/src")));
        assert_eq!(extension.jobs().len(), 1, "the read, alone");
        assert!(extension.jobs().is_empty(), "the save waits behind it");
        extension.absorb(Opaque::new(FileRead {
            root: PathBuf::from("/w"),
            answer: unanswered(&FileRequest::Read(PathBuf::from("/w/a.rs")), "gone"),
        }));
        assert_eq!(
            extension.jobs().len(),
            2,
            "then the save, and the listing behind it"
        );
    }

    #[test]
    fn a_write_that_failed_after_the_surface_closed_is_still_said() {
        let mut extension = opened(FILES, "/w");
        extension.close(SURFACE);
        let failed = extension.absorb(Opaque::new(FileRead {
            root: PathBuf::from("/w"),
            answer: FileAnswer::Saved {
                path: PathBuf::from("/w/src/main.rs"),
                outcome: Err("read-only".to_owned()),
            },
        }));
        assert_eq!(
            failed,
            Outcome::Failed {
                title: "save failed".to_owned(),
                detail: "main.rs: read-only".to_owned(),
            }
        );
        let listed = extension.absorb(Opaque::new(FileRead {
            root: PathBuf::from("/w"),
            answer: unanswered(&FileRequest::List(PathBuf::from("/w")), "gone"),
        }));
        assert_eq!(listed, Outcome::Stay, "a read that finished is not");
    }

    #[test]
    fn the_map_is_measured_once_and_kept_for_the_next_opening() {
        let machine = FakeMachine::default().with_file("/repo/a.rs", "fn a() {}\n");
        let mut extension = opened(FILES, "/repo");
        settle_hosted(&mut extension, &machine);
        extension.code_view_mut().unwrap().show(ContentMode::Map);
        assert_eq!(
            extension.layout(SURFACE),
            Layout::Board,
            "the map takes the frame"
        );
        let asked = extension.jobs();
        assert_eq!(asked.len(), 1, "measured once it is on show");
        extension.absorb(Opaque::new(MeasureRead {
            root: PathBuf::from("/repo"),
            measure: Some(measured()),
        }));
        assert!(extension.code_view().unwrap().has_map());

        extension.close(SURFACE);
        extension.enter(SURFACE, Entry::Door(FILES.to_owned()));
        extension.open(SURFACE, &checkout("/repo"));
        assert!(
            extension.code_view().unwrap().has_map(),
            "the next opening has it already"
        );
        settle_hosted(&mut extension, &machine);
        extension.code_view_mut().unwrap().show(ContentMode::Map);
        assert!(extension.jobs().is_empty(), "and does not measure again");
    }

    #[test]
    fn typing_and_a_paste_reach_the_file_open_for_editing() {
        let machine = FakeMachine::default().with_file("/w/a.txt", "one\n");
        let mut extension = opened(FILES, "/w");
        settle_hosted(&mut extension, &machine);
        let view = extension.code_view_mut().unwrap();
        view.select(PathBuf::from("/w/a.txt"));
        view.load_selection(None);
        settle_hosted(&mut extension, &machine);
        assert!(!extension.typing(SURFACE));
        extension.command(SURFACE, Command::Edit, space(), None);
        assert!(extension.typing(SURFACE), "a letter is text now");
        extension.paste(SURFACE, "two ", space());
        extension.command(SURFACE, Command::Type('!'), space(), None);
        assert_eq!(extension.text(SURFACE, 0..1), ["two !one"]);
    }

    #[test]
    fn the_checkout_in_front_has_its_history_read_and_a_commit_asks_for_its_account() {
        let repository = uze_testkit::git::Repository::new("code-hosted-timeline");
        repository.commit_file("a.txt", "a\n");
        let root = repository.root().to_path_buf();
        let mut extension = CodeExtension::default();
        assert!(
            extension.jobs().is_empty(),
            "nothing in front, nothing read"
        );
        let front = Checkout {
            root: root.clone(),
            display: root.display().to_string(),
            target: None,
            agent: None,
        };
        extension.focus(Some(&front));
        let reads: Vec<Opaque> = extension
            .jobs()
            .into_iter()
            .map(|job| (job.run)(&crate::shared::DiskHost))
            .collect();
        assert_eq!(reads.len(), 1);
        assert!(extension.jobs().is_empty(), "one read at a time");
        for read in reads {
            extension.absorb(read);
        }
        let section = extension.section(TIMELINE, false).expect("a history");
        assert_eq!(section.rows.len(), 2, "the first commit and this one");
        assert!(extension.jobs().is_empty(), "fresh, not read again");
        let Outcome::OpenCommit { project, hash } =
            extension.hit(TIMELINE, ViewHit::SelectItem(0), space(), None)
        else {
            panic!("a commit asks for its account");
        };
        assert_eq!(project, root);
        assert!(!hash.is_empty());
        assert_eq!(
            extension.hit(TIMELINE, ViewHit::SelectItem(5), space(), None),
            Outcome::Stay,
            "a row past the history is nothing"
        );

        let late = TimelineRead {
            cwd: PathBuf::from("/elsewhere"),
            timeline: None,
        };
        extension.absorb(Opaque::new(late));
        assert!(
            extension.section(TIMELINE, false).is_some(),
            "a read about a checkout not in front is dropped"
        );
        extension.focus(None);
        assert!(
            extension.section(TIMELINE, false).is_none(),
            "and none in front"
        );
    }

    /// What each of `extension`'s jobs answers, run against `host`.
    fn answers(extension: &mut CodeExtension, host: &dyn Host) -> Vec<Opaque> {
        extension
            .jobs()
            .into_iter()
            .map(|job| (job.run)(host))
            .collect()
    }

    fn asks_for_the_branch(extension: &mut CodeExtension, host: &dyn Host) -> bool {
        answers(extension, host)
            .into_iter()
            .any(|answer| answer.downcast::<BranchRead>().is_some())
    }

    /// The extension is the code surface and the timeline section, known
    /// to the host by the catalog's id.
    #[test]
    fn the_extension_offers_the_code_surface_and_the_timeline() {
        let extension = CodeExtension::default();
        assert_eq!(extension.identity(), "code");
        let surfaces: Vec<(String, SurfaceSlot)> = extension
            .surfaces()
            .into_iter()
            .map(|surface| (surface.id, surface.slot))
            .collect();
        assert_eq!(
            surfaces,
            [
                (SURFACE.to_owned(), SurfaceSlot::View),
                (TIMELINE.to_owned(), SurfaceSlot::Section)
            ]
        );
        assert_eq!(
            extension.lanes(),
            Lanes::Parallel,
            "a listing goes alongside the read before it"
        );
    }

    /// An open surface is drawn; the section is not a view.
    #[test]
    fn only_the_open_surface_is_drawn_as_a_view() {
        let extension = opened(FILES, "/w");
        assert!(extension.view(SURFACE, space()).is_some());
        assert!(extension.view(TIMELINE, space()).is_none());
        assert!(CodeExtension::default().view(SURFACE, space()).is_none());
    }

    /// The branch read for the checkout on show names it; one read for
    /// another checkout does not.
    #[test]
    fn the_branch_read_for_the_checkout_on_show_is_its_caption() {
        let mut extension = opened(FILES, "/w");
        extension.absorb(Opaque::new(BranchRead {
            root: PathBuf::from("/elsewhere"),
            branch: "other".to_owned(),
        }));
        assert_eq!(extension.code_view().unwrap().branch, "");
        extension.absorb(Opaque::new(BranchRead {
            root: PathBuf::from("/w"),
            branch: "feature".to_owned(),
        }));
        assert_eq!(extension.code_view().unwrap().branch, "feature");
    }

    /// Every opening asks which branch the checkout is on, once.
    #[test]
    fn each_opening_asks_for_the_branch_once() {
        let machine = FakeMachine::default().with_file("/w/a.txt", "a\n");
        let mut extension = opened(FILES, "/w");
        assert!(asks_for_the_branch(&mut extension, &machine));
        assert!(!asks_for_the_branch(&mut extension, &machine), "once");
        extension.close(SURFACE);
        extension.open(SURFACE, &checkout("/w"));
        assert!(
            asks_for_the_branch(&mut extension, &machine),
            "asked again on the next opening"
        );
    }

    /// A checkout found unmeasurable says so on the surface showing it.
    #[test]
    fn an_unmeasurable_checkout_is_said_on_its_own_surface() {
        let mut extension = opened(FILES, "/repo");
        extension.absorb(Opaque::new(MeasureRead {
            root: PathBuf::from("/elsewhere"),
            measure: None,
        }));
        assert!(!extension.code_view().unwrap().unmeasurable());
        extension.absorb(Opaque::new(MeasureRead {
            root: PathBuf::from("/repo"),
            measure: None,
        }));
        assert!(extension.code_view().unwrap().unmeasurable());
    }

    /// A door this surface does not have does nothing to it.
    #[test]
    fn a_door_the_surface_does_not_have_changes_nothing() {
        let mut extension = opened(FILES, "/w");
        extension.code_view_mut().unwrap().show(ContentMode::Map);
        assert_eq!(
            extension.enter(SURFACE, Entry::Door("elsewhere".to_owned())),
            Outcome::Stay
        );
        assert_eq!(extension.code_view().unwrap().showing(), ContentMode::Map);
    }

    /// The wheel over the content scrolls it and the scrollbar places it;
    /// the wheel over the list is the host's.
    #[test]
    fn the_wheel_and_the_scrollbar_reach_the_content_only() {
        let mut extension = opened(FILES, "/w");
        extension.scroll(
            SURFACE,
            ScrollTarget::Navigator,
            ScrollDirection::Down,
            space(),
        );
        assert_eq!(extension.code_view().unwrap().scroll, 0);
        extension.scroll(
            SURFACE,
            ScrollTarget::Content,
            ScrollDirection::Down,
            space(),
        );
        assert_eq!(extension.code_view().unwrap().scroll, 3);
        extension.scroll_to(SURFACE, 7, space());
        assert_eq!(extension.code_view().unwrap().scroll, 7);
    }

    /// The pointer over the row menu lights its entry, and a click off the
    /// surface shuts the menu.
    #[test]
    fn the_pointer_and_a_click_off_the_surface_reach_the_menu() {
        let machine = FakeMachine::default().with_file("/w/a.txt", "a\n");
        let mut extension = opened(FILES, "/w");
        settle_hosted(&mut extension, &machine);
        extension.command(SURFACE, Command::OpenMenu, space(), None);
        assert!(extension.hover(SURFACE, Some(ViewHit::MenuEntry(1))));
        assert!(!extension.hover(SURFACE, Some(ViewHit::MenuEntry(1))));
        assert!(extension.code_view().unwrap().menu.is_some());
        extension.missed(SURFACE, space());
        assert!(extension.code_view().unwrap().menu.is_none());
    }

    /// Unsaved work kept over a return comes back on the half it was
    /// left on: only a door says which half.
    #[test]
    fn unsaved_work_returned_to_comes_back_on_its_own_half() {
        let machine = FakeMachine::default().with_file("/w/a.txt", "aaa\n");
        let mut extension = opened(FILES, "/w");
        settle_hosted(&mut extension, &machine);
        let view = extension.code_view_mut().unwrap();
        press(view, Command::Activate);
        settle_hosted(&mut extension, &machine);
        let view = extension.code_view_mut().unwrap();
        handle_mouse(
            view,
            Some(ViewHit::PlaceCaret { line: 0, cell: 0 }),
            space(),
        );
        type_text(view, "x");
        view.content = ContentMode::Map;
        view.before_map = ContentMode::Contents;
        extension.close(SURFACE);

        extension.enter(SURFACE, Entry::Return);
        extension.open(SURFACE, &checkout("/w"));
        let view = extension.code_view().unwrap();
        assert!(view.has_unsaved(), "the kept surface");
        assert_eq!(view.showing(), ContentMode::Map);
    }

    /// The history is read again for the checkout moved to, once the read
    /// before it has answered.
    #[test]
    fn moving_to_another_checkout_reads_its_history() {
        let machine = FakeMachine::default();
        let mut extension = CodeExtension::default();
        extension.focus(Some(&checkout("/one")));
        let reads = answers(&mut extension, &machine);
        assert_eq!(reads.len(), 1);
        for read in reads {
            extension.absorb(read);
        }
        assert!(answers(&mut extension, &machine).is_empty(), "fresh");
        extension.focus(Some(&checkout("/two")));
        let reads: Vec<PathBuf> = answers(&mut extension, &machine)
            .into_iter()
            .filter_map(|answer| answer.downcast::<TimelineRead>())
            .map(|read| read.cwd)
            .collect();
        assert_eq!(reads, [PathBuf::from("/two")]);
    }

    /// A delete or a rename that failed after the surface closed is said
    /// all the same, naming what it was about.
    #[test]
    fn a_delete_or_rename_that_failed_after_the_surface_closed_is_still_said() {
        let mut extension = opened(FILES, "/w");
        extension.close(SURFACE);
        let deleted = extension.absorb(Opaque::new(FileRead {
            root: PathBuf::from("/w"),
            answer: FileAnswer::Deleted {
                path: PathBuf::from("/w/a.rs"),
                outcome: Err("busy".to_owned()),
            },
        }));
        assert_eq!(
            deleted,
            Outcome::Failed {
                title: "delete failed".to_owned(),
                detail: "a.rs: busy".to_owned(),
            }
        );
        let renamed = extension.absorb(Opaque::new(FileRead {
            root: PathBuf::from("/w"),
            answer: FileAnswer::Renamed {
                from: PathBuf::from("/w/b.rs"),
                to: PathBuf::from("/w/c.rs"),
                outcome: Err("busy".to_owned()),
            },
        }));
        assert_eq!(
            renamed,
            Outcome::Failed {
                title: "rename failed".to_owned(),
                detail: "b.rs: busy".to_owned(),
            }
        );
    }
}

/// Typing in the search's field asks every file as it goes; what it found
/// is listed by file, and Enter opens the first line where it was found,
/// with the match under the caret.
#[test]
fn a_search_finds_lines_in_every_file_and_opens_one() {
    let machine = FakeMachine::default()
        .with_file("/w/a.txt", "nothing\nthe Fog rolls\n")
        .with_file("/w/src/b.rs", "fog();\nfog();\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);

    press(&mut view, Command::Find);
    assert!(view.typing(), "the keys are in the field");
    type_text(&mut view, "fog");
    settle(&mut view, &machine);

    let drawn = render::view(&view, space());
    let navigator = drawn.navigator.expect("the search's list");
    let field = navigator.field.expect("its field");
    assert_eq!(field.text, "fog");
    assert_eq!(field.summary.text, "3 results in 2 files");
    let rows: Vec<String> = navigator
        .rows
        .iter()
        .map(|row| match row {
            NavigatorRow::Found {
                name,
                detail,
                count,
                ..
            } => format!("{name} {detail} {count}"),
            NavigatorRow::Match { spans, .. } => spans
                .iter()
                .map(|span| match span.ground {
                    Some(_) => format!("[{}]", span.text),
                    None => span.text.clone(),
                })
                .collect(),
            other => panic!("not a search's row: {other:?}"),
        })
        .collect();
    assert_eq!(
        rows,
        [
            "a.txt  1",
            "the [Fog] rolls",
            "b.rs src 2",
            "[fog]();",
            "[fog]();"
        ]
    );

    press(&mut view, Command::Newline);
    settle(&mut view, &machine);
    assert!(!view.typing(), "Enter leaves the field");
    let open = view.open.as_ref().expect("the file it was found in");
    assert_eq!(open.path, Path::new("/w/a.txt"));
    assert_eq!(open.caret, Caret { line: 1, column: 4 });
    let drawn = render::view(&view, space());
    assert_eq!(
        drawn
            .subjects
            .iter()
            .find(|mode| mode.active)
            .map(|mode| mode.label.as_str()),
        Some("Search"),
        "opening what it found stays on the search"
    );
    assert!(
        drawn
            .navigator
            .expect("a list")
            .rows
            .iter()
            .any(|row| matches!(row, NavigatorRow::Found { .. })),
        "the list beside it is still what the search found"
    );
}

/// An answer for text the field no longer holds is not drawn: only the
/// latest search is asked, and only its answer kept.
#[test]
fn only_the_latest_search_is_asked() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "fog\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Find);
    type_text(&mut view, "fo");
    type_text(&mut view, "x");
    let searches = std::iter::from_fn(|| view.take_request())
        .filter(|request| matches!(request, FileRequest::Search { .. }))
        .collect::<Vec<_>>();
    assert_eq!(
        searches,
        [FileRequest::Search {
            root: PathBuf::from("/w"),
            query: "fox".to_owned()
        }]
    );
}

/// Passing over files leaves one tab, in italics, that the next file
/// takes; a file changed keeps its tab and marks it; closing it asks
/// once, and the tab beside it comes on show.
#[test]
fn files_open_in_tabs_the_way_an_editor_keeps_them() {
    let machine = FakeMachine::default()
        .with_file("/w/a.txt", "aaa\n")
        .with_file("/w/b.txt", "bbb\n")
        .with_file("/w/c.txt", "ccc\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    let tabs = |view: &CodeView| -> Vec<(String, bool, bool)> {
        render::view(view, space())
            .tabs
            .into_iter()
            .map(|tab| (tab.name, tab.active, tab.unsaved))
            .collect()
    };
    let open = |view: &mut CodeView, index: usize| {
        handle_mouse(view, Some(ViewHit::SelectItem(index)), space());
        settle(view, &machine);
    };

    open(&mut view, 0);
    open(&mut view, 1);
    assert_eq!(
        tabs(&view),
        [("b.txt".to_owned(), true, false)],
        "the passed-over tab was taken by the next file"
    );

    handle_mouse(
        &mut view,
        Some(ViewHit::PlaceCaret { line: 0, cell: 0 }),
        space(),
    );
    type_text(&mut view, "x");
    press(&mut view, Command::Close);
    open(&mut view, 2);
    assert_eq!(
        tabs(&view),
        [
            ("b.txt".to_owned(), false, true),
            ("c.txt".to_owned(), true, false)
        ]
    );

    handle_mouse(&mut view, Some(ViewHit::SelectTab(0)), space());
    settle(&mut view, &machine);
    assert_eq!(
        view.open.as_ref().unwrap().lines,
        ["xbbb"],
        "the buffer, kept"
    );

    handle_mouse(&mut view, Some(ViewHit::CloseTab(0)), space());
    assert_eq!(tabs(&view).len(), 2, "asked, not closed");
    assert_eq!(
        render::view(&view, space())
            .notice
            .map(|notice| notice.text),
        Some("b.txt has unsaved changes · close the tab again to discard them".to_owned())
    );
    handle_mouse(&mut view, Some(ViewHit::CloseTab(0)), space());
    settle(&mut view, &machine);
    assert_eq!(tabs(&view), [("c.txt".to_owned(), true, false)]);
    assert!(view.unsaved().is_empty(), "the changes went with it");
    assert_eq!(
        machine
            .files
            .borrow()
            .get(Path::new("/w/b.txt"))
            .map(String::as_str),
        Some("bbb\n"),
        "and were never written"
    );

    press(&mut view, Command::CloseTab);
    assert!(tabs(&view).is_empty());
    assert!(view.open.is_none());
}

/// The map is entered over the search and left back onto it: what was
/// typed and found is still there.
#[test]
fn leaving_the_map_returns_to_the_search_it_was_entered_from() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "fog\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Find);
    type_text(&mut view, "fog");
    settle(&mut view, &machine);
    press(&mut view, Command::SelectNext);
    view.absorb_measure(measured());

    press(&mut view, Command::ToggleMap);
    assert_eq!(view.showing(), ContentMode::Map);
    press(&mut view, Command::ToggleMap);
    let field = render::view(&view, space())
        .navigator
        .and_then(|navigator| navigator.field)
        .expect("the search's field, again");
    assert_eq!(field.text, "fog");
    assert_eq!(field.summary.text, "1 result in 1 file");
}

fn tab_on_show(view: &CodeView) -> String {
    render::view(view, space())
        .subjects
        .iter()
        .find(|mode| mode.active)
        .map(|mode| mode.label.clone())
        .expect("a tab on show")
}

fn press_tab(view: &mut CodeView, label: &str) {
    let index = render::view(view, space())
        .subjects
        .iter()
        .position(|mode| mode.label == label)
        .expect("that tab");
    handle_mouse(view, Some(ViewHit::SelectSubject(index)), space());
}

/// The search is a tab beside the tree: the tree carries no field, and going
/// to it and back keeps what was typed, what it found and the cursor.
#[test]
fn the_search_is_a_tab_that_keeps_what_it_found_across_the_tree() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "fog\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    let list = |view: &CodeView| render::view(view, space()).navigator.expect("a list");
    assert!(list(&view).field.is_none(), "the tree carries no field");

    press_tab(&mut view, "Search");
    assert!(view.typing(), "an empty search takes the keys");
    type_text(&mut view, "fog");
    settle(&mut view, &machine);
    press(&mut view, Command::SelectNext);
    let cursor = view.search.cursor;
    assert!(cursor.is_some());

    press_tab(&mut view, "Files");
    assert!(!view.typing());
    let tree = list(&view);
    assert!(tree.field.is_none());
    assert!(
        matches!(tree.rows[0], NavigatorRow::Item { .. }),
        "the tree"
    );

    press_tab(&mut view, "Search");
    assert!(
        !view.typing(),
        "a search holding text comes back on its list"
    );
    let back = list(&view);
    assert_eq!(back.field.expect("the field").text, "fog");
    assert!(matches!(back.rows[0], NavigatorRow::Found { .. }));
    assert_eq!(view.search.cursor, cursor);
}

/// Esc goes down a level at a time and empties nothing: from the field to
/// what it found, from there to the tree, and only then out of the surface.
#[test]
fn esc_leaves_the_search_a_level_at_a_time_and_keeps_it() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "fog\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Find);
    type_text(&mut view, "fog");
    settle(&mut view, &machine);

    assert_eq!(press(&mut view, Command::Close), CodeOutcome::Stay);
    assert!(!view.typing(), "out of the field");
    assert_eq!(tab_on_show(&view), "Search");
    assert!(view.search.cursor.is_some(), "and onto what it found");

    assert_eq!(press(&mut view, Command::Close), CodeOutcome::Stay);
    assert_eq!(tab_on_show(&view), "Files");
    assert_eq!(view.search.query, "fog");

    assert_eq!(press(&mut view, Command::Close), CodeOutcome::Close);
}

/// With nothing found to go to, Esc in the field leaves the search.
#[test]
fn esc_in_an_empty_field_goes_back_to_the_tree() {
    let mut view = files_at("/w");
    press(&mut view, Command::Find);
    assert_eq!(press(&mut view, Command::Close), CodeOutcome::Stay);
    assert_eq!(tab_on_show(&view), "Files");
    assert!(!view.typing());
}

/// Ctrl+F reaches the field from every tab, the map included.
#[test]
fn find_goes_to_the_search_from_every_tab() {
    let mut view = files_at("/w");
    view.absorb_measure(measured());
    press(&mut view, Command::ToggleMap);
    assert_eq!(view.showing(), ContentMode::Map);
    press(&mut view, Command::Find);
    assert_eq!(tab_on_show(&view), "Search");
    assert!(view.typing());
}

/// The field's mark empties it and leaves the keys there; the search is
/// still the tab on show.
#[test]
fn the_clear_mark_empties_the_field_and_stays_on_the_search() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "fog\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Find);
    type_text(&mut view, "fog");
    settle(&mut view, &machine);
    handle_mouse(&mut view, Some(ViewHit::ClearField), space());
    settle(&mut view, &machine);
    assert!(view.search.query.is_empty());
    assert!(view.typing());
    assert_eq!(tab_on_show(&view), "Search");
    assert!(
        render::view(&view, space())
            .navigator
            .expect("a list")
            .rows
            .is_empty()
    );
}

/// A surface put away with its agent and handed back has the search as it
/// was left.
#[test]
fn a_surface_handed_back_keeps_its_search() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "fog\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Find);
    type_text(&mut view, "fog");
    settle(&mut view, &machine);
    let held = view.held();

    let mut back = files_at("/w").returning(held);
    settle(&mut back, &machine);
    assert_eq!(tab_on_show(&back), "Search");
    assert_eq!(back.search.query, "fog");
    assert!(!back.search.files().is_empty());
}

/// Changing list changes the list: a document opened from a search at a line
/// far down stays as it was read, rather than turning into a preview at a
/// scroll its source had, past the end of what the preview draws.
#[test]
fn changing_list_leaves_what_a_search_opened_as_it_was_read() {
    let long = format!("{}fog\n", "line\n".repeat(300));
    let machine = FakeMachine::default().with_file("/w/long.md", &long);
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Find);
    type_text(&mut view, "fog");
    settle(&mut view, &machine);
    press(&mut view, Command::Newline);
    settle(&mut view, &machine);
    assert_eq!(view.showing(), ContentMode::Contents);
    let scroll = view.scroll;
    assert!(scroll > 0, "opened down at the match");

    press_tab(&mut view, "Files");
    settle(&mut view, &machine);
    assert_eq!(view.showing(), ContentMode::Contents, "still its source");
    assert_eq!(view.scroll, scroll);

    press_tab(&mut view, "Search");
    settle(&mut view, &machine);
    assert_eq!(view.showing(), ContentMode::Contents);
    assert_eq!(view.scroll, scroll);
}

/// A preview opens at the top of the document: its rows are not the source's
/// lines, and a scroll into the source would draw nothing.
#[test]
fn a_document_shown_as_a_preview_from_far_down_its_source_is_not_blank() {
    // One paragraph: hundreds of lines of source, a few rows of document.
    let long = format!("{}fog\n", "line\n".repeat(300));
    let machine = FakeMachine::default().with_file("/w/long.md", &long);
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Find);
    type_text(&mut view, "fog");
    settle(&mut view, &machine);
    press(&mut view, Command::Newline);
    settle(&mut view, &machine);
    assert!(view.scroll > 0);

    press(&mut view, Command::TogglePreview);
    settle(&mut view, &machine);
    assert_eq!(view.showing(), ContentMode::Preview);
    let drawn = render::view(&view, space());
    let crate::view::Content::Lines { lines, .. } = drawn.content else {
        panic!("the document's lines");
    };
    assert!(!lines.is_empty(), "the preview draws something");
}

fn search_opened_far_down(view: &mut CodeView, machine: &FakeMachine) {
    settle(view, machine);
    press(view, Command::Find);
    type_text(view, "fog");
    settle(view, machine);
    press(view, Command::Newline);
    settle(view, machine);
    assert!(view.scroll > 0, "opened down at the match");
}

fn long_document() -> FakeMachine {
    // One paragraph: hundreds of lines of source, a few rows of document.
    let long = format!("{}fog\n", "line\n".repeat(300));
    FakeMachine::default().with_file("/w/long.md", &long)
}

/// The field's mark puts the keys in the field, whatever had them: what is
/// typed next is a search, never a change to the file beside it.
#[test]
fn clearing_the_field_while_editing_puts_the_keys_in_the_field() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "fog\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Find);
    type_text(&mut view, "fog");
    settle(&mut view, &machine);
    press(&mut view, Command::Newline);
    settle(&mut view, &machine);
    handle_mouse(
        &mut view,
        Some(ViewHit::PlaceCaret { line: 0, cell: 0 }),
        space(),
    );
    assert!(view.editing());

    handle_mouse(&mut view, Some(ViewHit::ClearField), space());
    type_text(&mut view, "x");
    assert_eq!(view.search.query, "x");
    assert!(!view.editing());
    assert!(!view.has_unsaved(), "the file was not typed into");
}

/// The source's place survives its preview, and a preview's its map.
#[test]
fn leaving_a_preview_or_the_map_lands_where_it_was_read() {
    let machine = long_document();
    let mut view = files_at("/w");
    search_opened_far_down(&mut view, &machine);
    let read = view.scroll;
    press(&mut view, Command::TogglePreview);
    assert_eq!(view.showing(), ContentMode::Preview);
    assert_eq!(view.scroll, 0);
    press(&mut view, Command::TogglePreview);
    assert_eq!(view.showing(), ContentMode::Contents);
    assert_eq!(view.scroll, read, "back where the source was read");

    press(&mut view, Command::TogglePreview);
    view.scroll = 2;
    view.absorb_measure(measured());
    press(&mut view, Command::ToggleMap);
    press(&mut view, Command::ToggleMap);
    assert_eq!(view.showing(), ContentMode::Preview);
    assert_eq!(view.scroll, 2, "back where the document was read");
}

/// A document left in its source is handed back in its source, at its place.
#[test]
fn a_document_held_in_its_source_comes_back_in_its_source() {
    let machine = long_document();
    let mut view = files_at("/w");
    search_opened_far_down(&mut view, &machine);
    let read = view.scroll;
    let held = view.held();

    let mut back = files_at("/w").returning(held);
    settle(&mut back, &machine);
    assert_eq!(back.showing(), ContentMode::Contents);
    assert_eq!(back.scroll, read);
    assert_eq!(tab_on_show(&back), "Search");
}

/// Opened by a door from the place left in a source, a document stands as a
/// preview at its top: that place is not one of its rows.
#[test]
fn a_door_opening_a_document_left_in_its_source_is_not_blank() {
    let machine = long_document();
    let mut view = files_at("/w");
    search_opened_far_down(&mut view, &machine);
    let place = view.place();

    let mut back = files_at("/w").resuming(place);
    settle(&mut back, &machine);
    assert_eq!(back.showing(), ContentMode::Preview);
    assert_eq!(back.scroll, 0);
}

/// A search come back to is asked again, for what the files hold now, and
/// keeps its cursor on the line it was on while that line is still found.
#[test]
fn a_search_come_back_to_is_asked_again_and_keeps_its_cursor() {
    let before = FakeMachine::default()
        .with_file("/w/a.txt", "fog\n")
        .with_file("/w/b.txt", "fog\n");
    let after = FakeMachine::default()
        .with_file("/w/a.txt", "gone\n")
        .with_file("/w/b.txt", "fog\n");
    let mut view = files_at("/w");
    settle(&mut view, &before);
    press(&mut view, Command::Find);
    type_text(&mut view, "fog");
    settle(&mut view, &before);
    press(&mut view, Command::SelectNext);
    press(&mut view, Command::SelectNext);
    assert_eq!(view.search.files().len(), 2);

    press_tab(&mut view, "Files");
    settle(&mut view, &after);
    press_tab(&mut view, "Search");
    settle(&mut view, &after);
    assert_eq!(view.search.files().len(), 1, "what the files hold now");
    let (path, line) = view
        .search
        .at(view.search.cursor.expect("a cursor"))
        .unwrap();
    assert_eq!((path, line), (Path::new("/w/b.txt"), 1));

    let mut back = files_at("/w").returning(view.held());
    settle(&mut back, &before);
    assert_eq!(back.search.files().len(), 2, "asked again on the way back");
}

/// A document left in its source under the map hands a door no place in that
/// source, which a preview would draw nothing at.
#[test]
fn a_door_opening_a_document_left_in_its_source_under_the_map_is_not_blank() {
    let machine = long_document();
    let mut view = files_at("/w");
    search_opened_far_down(&mut view, &machine);
    view.absorb_measure(measured());
    press(&mut view, Command::ToggleMap);
    let mut back = files_at("/w").resuming(view.place());
    settle(&mut back, &machine);
    assert_eq!(back.scroll, 0);
}

/// An agent's edit moves a line; the cursor follows to the nearest hit in the
/// same file rather than being lost. Folds survive the same question asked
/// again, and a new question starts with none.
#[test]
fn a_search_asked_again_keeps_the_cursor_near_and_the_folds_until_the_text_changes() {
    let before = FakeMachine::default()
        .with_file("/w/a.txt", "fog\nx\nfog\n")
        .with_file("/w/b.txt", "fog\n");
    let after = FakeMachine::default()
        .with_file("/w/a.txt", "new\nfog\nx\nfog\n")
        .with_file("/w/b.txt", "fog\n");
    let mut view = files_at("/w");
    settle(&mut view, &before);
    press(&mut view, Command::Find);
    type_text(&mut view, "fog");
    settle(&mut view, &before);
    press(&mut view, Command::SelectNext);
    press(&mut view, Command::SelectNext);
    view.search.toggle(1);
    assert_eq!(view.search.at(view.search.cursor.unwrap()).unwrap().1, 3);

    press_tab(&mut view, "Files");
    settle(&mut view, &after);
    press_tab(&mut view, "Search");
    settle(&mut view, &after);
    let (path, line) = view
        .search
        .at(view.search.cursor.expect("a cursor"))
        .unwrap();
    assert_eq!((path, line), (Path::new("/w/a.txt"), 4), "the nearest hit");
    let folded = |view: &CodeView| {
        view.search.rows().iter().any(|row| {
            matches!(
                row,
                NavigatorRow::Found {
                    collapsed: true,
                    ..
                }
            )
        })
    };
    assert!(folded(&view), "the fold stays");

    press(&mut view, Command::Find);
    type_text(&mut view, "x");
    settle(&mut view, &after);
    press(&mut view, Command::EraseBack);
    settle(&mut view, &after);
    assert!(!folded(&view), "another question starts unfolded");
}

/// A held search goes unasked until it is on show: the file beside it reads
/// first, and a click in the field of a search on show asks nothing.
#[test]
fn a_search_not_on_show_asks_nothing() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "fog\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Find);
    type_text(&mut view, "fog");
    settle(&mut view, &machine);
    let asked = |view: &mut CodeView| {
        std::iter::from_fn(|| view.take_request())
            .filter(|request| matches!(request, FileRequest::Search { .. }))
            .count()
    };
    press(&mut view, Command::Find);
    assert_eq!(asked(&mut view), 0, "already on show");

    press_tab(&mut view, "Files");
    let mut back = files_at("/w").returning(view.held());
    assert_eq!(asked(&mut back), 0, "the tree is on show");
}

/// A search that found nothing leaves Enter in the field too.
#[test]
fn enter_in_a_field_with_nothing_found_stays_in_it() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "fog\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Find);
    type_text(&mut view, "absent");
    settle(&mut view, &machine);
    press(&mut view, Command::Newline);
    assert!(view.typing(), "the keys stay in the field");
}

/// A search still unanswered when the surface was put away gets its answer.
#[test]
fn a_search_put_away_unanswered_is_answered_when_it_comes_back() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "fog\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Find);
    type_text(&mut view, "fog");
    let held = view.held();

    let mut back = files_at("/w").returning(held);
    settle(&mut back, &machine);
    assert!(!back.search.pending());
    assert_eq!(back.search.files().len(), 1);
}

/// With nothing found there is nowhere to go from the field: the footer does
/// not offer it and the key leaves the keys where they are.
#[test]
fn the_field_offers_no_way_down_to_nothing() {
    let mut view = files_at("/w");
    press(&mut view, Command::Find);
    assert!(
        !render::view(&view, space())
            .footer
            .contains(&Command::SelectNext)
    );
    press(&mut view, Command::SelectNext);
    assert!(view.typing(), "the keys stay in the field");
}

/// Going back to the tree from a search opens it down to the file the
/// search opened, wherever that is.
#[test]
fn leaving_a_search_shows_the_file_it_opened_in_the_tree() {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_directory("/w/src/deep")
        .with_file("/w/src/deep/b.rs", "fog();\n")
        .with_file("/w/a.txt", "nothing\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Find);
    type_text(&mut view, "fog");
    settle(&mut view, &machine);
    press(&mut view, Command::Newline);
    settle(&mut view, &machine);
    assert_eq!(
        view.selected.as_deref(),
        Some(Path::new("/w/src/deep/b.rs"))
    );

    press_tab(&mut view, "Files");
    settle(&mut view, &machine);
    assert_eq!(view.search.query, "fog", "kept for coming back to");
    let Some(crate::view::Navigator { rows, anchor, .. }) = render::view(&view, space()).navigator
    else {
        panic!("the tree");
    };
    let shown = anchor.and_then(|row| rows.get(row));
    assert!(
        matches!(shown, Some(NavigatorRow::Item { name, selected: true, .. }) if name == "b.rs"),
        "the tree is open down to the file, on it: {rows:?}"
    );
}

#[test]
#[ignore = "a measurement, run by hand"]
fn measure_the_editors_hot_paths() {
    use std::time::Instant;
    let best = |runs: usize, mut work: Box<dyn FnMut() + '_>| {
        (0..runs)
            .map(|_| {
                let start = Instant::now();
                work();
                start.elapsed()
            })
            .min()
            .unwrap()
    };
    // 2000 found lines across 100 files.
    let mut grep = String::new();
    for file in 0..100 {
        for line in 0..20 {
            grep.push_str(&format!(
                "src/f{file}.rs\0{}\01\0    <value name=\"c_fog_{line}_ref\">0.000000</value>\n",
                line + 1
            ));
        }
    }
    let machine = FakeMachine::default().with_file(
        "/w/big.rs",
        &"let value = some_call(argument, other);\n".repeat(70_000),
    );
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    let size = Size {
        width: 160,
        height: 50,
    };

    println!(
        "frame, 70k-line file:        {:?}",
        best(
            50,
            Box::new(|| {
                render::view(&view, size);
            })
        )
    );
    handle_mouse(
        &mut view,
        Some(ViewHit::PlaceCaret {
            line: 69_990,
            cell: 3,
        }),
        size,
    );
    let mut flip = false;
    println!(
        "keystroke near end of 70k:   {:?}",
        best(
            50,
            Box::new(|| {
                press(
                    &mut view,
                    if flip {
                        Command::EraseBack
                    } else {
                        Command::Type('x')
                    },
                );
                flip = !flip;
            })
        )
    );
    press(&mut view, Command::Close);

    view.search.query = "fog".to_owned();
    view.list = NavigatorMode::Search;
    println!(
        "absorb 2000 hits:            {:?}",
        best(
            20,
            Box::new(|| {
                let findings = search::parse(Path::new("/w"), &grep);
                view.search.absorb("fog", Ok(findings));
            })
        )
    );
    println!(
        "frame, 2000 search results:  {:?}",
        best(
            50,
            Box::new(|| {
                render::view(&view, size);
            })
        )
    );
    println!("frame, 70k file beside search:{:?}", {
        view.search.cursor = Some((0, 0));
        best(
            50,
            Box::new(|| {
                render::view(&view, size);
            }),
        )
    });
}

// --- what mutants showed untested -------------------------------------------

fn requests(view: &mut CodeView) -> Vec<FileRequest> {
    std::iter::from_fn(|| view.take_request()).collect()
}

/// A map measured and on show, over the files of `/repo`.
fn on_the_map() -> CodeView {
    let mut view = files_at("/repo");
    view.absorb_measure(measured());
    press(&mut view, Command::ToggleMap);
    assert_eq!(view.showing(), ContentMode::Map);
    view
}

fn map_heading(view: &CodeView) -> String {
    match render::view(view, space()).content {
        Content::Lines { heading, .. } => heading,
        other => panic!("not the map: {other:?}"),
    }
}

fn click_tile(view: &mut CodeView, path: &str) {
    let (x, y) = view
        .map_view()
        .expect("measured")
        .tiles((80, 20))
        .into_iter()
        .find(|tile| tile.path == path)
        .unwrap_or_else(|| panic!("no tile for {path}"))
        .frame
        .center();
    handle_mouse(
        view,
        Some(ViewHit::PlaceCaret {
            line: y as usize,
            cell: x as usize,
        }),
        space(),
    );
}

fn trail(view: &CodeView) -> Vec<String> {
    render::view(view, space())
        .trail
        .into_iter()
        .map(|step| step.name)
        .collect()
}

/// A map not measured yet has nothing to step out of: esc closes.
#[test]
fn esc_on_a_map_still_measuring_closes_the_surface() {
    let mut view = files_at("/repo");
    press(&mut view, Command::ToggleMap);
    assert!(matches!(
        press(&mut view, Command::Close),
        CodeOutcome::Close
    ));
}

/// Every arrow picks a tile on a map with none picked.
#[test]
fn every_arrow_picks_a_tile_on_the_map() {
    for command in [
        Command::SelectPrevious,
        Command::SelectNext,
        Command::Collapse,
        Command::Expand,
    ] {
        let mut view = on_the_map();
        let unpicked = map_heading(&view);
        press(&mut view, command);
        assert_ne!(map_heading(&view), unpicked, "{command:?} picked nothing");
    }
}

/// Enter on a picked directory goes into it.
#[test]
fn enter_goes_into_the_picked_directory_on_the_map() {
    let mut view = on_the_map();
    click_tile(&mut view, "src");
    assert_eq!(trail(&view), ["repo"], "picked, not entered");
    press(&mut view, Command::Activate);
    assert_eq!(trail(&view), ["repo", "src"]);
    handle_mouse(&mut view, Some(ViewHit::SelectTrail(0)), space());
    assert_eq!(trail(&view), ["repo"], "the trail's first step is the top");
}

/// The map's renderings come round in order, from the key and from the
/// chips, and a rendering picked on the map leaves it where it was opened.
#[test]
fn the_maps_renderings_come_round_and_leaving_the_map_still_works() {
    let mut view = on_the_map();
    let active = |view: &CodeView| -> Vec<String> {
        render::view(view, space())
            .modes
            .into_iter()
            .filter(|mode| mode.active)
            .map(|mode| mode.label)
            .collect()
    };
    assert_eq!(active(&view), ["Unicode"]);
    press(&mut view, Command::NextMode);
    assert_eq!(active(&view), ["ASCII"]);
    press(&mut view, Command::NextMode);
    assert_eq!(active(&view), ["Ranking"]);
    press(&mut view, Command::NextMode);
    assert_eq!(active(&view), ["Unicode"]);
    handle_mouse(&mut view, Some(ViewHit::SelectMode(1)), space());
    assert_eq!(active(&view), ["ASCII"]);
    press(&mut view, Command::ToggleMap);
    assert_eq!(view.showing(), ContentMode::Contents, "off the map again");
}

#[test]
fn the_maps_chips_and_close_button_answer_on_the_map() {
    let mut view = on_the_map();
    assert!(matches!(
        handle_mouse(&mut view, Some(ViewHit::Close), space()),
        CodeOutcome::Close
    ));
    handle_mouse(&mut view, Some(ViewHit::SelectSubject(0)), space());
    assert_ne!(view.showing(), ContentMode::Map, "the files half");
}

/// A checkout that is no repository says so on the map rather than
/// waiting for a measurement that will not come.
#[test]
fn a_checkout_that_cannot_be_measured_says_so_on_the_map() {
    let mut view = files_at("/repo");
    press(&mut view, Command::ToggleMap);
    let message = |view: &CodeView| match render::view(view, space()).content {
        Content::Message { text, .. } => text,
        other => panic!("not a message: {other:?}"),
    };
    assert_eq!(message(&view), "Measuring the checkout…");
    view.absorb_unmeasurable();
    assert_eq!(message(&view), "Nothing to measure outside a repository");
    assert!(!view.wants_measure());
}

fn three_kept_tabs() -> (CodeView, FakeMachine) {
    let machine = FakeMachine::default()
        .with_directory("/w/a")
        .with_directory("/w/b")
        .with_file("/w/a/mod.rs", "a\n")
        .with_file("/w/b/mod.rs", "b\n")
        .with_file("/w/c.txt", "c\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    for path in ["/w/a/mod.rs", "/w/b/mod.rs", "/w/c.txt"] {
        view.select(PathBuf::from(path));
        view.load_selection(None);
        settle(&mut view, &machine);
        view.pin_tab(Path::new(path));
    }
    (view, machine)
}

fn tabs_drawn(view: &CodeView) -> Vec<(String, String, bool)> {
    render::view(view, space())
        .tabs
        .into_iter()
        .map(|tab| (tab.name, tab.detail, tab.active))
        .collect()
}

/// Two tabs of one name say which directory each is in; a name of its
/// own needs no more.
#[test]
fn only_tabs_sharing_a_name_say_their_directory() {
    let (view, _machine) = three_kept_tabs();
    assert_eq!(
        tabs_drawn(&view),
        [
            ("mod.rs".to_owned(), "a".to_owned(), false),
            ("mod.rs".to_owned(), "b".to_owned(), false),
            ("c.txt".to_owned(), String::new(), true),
        ]
    );
}

/// The tab keys step to the tab beside the one on show, round the ends.
#[test]
fn the_tab_keys_step_round_the_ends() {
    let (mut view, machine) = three_kept_tabs();
    let on_show = |view: &CodeView| view.open.as_ref().map(|open| open.path.clone());
    press(&mut view, Command::NextTab);
    settle(&mut view, &machine);
    assert_eq!(on_show(&view), Some(PathBuf::from("/w/a/mod.rs")));
    press(&mut view, Command::PreviousTab);
    settle(&mut view, &machine);
    assert_eq!(on_show(&view), Some(PathBuf::from("/w/c.txt")));
    press(&mut view, Command::PreviousTab);
    settle(&mut view, &machine);
    assert_eq!(on_show(&view), Some(PathBuf::from("/w/b/mod.rs")));
}

/// Tabs are a file's: the map draws none and offers no way to close one,
/// and with no tab nothing offers to close one either.
#[test]
fn tabs_stand_only_beside_a_file() {
    let (mut view, _machine) = three_kept_tabs();
    view.absorb_measure(measured());
    press(&mut view, Command::ToggleMap);
    let drawn = render::view(&view, space());
    assert!(drawn.tabs.is_empty());
    assert!(!drawn.footer.contains(&Command::CloseTab));

    let empty = files_at("/w");
    assert!(
        !render::view(&empty, space())
            .footer
            .contains(&Command::CloseTab)
    );
}

/// A file deleted takes its own tab and nothing else's.
#[test]
fn a_deleted_file_takes_only_its_own_tab_and_unsaved_work() {
    let (mut view, machine) = three_kept_tabs();
    view.select(PathBuf::from("/w/a/mod.rs"));
    view.load_selection(None);
    settle(&mut view, &machine);
    press(&mut view, Command::Edit);
    type_text(&mut view, "x");
    press(&mut view, Command::Close);
    view.select(PathBuf::from("/w/c.txt"));
    view.load_selection(None);
    settle(&mut view, &machine);
    view.absorb(FileAnswer::Deleted {
        path: PathBuf::from("/w/b/mod.rs"),
        outcome: Ok(()),
    });
    let names: Vec<String> = tabs_drawn(&view)
        .into_iter()
        .map(|(name, detail, _)| format!("{detail}/{name}"))
        .collect();
    assert_eq!(names, ["/mod.rs", "/c.txt"]);
    assert!(
        view.is_unsaved(Path::new("/w/a/mod.rs")),
        "another file's unsaved work stays"
    );
}

/// An unedited file renamed is read again under its new name.
#[test]
fn an_unedited_file_renamed_is_read_again_under_its_new_name() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "a\n");
    let mut view = reading(&machine, "/w/a.txt");
    view.absorb(FileAnswer::Renamed {
        from: PathBuf::from("/w/a.txt"),
        to: PathBuf::from("/w/z.txt"),
        outcome: Ok(()),
    });
    assert_eq!(view.selected.as_deref(), Some(Path::new("/w/z.txt")));
    assert!(
        requests(&mut view).contains(&FileRequest::Read(PathBuf::from("/w/z.txt"))),
        "read again"
    );
}

/// Saving a file other than the editor settings leaves the tree's
/// exclusions as they were read.
#[test]
fn saving_any_other_file_does_not_read_the_exclusions_again() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "a\n");
    let mut view = reading(&machine, "/w/a.txt");
    view.absorb(FileAnswer::Saved {
        path: PathBuf::from("/w/a.txt"),
        outcome: Ok(()),
    });
    assert!(
        !requests(&mut view)
            .iter()
            .any(|request| matches!(request, FileRequest::Exclusions(_)))
    );
}

/// The checkout itself unreadable is a broken surface; a directory in it
/// unreadable folds shut and says why, the tree still standing.
#[test]
fn only_an_unreadable_checkout_breaks_the_surface() {
    let (mut view, _machine) = tree_fixture();
    view.absorb(FileAnswer::Listed {
        path: PathBuf::from("/w/src"),
        entries: Err("denied".to_owned()),
        chain: Vec::new(),
    });
    assert!(view.error.is_none());
    assert!(!view.files.expanded.contains(Path::new("/w/src")));
    assert_eq!(
        view.notice.as_ref().map(|notice| notice.text.as_str()),
        Some("denied")
    );

    let mut view = files_at("/w");
    view.absorb(FileAnswer::Listed {
        path: PathBuf::from("/w"),
        entries: Err("gone".to_owned()),
        chain: Vec::new(),
    });
    assert_eq!(view.error.as_deref(), Some("gone"));
}

/// A place left on a file reads it again; one left on a directory reads
/// nothing.
#[test]
fn a_place_resumed_reads_a_file_and_not_a_directory() {
    let root = Path::new("/w");
    let mut on_file =
        files_at("/w").resuming(CodePlace::at(root, Path::new("/w/src/main.rs"), false));
    assert!(requests(&mut on_file).contains(&FileRequest::Read(PathBuf::from("/w/src/main.rs"))));
    let mut on_directory = files_at("/w").resuming(CodePlace::at(root, Path::new("/w/src"), true));
    assert!(
        !requests(&mut on_directory)
            .iter()
            .any(|request| matches!(request, FileRequest::Read(_)))
    );
}

#[test]
fn the_caption_names_the_branch_the_checkout_is_on() {
    let mut view = files_at("/w");
    view.set_branch("feature/naming".to_owned());
    let caption: String = render::view(&view, space())
        .caption
        .iter()
        .map(|span| span.text.as_str())
        .collect();
    assert!(caption.contains("feature/naming"), "{caption}");
}

#[test]
fn the_surface_waits_while_a_request_is_out() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "a\n");
    let mut view = files_at("/w");
    assert!(view.waiting());
    settle(&mut view, &machine);
    assert!(!view.waiting());
}

/// Switching a document between its source and its preview keeps the
/// line the reader was on.
#[test]
fn a_document_switched_between_its_modes_keeps_the_readers_line() {
    let machine = long_document();
    let mut view = reading(&machine, "/w/long.md");
    press(&mut view, Command::TogglePreview);
    if view.showing() == ContentMode::Preview {
        press(&mut view, Command::TogglePreview);
    }
    assert_eq!(view.showing(), ContentMode::Contents);
    view.open.as_mut().unwrap().caret = Caret { line: 9, column: 0 };
    press(&mut view, Command::TogglePreview);
    assert_eq!(view.open.as_ref().unwrap().caret.line, 9);
    press(&mut view, Command::TogglePreview);
    assert_eq!(view.open.as_ref().unwrap().caret.line, 9);
}

/// A file read whole has all of its colour already: nothing more is
/// asked, nor for one still being read.
#[test]
fn colour_is_asked_only_for_a_file_read_in_part() {
    let machine = FakeMachine::default().with_file("/w/a.rs", "fn a() {}\n");
    let mut view = reading(&machine, "/w/a.rs");
    assert!(!view.open.as_ref().unwrap().partial);
    view.colour_the_rest();
    assert!(view.take_request().is_none());
    let open = view.open.as_mut().unwrap();
    open.partial = true;
    open.loading = true;
    view.colour_the_rest();
    assert!(view.take_request().is_none(), "still being read");
}

/// The way down stops on the tree's last row.
#[test]
fn the_way_down_stops_on_the_last_row() {
    let (mut view, _machine) = tree_fixture();
    view.select(PathBuf::from("/w/README.md"));
    view.focus = Focus::Navigator;
    press(&mut view, Command::SelectNext);
    assert_eq!(view.selected.as_deref(), Some(Path::new("/w/README.md")));
    press(&mut view, Command::SelectPrevious);
    assert_eq!(view.selected.as_deref(), Some(Path::new("/w/src/main.rs")));
}

/// Left and right fold and open the tree only while the tree has the
/// keys; enter on the content does not reach it either.
#[test]
fn the_tree_folds_only_while_it_has_the_keys() {
    let (mut view, _machine) = tree_fixture();
    let src = Path::new("/w/src");
    view.focus = Focus::Content;
    press(&mut view, Command::Collapse);
    assert_eq!(view.selected.as_deref(), Some(Path::new("/w/src/main.rs")));
    view.select(src.to_path_buf());
    view.focus = Focus::Content;
    press(&mut view, Command::Activate);
    assert!(view.files.expanded.contains(src), "enter on the content");
    view.focus = Focus::Navigator;
    press(&mut view, Command::Collapse);
    assert!(!view.files.expanded.contains(src));
    view.focus = Focus::Content;
    press(&mut view, Command::Expand);
    assert!(!view.files.expanded.contains(src), "right on the content");
}

/// Left on a folded directory steps out to the one holding it.
#[test]
fn left_on_a_folded_directory_steps_out_to_its_parent() {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_directory("/w/src/inner")
        .with_file("/w/src/inner/x.rs", "x\n")
        .with_file("/w/src/main.rs", "m\n")
        .with_file("/w/README.md", "r\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    view.select(PathBuf::from("/w/src"));
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    view.select(PathBuf::from("/w/src/inner"));
    view.focus = Focus::Navigator;
    press(&mut view, Command::Collapse);
    assert_eq!(view.selected.as_deref(), Some(Path::new("/w/src")));
}

/// A click on a directory's disclosure folds it and selects it.
#[test]
fn a_click_on_a_disclosure_folds_its_directory() {
    let (mut view, _machine) = tree_fixture();
    handle_mouse(&mut view, Some(ViewHit::ToggleGroup(0)), space());
    assert!(!view.files.expanded.contains(Path::new("/w/src")));
    assert_eq!(view.selected.as_deref(), Some(Path::new("/w/src")));
    assert!(matches!(
        handle_mouse(&mut view, Some(ViewHit::Close), space()),
        CodeOutcome::Close
    ));
}

/// The page keys move what is read by a screen.
#[test]
fn the_page_keys_move_a_file_being_read_by_a_screen() {
    let machine = long_document();
    let mut view = reading(&machine, "/w/long.md");
    view.focus = Focus::Content;
    press(&mut view, Command::ScrollPageDown);
    assert_eq!(view.scroll, usize::from(space().height));
    press(&mut view, Command::ScrollPageUp);
    assert_eq!(view.scroll, 0);
}

/// Only a document has a preview to toggle to.
#[test]
fn a_file_that_is_no_document_has_no_preview_to_toggle_to() {
    let machine = FakeMachine::default().with_file("/w/a.rs", "fn a() {}\n");
    let mut view = reading(&machine, "/w/a.rs");
    press(&mut view, Command::TogglePreview);
    assert_eq!(view.showing(), ContentMode::Contents);
}

fn searched_fog() -> (CodeView, FakeMachine) {
    let machine = FakeMachine::default().with_file("/w/a.txt", "fog\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    press(&mut view, Command::Find);
    type_text(&mut view, "fog");
    settle(&mut view, &machine);
    (view, machine)
}

fn found_collapsed(view: &CodeView) -> bool {
    navigator_of_tree(view)
        .rows
        .iter()
        .find_map(|row| match row {
            NavigatorRow::Found { collapsed, .. } => Some(*collapsed),
            _ => None,
        })
        .expect("a file found")
}

/// Left folds the file the search's cursor is in; right does not fold it.
#[test]
fn left_folds_the_searched_file_the_cursor_is_in() {
    let (mut view, _machine) = searched_fog();
    press(&mut view, Command::SelectNext);
    view.focus = Focus::Navigator;
    press(&mut view, Command::Expand);
    assert!(!found_collapsed(&view));
    press(&mut view, Command::Collapse);
    assert!(found_collapsed(&view));
}

/// A search's list is lines, not files: delete asks about nothing.
#[test]
fn delete_on_a_search_asks_about_nothing() {
    let (mut view, _machine) = searched_fog();
    press(&mut view, Command::SelectNext);
    press(&mut view, Command::Delete);
    assert!(view.confirming_delete.is_none());
}

/// In the search's field backspace takes the last character away, and
/// tab hands the keys to the content.
#[test]
fn the_search_field_erases_and_hands_the_keys_on() {
    let (mut view, _machine) = searched_fog();
    press(&mut view, Command::EraseBack);
    assert_eq!(view.search.query, "fo");
    press(&mut view, Command::FocusNext);
    assert!(!view.typing());
    assert_eq!(view.focus, Focus::Content);
}

/// A click anywhere but the field takes the keys out of it; a click on
/// the field puts them back.
#[test]
fn a_click_off_the_field_takes_the_keys_out_of_it() {
    let (mut view, _machine) = searched_fog();
    assert!(view.typing());
    handle_mouse(&mut view, Some(ViewHit::SelectTab(99)), space());
    assert!(!view.typing());
    handle_mouse(&mut view, Some(ViewHit::FocusField), space());
    assert!(view.typing());
}

/// A line opened from a search or from another surface stands with
/// `SEARCH_CONTEXT` lines of what comes before it above it.
#[test]
fn a_line_gone_to_stands_below_a_little_of_what_comes_before() {
    let machine = long_document();
    let mut view = files_at("/w");
    search_opened_far_down(&mut view, &machine);
    let fog = 301;
    assert_eq!(view.scroll, fog - 1 - SEARCH_CONTEXT);

    let mut view = reading(&machine, "/w/long.md");
    view.go_to_line(100);
    assert_eq!(view.scroll, 100 - 1 - SEARCH_CONTEXT);
}

/// The caret moved above the screen brings the screen up to it.
#[test]
fn the_caret_moved_above_the_screen_brings_it_up() {
    let machine = long_document();
    let mut view = editing(&machine, "/w/long.md");
    view.open.as_mut().unwrap().caret = Caret {
        line: 10,
        column: 0,
    };
    view.scroll = 10;
    press(&mut view, Command::SelectPrevious);
    assert_eq!(view.scroll, 9);
}

/// Enter splits the line at the caret and delete takes the character
/// after it.
#[test]
fn enter_splits_the_line_and_delete_takes_the_next_character() {
    let machine = FakeMachine::default().with_file("/w/a.txt", "abc\n");
    let mut view = editing(&machine, "/w/a.txt");
    view.open.as_mut().unwrap().caret = Caret { line: 0, column: 0 };
    press(&mut view, Command::EraseForward);
    press(&mut view, Command::CaretRight);
    press(&mut view, Command::Newline);
    assert_eq!(buffer(&view), "b\nc\n");
}

/// A directory folded again before its listing lands stays folded, and
/// the selection stays on its row rather than following a chain nobody
/// opened.
#[test]
fn a_directory_folded_before_its_listing_lands_stays_folded() {
    let machine = FakeMachine::default()
        .with_directory("/w/src")
        .with_directory("/w/src/main")
        .with_directory("/w/src/main/java")
        .with_file("/w/src/main/java/App.java", "class App {}\n")
        .with_file("/w/README.md", "# hi\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    view.focus = Focus::Navigator;
    assert_eq!(view.selected.as_deref(), Some(Path::new("/w/src")));
    press(&mut view, Command::Activate);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    assert_eq!(view.selected.as_deref(), Some(Path::new("/w/src")));
    assert!(!view.files.expanded.contains(Path::new("/w/src/main")));
}

/// Esc on the delete question cancels it and says so.
#[test]
fn esc_on_the_delete_question_cancels_it() {
    let (mut view, _machine) = tree_fixture();
    view.focus = Focus::Navigator;
    press(&mut view, Command::Delete);
    assert!(view.confirming_delete.is_some());
    press(&mut view, Command::Close);
    assert!(view.confirming_delete.is_none());
    assert!(view.take_request().is_none(), "nothing deleted");
    assert_eq!(
        view.notice.as_ref().map(|notice| notice.text.as_str()),
        Some("delete cancelled")
    );
}

/// Up in the menu steps the highlight back and leaves the menu open.
#[test]
fn the_rows_menu_highlight_steps_back_and_stays_open() {
    let (mut view, _machine) = tree_fixture();
    press(&mut view, Command::OpenMenu);
    press(&mut view, Command::SelectNext);
    press(&mut view, Command::SelectNext);
    press(&mut view, Command::SelectPrevious);
    assert_eq!(menu_of(&view).map(|(.., highlighted)| highlighted), Some(1));
    assert_eq!(
        press(&mut view, Command::Activate),
        CodeOutcome::Copy(spelled(Path::new("src").join("main.rs")))
    );
}

/// A click on an entry picks it; the pointer past the last entry lights
/// nothing.
#[test]
fn a_click_on_a_menu_entry_picks_it_and_past_the_last_lights_nothing() {
    let (mut view, _machine) = tree_fixture();
    press(&mut view, Command::OpenMenu);
    let entries = menu_of(&view).expect("open").1.len();
    assert!(!handle_hover(&mut view, Some(ViewHit::MenuEntry(entries))));
    assert_eq!(menu_of(&view).map(|(.., highlighted)| highlighted), Some(0));
    assert_eq!(
        handle_mouse(&mut view, Some(ViewHit::MenuEntry(1)), space()),
        CodeOutcome::Copy(spelled(Path::new("src").join("main.rs")))
    );
    assert!(menu_of(&view).is_none());
}

/// The rename dialog's buttons answer it: one renames what was typed, the
/// other leaves it; a click anywhere else does neither.
#[test]
fn the_rename_dialogs_buttons_rename_or_leave() {
    let machine = FakeMachine::default().with_file("/w/main.rs", "\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    view.select(PathBuf::from("/w/main.rs"));

    pick_from_menu(&mut view, 2);
    type_text(&mut view, "x");
    handle_mouse(&mut view, Some(ViewHit::SelectItem(0)), space());
    assert!(view.typing(), "still open");
    handle_mouse(&mut view, Some(ViewHit::Answer(false)), space());
    assert!(!view.typing());
    assert!(view.peek_request().is_none());

    pick_from_menu(&mut view, 2);
    type_text(&mut view, "x");
    handle_mouse(&mut view, Some(ViewHit::Answer(true)), space());
    assert!(!view.typing());
    assert_eq!(
        view.peek_request(),
        Some(&FileRequest::Rename {
            root: PathBuf::from("/w"),
            from: PathBuf::from("/w/main.rs"),
            to: PathBuf::from("/w/main.rsx"),
        })
    );
}

/// No name at all, and the names a directory already answers to, are
/// refused where they are typed.
#[test]
fn a_rename_refuses_no_name_and_the_directorys_own_names() {
    let machine = FakeMachine::default().with_file("/w/a", "\n");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    view.select(PathBuf::from("/w/a"));

    for typed in ["", ".", ".."] {
        pick_from_menu(&mut view, 2);
        press(&mut view, Command::EraseBack);
        type_text(&mut view, typed);
        press(&mut view, Command::Newline);
        assert!(view.typing(), "{typed:?} leaves the dialog open");
        assert_eq!(
            view.notice.as_ref().map(|notice| notice.role),
            Some(Role::Warning)
        );
        assert!(view.peek_request().is_none(), "{typed:?}");
        press(&mut view, Command::Close);
    }
}

/// Editor settings with no `settings.json` among them are no exclusion
/// and no failure: the tree shows everything and says nothing.
#[test]
fn editor_settings_without_the_settings_file_hide_nothing_quietly() {
    let machine = FakeMachine::default()
        .with_directory("/w/.vscode")
        .with_file("/w/.vscode/extensions.json", "{}")
        .with_directory("/w/node_modules");
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    assert_eq!(item_names_of_tree(&view), [".vscode", "node_modules"]);
    assert!(view.notice.is_none(), "{:?}", view.notice);
}

/// A chain of only children with no bottom — what a link naming its own
/// directory looks like — is read thirty-two directories down and no
/// further.
#[test]
fn a_chain_with_no_bottom_is_read_only_so_far_down() {
    let mut machine = FakeMachine::default().with_file("/w/README.md", "# hi\n");
    let mut path = String::from("/w/top");
    machine = machine.with_directory(&path);
    for _ in 0..40 {
        path.push_str("/a");
        machine = machine.with_directory(&path);
    }
    let mut view = files_at("/w");
    settle(&mut view, &machine);
    view.select(PathBuf::from("/w/top"));
    press(&mut view, Command::Activate);
    let request = view.take_request().expect("the opened directory is read");
    view.absorb(fulfill(&machine, request));
    let below_top = view
        .files
        .listings
        .keys()
        .filter(|listed| listed.starts_with("/w/top/a"))
        .count();
    assert_eq!(below_top, 32);
}

/// The ASCII rendering of the map draws with ASCII alone, for a terminal
/// whose font has no box-drawing glyphs.
#[test]
fn the_ascii_map_is_drawn_in_ascii_alone() {
    let mut view = on_the_map();
    view.map_showing = MapShowing::Ascii;
    let Content::Lines { lines, .. } = render::view(&view, space()).content else {
        panic!("the map is lines");
    };
    let drawn: String = lines
        .iter()
        .flat_map(|line| line.spans.iter().map(|span| span.text.as_str()))
        .collect();
    assert!(!drawn.trim().is_empty());
    assert!(drawn.is_ascii(), "{drawn}");
}

/// The trail stands on the directory the map is in: its last step.
#[test]
fn the_maps_trail_stands_on_its_last_step() {
    let current = |view: &CodeView| -> Vec<bool> {
        render::view(view, space())
            .trail
            .into_iter()
            .map(|step| step.current)
            .collect()
    };
    let mut view = on_the_map();
    assert_eq!(current(&view), [true]);
    click_tile(&mut view, "src");
    press(&mut view, Command::Activate);
    assert_eq!(current(&view), [false, true]);
}

/// The footer names what each state answers: nothing over a question,
/// which names its own keys; a file's actions on a file, a directory's
/// on a directory; and the map's own way through.
#[test]
fn the_footer_names_what_the_surface_answers_now() {
    let footer = |view: &CodeView| render::view(view, space()).footer;
    let (mut view, _machine) = tree_fixture();
    let on_a_file = footer(&view);
    for command in [
        Command::SelectNext,
        Command::Collapse,
        Command::Expand,
        Command::OpenMenu,
        Command::Edit,
        Command::Delete,
        Command::Find,
        Command::ToggleMap,
        Command::Close,
    ] {
        assert!(on_a_file.contains(&command), "{command:?} in {on_a_file:?}");
    }

    view.select(PathBuf::from("/w/src"));
    let on_a_directory = footer(&view);
    assert!(on_a_directory.contains(&Command::OpenMenu));
    assert!(on_a_directory.contains(&Command::Delete));
    assert!(
        !on_a_directory.contains(&Command::Edit),
        "{on_a_directory:?}"
    );

    press(&mut view, Command::Delete);
    assert!(view.confirming_delete.is_some());
    assert_eq!(footer(&view), [], "the question names its own keys");
    press(&mut view, Command::Close);

    view.select(PathBuf::from("/w/README.md"));
    pick_from_menu(&mut view, 2);
    assert!(view.renaming.is_some());
    assert_eq!(footer(&view), []);
    press(&mut view, Command::Close);

    let machine = FakeMachine::default().with_directory("/w");
    let mut empty = files_at("/w");
    settle(&mut empty, &machine);
    assert_eq!(empty.selected, None);
    let on_nothing = footer(&empty);
    assert!(!on_nothing.contains(&Command::OpenMenu), "{on_nothing:?}");
    assert!(!on_nothing.contains(&Command::Delete));

    let map = on_the_map();
    assert_eq!(
        footer(&map),
        [
            Command::SelectNext,
            Command::Activate,
            Command::ToggleMap,
            Command::Close
        ]
    );
}

/// Beside a search the list's own keys are a search's: no folding, no
/// row menu, and no second search to start.
#[test]
fn beside_a_search_the_footer_offers_no_tree_keys() {
    let (mut view, _machine) = searched_fog();
    press(&mut view, Command::FocusNext);
    assert!(!view.typing(), "the keys are out of the field");
    let footer = render::view(&view, space()).footer;
    for command in [
        Command::Collapse,
        Command::OpenMenu,
        Command::Edit,
        Command::Find,
    ] {
        assert!(!footer.contains(&command), "{command:?} in {footer:?}");
    }
}

/// The tree's badge counts its files, not its directories.
#[test]
fn the_trees_badge_counts_its_files() {
    let (view, _machine) = tree_fixture();
    assert_eq!(navigator_of_tree(&view).badge, "2");
}

/// The search's list is lit while it has the keys.
#[test]
fn the_search_list_is_focused_while_it_has_the_keys() {
    let (mut view, _machine) = searched_fog();
    view.focus = Focus::Navigator;
    assert!(navigator_of_tree(&view).focused);
    view.focus = Focus::Content;
    assert!(!navigator_of_tree(&view).focused);
}

/// A file opened from a search has what was searched for set apart in
/// it; the same file read from the tree does not.
#[test]
fn a_file_beside_its_search_sets_the_matches_apart() {
    let grounds = |view: &CodeView| -> Vec<bool> {
        let Content::Lines { lines, .. } = render::view(view, space()).content else {
            panic!("a file's lines");
        };
        lines[0]
            .spans
            .iter()
            .map(|span| span.ground.is_some())
            .collect()
    };
    let (mut view, machine) = searched_fog();
    press(&mut view, Command::SelectNext);
    press(&mut view, Command::Activate);
    settle(&mut view, &machine);
    assert!(grounds(&view).contains(&true), "{:?}", grounds(&view));

    let mut read = reading(&machine, "/w/a.txt");
    read.search.query = "fog".to_owned();
    assert!(!grounds(&read).contains(&true));
}

/// The caret is drawn only while the file is being typed into.
#[test]
fn the_caret_is_drawn_only_while_editing() {
    let caret = |view: &CodeView| match render::view(view, space()).content {
        Content::Lines { caret, .. } => caret,
        other => panic!("a file's lines: {other:?}"),
    };
    let machine = FakeMachine::default().with_file("/w/a.txt", "one\n");
    assert_eq!(caret(&reading(&machine, "/w/a.txt")), None);
    assert!(caret(&editing(&machine, "/w/a.txt")).is_some());
}

/// A directory's row says whether it is open or folded.
#[test]
fn a_directory_row_says_whether_it_is_open() {
    let (mut view, _machine) = tree_fixture();
    let collapsed = |view: &CodeView| {
        navigator_of_tree(view)
            .rows
            .iter()
            .find_map(|row| match row {
                NavigatorRow::Group { collapsed, .. } => Some(*collapsed),
                _ => None,
            })
    };
    assert_eq!(collapsed(&view), Some(false), "src is open");
    view.select(PathBuf::from("/w/src"));
    press(&mut view, Command::Collapse);
    assert_eq!(collapsed(&view), Some(true));
}

/// Two parts, so the one before is the other one.
#[test]
fn going_back_a_part_is_going_to_the_other() {
    let (mut view, _) = tree_fixture();
    let opened = view.focus;
    press(&mut view, Command::FocusNext);
    let other = view.focus;
    assert_ne!(other, opened);
    for part in [opened, other] {
        press(&mut view, Command::FocusPrevious);
        assert_eq!(view.focus, part);
    }
}
