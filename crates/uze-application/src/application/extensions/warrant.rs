//! Whether an MCP server may run for an extension, and from what: the one
//! answer a call and the workspace's review of its servers both go by.

use std::borrow::Borrow;
use std::path::Path;

use uze_contract::{Grant, Identity, Manifest};
use uze_core::UzeHome;
use uze_core::store::{PackageId, StoredPackage, UzeStore};
use uze_workspace::extensions::consent;

use super::compiled::ExtensionLoad;
use super::consent::consent_key;
use super::place::JudgedIn;
use super::{ExtensionState, InstalledExtension};
use crate::application::services::Extensions;

/// What a server was started from: a package, by the digest the Store
/// recorded of its bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct ServedFrom {
    package: PackageId,
    content: String,
}

/// What a server started now would be started from.
pub(super) struct Served {
    pub package: StoredPackage,
    pub from: ServedFrom,
}

/// Whether an extension may call a server, as the machine says now.
pub(super) enum Warrant {
    Given(Box<Served>),
    /// Whether the extension is switched off cannot be read, and why: a
    /// server it calls already may go on, and none starts.
    Undecided(Box<Served>, String),
    /// The operator took it away, or the extension stopped asking for it.
    Withdrawn,
    /// Something it rests on is not there or cannot be read, and why. An
    /// update takes a plugin away before it puts it back, and a file being
    /// saved does not compile, so this alone withdraws nothing.
    Unseen(String),
}

/// What a warrant says of a server already running.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Verdict {
    Keep,
    /// It is not what a call would start now.
    Outdated,
    Withdrawn,
    Unseen,
}

impl Warrant {
    /// What this says of a server started from `from`.
    pub(super) fn verdict(&self, from: &ServedFrom) -> Verdict {
        match self {
            Self::Given(served) | Self::Undecided(served, _) => {
                if served.from == *from {
                    Verdict::Keep
                } else {
                    Verdict::Outdated
                }
            }
            Self::Withdrawn => Verdict::Withdrawn,
            Self::Unseen(_) => Verdict::Unseen,
        }
    }
}

/// `found`, compiled, or why nothing can be said of it.
pub(super) fn read(
    extensions: &Extensions<'_>,
    identity: &Identity,
    found: Option<&InstalledExtension>,
) -> Result<ExtensionLoad, String> {
    let found = found.ok_or_else(|| format!("no installed plugin carries {identity}"))?;
    extensions
        .load(found)
        .map_err(|_| format!("{identity} does not compile"))
}

/// Whether `identity`, which `load` reads, may call `tool` of `server`, or
/// any tool of it, where it was judged. What the operator recorded is read
/// first, so nothing missing can stand in for an answer they gave.
pub(super) fn warrant<L: Borrow<ExtensionLoad>>(
    extensions: &Extensions<'_>,
    load: impl FnOnce() -> Result<L, String>,
    identity: &Identity,
    server: &str,
    tool: Option<&str>,
    judged_in: &JudgedIn,
) -> Warrant {
    let home = &extensions.0.home;
    let key = consent_key(identity);
    let calls = |grant: &Grant| {
        grant
            .mcp_tool()
            .is_some_and(|(of, named)| of == server && tool.is_none_or(|tool| tool == named))
    };
    let accepted = consent::consent(home, &key).is_some_and(|recorded| {
        judged_in.holds(|project| recorded.enabled_in(project))
            && recorded
                .accepted_grants
                .iter()
                .filter_map(|name| Grant::parse(name))
                .any(|grant| calls(&grant))
    });
    let switches = extensions.disabled();
    let switched_off = switches.as_ref().is_ok_and(|off| off.contains(&key));
    if !accepted || switched_off {
        return Warrant::Withdrawn;
    }
    let load = match load() {
        Ok(load) => load,
        Err(why) => return Warrant::Unseen(why),
    };
    let load = load.borrow();
    let manifest = &load.compiled.manifest;
    if !manifest.wants.iter().any(calls) {
        return Warrant::Withdrawn;
    }
    let judged = |project: &Path| extensions.judged(load, project);
    for project in std::iter::once(&judged_in.place).chain(&judged_in.lender) {
        match judged(project) {
            Ok(ExtensionState::Enabled) => {}
            Ok(_) => return Warrant::Withdrawn,
            Err(error) => return Warrant::Unseen(error.to_string()),
        }
    }
    match (served_by(home, identity, manifest, server), switches) {
        (Err(why), _) => Warrant::Unseen(why),
        (Ok(served), Ok(_)) => Warrant::Given(Box::new(served)),
        (Ok(served), Err(error)) => Warrant::Undecided(Box::new(served), error.to_string()),
    }
}

/// The installed package that delivers `server` to `identity`: the plugin
/// an `mcp` node names, or the extension's own.
pub(super) fn served_by(
    home: &UzeHome,
    identity: &Identity,
    manifest: &Manifest,
    server: &str,
) -> Result<Served, String> {
    let named = manifest
        .mcp
        .iter()
        .find(|decl| decl.server == server)
        .and_then(|decl| decl.plugin.as_deref());
    let (plugin, marketplace) = match named {
        Some(named) => named
            .split_once('@')
            .ok_or_else(|| format!("`{named}` is not a plugin as `<plugin>@<marketplace>`"))?,
        None => (identity.plugin.as_str(), identity.marketplace.as_str()),
    };
    let id = PackageId::from_marketplace_plugin(marketplace, plugin, &home.plugins_dir())
        .map_err(|error| error.to_string())?;
    let store = UzeStore::new(home.clone());
    let package = store
        .package(&id)
        .map_err(|_| format!("{plugin}@{marketplace} is not installed"))?;
    let content = match store.recorded_digest(&id) {
        Ok(Some(recorded)) => Ok(recorded),
        Ok(None) => store.digest(&package),
        Err(error) => Err(error),
    }
    .map_err(|error| format!("{plugin}@{marketplace} cannot be read: {error}"))?;
    Ok(Served {
        package,
        from: ServedFrom {
            package: id,
            content,
        },
    })
}
