//! `needs "std@cardinal"`: a plugin the extension relies on. Named and
//! never installed for it, with no version and nothing followed from it.

use kdl::KdlNode;

use super::string_arg;
use crate::capability::extension::document::{Place, Report, entries, refuse_extra};

pub(super) fn decode(node: &KdlNode, report: &mut Report<'_>) -> Option<String> {
    let parts = entries(node, report);
    refuse_extra(node, &parts, 1, &[], false, report);
    let written = string_arg(node, parts.args.first().copied(), report)?;
    plugin(written, node.offset(), report)
}

/// `written` when it names a plugin, reported at `at` when it does not.
pub(super) fn plugin(written: String, at: usize, report: &mut Report<'_>) -> Option<String> {
    if uze_contract::is_plugin_reference(&written) {
        return Some(written);
    }
    report.at(
        at,
        format!("`{written}` is not a plugin as `<plugin>@<marketplace>`"),
        Some("write it as `uze` lists it, such as `std@cardinal`".to_owned()),
    );
    None
}
