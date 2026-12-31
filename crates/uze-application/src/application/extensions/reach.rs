//! `read:checkout` answered over one checkout: what a script's
//! `read_checkout` and `list_checkout` reach, and no further; and, when
//! the extension holds them, its store as it was when the script began,
//! the programs its `exec:` grants cover and the hosts its `net:` grants
//! name.
//!
//! Where the agent stands in no checkout the reach is built all the same
//! (`extension-anywhere` D2): a read or a listing fails saying why that
//! place is none, and everything else answers as it does inside one.
//!
//! `uze-script` has already refused an absolute path and a `..`. What is
//! left is the filesystem's half: a link inside the checkout may point
//! anywhere, so every path is resolved through its links and must still
//! land beneath the root, and what is read or listed is bounded before it
//! reaches the engine.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use uze_script::{
    CheckoutPath, Entry, EntryKind, FetchReply, FetchRequest, ProgramReply, Reach, ReachError,
};

/// What runs a granted program for a script, as the runner runs a `run`
/// source.
pub type RunsPrograms =
    Arc<dyn Fn(&str, &[String]) -> Result<ProgramReply, ReachError> + Send + Sync>;

/// What calls an MCP tool for a script (`extension-mcp`).
pub type CallsMcp = Arc<
    dyn Fn(&str, &str, &serde_json::Value) -> Result<serde_json::Value, ReachError> + Send + Sync,
>;

/// The most of one file a script is handed: the engine's own bound on a
/// string, so a read never hands over what the script could not hold.
pub const CHECKOUT_READ_LIMIT: u64 = 1024 * 1024;

/// The most entries one listing hands a script: the engine's bound on an
/// array.
pub const CHECKOUT_LIST_LIMIT: usize = 10_000;

/// A checkout's files, as a script under `read:checkout` may reach them.
#[derive(Clone)]
pub struct CheckoutReach {
    /// Canonical, as [`super::ExtensionCheckout`] resolved it, or why the
    /// place the agent stands in is no checkout.
    root: Result<PathBuf, super::NotACheckout>,
    /// Set once something was refused for want of a checkout.
    missed_checkout: Arc<AtomicBool>,
    store: Option<serde_json::Value>,
    programs: Option<RunsPrograms>,
    fetcher: Option<super::fetch::Fetcher>,
    mcp: Option<CallsMcp>,
}

impl std::fmt::Debug for CheckoutReach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckoutReach")
            .field("root", &self.root)
            .field("store", &self.store.is_some())
            .field("programs", &self.programs.is_some())
            .field("fetcher", &self.fetcher.is_some())
            .field("mcp", &self.mcp.is_some())
            .finish()
    }
}

impl CheckoutReach {
    pub fn new(root: PathBuf) -> Self {
        Self::over(Ok(root))
    }

    /// A reach for a place that is no checkout: `refused` is what a read
    /// or a listing fails with.
    pub fn without_checkout(refused: super::NotACheckout) -> Self {
        Self::over(Err(refused))
    }

    fn over(root: Result<PathBuf, super::NotACheckout>) -> Self {
        Self {
            root,
            missed_checkout: Arc::default(),
            store: None,
            programs: None,
            fetcher: None,
            mcp: None,
        }
    }

    /// What calls the MCP tools the script asks for with `mcp`.
    pub fn with_mcp(mut self, mcp: CallsMcp) -> Self {
        self.mcp = Some(mcp);
        self
    }

    /// What makes the requests the script asks for with `fetch`.
    pub(super) fn with_fetcher(mut self, fetcher: super::fetch::Fetcher) -> Self {
        self.fetcher = Some(fetcher);
        self
    }

    /// The store the script reads with `store()`.
    pub fn with_store(mut self, store: serde_json::Value) -> Self {
        self.store = Some(store);
        self
    }

    /// What runs the programs the script asks for with `run_program`.
    pub fn with_programs(mut self, programs: RunsPrograms) -> Self {
        self.programs = Some(programs);
        self
    }

    /// The checkout's root, where there is one.
    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref().ok()
    }

    /// Why there is no checkout, once something was refused for it.
    pub(super) fn missed_checkout(&self) -> Option<&super::NotACheckout> {
        let refused = self.root.as_ref().err()?;
        self.missed_checkout
            .load(Ordering::Relaxed)
            .then_some(refused)
    }

    /// The checkout's root, or why there is none, noted as missed.
    fn required_root(&self) -> Result<&Path, &super::NotACheckout> {
        self.root
            .as_deref()
            .inspect_err(|_| self.missed_checkout.store(true, Ordering::Relaxed))
    }

    /// Where `path` lands once its links are followed, refused when there
    /// is no checkout or that is not beneath its root.
    fn resolve(&self, path: &CheckoutPath) -> Result<PathBuf, ReachError> {
        let root = self
            .required_root()
            .map_err(|refused| ReachError(refused.reason().to_owned()))?;
        let asked = path.as_str();
        let joined = if asked.is_empty() {
            root.to_path_buf()
        } else {
            root.join(asked)
        };
        let landed = uze_platform::path::canonical(&joined)
            .map_err(|error| ReachError(format!("`{asked}`: {}", plain(&error))))?;
        if !uze_platform::path::is_within(&landed, root) {
            return Err(ReachError(format!(
                "`{asked}` leads outside the checkout, and is not read"
            )));
        }
        Ok(landed)
    }
}

impl Reach for CheckoutReach {
    fn store(&self) -> Result<serde_json::Value, ReachError> {
        self.store
            .clone()
            .ok_or_else(|| ReachError("this extension keeps no store".to_owned()))
    }

    fn run_program(&self, name: &str, args: &[String]) -> Result<ProgramReply, ReachError> {
        self.required_root().map_err(|refused| {
            ReachError(format!(
                "`{name}`: {}",
                super::program::needs_checkout(refused)
            ))
        })?;
        match &self.programs {
            Some(programs) => programs(name, args),
            None => Err(ReachError(format!("`{name}` is not run here"))),
        }
    }

    fn fetch(&self, request: &FetchRequest) -> Result<FetchReply, ReachError> {
        match &self.fetcher {
            Some(fetcher) => fetcher.fetch(request),
            None => Err(ReachError(
                "fetch: a check reaches no host; its recorded answers stand in".to_owned(),
            )),
        }
    }

    fn mcp(
        &self,
        server: &str,
        tool: &str,
        arguments: &serde_json::Value,
    ) -> Result<serde_json::Value, ReachError> {
        match &self.mcp {
            Some(mcp) => mcp(server, tool, arguments),
            None => Err(ReachError(
                "mcp: a check starts no server; its recorded answers stand in".to_owned(),
            )),
        }
    }

    fn read_checkout(&self, path: &CheckoutPath) -> Result<String, ReachError> {
        let asked = path.as_str();
        let landed = self.resolve(path)?;
        if !landed.is_file() {
            return Err(ReachError(format!("`{asked}` is not a file")));
        }
        let mut bytes = Vec::new();
        std::fs::File::open(&landed)
            .and_then(|file| file.take(CHECKOUT_READ_LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|error| ReachError(format!("`{asked}`: {}", plain(&error))))?;
        if bytes.len() as u64 > CHECKOUT_READ_LIMIT {
            return Err(ReachError(format!("`{asked}` is larger than 1 MiB")));
        }
        String::from_utf8(bytes).map_err(|_| ReachError(format!("`{asked}` is not text")))
    }

    fn list_checkout(&self, path: &CheckoutPath) -> Result<Vec<Entry>, ReachError> {
        let asked = path.as_str();
        let landed = self.resolve(path)?;
        let entries = std::fs::read_dir(&landed)
            .map_err(|error| ReachError(format!("`{asked}`: {}", plain(&error))))?;
        let mut listed = Vec::new();
        for entry in entries.filter_map(Result::ok) {
            if listed.len() == CHECKOUT_LIST_LIMIT {
                return Err(ReachError(format!(
                    "`{asked}` holds more than {CHECKOUT_LIST_LIMIT} entries"
                )));
            }
            let kind = match entry.file_type() {
                Ok(kind) if kind.is_symlink() => EntryKind::Link,
                Ok(kind) if kind.is_dir() => EntryKind::Directory,
                Ok(kind) if kind.is_file() => EntryKind::File,
                _ => EntryKind::Other,
            };
            listed.push(Entry {
                name: entry.file_name().to_string_lossy().into_owned(),
                kind,
            });
        }
        listed.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(listed)
    }
}

/// An I/O error as a script reads it: what happened, never the absolute
/// path the host resolved.
fn plain(error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => "not found".to_owned(),
        std::io::ErrorKind::PermissionDenied => "not permitted".to_owned(),
        _ => "cannot be read".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn path(text: &str) -> CheckoutPath {
        CheckoutPath::parse(text).unwrap()
    }

    fn checkout(label: &str) -> (PathBuf, CheckoutReach) {
        let scratch = uze_platform::path::canonical(&uze_testkit::temp::scratch(label)).unwrap();
        let root = scratch.join("checkout");
        fs::create_dir_all(root.join(".planning/phases")).unwrap();
        fs::write(root.join(".planning/STATE.md"), "one\ntwo\n").unwrap();
        fs::write(scratch.join("secret"), "outside").unwrap();
        (scratch, CheckoutReach::new(root))
    }

    #[test]
    fn a_file_beneath_the_root_is_read_and_listed() {
        let (scratch, reach) = checkout("reach-read");
        assert_eq!(
            reach.read_checkout(&path(".planning/STATE.md")).unwrap(),
            "one\ntwo\n"
        );
        let names: Vec<_> = reach
            .list_checkout(&path(".planning"))
            .unwrap()
            .into_iter()
            .map(|entry| (entry.name, entry.kind))
            .collect();
        assert_eq!(
            names,
            [
                ("STATE.md".to_owned(), EntryKind::File),
                ("phases".to_owned(), EntryKind::Directory)
            ]
        );
        assert!(reach.read_checkout(&path("missing.md")).is_err());
        assert!(reach.read_checkout(&path(".planning")).is_err());
        fs::remove_dir_all(scratch).unwrap();
    }

    /// Without a checkout nothing of the filesystem is reached, a program
    /// is not run however the reach came by one, and the rest answers.
    #[test]
    fn a_reach_without_a_checkout_refuses_what_needs_one_and_answers_the_rest() {
        let scratch =
            uze_platform::path::canonical(&uze_testkit::temp::scratch("reach-without")).unwrap();
        let refused = crate::application::extensions::checkout::extension_checkout(
            &scratch,
            &crate::application::extensions::checkout::Surroundings::default(),
        )
        .unwrap_err();
        let why = refused.reason().to_owned();
        let reach = CheckoutReach::without_checkout(refused)
            .with_store(serde_json::json!({ "last": 3 }))
            .with_programs(Arc::new(|_: &str, _: &[String]| {
                panic!("a program was started")
            }));
        assert_eq!(reach.root(), None);
        assert_eq!(reach.store().unwrap(), serde_json::json!({ "last": 3 }));
        assert!(reach.missed_checkout().is_none(), "nothing asked for one");

        assert_eq!(reach.read_checkout(&path("a")).unwrap_err().0, why);
        assert_eq!(reach.list_checkout(&path("")).unwrap_err().0, why);
        assert_eq!(
            reach.run_program("sh", &[]).unwrap_err().0,
            format!("`sh`: needs a checkout: {why}")
        );
        assert_eq!(reach.missed_checkout().unwrap().reason(), why);
        fs::remove_dir_all(scratch).unwrap();
    }

    // Making a symbolic link takes no privilege on Unix; on Windows it
    // needs developer mode, which a test machine may not have.
    #[cfg(unix)]
    #[test]
    fn a_link_out_of_the_root_is_not_followed() {
        let (scratch, reach) = checkout("reach-link");
        std::os::unix::fs::symlink(scratch.join("secret"), reach.root().unwrap().join("notes"))
            .unwrap();
        std::os::unix::fs::symlink(&scratch, reach.root().unwrap().join("up")).unwrap();
        std::os::unix::fs::symlink(".planning/STATE.md", reach.root().unwrap().join("state"))
            .unwrap();
        let refused = reach.read_checkout(&path("notes")).unwrap_err();
        assert!(refused.0.contains("outside the checkout"), "{refused}");
        assert!(!refused.0.contains("outside\""), "nothing of the target");
        assert!(reach.list_checkout(&path("up")).is_err());
        assert_eq!(reach.read_checkout(&path("state")).unwrap(), "one\ntwo\n");
        let listed = reach.list_checkout(&path("")).unwrap();
        assert!(
            listed
                .iter()
                .any(|entry| entry.name == "notes" && entry.kind == EntryKind::Link)
        );
        fs::remove_dir_all(scratch).unwrap();
    }

    #[test]
    fn a_file_past_the_bound_or_not_text_is_refused() {
        let (scratch, reach) = checkout("reach-bounds");
        fs::write(
            reach.root().unwrap().join("large"),
            vec![b'a'; CHECKOUT_READ_LIMIT as usize + 1],
        )
        .unwrap();
        fs::write(reach.root().unwrap().join("binary"), [0xff, 0xfe, 0x00]).unwrap();
        assert!(
            reach
                .read_checkout(&path("large"))
                .unwrap_err()
                .0
                .contains("larger than 1 MiB")
        );
        assert!(
            reach
                .read_checkout(&path("binary"))
                .unwrap_err()
                .0
                .contains("not text")
        );
        fs::remove_dir_all(scratch).unwrap();
    }

    /// The bound is one MiB, and a file of exactly that is read whole.
    #[test]
    fn a_file_of_exactly_the_bound_is_read_whole() {
        let (scratch, reach) = checkout("reach-at-bound");
        fs::write(
            reach.root().unwrap().join("at-bound"),
            vec![b'a'; 1024 * 1024],
        )
        .unwrap();
        assert_eq!(
            reach.read_checkout(&path("at-bound")).unwrap().len(),
            1024 * 1024
        );
        fs::remove_dir_all(scratch).unwrap();
    }

    /// A script is told what went wrong in plain words, never the absolute
    /// path the host resolved.
    #[test]
    fn a_missing_file_is_said_not_found() {
        let (scratch, reach) = checkout("reach-not-found");
        let refused = reach.read_checkout(&path("missing.md")).unwrap_err();
        assert_eq!(refused.0, "`missing.md`: not found");
        fs::remove_dir_all(scratch).unwrap();
    }

    /// Without a store, a program runner or an MCP caller, a reach refuses
    /// each; with a store, it hands the store over.
    #[test]
    fn a_reach_hands_over_only_what_it_was_given() {
        let (scratch, reach) = checkout("reach-given");
        assert!(reach.store().is_err());
        assert!(reach.run_program("sh", &[]).is_err());
        assert!(reach.mcp("rtc", "search", &serde_json::json!({})).is_err());

        let stored = serde_json::json!({ "last": 3 });
        let reach = reach
            .with_store(stored.clone())
            .with_mcp(Arc::new(
                |server: &str, tool: &str, _: &serde_json::Value| {
                    Ok(serde_json::json!(format!("{server}/{tool}")))
                },
            ))
            .with_programs(Arc::new(|name: &str, _: &[String]| {
                Ok(ProgramReply {
                    code: Some(0),
                    stdout: name.to_owned(),
                    stderr: String::new(),
                })
            }));
        assert_eq!(reach.store().unwrap(), stored);
        assert_eq!(
            reach.mcp("rtc", "search", &serde_json::json!({})).unwrap(),
            serde_json::json!("rtc/search")
        );
        assert_eq!(reach.run_program("sh", &[]).unwrap().stdout, "sh");
        fs::remove_dir_all(scratch).unwrap();
    }

    /// An entry that is neither a file, a directory nor a link is listed as
    /// another kind.
    // Unix only: a Unix-domain socket is the entry of another kind.
    #[cfg(unix)]
    #[test]
    fn a_socket_is_listed_as_another_kind() {
        let scratch = uze_testkit::temp::socket_scratch("reach-socket");
        fs::create_dir_all(&scratch).unwrap();
        let reach = CheckoutReach::new(uze_platform::path::canonical(&scratch).unwrap());
        let _socket =
            std::os::unix::net::UnixListener::bind(reach.root().unwrap().join("sock")).unwrap();
        let listed = reach.list_checkout(&path("")).unwrap();
        assert!(
            listed
                .iter()
                .any(|entry| entry.name == "sock" && entry.kind == EntryKind::Other),
            "{listed:?}"
        );
        fs::remove_dir_all(scratch).unwrap();
    }
}
