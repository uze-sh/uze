//! A YAML document as a tree that knows where each value is, so a refusal
//! can name the line.

use std::{fmt, path::Path};

use noyalib::{Error, ErrorKind, ParserConfig, RequireIndent, Spanned, from_str_with_config};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, SeqAccess, Visitor},
};
use uze_core::{acquisition::git::redact, authored::inert_line};

use crate::DotsError;

pub(crate) type Placed = Spanned<Node>;

pub(crate) enum Node {
    /// A key with nothing after it.
    Empty,
    Text(String),
    /// A number or a boolean, which nothing in `dots.yaml` is.
    Unquoted,
    List(Vec<Placed>),
    Table(Vec<(String, Placed)>),
}

/// Reads `text`, refusing a key written twice and an alias, and stopping at
/// the parser's own bounds for a document nobody vouches for.
pub(crate) fn read(text: &str, path: &Path) -> Result<Placed, DotsError> {
    let config = ParserConfig::strict()
        .require_indent(RequireIndent::Unchecked)
        .max_alias_expansions(0);
    from_str_with_config(text, &config).map_err(|error| {
        let what = match (&error, error.kind()) {
            (Error::RepetitionLimitExceeded, _) => {
                "it uses a YAML alias (`*name`); write the value where it is used"
            }
            (_, ErrorKind::DuplicateKey) => "a key is written twice; keep one",
            _ => "it does not read as YAML",
        };
        DotsError::Malformed {
            path: path.to_path_buf(),
            line: error.location().map(|location| location.line()),
            reason: format!("{what} ({})", inert_line(&redact(&error.to_string()))),
        }
    })
}

/// The line `key` is on: at or above its value, which for a nested table or
/// list starts at its first entry. `inside` is where the table holding the
/// key starts.
pub(crate) fn line_of_key(text: &str, inside: usize, key: &str, value: &Placed) -> usize {
    let value_at = value.start.index();
    let before = text.get(inside..value_at).unwrap_or_default();
    let mut end = before.len();
    for line in before.split('\n').rev() {
        let start = end - line.len();
        if opens(line, key) {
            return line_at(text, inside + start);
        }
        end = start.saturating_sub(1);
    }
    line_at(text, value_at)
}

fn line_at(text: &str, index: usize) -> usize {
    text.as_bytes()[..index.min(text.len())]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}

fn opens(line: &str, key: &str) -> bool {
    ["", "\"", "'"].into_iter().any(|quote| {
        line.trim_start()
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_prefix(key))
            .and_then(|rest| rest.strip_prefix(quote))
            .map(str::trim_start)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
    })
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(NodeVisitor)
    }
}

struct NodeVisitor;

impl<'de> Visitor<'de> for NodeVisitor {
    type Value = Node;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("text, a list or a table, with no tag")
    }

    fn visit_none<E>(self) -> Result<Node, E> {
        Ok(Node::Empty)
    }

    fn visit_bool<E>(self, _: bool) -> Result<Node, E> {
        Ok(Node::Unquoted)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Node, E> {
        Ok(Node::Unquoted)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Node, E> {
        Ok(Node::Unquoted)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Node, E> {
        Ok(Node::Unquoted)
    }

    fn visit_str<E>(self, text: &str) -> Result<Node, E> {
        Ok(Node::Text(text.to_owned()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Node, A::Error> {
        let mut list = Vec::new();
        while let Some(item) = items.next_element()? {
            list.push(item);
        }
        Ok(Node::List(list))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Node, A::Error> {
        let mut table = Vec::new();
        while let Some(entry) = entries.next_entry()? {
            table.push(entry);
        }
        Ok(Node::Table(table))
    }
}
