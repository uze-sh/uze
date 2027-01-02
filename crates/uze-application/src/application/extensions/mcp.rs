//! The MCP servers extensions call, one live session per extension, server,
//! place and checkout (`extension-mcp` D3, D5, D7).
//!
//! A server is the one a harness is handed: the stdio launch the plugin's
//! `mcp.json` declares, read by `uze-integrations` as delivery reads it,
//! started with the operator's environment, unconfined, in the checkout of
//! the agent whose call started it, or, where it stands in none, in the
//! delivered copy of the plugin the server comes from. An entry that names
//! a `url` is a remote server, called there as the operator signed in
//! ([`remote`], [`account`]; `extension-mcp-remote`).
//! It starts on the first call and stays for the next, its calls one at a
//! time; it is ended once idle for [`IDLE`], when a call times out or the
//! server stops answering, when what it was started from or for is gone
//! ([`McpSessions::review`]), and when the workspace closes. A server
//! UZE did not end itself sees its standard input close when UZE exits,
//! which ends a stdio server.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use uze_contract::Identity;
use uze_core::UzeHome;
use uze_core::machine::mcp::{McpEnd, McpError, McpLaunch, McpSession};
use uze_core::store::{StoredPackage, UzeStore};
use uze_script::ReachError;

use super::place::JudgedIn;
use super::warrant::{ServedFrom, Verdict, Warrant};

mod account;
mod http;
mod remote;

pub(super) use http::Http;

/// How long a session waits for its next call before it is ended.
pub const IDLE: Duration = Duration::from_secs(300);

/// How often idle sessions are looked for.
const SWEEP: Duration = Duration::from_secs(30);

/// How long closing waits for the servers it ended to be reaped.
const REAPING: Duration = Duration::from_secs(2);

/// One extension's session with one server: absent until the first call,
/// and after one that left it unusable.
#[derive(Default)]
struct Live {
    session: Option<McpSession>,
    used: Option<Instant>,
}

/// What the server of a session runs from, and what ends it.
#[derive(Clone)]
struct Running {
    end: McpEnd,
    from: ServedFrom,
    /// Whether the last review could not see what it rests on.
    unseen: bool,
    /// Whether two reviews running could not: it answers the call it is in
    /// and no other, whatever is seen after.
    over: bool,
}

/// Where the sessions of one [`Key`] live, one at a time.
#[derive(Default)]
struct Slot {
    /// Held for as long as a call takes.
    live: Mutex<Live>,
    /// Told apart from `live` so a session can be judged, and ended, while
    /// a call of it is waiting.
    running: Mutex<Option<Running>>,
    /// Told whenever `running` goes, its server reaped.
    gone: Condvar,
}

impl Slot {
    fn end_session(&self, live: &mut Live) {
        live.session = None;
        *lock(&self.running) = None;
        self.gone.notify_all();
    }

    /// Ends the session `judged` ends, unless a call holds it or another
    /// took its place.
    fn end_if_free(&self, judged: &McpEnd) {
        if let Ok(mut live) = self.live.try_lock() {
            let held = lock(&self.running)
                .as_ref()
                .is_some_and(|running| running.end.is(judged));
            if held {
                self.end_session(&mut live);
            }
        }
    }

    /// Ends its session, waiting until `until` for a call that holds it to
    /// let go.
    fn end_by(&self, until: Instant) {
        if let Ok(mut live) = self.live.try_lock() {
            self.end_session(&mut live);
            return;
        }
        let left = until.saturating_duration_since(Instant::now());
        let _ = self
            .gone
            .wait_timeout_while(lock(&self.running), left, |running| running.is_some());
    }
}

/// Whose a session is, its server, and where it was started for. A server
/// runs in one checkout, and stands while its extension does in one place,
/// so neither is ever shared.
#[derive(Clone, Eq, Hash, PartialEq)]
struct Key {
    identity: Identity,
    server: String,
    judged_in: JudgedIn,
    checkout: Option<PathBuf>,
}

#[derive(Default)]
struct Slots {
    by_key: HashMap<Key, Arc<Slot>>,
    /// Set once, as the workspace closes: nothing starts after it.
    closed: bool,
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

/// One call of a tool.
pub(super) struct Call<'a> {
    pub home: &'a UzeHome,
    /// What a remote server is reached with.
    pub http: &'a Http,
    pub identity: &'a Identity,
    pub server: &'a str,
    pub tool: &'a str,
    /// How long it may take.
    pub within: Duration,
    /// Where the extension was judged for the answer that calls.
    pub judged_in: &'a JudgedIn,
    /// The root of the checkout the call is made from, when there is one:
    /// where a server this call starts runs.
    pub checkout: Option<&'a Path>,
    /// Whether the extension may call a tool of the server, or any. Asked on every call: an answer still running, or a
    /// resident one, outlives what it was judged with.
    pub warrant: &'a dyn Fn(Option<&str>) -> Warrant,
}

impl McpSessions {
    /// Makes `call`, starting the server when no session of it is live.
    pub(super) fn call(
        self: &Arc<Self>,
        call: &Call<'_>,
        arguments: &serde_json::Value,
    ) -> Result<serde_json::Value, ReachError> {
        self.sweep_idle_from_now_on();
        let (server, tool) = (call.server, call.tool);
        let key = Key {
            identity: call.identity.clone(),
            server: server.to_owned(),
            judged_in: call.judged_in.clone(),
            checkout: call.checkout.map(Path::to_path_buf),
        };
        let slot = Arc::clone(lock(&self.slots).by_key.entry(key).or_default());
        let mut live = lock(&slot.live);
        live.used = Some(Instant::now());
        let warrant = (call.warrant)(Some(tool));
        let running = lock(&slot.running).clone();
        if let Some(running) = running {
            let verdict = (call.warrant)(None).verdict(&running.from);
            if running.over || matches!(verdict, Verdict::Outdated | Verdict::Withdrawn) {
                slot.end_session(&mut live);
            }
        }
        match warrant {
            Warrant::Withdrawn => {
                return Err(ReachError::new(format!(
                    "mcp `{server}`: `{tool}` is no longer allowed here"
                )));
            }
            Warrant::Unseen(why) | Warrant::Undecided(_, why) if live.session.is_none() => {
                return Err(ReachError::new(why));
            }
            Warrant::Given(served) if live.session.is_none() => {
                let reached = reached(call, &served.package, server).map_err(ReachError::new)?;
                let end = McpEnd::default();
                let running = Running {
                    end: end.clone(),
                    from: served.from,
                    unseen: false,
                    over: false,
                };
                if !self.admit(&slot, running) {
                    return Err(ReachError::new(format!(
                        "mcp `{server}`: the workspace is closing"
                    )));
                }
                let opened = match reached {
                    Reached::Launch(launch) => McpSession::start(&launch, call.within, end),
                    Reached::Url { url, client_id } => {
                        let server = uze_core::connections::Server {
                            plugin: served.package.id.clone(),
                            name: server.to_owned(),
                        };
                        let remote =
                            remote::Remote::new(call.http.clone(), server, url, client_id, end);
                        McpSession::over(Box::new(remote), call.within)
                    }
                };
                match opened {
                    Ok(session) => live.session = Some(session),
                    Err(error) => {
                        slot.end_session(&mut live);
                        return Err(said(server, &error));
                    }
                }
            }
            Warrant::Unseen(_) | Warrant::Undecided(..) | Warrant::Given(_) => {}
        }
        let session = live.session.as_mut().expect("started above");
        let answered = session.call(tool, arguments.clone(), call.within);
        live.used = Some(Instant::now());
        let ended = lock(&slot.running)
            .as_ref()
            .is_some_and(|running| running.over || running.end.asked());
        if ended
            || answered
                .as_ref()
                .is_err_and(|error| !error.leaves_session())
        {
            slot.end_session(&mut live);
        }
        answered.map_err(|error| said(server, &error))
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

    /// Ends every session not called for `idle`, and lets go of each place
    /// nothing runs in; one in a call is busy and left alone.
    fn end_idle(&self, idle: Duration) {
        for (_, slot) in self.held() {
            if let Ok(mut live) = slot.live.try_lock()
                && live.used.is_some_and(|used| used.elapsed() >= idle)
            {
                slot.end_session(&mut live);
            }
        }
        // A call takes its slot under this lock, so one nobody else holds
        // is in no call.
        lock(&self.slots)
            .by_key
            .retain(|_, slot| Arc::strong_count(slot) > 1 || lock(&slot.running).is_some());
    }

    /// Whether any server runs or is starting.
    pub(super) fn any_running(&self) -> bool {
        self.held()
            .iter()
            .any(|(_, slot)| lock(&slot.running).is_some())
    }

    /// Asks of each session whether its extension may still call its server
    /// where it was judged, and ends the ones that go. A withdrawn one goes
    /// with the call waiting on it; one outdated, or unseen twice running,
    /// once no call holds it, and the latter takes no other. Waits on processes to end, so never while
    /// drawing.
    pub(super) fn review(&self, warrant: impl Fn(&Identity, &str, &JudgedIn) -> Warrant) {
        for (key, slot) in self.held() {
            let Some(judged) = lock(&slot.running).clone() else {
                continue;
            };
            let verdict = warrant(&key.identity, &key.server, &key.judged_in).verdict(&judged.from);
            let over = judged.over || (judged.unseen && verdict == Verdict::Unseen);
            if let Some(running) = lock(&slot.running).as_mut()
                && running.end.is(&judged.end)
            {
                running.unseen = verdict == Verdict::Unseen;
                running.over = over;
            }
            match verdict {
                Verdict::Keep | Verdict::Unseen if !over => continue,
                Verdict::Keep | Verdict::Unseen | Verdict::Outdated => {}
                Verdict::Withdrawn => judged.end.end(),
            }
            slot.end_if_free(&judged.end);
        }
    }

    /// Ends every session, a call waiting on one included, and refuses to
    /// start another. Waits, no longer than [`REAPING`], for each server to
    /// be reaped: a workspace that restarts in place is still its parent.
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
        let until = Instant::now() + REAPING;
        // At once: a remote server is told of its session's end, and each
        // is given the time for it.
        thread::scope(|scope| {
            for (_, slot) in self.held() {
                scope.spawn(move || slot.end_by(until));
            }
        });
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

/// How a session with a server is opened.
enum Reached {
    Launch(McpLaunch),
    Url {
        url: String,
        client_id: Option<String>,
    },
}

/// How `server` of `package` is reached: a launch is read as a harness is
/// handed it.
fn reached(call: &Call<'_>, package: &StoredPackage, server: &str) -> Result<Reached, String> {
    let (command, args) = match uze_integrations::extension_server(package, server)? {
        uze_integrations::ExtensionServer::Stdio { command, args } => (command, args),
        uze_integrations::ExtensionServer::Remote { url, client_id, .. } => {
            return Ok(Reached::Url { url, client_id });
        }
    };
    // `${PLUGIN_ROOT}` names the delivered copy, which a plugin no harness
    // was handed yet has not got.
    let delivered = uze_core::delivered_root::materialize(call.home, package)
        .map_err(|error| error.to_string())?;
    Ok(Reached::Launch(McpLaunch {
        command,
        args,
        environment: std::env::vars_os()
            .filter_map(|(key, value)| Some((key.into_string().ok()?, value)))
            .collect(),
        cwd: call.checkout.unwrap_or(&delivered).to_path_buf(),
    }))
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
    use crate::application::extensions::warrant::served_by;
    use uze_contract::Manifest;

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
    *'"hang"'*) mkfifo gate; exec 3<>gate; echo "$$" > hung.new && mv hung.new hung; read -r _ <&3
      printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"{\\"pid\\":%s}"}]}}\n' "$id" "$$" ;;
    *'"where"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"{\\"cwd\\":\\"%s\\"}"}]}}\n' "$id" "$(pwd -P)" ;;
    *'"tools/call"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"{\\"pid\\":%s}"}]}}\n' "$id" "$$" ;;
  esac
done
"#;

    // The server is the POSIX `sh` stand-in above.
    #[cfg(unix)]
    #[test]
    fn a_server_is_started_once_kept_between_calls_and_ended_when_idle() {
        let caller = Caller::new("mcp-session");
        let checkout = Some(caller.root.as_path());
        let first = caller.pid(checkout);
        assert_eq!(caller.pid(checkout), first, "the second call reuses it");
        caller.sessions.end_idle(IDLE);
        assert_eq!(caller.pid(checkout), first, "called just now");
        caller.sessions.end_idle(Duration::ZERO);
        assert!(ended(first));
        assert!(
            lock(&caller.sessions.slots).by_key.is_empty(),
            "nothing is kept of a place nothing runs in"
        );
        assert_ne!(caller.pid(checkout), first, "an ended session starts again");

        let absent = caller.ask(checkout, "jira", "search").unwrap_err();
        assert!(
            absent.to_string().contains("no plugin is named for `jira`"),
            "{absent:?}"
        );
    }

    /// A remote server is called over one session, which is given up with
    /// it, and needs no copy of its plugin.
    // The stand-in `curl` is a `/bin/sh` script, which only a Unix runs.
    #[cfg(unix)]
    #[test]
    fn a_remote_server_is_called_where_its_entry_says() {
        use uze_testkit::remote::{Admission, Market, McpServer};
        let market = Market::open();
        let server = Arc::new(McpServer::at(
            "https://tracker.example/mcp",
            Admission::Anyone,
        ));
        market.serve("tracker.example", server.clone());
        let root = uze_testkit::temp::scratch("mcp-remote-entry");
        let home = UzeHome::at(root.join("home"));
        let http = Http {
            home: home.clone(),
            curl: market.curl(&root).path,
            helper: None,
        };
        let source = root.join("forge");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("plugin.json"), r#"{"name":"forge"}"#).unwrap();
        std::fs::write(
            source.join("mcp.json"),
            r#"{"mcpServers":{
                "tracker":{"type":"http","url":"https://tracker.example/mcp"},
                "plain":{"type":"http","url":"http://tracker.internal/mcp"}
            }}"#,
        )
        .unwrap();
        let package = UzeStore::new(home.clone())
            .ingest(
                &uze_core::acquisition::acquire(&uze_core::PackageSource::local(source)).unwrap(),
                "local",
                None,
            )
            .unwrap();
        let sessions = Arc::new(McpSessions::default());
        let ask = |server: &str| {
            let judged_in = JudgedIn {
                place: root.clone(),
                lender: None,
            };
            let call = Call {
                home: &home,
                http: &http,
                identity: &Identity {
                    marketplace: "local".into(),
                    id: "requests".into(),
                },
                server,
                tool: "list_issues",
                within: uze_contract::MCP_TIMEOUT,
                judged_in: &judged_in,
                checkout: Some(&root),
                warrant: &|_| {
                    served_by(&home, &manifest_naming(server, "forge"), server)
                        .map_or_else(Warrant::Unseen, |served| Warrant::Given(Box::new(served)))
                },
            };
            sessions.call(&call, &serde_json::json!({ "state": "opened" }))
        };

        for _ in 0..2 {
            let answered = ask("tracker").unwrap();
            assert_eq!(
                answered,
                serde_json::json!({ "open": 3, "state": "opened" })
            );
        }
        assert!(sessions.any_running());
        let refused = ask("plain").unwrap_err().to_string();
        assert!(refused.contains("over `https` only"), "{refused}");
        sessions.close();
        assert!(!sessions.any_running());
        assert_eq!(
            server.methods(),
            [
                "initialize",
                "notifications/initialized",
                "tools/call",
                "tools/call",
                "DELETE"
            ]
        );
        assert!(!home.delivered_package_dir(&package.id).exists());
        let _ = std::fs::remove_dir_all(&root);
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

    /// The extension `timesheet`, calling the server `tracker` delivers,
    /// allowed everything.
    // For the tests of the POSIX `sh` stand-in.
    #[cfg(unix)]
    struct Caller {
        root: PathBuf,
        home: UzeHome,
        identity: Identity,
        manifest: Manifest,
        sessions: Arc<McpSessions>,
    }

    // For the tests of the POSIX `sh` stand-in.
    #[cfg(unix)]
    impl Caller {
        fn new(label: &str) -> Self {
            let root = uze_platform::path::canonical(&uze_testkit::temp::scratch(label)).unwrap();
            let home = UzeHome::at(root.join("home"));
            tracker_installed(&root, &home);
            Self {
                root,
                home,
                identity: Identity {
                    marketplace: "local".into(),
                    id: "timesheet".into(),
                },
                manifest: manifest_naming("rtc", "tracker"),
                sessions: Arc::default(),
            }
        }

        fn warrant(&self, server: &str) -> Warrant {
            served_by(&self.home, &self.manifest, server)
                .map_or_else(Warrant::Unseen, |served| Warrant::Given(Box::new(served)))
        }

        fn ask(
            &self,
            checkout: Option<&Path>,
            server: &str,
            tool: &str,
        ) -> Result<serde_json::Value, ReachError> {
            self.ask_in(&self.root, checkout, server, tool)
        }

        fn ask_in(
            &self,
            place: &Path,
            checkout: Option<&Path>,
            server: &str,
            tool: &str,
        ) -> Result<serde_json::Value, ReachError> {
            let call = Call {
                home: &self.home,
                http: &Http {
                    home: self.home.clone(),
                    curl: PathBuf::from("no-curl"),
                    helper: None,
                },
                identity: &self.identity,
                server,
                tool,
                within: uze_contract::MCP_TIMEOUT,
                judged_in: &JudgedIn {
                    place: place.to_owned(),
                    lender: None,
                },
                checkout,
                warrant: &|_| self.warrant(server),
            };
            self.sessions.call(&call, &serde_json::json!({}))
        }

        fn pid(&self, checkout: Option<&Path>) -> u32 {
            let answered = self.ask(checkout, "rtc", "rtc_timesheet").unwrap();
            answered["pid"].as_u64().unwrap() as u32
        }
    }

    // For the tests of the POSIX `sh` stand-in.
    #[cfg(unix)]
    impl Drop for Caller {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    /// An extension naming the server `server` of `plugin`.
    fn manifest_naming(server: &str, plugin: &str) -> Manifest {
        Manifest {
            protocol: 1,
            id: "timesheet".into(),
            name: "Timesheet".into(),
            description: String::new(),
            surfaces: Vec::new(),
            needs: Vec::new(),
            wants: Vec::new(),
            sources: Vec::new(),
            actions: Vec::new(),
            exec: Vec::new(),
            preferences: Vec::new(),
            sprites: Vec::new(),
            icons: Vec::new(),
            mcp: vec![uze_contract::McpDecl {
                server: server.into(),
                plugin: format!("{plugin}@local"),
                timeout: None,
            }],
        }
    }

    /// One session never answers for two checkouts: each has a server that
    /// runs in it, and an agent that stands in none has the one that runs in
    /// the delivered copy of the plugin.
    // The server is the POSIX `sh` stand-in above.
    #[cfg(unix)]
    #[test]
    fn a_server_runs_in_the_checkout_of_whoever_calls_it_or_in_its_own_package() {
        let caller = Caller::new("mcp-directory");
        let checkouts = ["one", "two"].map(|name| caller.root.join(name));
        for checkout in &checkouts {
            std::fs::create_dir_all(checkout).unwrap();
        }
        let runs_in = |checkout: Option<&Path>| {
            let answered = caller.ask(checkout, "rtc", "where").unwrap();
            PathBuf::from(answered["cwd"].as_str().unwrap())
        };
        for checkout in &checkouts {
            assert_eq!(runs_in(Some(checkout)), *checkout);
        }
        let package = uze_core::store::PackageId::from_marketplace_plugin(
            "local",
            "tracker",
            &caller.home.plugins_dir(),
        )
        .unwrap();
        assert_eq!(runs_in(None), caller.home.delivered_package_dir(&package));
        assert_eq!(runs_in(Some(&checkouts[0])), checkouts[0]);
    }

    /// A tool's error leaves the session as it was.
    // The server is the POSIX `sh` stand-in above.
    #[cfg(unix)]
    #[test]
    fn a_server_is_kept_past_a_tool_error() {
        let caller = Caller::new("mcp-named-plugin");
        let checkout = Some(caller.root.as_path());
        let first = caller.pid(checkout);
        let refused = caller.ask(checkout, "rtc", "refuse").unwrap_err();
        assert!(refused.to_string().contains("refused"), "{refused:?}");
        assert_eq!(caller.pid(checkout), first, "the same server answers after");
    }

    /// The Store recorded what it holds when it took it in, so a call reads
    /// that rather than every byte of the plugin.
    // The server is the POSIX `sh` stand-in above.
    #[cfg(unix)]
    #[test]
    fn a_server_is_told_from_another_by_what_the_store_recorded() {
        let caller = Caller::new("mcp-recorded");
        let checkout = Some(caller.root.as_path());
        let first = caller.pid(checkout);
        let Warrant::Given(served) = caller.warrant("rtc") else {
            panic!("the tracker is installed");
        };
        std::fs::write(served.package.root.join("unrecorded"), "").unwrap();
        assert_eq!(caller.pid(checkout), first);
    }

    /// What replaced a session while it was judged is another's: the
    /// judgement is not for it.
    // The server is the POSIX `sh` stand-in above.
    #[cfg(unix)]
    #[test]
    fn a_review_ends_the_session_it_judged_and_not_the_one_that_took_its_place() {
        let caller = Caller::new("mcp-replaced");
        let checkout = Some(caller.root.as_path());
        let first = caller.pid(checkout);
        let second = std::cell::Cell::new(first);
        caller.sessions.review(|_, _, _| {
            caller.sessions.end_idle(Duration::ZERO);
            second.set(caller.pid(checkout));
            Warrant::Withdrawn
        });
        assert_ne!(second.get(), first);
        assert!(ended(first));
        assert!(!ended(second.get()));
        assert_eq!(caller.pid(checkout), second.get());
    }

    /// Two folders that are no checkout run nothing in common either: each
    /// has the server the extension's standing there keeps.
    // The server is the POSIX `sh` stand-in above.
    #[cfg(unix)]
    #[test]
    fn a_session_goes_with_the_place_it_was_started_for_and_no_other() {
        let caller = Caller::new("mcp-places");
        let [notes, desk] = ["notes", "desk"].map(|name| caller.root.join(name));
        let pid = |place: &Path| {
            let answered = caller.ask_in(place, None, "rtc", "rtc_timesheet").unwrap();
            answered["pid"].as_u64().unwrap() as u32
        };
        let (in_notes, in_desk) = (pid(&notes), pid(&desk));
        assert_ne!(in_notes, in_desk);
        caller
            .sessions
            .review(|_, _, judged_in| match judged_in.place == notes {
                true => Warrant::Withdrawn,
                false => caller.warrant("rtc"),
            });
        assert!(ended(in_notes));
        assert_eq!(pid(&desk), in_desk);
    }

    /// Two reviews running saw nothing of what the server rests on while a
    /// call held it, and left it to the end of that call. Nothing seen after
    /// has it answer another.
    // The server is the POSIX `sh` stand-in above.
    #[cfg(unix)]
    #[test]
    fn a_session_two_reviews_gave_up_on_answers_no_other_call() {
        let caller = Caller::new("mcp-given-up");
        let checkout = Some(caller.root.as_path());
        let first = caller.pid(checkout);
        let (_, slot) = caller.sessions.held().remove(0);
        let held = lock(&slot.live);
        for _ in 0..2 {
            caller
                .sessions
                .review(|_, _, _| Warrant::Unseen("not there".into()));
        }
        assert!(!ended(first), "a call holds it");
        drop(held);
        assert_ne!(caller.pid(checkout), first);
        assert!(ended(first));
    }
}
