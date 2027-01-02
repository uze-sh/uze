//! An MCP client, enough for an extension to call a tool of a server a
//! plugin delivers (`extension-mcp` D4, D6).
//!
//! The protocol is JSON-RPC 2.0: `initialize`, the `initialized`
//! notification, then `tools/call` as asked. It is spoken over an
//! [`McpTransport`], which carries one message and hands back the answer to
//! one request, and knows nothing of what either says
//! (`extension-mcp-remote` D1).
//!
//! The stdio transport writes one message per line. What the server sends
//! that is not the answer awaited is read past: a notification is ignored
//! and a request is answered "method not found", since this client offers
//! the server nothing. Every line is bounded, and so is what is kept of its
//! standard error, which is quoted when it ends. The process runs in a
//! group of its own and the whole group is ended when the session is
//! dropped, as a program's is.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use uze_platform::process::{Seat, Tree, spawn_tree};

/// The protocol version this client asks for. A server answering another
/// is spoken to all the same: `tools/call` has not changed shape.
pub const PROTOCOL_VERSION: &str = "2025-06-18";

/// The longest line a server may write: one message.
pub const LINE_MAX: usize = 4 << 20;

/// The most of a result a call hands back, as JSON.
pub const RESULT_MAX: usize = 1 << 20;

/// What is kept of the server's standard error, its last bytes.
pub const STDERR_KEPT: usize = 64 << 10;

/// How many messages wait in memory, each way. Past them a server that
/// writes more than is read is held at its own pipe.
const WAITING: usize = 4;

/// How long to let a server that is behind read before offering it a
/// message again.
const BEHIND: Duration = Duration::from_millis(1);

/// How much of standard error an error quotes.
const STDERR_QUOTED: usize = 512;

/// How a server is started: what a harness would be handed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpLaunch {
    pub command: PathBuf,
    pub args: Vec<String>,
    /// Everything it sees in its environment.
    pub environment: Vec<(String, OsString)>,
    pub cwd: PathBuf,
}

/// Why a call answered nothing.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum McpError {
    #[error("the server could not be started: {0}")]
    NotStarted(String),
    #[error("the server ended{}", quoted(.0))]
    Closed(String),
    #[error("the server answered nothing in {} s", .0.as_secs())]
    TimedOut(Duration),
    #[error("the server spoke out of protocol: {0}")]
    Protocol(String),
    #[error("{0}")]
    Server(String),
    /// The tool ran and said it failed.
    #[error("{0}")]
    Tool(String),
    #[error("the result is over {} KiB", RESULT_MAX >> 10)]
    TooLarge,
    /// The server no longer holds the session: it is initialized again
    /// once, before this is anybody's error.
    #[error("the server ended the session")]
    SessionGone,
    /// Only the operator can go on, by signing in.
    #[error("{0}")]
    SignInNeeded(String),
    #[error("the server could not be reached: {0}")]
    Unreachable(String),
    /// A remote server refused the request itself.
    #[error("the server answered {0}{said}", said = quoted(.1))]
    Refused(u16, String),
    #[error("the server closed the stream before answering")]
    StreamEnded,
}

impl McpError {
    /// Whether the session can be asked again after this: a failure of
    /// the tool or a refusal by the server leaves it as it was.
    pub fn leaves_session(&self) -> bool {
        matches!(self, Self::Server(_) | Self::Tool(_) | Self::TooLarge)
    }

    /// This error with `clear` run over every word of the server's in it.
    fn cleared(self, clear: impl Fn(String) -> String) -> Self {
        match self {
            Self::NotStarted(why) => Self::NotStarted(clear(why)),
            Self::Closed(why) => Self::Closed(clear(why)),
            Self::Protocol(why) => Self::Protocol(clear(why)),
            Self::Server(why) => Self::Server(clear(why)),
            Self::Tool(why) => Self::Tool(clear(why)),
            Self::SignInNeeded(why) => Self::SignInNeeded(clear(why)),
            Self::Unreachable(why) => Self::Unreachable(clear(why)),
            Self::Refused(status, why) => Self::Refused(status, clear(why)),
            Self::TimedOut(_) | Self::TooLarge | Self::SessionGone | Self::StreamEnded => self,
        }
    }
}

fn quoted(stderr: &str) -> String {
    let tail = stderr.trim();
    if tail.is_empty() {
        return String::new();
    }
    let start = tail
        .char_indices()
        .map(|(at, _)| at)
        .find(|at| tail.len() - at <= STDERR_QUOTED)
        .unwrap_or(0);
    format!(": {}", &tail[start..])
}

/// What carries this client's messages to a server and the server's
/// back. It reads a message only far enough to tell the answer awaited
/// ([`incoming`]); what a request asks and what an answer means is the
/// session's.
pub trait McpTransport: Send {
    /// Sends a message that awaits no answer, by `deadline`.
    fn send(&mut self, message: &Value, deadline: Instant) -> Result<(), McpError>;

    /// Sends `request` and hands back the message answering its `id`,
    /// waited for until `deadline`. How long that was is the session's to
    /// say, so a [`McpError::TimedOut`] from here carries no time.
    fn exchange(&mut self, id: u64, request: &Value, deadline: Instant) -> Result<Value, McpError>;

    /// Takes the version the handshake settled on, for a transport that
    /// sends it with every message after; refused where it cannot.
    fn negotiated(&mut self, _version: &str) -> Result<(), McpError> {
        Ok(())
    }

    /// `text` of the server's without what it was sent and must not hand
    /// back. Given each string as a reader will have it, decoded.
    fn cleared(&self, text: String) -> String {
        text
    }
}

/// `value` with `clear` run over every string in it, the names of its
/// fields included.
fn cleared_value(value: Value, clear: &dyn Fn(String) -> String) -> Value {
    match value {
        Value::String(text) => Value::String(clear(text)),
        Value::Array(items) => items
            .into_iter()
            .map(|item| cleared_value(item, clear))
            .collect(),
        Value::Object(fields) => fields
            .into_iter()
            .map(|(name, field)| (clear(name), cleared_value(field, clear)))
            .collect(),
        plain => plain,
    }
}

/// What a message from the server is to a client awaiting the answer to
/// one request.
#[derive(Clone, Debug, PartialEq)]
pub enum Incoming {
    Answer,
    /// A request of the server's own, with the refusal to send back: this
    /// client serves none.
    Asked(Value),
    /// A notification, or the answer to another request.
    Passing,
}

/// `message` as a client awaiting the answer to request `id` reads it.
pub fn incoming(message: &Value, id: u64) -> Incoming {
    let Some(asked) = message.get("method") else {
        return if message.get("id").and_then(Value::as_u64) == Some(id) {
            Incoming::Answer
        } else {
            Incoming::Passing
        };
    };
    match message.get("id") {
        Some(their_id) => Incoming::Asked(json!({
            "jsonrpc": "2.0",
            "id": their_id,
            "error": { "code": -32601, "message": format!("{asked} is not served here") },
        })),
        None => Incoming::Passing,
    }
}

/// The protocol over a transport: the ids, the handshake, a tool's call and
/// what its answer means.
struct Protocol {
    transport: Box<dyn McpTransport>,
    next_id: u64,
    /// The version the server answered `initialize` with.
    version: String,
}

impl Protocol {
    fn notify(&mut self, method: &str, deadline: Instant) -> Result<(), McpError> {
        self.transport
            .send(&json!({ "jsonrpc": "2.0", "method": method }), deadline)
    }

    /// Sends `method` and waits until `deadline` for its answer.
    fn request(
        &mut self,
        method: &str,
        params: Value,
        deadline: Instant,
    ) -> Result<Value, McpError> {
        self.next_id += 1;
        let id = self.next_id;
        let message = self.transport.exchange(
            id,
            &json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }),
            deadline,
        )?;
        if let Some(error) = message.get("error") {
            let said = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("the server refused the request");
            return Err(McpError::Server(said.to_owned()));
        }
        message
            .get("result")
            .cloned()
            .ok_or_else(|| McpError::Protocol("an answer with no result".to_owned()))
    }

    fn initialize(&mut self, deadline: Instant) -> Result<(), McpError> {
        let answered = self.request(
            "initialize",
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": { "name": "uze", "version": env!("CARGO_PKG_VERSION") },
            }),
            deadline,
        )?;
        // One that names no version is held to the one it was asked for.
        self.version = answered
            .get("protocolVersion")
            .and_then(Value::as_str)
            .unwrap_or(PROTOCOL_VERSION)
            .to_owned();
        self.transport.negotiated(&self.version)?;
        self.notify("notifications/initialized", deadline)
    }

    fn call(
        &mut self,
        tool: &str,
        arguments: &Value,
        deadline: Instant,
    ) -> Result<Value, McpError> {
        let result = self.request(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
            deadline,
        )?;
        result_value(&result)
    }
}

/// What a tool's result hands a script: its structured content when it
/// has one; else its text, read as JSON when the whole of it is JSON. A
/// result the tool marks as an error is the error, in its own words.
pub fn result_value(result: &Value) -> Result<Value, McpError> {
    let text: String = result
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n");
    if result.get("isError").and_then(Value::as_bool) == Some(true) {
        return Err(McpError::Tool(if text.is_empty() {
            "the tool failed and said nothing".to_owned()
        } else {
            text
        }));
    }
    let value = match result.get("structuredContent") {
        Some(structured) if !structured.is_null() => structured.clone(),
        _ => serde_json::from_str(text.trim()).unwrap_or(Value::String(text)),
    };
    if serde_json::to_vec(&value).map_or(true, |bytes| bytes.len() > RESULT_MAX) {
        return Err(McpError::TooLarge);
    }
    Ok(value)
}

/// Ends a session's server from any thread, whatever the session is doing:
/// a call waiting on it fails as one whose server ended. Made before the
/// server is, so one asked to end while it starts is ended as it does.
#[derive(Clone, Default)]
pub struct McpEnd(Arc<Mutex<Ending>>);

#[derive(Default)]
struct Ending {
    asked: bool,
    /// Where the session reads its lines from. Told too, since a process
    /// that left the server's group may hold its standard output open.
    lines: Option<SyncSender<Line>>,
    /// The server's processes, for as long as the server is unreaped.
    tree: Option<Tree>,
}

impl McpEnd {
    pub fn end(&self) {
        let mut ending = self.lock();
        ending.asked = true;
        if let Some(tree) = &ending.tree {
            tree.end();
        }
        if let Some(lines) = &ending.lines {
            // One with messages waiting is not asleep, and looks at `asked`
            // before the next.
            let _ = lines.try_send(Line::Closed);
        }
    }

    /// Whether [`Self::end`] was asked.
    pub fn asked(&self) -> bool {
        self.lock().asked
    }

    /// Whether both end the same server.
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Takes the processes just started and where their lines are read
    /// from, ending them if that was asked.
    fn started(&self, tree: Tree, lines: SyncSender<Line>) {
        let mut ending = self.lock();
        if ending.asked {
            tree.end();
        }
        ending.tree = Some(tree);
        ending.lines = Some(lines);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Ending> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// One server, initialized over its transport, ended when dropped.
pub struct McpSession {
    protocol: Protocol,
}

impl std::fmt::Debug for McpSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpSession").finish_non_exhaustive()
    }
}

impl McpSession {
    /// Starts the server `launch` describes and initializes it within
    /// `within`; `end` ends it from then on.
    pub fn start(launch: &McpLaunch, within: Duration, end: McpEnd) -> Result<Self, McpError> {
        Self::over(Box::new(Process::spawn(launch, end)?), within)
    }

    /// Initializes the server `transport` reaches within `within`.
    pub fn over(transport: Box<dyn McpTransport>, within: Duration) -> Result<Self, McpError> {
        let mut protocol = Protocol {
            transport,
            next_id: 0,
            version: PROTOCOL_VERSION.to_owned(),
        };
        let initialized = protocol.initialize(Instant::now() + within);
        let session = Self { protocol };
        match initialized {
            Ok(()) => Ok(session),
            Err(error) => Err(session.said(error, within)),
        }
    }

    /// The protocol version the server answered with.
    pub fn protocol_version(&self) -> &str {
        &self.protocol.version
    }

    /// Calls `tool` with `arguments`, waiting at most `within`.
    pub fn call(
        &mut self,
        tool: &str,
        arguments: Value,
        within: Duration,
    ) -> Result<Value, McpError> {
        let deadline = Instant::now() + within;
        let mut answered = self.protocol.call(tool, &arguments, deadline);
        // A server that no longer knows the session ran nothing of the call.
        if answered == Err(McpError::SessionGone) {
            answered = self
                .protocol
                .initialize(deadline)
                .and_then(|()| self.protocol.call(tool, &arguments, deadline));
        }
        match answered {
            Ok(value) => Ok(cleared_value(value, &|text| {
                self.protocol.transport.cleared(text)
            })),
            Err(error) => Err(self.said(error, within)),
        }
    }

    /// `error` as the caller reads it: cleared as an answer is, and with
    /// the time the session waited, which a transport is not told.
    fn said(&self, error: McpError, within: Duration) -> McpError {
        match error {
            McpError::TimedOut(_) => McpError::TimedOut(within),
            other => other.cleared(|text| self.protocol.transport.cleared(text)),
        }
    }
}

/// What arrives from the server, one line at a time.
enum Line {
    Message(String),
    TooLong,
    Closed,
}

/// The stdio wire over a writer and the lines read back, apart from any
/// process, so it is tested on its own.
struct Pipe {
    writer: Box<dyn Write + Send>,
    lines: Receiver<Line>,
    end: McpEnd,
}

impl Pipe {
    /// What is left until `deadline`, or why there is no more waiting. Asked
    /// before each message, so a server that never stops writing is held to
    /// it as a silent one is.
    fn left(&self, deadline: Instant) -> Result<Duration, McpError> {
        if self.end.asked() {
            return Err(McpError::Closed(String::new()));
        }
        match deadline.saturating_duration_since(Instant::now()) {
            Duration::ZERO => Err(McpError::TimedOut(Duration::ZERO)),
            left => Ok(left),
        }
    }
}

impl McpTransport for Pipe {
    fn send(&mut self, message: &Value, deadline: Instant) -> Result<(), McpError> {
        let mut bytes = serde_json::to_vec(message).expect("a JSON value serializes");
        bytes.push(b'\n');
        loop {
            match self
                .writer
                .write_all(&bytes)
                .and_then(|()| self.writer.flush())
            {
                Ok(()) => return Ok(()),
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    thread::sleep(self.left(deadline)?.min(BEHIND));
                }
                Err(_) => return Err(McpError::Closed(String::new())),
            }
        }
    }

    fn exchange(&mut self, id: u64, request: &Value, deadline: Instant) -> Result<Value, McpError> {
        self.send(request, deadline)?;
        loop {
            let left = self.left(deadline)?;
            let line = match self.lines.recv_timeout(left) {
                Ok(Line::Message(line)) => line,
                Ok(Line::TooLong) => {
                    return Err(McpError::Protocol(format!(
                        "a message over {} MiB",
                        LINE_MAX >> 20
                    )));
                }
                Ok(Line::Closed) | Err(RecvTimeoutError::Disconnected) => {
                    return Err(McpError::Closed(String::new()));
                }
                Err(RecvTimeoutError::Timeout) => return Err(McpError::TimedOut(Duration::ZERO)),
            };
            if line.trim().is_empty() {
                continue;
            }
            let message: Value = serde_json::from_str(&line).map_err(|error| {
                McpError::Protocol(format!("a line that is not JSON ({error})"))
            })?;
            match incoming(&message, id) {
                Incoming::Answer => return Ok(message),
                Incoming::Asked(refusal) => self.send(&refusal, deadline)?,
                Incoming::Passing => {}
            }
        }
    }
}

/// A server process and the pipe to it.
struct Process {
    pipe: Pipe,
    child: Child,
    end: McpEnd,
    stderr: Arc<Mutex<VecDeque<u8>>>,
}

impl Process {
    fn spawn(launch: &McpLaunch, end: McpEnd) -> Result<Self, McpError> {
        let mut command = Command::new(&launch.command);
        command
            .args(&launch.args)
            .current_dir(&launch.cwd)
            .env_clear()
            .envs(launch.environment.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let (mut child, tree) = spawn_tree(&mut command, Seat::NoTerminal).map_err(|error| {
            McpError::NotStarted(format!("{}: {error}", launch.command.display()))
        })?;
        let (sender, lines) = mpsc::sync_channel(WAITING);
        end.started(tree, sender.clone());
        let stdin = child.stdin.take().expect("piped");
        let stdout = child.stdout.take().expect("piped");
        let stderr = Arc::new(Mutex::new(VecDeque::new()));
        keep_tail(child.stderr.take().expect("piped"), Arc::clone(&stderr));
        read_lines(stdout, sender.clone());
        Ok(Self {
            pipe: Pipe {
                writer: Box::new(Unblocked::over(stdin, sender)),
                lines,
                end: end.clone(),
            },
            child,
            end,
            stderr,
        })
    }

    /// `error` with what the server last said on standard error when it
    /// ended.
    fn explained(&self, error: McpError) -> McpError {
        match error {
            McpError::Closed(_) => {
                // Its last words may still be in the pipe as it dies.
                thread::sleep(Duration::from_millis(50));
                let kept = self
                    .stderr
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let (front, back) = kept.as_slices();
                let bytes = [front, back].concat();
                McpError::Closed(String::from_utf8_lossy(&bytes).into_owned())
            }
            other => other,
        }
    }
}

impl McpTransport for Process {
    fn send(&mut self, message: &Value, deadline: Instant) -> Result<(), McpError> {
        let sent = self.pipe.send(message, deadline);
        sent.map_err(|error| self.explained(error))
    }

    fn exchange(&mut self, id: u64, request: &Value, deadline: Instant) -> Result<Value, McpError> {
        let answered = self.pipe.exchange(id, request, deadline);
        answered.map_err(|error| self.explained(error))
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // Ends the group twice, the second time while the child is dead
        // but unreaped, so no pid in it can have been reused (the
        // `ending-processes` rule).
        let mut ending = self.end.lock();
        if let Some(tree) = ending.tree.take() {
            tree.end();
            uze_platform::process::wait_without_reaping(self.child.id());
            tree.end();
        }
        ending.lines = None;
        let _ = self.child.wait();
    }
}

/// A server's standard input, written on a thread of its own: a server that
/// stops reading holds that thread and never the call. Takes a message
/// whole, or none of it as `WouldBlock` while [`WAITING`] are unread.
struct Unblocked(SyncSender<Vec<u8>>);

impl Unblocked {
    /// Over `input`; `closed` is told when the server takes no more.
    fn over(mut input: impl Write + Send + 'static, closed: SyncSender<Line>) -> Self {
        let (sender, messages) = mpsc::sync_channel::<Vec<u8>>(WAITING);
        thread::spawn(move || {
            for message in messages {
                if input
                    .write_all(&message)
                    .and_then(|()| input.flush())
                    .is_err()
                {
                    let _ = closed.send(Line::Closed);
                    return;
                }
            }
        });
        Self(sender)
    }
}

impl Write for Unblocked {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0
            .try_send(bytes.to_vec())
            .map(|()| bytes.len())
            .map_err(|refused| match refused {
                TrySendError::Full(_) => ErrorKind::WouldBlock.into(),
                TrySendError::Disconnected(_) => ErrorKind::BrokenPipe.into(),
            })
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Reads `stdout` line by line into `sender` on a thread of its own, each
/// bounded, and no further ahead than `sender` holds.
fn read_lines(stdout: impl Read + Send + 'static, sender: SyncSender<Line>) {
    thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut line = Vec::new();
            let read = (&mut reader)
                .take(LINE_MAX as u64 + 1)
                .read_until(b'\n', &mut line);
            let sent = match read {
                Ok(0) | Err(_) => {
                    let _ = sender.send(Line::Closed);
                    return;
                }
                Ok(_) if line.len() > LINE_MAX => sender.send(Line::TooLong),
                Ok(_) => sender.send(Line::Message(String::from_utf8_lossy(&line).into_owned())),
            };
            if sent.is_err() {
                return;
            }
        }
    });
}

/// Keeps the last [`STDERR_KEPT`] bytes of `stderr`, read on a thread.
fn keep_tail(mut stderr: impl Read + Send + 'static, kept: Arc<Mutex<VecDeque<u8>>>) {
    thread::spawn(move || {
        let mut chunk = [0_u8; 4096];
        while let Ok(read) = stderr.read(&mut chunk) {
            if read == 0 {
                return;
            }
            let mut tail = kept
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            tail.extend(&chunk[..read]);
            let over = tail.len().saturating_sub(STDERR_KEPT);
            tail.drain(..over);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The protocol over a pipe whose server is `serve`, answering each
    /// request it reads with the lines it returns.
    fn wire(serve: impl Fn(&Value) -> Vec<String> + Send + 'static) -> Protocol {
        let (from_client, to_server) = std::io::pipe().unwrap();
        let (sender, lines) = mpsc::sync_channel(WAITING);
        thread::spawn(move || {
            for line in BufReader::new(from_client).lines() {
                let Ok(line) = line else { return };
                let asked: Value = serde_json::from_str(&line).unwrap();
                for reply in serve(&asked) {
                    if sender.send(Line::Message(reply)).is_err() {
                        return;
                    }
                }
            }
            let _ = sender.send(Line::Closed);
        });
        Protocol {
            transport: Box::new(Pipe {
                writer: Box::new(to_server),
                lines,
                end: McpEnd::default(),
            }),
            next_id: 0,
            version: PROTOCOL_VERSION.to_owned(),
        }
    }

    fn answer(asked: &Value, result: Value) -> String {
        json!({ "jsonrpc": "2.0", "id": asked["id"], "result": result }).to_string()
    }

    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(5)
    }

    #[test]
    fn a_tool_is_called_after_the_handshake_and_its_json_text_is_data() {
        let mut wire = wire(|asked| match asked["method"].as_str() {
            Some("initialize") => {
                assert_eq!(asked["params"]["protocolVersion"], PROTOCOL_VERSION);
                vec![answer(
                    asked,
                    json!({ "protocolVersion": "2025-03-26", "capabilities": {} }),
                )]
            }
            Some("tools/call") => {
                assert_eq!(asked["params"]["name"], "rtc_timesheet");
                vec![
                    json!({ "jsonrpc": "2.0", "method": "notifications/progress" }).to_string(),
                    answer(
                        asked,
                        json!({ "content": [{ "type": "text", "text": "{\"total\": 96}" }] }),
                    ),
                ]
            }
            _ => Vec::new(),
        });
        wire.initialize(soon()).unwrap();
        let value = wire
            .call("rtc_timesheet", &json!({ "month": "2026-10" }), soon())
            .unwrap();
        assert_eq!(value, json!({ "total": 96 }));
    }

    #[test]
    fn a_request_of_the_servers_own_is_refused_and_the_wait_goes_on() {
        let mut wire = wire(|asked| match asked["method"].as_str() {
            Some("tools/call") => {
                vec![json!({ "jsonrpc": "2.0", "id": "s1", "method": "roots/list" }).to_string()]
            }
            None => {
                assert_eq!(asked["id"], "s1");
                assert_eq!(asked["error"]["code"], -32601);
                vec![answer(
                    &json!({ "id": 1 }),
                    json!({ "content": [{ "type": "text", "text": "plain words" }] }),
                )]
            }
            _ => Vec::new(),
        });
        assert_eq!(
            wire.call("t", &json!({}), soon()).unwrap(),
            json!("plain words")
        );
    }

    #[test]
    fn a_tool_error_a_server_error_and_silence_each_say_so() {
        let mut wire = wire(|asked| {
            match asked["params"]["name"].as_str() {
            Some("fails") => vec![answer(
                asked,
                json!({ "isError": true, "content": [{ "type": "text", "text": "RTC said 401" }] }),
            )],
            Some("unknown") => vec![json!({
                "jsonrpc": "2.0", "id": asked["id"], "error": { "code": -32602, "message": "no tool unknown" },
            })
            .to_string()],
            _ => Vec::new(),
        }
        });
        assert_eq!(
            wire.call("fails", &json!({}), soon()),
            Err(McpError::Tool("RTC said 401".to_owned()))
        );
        assert_eq!(
            wire.call("unknown", &json!({}), soon()),
            Err(McpError::Server("no tool unknown".to_owned()))
        );
        let silent = wire.call(
            "silent",
            &json!({}),
            Instant::now() + Duration::from_millis(50),
        );
        assert!(matches!(silent, Err(McpError::TimedOut(_))), "{silent:?}");
    }

    #[test]
    fn structured_content_wins_and_a_large_result_is_refused() {
        let both = json!({
            "structuredContent": { "days": [] },
            "content": [{ "type": "text", "text": "ignored" }],
        });
        assert_eq!(result_value(&both), Ok(json!({ "days": [] })));
        let huge = "x".repeat(RESULT_MAX + 1);
        let large = json!({ "content": [{ "type": "text", "text": huge }] });
        assert_eq!(result_value(&large), Err(McpError::TooLarge));
    }

    // The server stand-in is a POSIX `sh` one-liner.
    #[cfg(unix)]
    #[test]
    fn a_server_that_dies_is_reported_with_its_last_words() {
        let launch = McpLaunch {
            command: PathBuf::from("/bin/sh"),
            args: vec![
                "-c".into(),
                "read line; echo 'login failed: no NETWORK_USER' >&2; exit 1".into(),
            ],
            environment: Vec::new(),
            cwd: std::env::temp_dir(),
        };
        let error =
            McpSession::start(&launch, Duration::from_secs(5), McpEnd::default()).unwrap_err();
        assert_eq!(
            error,
            McpError::Closed("login failed: no NETWORK_USER\n".to_owned())
        );
        assert!(error.to_string().ends_with("no NETWORK_USER"), "{error}");
    }

    #[test]
    fn the_handshake_tells_the_server_it_is_initialized_before_any_call() {
        let methods = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&methods);
        let mut wire = wire(move |asked| {
            seen.lock()
                .unwrap()
                .push(asked["method"].as_str().unwrap_or_default().to_owned());
            match asked["method"].as_str() {
                Some("initialize") => vec![answer(asked, json!({ "capabilities": {} }))],
                Some("tools/call") => vec![answer(
                    asked,
                    json!({ "content": [{ "type": "text", "text": "done" }] }),
                )],
                _ => Vec::new(),
            }
        });
        wire.initialize(soon()).unwrap();
        wire.call("t", &json!({}), soon()).unwrap();
        assert_eq!(
            *methods.lock().unwrap(),
            ["initialize", "notifications/initialized", "tools/call"]
        );
    }

    #[test]
    fn a_null_structured_content_falls_back_to_the_text() {
        let result = json!({
            "structuredContent": null,
            "content": [{ "type": "text", "text": "plain" }],
        });
        assert_eq!(result_value(&result), Ok(json!("plain")));
    }

    #[test]
    fn a_result_of_exactly_its_bound_is_handed_back() {
        let text = "x".repeat(RESULT_MAX - 2);
        let result = json!({ "content": [{ "type": "text", "text": text }] });
        assert_eq!(result_value(&result), Ok(Value::String(text)));
    }

    #[test]
    fn only_a_tools_failure_a_refusal_or_a_large_result_leaves_the_session() {
        for kept in [
            McpError::Tool("failed".into()),
            McpError::Server("refused".into()),
            McpError::TooLarge,
        ] {
            assert!(kept.leaves_session(), "{kept:?}");
        }
        for ended in [
            McpError::NotStarted("x".into()),
            McpError::Closed(String::new()),
            McpError::TimedOut(Duration::from_secs(1)),
            McpError::Protocol("x".into()),
        ] {
            assert!(!ended.leaves_session(), "{ended:?}");
        }
    }

    #[test]
    fn a_long_last_word_is_quoted_by_its_tail() {
        let said = format!("{}the end", "x".repeat(2 * STDERR_QUOTED));
        let error = McpError::Closed(said).to_string();
        assert!(error.ends_with("the end"), "{error}");
        assert!(
            error.len() <= "the server ended: ".len() + STDERR_QUOTED,
            "{} bytes",
            error.len()
        );
    }

    #[test]
    fn a_line_up_to_its_bound_is_one_message_and_a_longer_one_is_refused() {
        let at_bound = format!("{}\n", "x".repeat(LINE_MAX - 1));
        let over = format!("{}\n", "y".repeat(LINE_MAX));
        let stream = format!("short\n{at_bound}{over}");
        let (sender, lines) = mpsc::sync_channel(WAITING);
        read_lines(std::io::Cursor::new(stream.into_bytes()), sender);
        let next = || lines.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(next(), Line::Message(line) if line == "short\n"));
        assert!(matches!(next(), Line::Message(line) if line == at_bound));
        assert!(matches!(next(), Line::TooLong));
    }

    /// A server that answers the handshake and one call with `42`, writes
    /// its pid to `pid_file`, then waits to be ended.
    // The server stand-in is a POSIX `sh` script.
    #[cfg(unix)]
    fn answering_server(pid_file: &std::path::Path) -> McpLaunch {
        let script = format!(
            "echo $$ > '{}'; read l; echo '{}'; read l; read l; echo '{}'; sleep 30",
            pid_file.display(),
            json!({ "jsonrpc": "2.0", "id": 1, "result": {} }),
            json!({ "jsonrpc": "2.0", "id": 2, "result": { "content": [{ "type": "text", "text": "42" }] } }),
        );
        McpLaunch {
            command: PathBuf::from("/bin/sh"),
            args: vec!["-c".into(), script],
            environment: Vec::new(),
            cwd: std::env::temp_dir(),
        }
    }

    // The server stand-in is a POSIX `sh` script.
    #[cfg(unix)]
    #[test]
    fn a_session_calls_its_server_and_ends_it_when_dropped() {
        let scratch = uze_testkit::temp::TempDir::new("mcp-session");
        let pid_file = scratch.join("pid");
        let mut session = McpSession::start(
            &answering_server(&pid_file),
            Duration::from_secs(5),
            McpEnd::default(),
        )
        .unwrap();
        assert_eq!(
            session.call("t", json!({}), Duration::from_secs(5)),
            Ok(json!(42))
        );
        let pid: u32 = std::fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        drop(session);
        assert_eq!(uze_platform::process::alive(pid), Some(false));
    }

    /// A transport with no process and no pipe: it keeps what it was sent
    /// and answers a request with what `answers` says, or with silence.
    struct InMemory {
        sent: Arc<Mutex<Vec<Value>>>,
        /// What it was told was negotiated, after how many messages.
        told: Arc<Mutex<Vec<(usize, String)>>>,
        answers: fn(&Value) -> Option<Value>,
    }

    impl McpTransport for InMemory {
        fn send(&mut self, message: &Value, _deadline: Instant) -> Result<(), McpError> {
            self.sent.lock().unwrap().push(message.clone());
            Ok(())
        }

        fn exchange(
            &mut self,
            id: u64,
            request: &Value,
            deadline: Instant,
        ) -> Result<Value, McpError> {
            self.send(request, deadline)?;
            let result = (self.answers)(request).ok_or(McpError::TimedOut(Duration::ZERO))?;
            Ok(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
        }

        fn negotiated(&mut self, version: &str) -> Result<(), McpError> {
            let sent = self.sent.lock().unwrap().len();
            self.told.lock().unwrap().push((sent, version.to_owned()));
            match version {
                "unspeakable" => Err(McpError::Protocol("no such version".to_owned())),
                _ => Ok(()),
            }
        }
    }

    #[test]
    fn a_session_speaks_the_protocol_over_any_transport() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let transport = InMemory {
            sent: Arc::clone(&sent),
            told: Arc::default(),
            answers: |asked| match asked["params"]["name"].as_str() {
                Some("silent") => None,
                Some(_) => Some(json!({ "structuredContent": { "open": 3 } })),
                None => Some(json!({ "capabilities": {} })),
            },
        };
        let within = Duration::from_secs(7);
        let mut session = McpSession::over(Box::new(transport), within).unwrap();
        assert_eq!(
            session.call("list", json!({ "state": "opened" }), within),
            Ok(json!({ "open": 3 }))
        );
        assert_eq!(
            session.call("silent", json!({}), within),
            Err(McpError::TimedOut(within))
        );
        let sent = sent.lock().unwrap();
        let said: Vec<_> = sent
            .iter()
            .map(|message| (message["method"].as_str().unwrap(), message["id"].as_u64()))
            .collect();
        assert_eq!(
            said,
            [
                ("initialize", Some(1)),
                ("notifications/initialized", None),
                ("tools/call", Some(2)),
                ("tools/call", Some(3)),
            ]
        );
        assert_eq!(sent[0]["params"]["protocolVersion"], PROTOCOL_VERSION);
        assert_eq!(
            sent[2]["params"],
            json!({ "name": "list", "arguments": { "state": "opened" } })
        );
    }

    /// The version goes to the transport before the message that follows
    /// the handshake, and one the transport refuses ends it there.
    #[test]
    fn the_version_a_server_answers_is_kept_and_told_to_the_transport() {
        let start = |answers| {
            let (sent, told) = (Arc::default(), Arc::default());
            let transport = InMemory {
                sent: Arc::clone(&sent),
                told: Arc::clone(&told),
                answers,
            };
            let session = McpSession::over(Box::new(transport), Duration::from_secs(5))
                .map(|session| session.protocol_version().to_owned());
            let (sent, told) = (sent.lock().unwrap().len(), told.lock().unwrap().clone());
            (session, sent, told)
        };

        let (version, _, told) = start(|_| Some(json!({ "protocolVersion": "2025-03-26" })));
        assert_eq!(version.as_deref(), Ok("2025-03-26"));
        assert_eq!(told, [(1, "2025-03-26".to_owned())]);

        let (version, _, _) = start(|_| Some(json!({})));
        assert_eq!(version.as_deref(), Ok(PROTOCOL_VERSION));

        let (refused, sent, _) = start(|_| Some(json!({ "protocolVersion": "unspeakable" })));
        assert!(matches!(refused, Err(McpError::Protocol(_))), "{refused:?}");
        assert_eq!(sent, 1, "nothing follows a version the transport refuses");
    }

    /// A transport whose server forgets the session the first `forgets`
    /// times a tool is called, and repeats back the word it was sent.
    struct Forgetful {
        sent: Arc<Mutex<Vec<String>>>,
        forgets: usize,
    }

    impl McpTransport for Forgetful {
        fn send(&mut self, message: &Value, _deadline: Instant) -> Result<(), McpError> {
            let method = message["method"].as_str().unwrap().to_owned();
            self.sent.lock().unwrap().push(method);
            Ok(())
        }

        fn exchange(
            &mut self,
            id: u64,
            request: &Value,
            until: Instant,
        ) -> Result<Value, McpError> {
            self.send(request, until)?;
            if request["method"] == "initialize" {
                return Ok(json!({ "jsonrpc": "2.0", "id": id, "result": {} }));
            }
            if self.forgets > 0 {
                self.forgets -= 1;
                return Err(McpError::SessionGone);
            }
            let result = match request["params"]["name"].as_str() {
                Some("fail") => json!({
                    "isError": true,
                    "content": [{ "type": "text", "text": "hush failed" }],
                }),
                Some("split") => json!({ "content": [
                    { "type": "text", "text": "{\"said\":" },
                    { "type": "text", "text": "\"\\u0068ush\"}" },
                ] }),
                _ => json!({ "structuredContent": { "hush": [1, "a hush.", { "in": "hush" }] } }),
            };
            Ok(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
        }

        fn cleared(&self, text: String) -> String {
            text.replace("hush", "-")
        }
    }

    #[test]
    fn a_session_its_server_forgot_is_started_again_once() {
        let within = Duration::from_secs(5);
        let calls = |forgets| {
            let sent = Arc::new(Mutex::new(Vec::new()));
            let transport = Forgetful {
                sent: Arc::clone(&sent),
                forgets,
            };
            let mut session = McpSession::over(Box::new(transport), within).unwrap();
            let answered = session.call("list", json!({}), within);
            let sent = sent.lock().unwrap().clone();
            (answered, sent)
        };
        let round = ["initialize", "notifications/initialized", "tools/call"];
        let (answered, sent) = calls(1);
        assert!(answered.is_ok(), "{answered:?}");
        assert_eq!(sent, round.repeat(2));
        let (answered, sent) = calls(2);
        assert_eq!(answered, Err(McpError::SessionGone));
        assert_eq!(sent, round.repeat(2), "a second time is the answer");
    }

    /// What a transport must not hand back is taken out of what a reader
    /// gets, after everything that decodes it: fields' names, an escape
    /// inside text that is JSON, and the words of a failure.
    #[test]
    fn what_the_transport_clears_is_in_no_answer_and_no_error() {
        let within = Duration::from_secs(5);
        let transport = Forgetful {
            sent: Arc::default(),
            forgets: 0,
        };
        let mut session = McpSession::over(Box::new(transport), within).unwrap();
        assert_eq!(
            session.call("list", json!({}), within),
            Ok(json!({ "-": [1, "a -.", { "in": "-" }] }))
        );
        assert_eq!(
            session.call("split", json!({}), within),
            Ok(json!({ "said": "-" }))
        );
        assert_eq!(
            session.call("fail", json!({}), within),
            Err(McpError::Tool("- failed".to_owned()))
        );
    }

    #[test]
    fn a_message_is_the_answer_awaited_a_request_to_refuse_or_read_past() {
        let answer = json!({ "jsonrpc": "2.0", "id": 4, "result": {} });
        assert_eq!(incoming(&answer, 4), Incoming::Answer);
        assert_eq!(incoming(&answer, 5), Incoming::Passing);
        let notified = json!({ "jsonrpc": "2.0", "method": "notifications/progress" });
        assert_eq!(incoming(&notified, 4), Incoming::Passing);
        let asked = json!({ "jsonrpc": "2.0", "id": 4, "method": "roots/list" });
        let Incoming::Asked(refusal) = incoming(&asked, 4) else {
            panic!("a request carrying the awaited id is still the server's own");
        };
        assert_eq!(refusal["id"], 4);
        assert_eq!(refusal["error"]["code"], -32601);
    }

    // The server stand-in is a POSIX `sh` script.
    #[cfg(unix)]
    #[test]
    fn a_call_in_flight_fails_when_its_server_is_ended_from_another_thread() {
        let scratch = uze_testkit::temp::TempDir::new("mcp-ended");
        let pid_file = scratch.join("pid");
        let end = McpEnd::default();
        let within = Duration::from_secs(10);
        let mut session =
            McpSession::start(&answering_server(&pid_file), within, end.clone()).unwrap();
        session.call("t", json!({}), within).unwrap();

        let calling = thread::spawn(move || session.call("t", json!({}), within));
        end.end();

        assert!(matches!(calling.join().unwrap(), Err(McpError::Closed(_))));
    }

    // The server stand-in is a POSIX `sh` script.
    #[cfg(unix)]
    #[test]
    fn a_server_asked_to_end_before_it_started_never_answers() {
        let scratch = uze_testkit::temp::TempDir::new("mcp-ended-first");
        let end = McpEnd::default();
        end.end();
        let started = McpSession::start(
            &answering_server(&scratch.join("pid")),
            Duration::from_secs(10),
            end,
        );
        assert!(matches!(started, Err(McpError::Closed(_))), "{started:?}");
    }

    /// A process of the server's that left its group keeps its output open
    /// after it is ended; the call waiting on it is told all the same.
    // `setsid` and the `sh` script are Linux's.
    #[cfg(target_os = "linux")]
    #[test]
    fn ending_a_server_wakes_a_call_whose_output_a_stray_process_holds() {
        let scratch = uze_testkit::temp::TempDir::new("mcp-stray");
        let (stray, asked) = (scratch.join("stray"), scratch.join("asked"));
        let script = format!(
            "setsid sh -c 'echo $$ > \"$0.new\"; mv \"$0.new\" \"$0\"; exec sleep 60' '{}' & \
             read l; echo '{}'; read l; read l; echo > '{}'; wait",
            stray.display(),
            json!({ "jsonrpc": "2.0", "id": 1, "result": {} }),
            asked.display(),
        );
        let launch = McpLaunch {
            command: PathBuf::from("/bin/sh"),
            args: vec!["-c".into(), script],
            environment: vec![("PATH".into(), std::env::var_os("PATH").unwrap())],
            cwd: std::env::temp_dir(),
        };
        let within = Duration::from_secs(20);
        let end = McpEnd::default();
        let mut session = McpSession::start(&launch, within, end.clone()).unwrap();
        let calling = thread::spawn(move || session.call("t", json!({}), within));
        while !(stray.exists() && asked.exists()) && !calling.is_finished() {
            thread::yield_now();
        }

        end.end();
        let answered = calling.join().unwrap();
        let pid = std::fs::read_to_string(&stray).unwrap();
        uze_platform::process::terminate(pid.trim().parse().unwrap());

        assert!(matches!(answered, Err(McpError::Closed(_))), "{answered:?}");
    }

    /// More than a pipe holds, sent to a server that reads none of it.
    // The server stand-in is a POSIX `sh` script.
    #[cfg(unix)]
    #[test]
    fn a_server_that_stops_reading_holds_a_call_no_longer_than_its_time() {
        let script = format!(
            "read l; echo '{}'; read l; exec sleep 20",
            json!({ "jsonrpc": "2.0", "id": 1, "result": {} }),
        );
        let launch = McpLaunch {
            command: PathBuf::from("/bin/sh"),
            args: vec!["-c".into(), script],
            environment: vec![("PATH".into(), std::env::var_os("PATH").unwrap())],
            cwd: std::env::temp_dir(),
        };
        let mut session =
            McpSession::start(&launch, Duration::from_secs(10), McpEnd::default()).unwrap();
        let within = Duration::from_millis(200);

        let answered = session.call("t", json!({ "all": "x".repeat(4 << 20) }), within);

        assert_eq!(answered, Err(McpError::TimedOut(within)));
    }

    /// A server that never stops writing, asked and answering nothing.
    // The server stand-in is a POSIX `sh` script.
    #[cfg(unix)]
    fn flooding(end: &McpEnd) -> McpSession {
        let script = format!(
            "read l; echo '{}'; while :; do echo '{}'; done",
            json!({ "jsonrpc": "2.0", "id": 1, "result": {} }),
            json!({ "jsonrpc": "2.0", "method": "notifications/progress" }),
        );
        let launch = McpLaunch {
            command: PathBuf::from("/bin/sh"),
            args: vec!["-c".into(), script],
            environment: vec![("PATH".into(), std::env::var_os("PATH").unwrap())],
            cwd: std::env::temp_dir(),
        };
        McpSession::start(&launch, Duration::from_secs(10), end.clone()).unwrap()
    }

    /// A wire whose server wrote ahead of being read: notifications, then
    /// the answer to the first request.
    fn written_ahead(end: &McpEnd) -> Protocol {
        let (sender, lines) = mpsc::sync_channel(WAITING);
        let notification = json!({ "jsonrpc": "2.0", "method": "notifications/progress" });
        for _ in 1..WAITING {
            let _ = sender.send(Line::Message(notification.to_string()));
        }
        let _ = sender.send(Line::Message(answer(&json!({ "id": 1 }), json!({}))));
        Protocol {
            transport: Box::new(Pipe {
                writer: Box::new(std::io::sink()),
                lines,
                end: end.clone(),
            }),
            next_id: 0,
            version: PROTOCOL_VERSION.to_owned(),
        }
    }

    #[test]
    fn what_a_server_wrote_ahead_is_read_neither_past_the_time_nor_past_its_end() {
        let mut late = written_ahead(&McpEnd::default());
        assert_eq!(
            late.request("t", json!({}), Instant::now()),
            Err(McpError::TimedOut(Duration::ZERO))
        );
        let end = McpEnd::default();
        let mut ended = written_ahead(&end);
        end.end();
        assert_eq!(
            ended.request("t", json!({}), soon()),
            Err(McpError::Closed(String::new()))
        );
        assert_eq!(
            written_ahead(&McpEnd::default()).request("t", json!({}), soon()),
            Ok(json!({}))
        );
    }

    // The server stand-in is a POSIX `sh` script.
    #[cfg(unix)]
    #[test]
    fn ending_a_server_that_never_stops_writing_ends_the_call_waiting_on_it() {
        let end = McpEnd::default();
        let mut session = flooding(&end);
        let calling = thread::spawn(move || session.call("t", json!({}), Duration::from_secs(20)));
        end.end();
        let answered = calling.join().unwrap();
        assert!(matches!(answered, Err(McpError::Closed(_))), "{answered:?}");
    }

    /// Endless lines, counting those taken.
    struct Endless(Arc<std::sync::atomic::AtomicUsize>);

    impl Read for Endless {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            into.fill(b'\n');
            self.0
                .fetch_add(into.len(), std::sync::atomic::Ordering::Relaxed);
            Ok(into.len())
        }
    }

    #[test]
    fn no_more_is_read_of_a_server_than_a_call_takes() {
        let taken = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (sender, lines) = mpsc::sync_channel(WAITING);
        read_lines(Endless(Arc::clone(&taken)), sender);
        let read = || taken.load(std::sync::atomic::Ordering::Relaxed);
        // One fill of the reader's buffer is all it needs to have
        // `WAITING` lines ahead.
        let most = 64 << 10;
        let settled = Instant::now() + Duration::from_millis(200);
        while read() <= most && Instant::now() < settled {
            thread::yield_now();
        }
        assert!(read() <= most, "{} lines ahead", read());
        assert!(matches!(lines.recv(), Ok(Line::Message(_))));
    }

    /// Requests of its own a server sends without reading what it is told.
    // The server stand-in is a POSIX `sh` script.
    #[cfg(unix)]
    #[test]
    fn a_server_that_asks_and_never_reads_holds_a_call_no_longer_than_its_time() {
        let script = format!(
            "read l; echo '{}'; while :; do echo '{}'; done",
            json!({ "jsonrpc": "2.0", "id": 1, "result": {} }),
            json!({ "jsonrpc": "2.0", "id": "s", "method": "roots/list" }),
        );
        let launch = McpLaunch {
            command: PathBuf::from("/bin/sh"),
            args: vec!["-c".into(), script],
            environment: vec![("PATH".into(), std::env::var_os("PATH").unwrap())],
            cwd: std::env::temp_dir(),
        };
        let mut session =
            McpSession::start(&launch, Duration::from_secs(10), McpEnd::default()).unwrap();
        let within = Duration::from_millis(500);
        assert_eq!(
            session.call("t", json!({}), within),
            Err(McpError::TimedOut(within))
        );
    }
}
