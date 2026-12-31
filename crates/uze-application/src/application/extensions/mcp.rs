//! The MCP servers extensions call, one live session per extension and
//! server (`extension-mcp` D3, D5, D7).
//!
//! A server is the one a harness is handed: the stdio launch the plugin's
//! `mcp.json` declares, read by `uze-integrations` as delivery reads it,
//! started with the operator's environment, unconfined, in the checkout of
//! the agent whose call started it, or, where it stands in none, in the
//! delivered copy of the plugin the server comes from.
//! It starts on the first call and stays for the next, its calls one at a
//! time; it is ended once idle for [`IDLE`], when a call times out or the
//! server stops answering, when what it was started from or for is gone
//! ([`McpSessions::review`]), and when the workspace closes. A server
//! UZE did not end itself sees its standard input close when UZE exits,
//! which ends a stdio server.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use uze_contract::{Grant, Identity, MCP_TIMEOUT, Manifest};
use uze_core::UzeHome;
use uze_core::machine::mcp::{McpEnd, McpError, McpLaunch, McpSession};
use uze_core::store::{PackageId, StoredPackage, UzeStore};
use uze_script::ReachError;
use uze_workspace::extensions::consent;

use super::consent::consent_key;
use super::place::JudgedIn;

/// How long a session waits for its next call before it is ended.
pub const IDLE: Duration = Duration::from_secs(300);

/// How often idle sessions are looked for.
const SWEEP: Duration = Duration::from_secs(30);

/// One extension's session with one server: absent until the first call,
/// and after one that left it unusable.
#[derive(Default)]
struct Live {
    session: Option<McpSession>,
    used: Option<Instant>,
}

/// What a session's server was started from: a package, by the digest of
/// its bytes in the Store.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct ServedFrom {
    package: PackageId,
    content: String,
}

/// What the server of a session runs for and from, and what ends it.
#[derive(Clone)]
struct Running {
    end: McpEnd,
    judged_in: JudgedIn,
    from: ServedFrom,
}

/// Where one extension's sessions with one server live, one at a time.
#[derive(Default)]
struct Slot {
    /// Held for as long as a call takes.
    live: Mutex<Live>,
    /// Told apart from `live` so a session can be judged, and ended, while
    /// a call of it is waiting.
    running: Mutex<Option<Running>>,
}

impl Slot {
    fn end_session(&self, live: &mut Live) {
        live.session = None;
        *lock(&self.running) = None;
    }

    /// Ends its session unless a call holds it.
    fn end_if_free(&self) {
        if let Ok(mut live) = self.live.try_lock() {
            self.end_session(&mut live);
        }
    }
}

type Key = (Identity, String);

#[derive(Default)]
struct Slots {
    by_key: HashMap<Key, Arc<Slot>>,
    /// Set once, as the workspace closes: nothing starts after it.
    closed: bool,
}

/// What becomes of a session, as [`McpSessions::review`] is told.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Verdict {
    Keep,
    /// Its server is not what a call would start now. A call waiting on it
    /// is left to finish; the next starts another.
    Outdated,
    /// Nothing may call it any more: ended, a call waiting on it included.
    Unwarranted,
}

/// Every session the runner holds.
pub(super) struct McpSessions {
    slots: Mutex<Slots>,
    sweeping: std::sync::Once,
}

impl Default for McpSessions {
    fn default() -> Self {
        Self {
            slots: Mutex::default(),
            sweeping: std::sync::Once::new(),
        }
    }
}

impl std::fmt::Debug for McpSessions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let slots = lock(&self.slots).by_key.len();
        f.debug_struct("McpSessions")
            .field("slots", &slots)
            .finish()
    }
}

/// What one call needs to find and start its server.
pub(super) struct Call<'a> {
    pub home: &'a UzeHome,
    pub identity: &'a Identity,
    pub manifest: &'a Manifest,
    /// Where the extension was judged for the answer that calls.
    pub judged_in: &'a JudgedIn,
    /// The root of the checkout the call is made from, when there is one:
    /// where a server this call starts runs.
    pub checkout: Option<&'a Path>,
}

impl McpSessions {
    /// Calls `tool` of `server` for the extension `call` names, starting
    /// the server when no session of it is live. What was accepted and what
    /// is installed are read on every call: an answer still running, or a
    /// resident one, outlives both.
    pub(super) fn call(
        self: &Arc<Self>,
        call: &Call<'_>,
        server: &str,
        tool: &str,
        arguments: &serde_json::Value,
    ) -> Result<serde_json::Value, ReachError> {
        self.sweep_idle_from_now_on();
        let within = call
            .manifest
            .mcp
            .iter()
            .find(|decl| decl.server == server)
            .and_then(|decl| decl.timeout)
            .unwrap_or(MCP_TIMEOUT);
        let slot = Arc::clone(
            lock(&self.slots)
                .by_key
                .entry((call.identity.clone(), server.to_owned()))
                .or_default(),
        );
        let mut live = lock(&slot.live);
        live.used = Some(Instant::now());
        let served = served_by(call.home, call.identity, call.manifest, server);
        let stands = lock(&slot.running).as_ref().is_some_and(|running| {
            served.as_ref().is_ok_and(|(_, from)| *from == running.from)
                && accepted(call, &running.judged_in, server, None)
        });
        if !stands {
            slot.end_session(&mut live);
        }
        if !accepted(call, call.judged_in, server, Some(tool)) {
            return Err(ReachError::new(format!(
                "mcp `{server}`: `{tool}` is no longer allowed here"
            )));
        }
        let (package, from) = served.map_err(ReachError::new)?;
        if live.session.is_none() {
            let launch = launch_of(call, &package, server).map_err(ReachError::new)?;
            let end = McpEnd::default();
            let running = Running {
                end: end.clone(),
                judged_in: call.judged_in.clone(),
                from,
            };
            if !self.admit(&slot, running) {
                return Err(ReachError::new(format!(
                    "mcp `{server}`: the workspace is closing"
                )));
            }
            match McpSession::start(&launch, within, end) {
                Ok(session) => live.session = Some(session),
                Err(error) => {
                    slot.end_session(&mut live);
                    return Err(said(server, &error));
                }
            }
        }
        let session = live.session.as_mut().expect("started above");
        let answered = session.call(tool, arguments.clone(), within);
        live.used = Some(Instant::now());
        answered.map_err(|error| {
            if !error.leaves_session() {
                slot.end_session(&mut live);
            }
            said(server, &error)
        })
    }

    /// Records what `slot` is about to run, unless the workspace is
    /// closing. Under the lock [`Self::close`] takes, so a server is either
    /// refused or there for it to end.
    fn admit(&self, slot: &Slot, running: Running) -> bool {
        let slots = lock(&self.slots);
        if slots.closed {
            return false;
        }
        *lock(&slot.running) = Some(running);
        true
    }

    /// Starts, once, the thread that ends sessions idle past [`IDLE`]. It
    /// holds the sessions weakly, so it ends with the runner.
    fn sweep_idle_from_now_on(self: &Arc<Self>) {
        self.sweeping.call_once(|| {
            let sessions: Weak<Self> = Arc::downgrade(self);
            thread::spawn(move || {
                loop {
                    thread::sleep(SWEEP);
                    let Some(sessions) = sessions.upgrade() else {
                        return;
                    };
                    sessions.end_idle(IDLE);
                }
            });
        });
    }

    /// Ends every session not called for `idle`; one in a call is busy and
    /// left alone.
    fn end_idle(&self, idle: Duration) {
        for (_, slot) in self.held() {
            if let Ok(mut live) = slot.live.try_lock()
                && live.used.is_some_and(|used| used.elapsed() >= idle)
            {
                slot.end_session(&mut live);
                live.used = None;
            }
        }
    }

    /// Whether any server runs or is starting.
    pub(super) fn any_running(&self) -> bool {
        self.held()
            .iter()
            .any(|(_, slot)| lock(&slot.running).is_some())
    }

    /// Asks `judge` of each session (whose it is, its server, where its
    /// extension was judged and what it was started from) and ends the ones
    /// it does not keep. Waits on processes to end, so never while drawing.
    pub(super) fn review(
        &self,
        judge: impl Fn(&Identity, &str, &JudgedIn, &ServedFrom) -> Verdict,
    ) {
        for ((identity, server), slot) in self.held() {
            let Some(running) = lock(&slot.running).clone() else {
                continue;
            };
            match judge(&identity, &server, &running.judged_in, &running.from) {
                Verdict::Keep => continue,
                Verdict::Outdated => {}
                Verdict::Unwarranted => running.end.end(),
            }
            slot.end_if_free();
        }
    }

    /// Ends every session, a call waiting on one included, and refuses to
    /// start another.
    pub(super) fn close(&self) {
        {
            let mut slots = lock(&self.slots);
            slots.closed = true;
            for slot in slots.by_key.values() {
                if let Some(running) = lock(&slot.running).as_ref() {
                    running.end.end();
                }
            }
        }
        for (_, slot) in self.held() {
            slot.end_if_free();
        }
    }

    fn held(&self) -> Vec<(Key, Arc<Slot>)> {
        lock(&self.slots)
            .by_key
            .iter()
            .map(|(key, slot)| (key.clone(), Arc::clone(slot)))
            .collect()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `error` as the script reads it, naming the server.
fn said(server: &str, error: &McpError) -> ReachError {
    ReachError::new(format!("mcp `{server}`: {error}"))
}

/// Whether the operator's record allows the caller `tool` of `server`, or
/// any tool of it, in `judged_in` now.
fn accepted(call: &Call<'_>, judged_in: &JudgedIn, server: &str, tool: Option<&str>) -> bool {
    consent::consent(call.home, &consent_key(call.identity)).is_some_and(|recorded| {
        judged_in.holds(|project| recorded.enabled_in(project))
            && recorded
                .accepted_grants
                .iter()
                .filter_map(|name| Grant::parse(name))
                .any(|grant| {
                    grant.mcp_tool().is_some_and(|(of, named)| {
                        of == server && tool.is_none_or(|tool| tool == named)
                    })
                })
    })
}

/// The installed package that delivers `server` to `identity`, the plugin
/// an `mcp` node names or the extension's own, and what a server started
/// from it now is started from.
pub(super) fn served_by(
    home: &UzeHome,
    identity: &Identity,
    manifest: &Manifest,
    server: &str,
) -> Result<(StoredPackage, ServedFrom), String> {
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
    let package = UzeStore::new(home.clone())
        .package(&id)
        .map_err(|_| format!("{plugin}@{marketplace} is not installed"))?;
    let content = uze_core::digest::tree_sha256(&package.root)
        .map_err(|error| format!("{plugin}@{marketplace} cannot be read: {error}"))?;
    Ok((
        package,
        ServedFrom {
            package: id,
            content,
        },
    ))
}

/// The launch of `server` from `package`, read as a harness is handed it.
fn launch_of(call: &Call<'_>, package: &StoredPackage, server: &str) -> Result<McpLaunch, String> {
    // `${PLUGIN_ROOT}` names the delivered copy, which a plugin no harness
    // was handed yet has not got.
    let delivered = uze_core::delivered_root::materialize(call.home, package)
        .map_err(|error| error.to_string())?;
    let (command, args) = uze_integrations::stdio_server_launch(package, server)?;
    Ok(McpLaunch {
        command,
        args,
        environment: std::env::vars_os()
            .filter_map(|(key, value)| Some((key.into_string().ok()?, value)))
            .collect(),
        cwd: call.checkout.unwrap_or(&delivered).to_path_buf(),
    })
}

/// The copies UZE's extension MCP launcher hands a server it starts
/// (`UzeHome::delivered_package_dir`), kept while their package is
/// installed and declares an MCP server (`mcp.json`); one is made again on
/// the next launch that needs it. And the copies an earlier release made
/// for every harness, kept while a receipt names one
/// (`earlier::collect_package_copies`). Collects under the mutation lock,
/// which keeps it from an install replacing the packages it judges by.
pub(crate) struct DeliveredPackages;

impl crate::application::Collectable for DeliveredPackages {
    fn name(&self) -> &'static str {
        "delivered packages"
    }

    fn roots(&self) -> &'static [&'static str] {
        &[
            "delivered_package_dir",
            crate::application::earlier::PACKAGE_COPIES,
        ]
    }

    fn collect(&self, home: &UzeHome) -> crate::application::Collected {
        let entries: Vec<_> = std::fs::read_dir(home.delivered_packages_dir())
            .into_iter()
            .flatten()
            .flatten()
            .collect();
        if entries.is_empty() && !crate::application::earlier::holds_package_copies(home) {
            return crate::application::Collected::removed(self.name(), Vec::new());
        }
        let _mutation = match uze_core::persistence::MutationLock::acquire(home) {
            Ok(lock) => lock,
            Err(error) => {
                return crate::application::Collected::skipped(self.name(), error.to_string());
            }
        };
        // Nothing is judged from a registry or a ledger that cannot be read.
        let Ok(packages) = UzeStore::new(home.clone()).packages() else {
            return crate::application::Collected::skipped(
                self.name(),
                "the installed packages could not be read",
            );
        };
        let Ok(receipts) = uze_core::state::receipts(home, None) else {
            return crate::application::Collected::skipped(
                self.name(),
                "the delivery ledger could not be read",
            );
        };
        let named = serde_json::to_string(&receipts).unwrap_or_default();
        let servers: std::collections::BTreeSet<&str> = packages
            .iter()
            .filter(|package| package.root.join("mcp.json").is_file())
            .map(|package| package.id.as_str())
            .collect();
        let serves = |id: &str| servers.contains(id);
        let floor_release_may_run = uze_core::earlier::holds_uncarried_records(home);
        let mut removed =
            crate::application::earlier::collect_package_copies(home, &named, &|id| {
                floor_release_may_run && serves(id)
            });
        for entry in entries {
            if serves(&entry.file_name().to_string_lossy()) {
                continue;
            }
            let path = entry.path();
            let gone = if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
            if gone.is_ok() {
                removed.push(path);
            }
        }
        crate::application::Collected::removed(self.name(), removed)
    }
}

// The server it installs is a POSIX `sh` stand-in, which only a Unix runs.
#[cfg(all(test, unix))]
pub(super) use tests::{ended, tracker_installed, tracker_rewritten};

#[cfg(test)]
mod tests {
    use super::*;

    /// A stdio MCP server in POSIX `sh`: it answers `initialize`, a call of
    /// the tool `refuse` with a tool error, and every other `tools/call`
    /// with its own process id as JSON text, the tool `where` with the
    /// directory it runs in. The tool `hang` leaves its process id in the
    /// file `hung` there and answers once somebody writes the pipe `gate`.
    #[cfg(unix)]
    const SERVER: &str = r#"while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case "$line" in
    *'"initialize"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":"2025-06-18","capabilities":{}}}\n' "$id" ;;
    *'"refuse"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"isError":true,"content":[{"type":"text","text":"refused"}]}}\n' "$id" ;;
    *'"hang"'*) mkfifo gate; echo "$$" > hung.new && mv hung.new hung; cat gate > /dev/null
      printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"{\\"pid\\":%s}"}]}}\n' "$id" "$$" ;;
    *'"where"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"{\\"cwd\\":\\"%s\\"}"}]}}\n' "$id" "$(pwd -P)" ;;
    *'"tools/call"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"{\\"pid\\":%s}"}]}}\n' "$id" "$$" ;;
  esac
done
"#;

    // The server is the POSIX `sh` stand-in above.
    #[cfg(unix)]
    #[test]
    fn a_plugins_server_is_started_once_kept_between_calls_and_ended_when_idle() {
        let root = uze_testkit::temp::scratch("mcp-session");
        let home = UzeHome::at(root.join("home"));
        tracker_installed(&root, &home);
        let identity = timesheet_of("tracker");
        let manifest = manifest_naming(Vec::new());
        let judged_in = allowed(
            &home,
            &identity,
            &root,
            &["mcp:rtc/rtc_timesheet", "mcp:jira/search"],
        );
        let call = Call {
            home: &home,
            identity: &identity,
            manifest: &manifest,
            judged_in: &judged_in,
            checkout: Some(&root),
        };
        let sessions = Arc::new(McpSessions::default());
        let pid = |sessions: &Arc<McpSessions>| {
            sessions
                .call(
                    &call,
                    "rtc",
                    "rtc_timesheet",
                    &serde_json::json!({ "month": "2026-10" }),
                )
                .unwrap()["pid"]
                .as_u64()
                .unwrap()
        };
        let first = pid(&sessions);
        assert_eq!(pid(&sessions), first, "the second call reuses the server");
        sessions.end_idle(Duration::ZERO);
        assert_ne!(pid(&sessions), first, "an ended session starts again");

        let absent = sessions
            .call(&call, "jira", "search", &serde_json::json!({}))
            .unwrap_err();
        assert!(
            absent.to_string().contains("no MCP server `jira`"),
            "{absent:?}"
        );
    }

    /// The launcher's copy of a plugin with an MCP server stays; the
    /// earlier layout's copies of one without, and of one gone, go.
    #[test]
    fn the_launchers_copies_are_kept_only_for_an_installed_mcp_server() {
        use crate::application::Collectable as _;
        let root = uze_testkit::temp::scratch("mcp-delivered-packages");
        let home = UzeHome::at(root.join("home"));
        let store = UzeStore::new(home.clone());
        let mut installed = Vec::new();
        for (name, serves) in [("served", true), ("plain", false)] {
            let source = root.join(name);
            std::fs::create_dir_all(&source).unwrap();
            std::fs::write(
                source.join("plugin.json"),
                format!(r#"{{"name":"{name}"}}"#),
            )
            .unwrap();
            if serves {
                std::fs::write(
                    source.join("mcp.json"),
                    r#"{"mcpServers":{"rtc":{"command":"/bin/sh"}}}"#,
                )
                .unwrap();
            }
            let package = store
                .ingest(
                    &uze_core::acquisition::acquire(&uze_core::PackageSource::local(source))
                        .unwrap(),
                    "local",
                    None,
                )
                .unwrap();
            installed.push(home.delivered_package_dir(&package.id));
        }
        let gone = home.delivered_packages_dir().join("removed@local");
        for copy in installed.iter().chain([&gone]) {
            std::fs::create_dir_all(copy).unwrap();
            std::fs::write(copy.join("plugin.json"), "{}").unwrap();
        }

        let collected = DeliveredPackages.collect(&home);

        let mut removed = collected.removed.clone();
        removed.sort();
        let mut expected = vec![installed[1].clone(), gone.clone()];
        expected.sort();
        assert_eq!(removed, expected, "{collected:?}");
        assert!(installed[0].is_dir(), "the MCP server's copy was swept");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_idle_session_is_forgotten_and_a_used_one_kept() {
        let sessions = McpSessions::default();
        let used_ago = |server: &str, ago: Duration| {
            let slot = Arc::new(Slot::default());
            lock(&slot.live).used = Some(Instant::now() - ago);
            let key = (timesheet_of("timesheet"), server.to_owned());
            lock(&sessions.slots).by_key.insert(key, Arc::clone(&slot));
            slot
        };
        let old = used_ago("old", Duration::from_secs(600));
        let new = used_ago("new", Duration::ZERO);
        sessions.end_idle(IDLE);
        assert_eq!(lock(&old.live).used, None);
        assert!(lock(&new.live).used.is_some());
    }

    /// Installs the plugin `tracker`, which delivers the MCP server `rtc`,
    /// into `home`.
    // The server is the POSIX `sh` stand-in above.
    #[cfg(unix)]
    pub(crate) fn tracker_installed(root: &Path, home: &UzeHome) {
        let source = root.join("tracker");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("plugin.json"), r#"{"name":"tracker"}"#).unwrap();
        std::fs::write(source.join("server.sh"), SERVER).unwrap();
        std::fs::write(
            source.join("mcp.json"),
            r#"{"mcpServers":{"rtc":{"command":"/bin/sh","args":["${PLUGIN_ROOT}/server.sh"]}}}"#,
        )
        .unwrap();
        UzeStore::new(home.clone())
            .ingest(
                &uze_core::acquisition::acquire(&uze_core::PackageSource::local(source)).unwrap(),
                "local",
                None,
            )
            .unwrap();
    }

    /// Changes what [`tracker_installed`] installed from, so an update of
    /// it brings a server that answers with its process id as `updated`.
    // For the tests of the POSIX `sh` stand-in.
    #[cfg(unix)]
    pub(crate) fn tracker_rewritten(root: &Path) {
        let updated = SERVER.replace(r#"{\\"pid\\""#, r#"{\\"updated\\""#);
        assert_ne!(updated, SERVER);
        std::fs::write(root.join("tracker/server.sh"), updated).unwrap();
    }

    /// Whether the process `pid` of a stand-in is gone.
    // For the tests of the POSIX `sh` stand-in.
    #[cfg(unix)]
    pub(crate) fn ended(pid: u32) -> bool {
        uze_platform::process::alive(pid) == Some(false)
    }

    fn timesheet_of(plugin: &str) -> Identity {
        Identity {
            marketplace: "local".into(),
            plugin: plugin.into(),
            id: "timesheet".into(),
        }
    }

    /// Records that the operator accepted `grants` for `identity` and
    /// enabled it in `place`.
    // Used only by the tests the POSIX `sh` server above runs.
    #[cfg(unix)]
    fn allowed(home: &UzeHome, identity: &Identity, place: &Path, grants: &[&str]) -> JudgedIn {
        let key = consent_key(identity);
        let grants = grants.iter().map(|grant| (*grant).to_owned()).collect();
        consent::accept(
            home,
            &key,
            &consent::Wants::grants(grants),
            "sha256:any",
            1,
            None,
        )
        .unwrap();
        consent::enable(home, &key, place).unwrap();
        JudgedIn {
            place: place.to_path_buf(),
            lender: None,
        }
    }

    // Used only by the tests the POSIX `sh` server above runs.
    #[cfg(unix)]
    fn manifest_naming(mcp: Vec<uze_contract::McpDecl>) -> Manifest {
        Manifest {
            protocol: 1,
            id: "timesheet".into(),
            name: "Timesheet".into(),
            description: String::new(),
            surfaces: Vec::new(),
            wants: Vec::new(),
            sources: Vec::new(),
            actions: Vec::new(),
            exec: Vec::new(),
            preferences: Vec::new(),
            sprites: Vec::new(),
            icons: Vec::new(),
            mcp,
        }
    }

    /// A server starts in the checkout's root, and, for an agent that
    /// stands in none, in the delivered copy of the plugin it comes from.
    // The server is the POSIX `sh` stand-in above.
    #[cfg(unix)]
    #[test]
    fn a_server_starts_in_the_checkout_or_in_its_own_package() {
        let root =
            uze_platform::path::canonical(&uze_testkit::temp::scratch("mcp-directory")).unwrap();
        let home = UzeHome::at(root.join("home"));
        tracker_installed(&root, &home);
        let checkout = root.join("checkout");
        std::fs::create_dir_all(&checkout).unwrap();
        let identity = timesheet_of("tracker");
        let manifest = manifest_naming(Vec::new());
        let judged_in = allowed(&home, &identity, &checkout, &["mcp:rtc/where"]);
        let started_in = |checkout: Option<&Path>| {
            let call = Call {
                home: &home,
                identity: &identity,
                manifest: &manifest,
                judged_in: &judged_in,
                checkout,
            };
            let answered = Arc::new(McpSessions::default())
                .call(&call, "rtc", "where", &serde_json::json!({}))
                .unwrap();
            std::path::PathBuf::from(answered["cwd"].as_str().unwrap())
        };
        assert_eq!(started_in(Some(&checkout)), checkout);
        let package =
            PackageId::from_marketplace_plugin("local", "tracker", &home.plugins_dir()).unwrap();
        assert_eq!(started_in(None), home.delivered_package_dir(&package));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A server its manifest says another plugin delivers is started from
    /// that plugin, and a tool's error leaves the session as it was.
    // The server is the POSIX `sh` stand-in above.
    #[cfg(unix)]
    #[test]
    fn a_server_another_plugin_delivers_is_started_from_it_and_kept_past_a_tool_error() {
        let root = uze_testkit::temp::scratch("mcp-named-plugin");
        let home = UzeHome::at(root.join("home"));
        tracker_installed(&root, &home);
        let identity = timesheet_of("timesheets");
        let judged_in = allowed(
            &home,
            &identity,
            &root,
            &["mcp:rtc/rtc_timesheet", "mcp:rtc/refuse"],
        );
        let manifest = manifest_naming(vec![uze_contract::McpDecl {
            server: "rtc".into(),
            plugin: Some("tracker@local".into()),
            timeout: None,
        }]);
        let call = Call {
            home: &home,
            identity: &identity,
            manifest: &manifest,
            judged_in: &judged_in,
            checkout: Some(&root),
        };
        let sessions = Arc::new(McpSessions::default());
        let pid = |sessions: &Arc<McpSessions>| {
            sessions
                .call(&call, "rtc", "rtc_timesheet", &serde_json::json!({}))
                .unwrap()["pid"]
                .as_u64()
                .unwrap()
        };

        let first = pid(&sessions);
        let refused = sessions
            .call(&call, "rtc", "refuse", &serde_json::json!({}))
            .unwrap_err();
        assert!(refused.to_string().contains("refused"), "{refused:?}");
        assert_eq!(pid(&sessions), first, "the same server answers after it");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// An answer still running holds what it was judged with, so the record
    /// is read on every call: a tool nobody allows any more is refused, a
    /// session nothing may call is ended rather than reused, and one kept
    /// for another project is left alone.
    // The server is the POSIX `sh` stand-in above.
    #[cfg(unix)]
    #[test]
    fn a_call_after_its_grant_or_its_place_went_is_refused() {
        let root = uze_testkit::temp::scratch("mcp-withdrawn");
        let home = UzeHome::at(root.join("home"));
        tracker_installed(&root, &home);
        let identity = timesheet_of("tracker");
        let manifest = manifest_naming(Vec::new());
        let (here, there) = (root.join("here"), root.join("there"));
        let granted = ["mcp:rtc/rtc_timesheet", "mcp:rtc/other"];
        let in_here = allowed(&home, &identity, &here, &granted);
        let in_there = allowed(&home, &identity, &there, &granted);
        let sessions = Arc::new(McpSessions::default());
        let ask = |judged_in: &JudgedIn, tool: &str| {
            let call = Call {
                home: &home,
                identity: &identity,
                manifest: &manifest,
                judged_in,
                checkout: Some(&root),
            };
            sessions
                .call(&call, "rtc", tool, &serde_json::json!({}))
                .map(|answered| answered["pid"].as_u64().unwrap() as u32)
                .map_err(|error| error.to_string())
        };
        let first = ask(&in_here, "rtc_timesheet").unwrap();

        consent::disable(&home, &consent_key(&identity), &there).unwrap();
        let refused = ask(&in_there, "rtc_timesheet").unwrap_err();
        assert!(refused.contains("no longer allowed"), "{refused}");
        assert_eq!(ask(&in_here, "rtc_timesheet"), Ok(first), "kept for here");

        allowed(&home, &identity, &there, &["mcp:rtc/other"]);
        let refused = ask(&in_here, "rtc_timesheet").unwrap_err();
        assert!(refused.contains("no longer allowed"), "{refused}");
        assert_eq!(ask(&in_here, "other"), Ok(first), "a tool still allowed");

        consent::disable(&home, &consent_key(&identity), &here).unwrap();
        let second = ask(&in_there, "other").unwrap();
        assert_ne!(second, first, "started for a project it is off in");
        assert!(ended(first));
        let _ = std::fs::remove_dir_all(&root);
    }
}
