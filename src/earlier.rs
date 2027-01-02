//! What the binary does only because an earlier release spelled something
//! differently (the `earlier-releases` rule).
//!
//! `uze workspace --resumed` and the hidden `uze terminal` are not declared
//! here: an older client that self-updated still speaks them to the binary
//! now on disk, so every later release keeps reading them.

use uze_application::earlier::{Earlier, Lasts};

/// A spelling that is gone: what is said of it, and what to type instead.
#[derive(Clone, Copy, Debug)]
pub struct Retired {
    pub said: &'static str,
    pub instead: &'static str,
}

pub const INSTRUCTIONS_FLAG: Retired = Retired {
    said: "`--instructions` is gone: a plugin's AGENTS.md is no longer delivered, and a plugin \
           speaks to every agent of a project that declares it through a rule with \
           `trigger: always_on`",
    instead: "uze agent plugin create <name> --market <name> --rules",
};

pub const EXTENSION_FLAG: Retired = Retired {
    said: "`--extension` is gone: a marketplace lists extensions apart from its plugins",
    instead: "uze agent extension create <id> --market <name>",
};

/// The commands that are gone, by the words that asked for each.
///
/// An alias would keep two spellings of one operation alive, which the
/// command-grammar spec refuses — but a removal that leaves no message
/// naming its replacement is a removal the next caller repeats wrong.
const COMMANDS: &[(&[&str], Retired)] = &[
    (
        &["plugin"],
        Retired {
            said: "`uze plugin` is gone: add, install, remove, update, inspect and status are \
                   root verbs, and `-m` states machine scope",
            instead: "uze --help",
        },
    ),
    (
        &["agent", "task"],
        Retired {
            said: "`uze agent task` is gone: the agent grammar speaks of work",
            instead: "uze agent work",
        },
    ),
    (
        &["agent", "plugin", "lsp"],
        Retired {
            said: "`uze agent plugin lsp` is gone: the language server is for extension files",
            instead: "uze agent extension lsp",
        },
    ),
    (
        &["theme"],
        Retired {
            said: "`uze theme` is gone: appearance is this machine's configuration",
            instead: "uze config theme",
        },
    ),
    (
        &["terminal", "attach"],
        Retired {
            said: "`uze terminal attach` is gone",
            instead: "uze workspace",
        },
    ),
    (
        &["terminal", "stop"],
        Retired {
            said: "`uze terminal stop` is gone",
            instead: "uze workspace stop",
        },
    ),
];

/// The retired command `argv` asks for. Matched on the prefix, so whatever
/// followed the words is answered the same way rather than reaching clap's
/// bare error — or, for a first word clap does not know, the shorthand's
/// "did you mean".
pub fn retired(argv: &[String]) -> Option<&'static Retired> {
    COMMANDS
        .iter()
        .find(|(words, _)| {
            argv.len() >= words.len()
                && words
                    .iter()
                    .zip(argv)
                    .all(|(word, given)| word.eq_ignore_ascii_case(given))
        })
        .map(|(_, retired)| retired)
}

/// The binary's entries.
pub fn earlier() -> Vec<Earlier> {
    // Each is refused whenever it is passed; nothing on a machine holds it.
    [
        "the retired --instructions flag of plugin scaffolding",
        "the retired --extension flag of plugin scaffolding",
        "the retired command spellings",
    ]
    .map(|name| Earlier {
        name,
        lasts: Lasts::Unbounded,
        spelled: &[],
        site: file!(),
    })
    .into()
}
