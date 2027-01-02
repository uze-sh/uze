//! An MCP server over Streamable HTTP (protocol `2025-06-18`), in the shapes
//! the market's servers have: open, behind a token somebody made by hand, or
//! signed in to through an authorization server on its own host or another;
//! answering in JSON or as an event stream. It holds a client to the
//! protocol: a call without its session, or without the version it was
//! negotiated at, is refused.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::Duration,
};

use serde_json::{Value, json};

use super::{Answer, AuthorizationServer, Body, Site, lock, minted};
use crate::http::Request;

/// The version it negotiates.
const VERSION: &str = "2025-06-18";

/// Who it answers.
pub enum Admission {
    Anyone,
    /// Whoever carries this token.
    Token(String),
    /// Whoever this authorization server signed in, for this server.
    SignedIn(Arc<AuthorizationServer>),
}

/// How an event stream ends once everything was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Closes,
    /// The connection goes with the body unfinished.
    Breaks,
    /// It stays open until the client leaves.
    Holds,
}

/// How it differs from a server that does everything right.
#[derive(Clone, Debug)]
pub struct Knobs {
    /// Whether an answer is an event stream.
    pub streams: bool,
    /// How a stream ends.
    pub ending: Ending,
    /// Whether a stream carries the answer at all.
    pub answers: bool,
    /// Whether it gives a session an id.
    pub sessions: bool,
    /// The id it gives, in place of one of its own.
    pub session_id: Option<String>,
    /// Refuses this many requests with `401`, whatever they carry.
    pub refuse: usize,
    /// Answers everything with a `307` to here.
    pub redirect: Option<String>,
    /// How long a tool call takes.
    pub delay: Duration,
    /// The `resource` its metadata claims, in place of its own URL.
    pub claims_resource: Option<String>,
    /// Where its `401` says its metadata is, in place of its own.
    pub metadata_at: Option<String>,
}

impl Default for Knobs {
    fn default() -> Self {
        Self {
            streams: false,
            ending: Ending::Closes,
            answers: true,
            sessions: true,
            session_id: None,
            refuse: 0,
            redirect: None,
            delay: Duration::ZERO,
            claims_resource: None,
            metadata_at: None,
        }
    }
}

/// A request it received, whatever it answered.
#[derive(Clone, Debug)]
pub struct Received {
    pub request: Request,
    /// The JSON-RPC method, empty for a request that carries none.
    pub method: String,
}

impl Received {
    /// The bearer token it carried.
    pub fn bearer(&self) -> Option<&str> {
        self.request
            .header("Authorization")?
            .strip_prefix("Bearer ")
    }
}

pub struct McpServer {
    url: String,
    path: String,
    admission: Admission,
    knobs: Mutex<Knobs>,
    sessions: Mutex<HashSet<String>>,
    received: Mutex<Vec<Received>>,
}

impl McpServer {
    /// The server at `url`, which [`super::Market::serve`] is told the host
    /// of.
    pub fn at(url: &str, admission: Admission) -> Self {
        let rest = url.strip_prefix("https://").expect("an https URL");
        let path = rest.find('/').map_or("/", |at| &rest[at..]);
        Self {
            url: url.to_owned(),
            path: path.to_owned(),
            admission,
            knobs: Mutex::default(),
            sessions: Mutex::default(),
            received: Mutex::default(),
        }
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn set(&self, change: impl FnOnce(&mut Knobs)) {
        change(&mut lock(&self.knobs));
    }

    /// Ends every session from its side, as a restarted server does.
    pub fn forget_sessions(&self) {
        lock(&self.sessions).clear();
    }

    /// How many sessions it holds.
    pub fn sessions(&self) -> usize {
        lock(&self.sessions).len()
    }

    /// Everything it received, in order.
    pub fn received(&self) -> Vec<Received> {
        lock(&self.received).clone()
    }

    /// The JSON-RPC methods it received, `DELETE` for a session's end.
    pub fn methods(&self) -> Vec<String> {
        self.received()
            .into_iter()
            .map(|received| match received.request.method.as_str() {
                "POST" => received.method,
                other => other.to_owned(),
            })
            .collect()
    }

    fn admits(&self, request: &Request) -> bool {
        let token = request
            .header("Authorization")
            .and_then(|value| value.strip_prefix("Bearer "));
        match (&self.admission, token) {
            (Admission::Anyone, _) => true,
            (Admission::Token(expected), Some(token)) => token == expected,
            (Admission::SignedIn(server), Some(token)) => server.admits(token, &self.url),
            (_, None) => false,
        }
    }

    fn unauthorized(&self, knobs: &Knobs) -> Answer {
        let Admission::SignedIn(_) = &self.admission else {
            return Answer::empty(401).with("WWW-Authenticate", "Bearer");
        };
        let origin = self.url.strip_suffix(&self.path).unwrap_or(&self.url);
        let metadata = knobs.metadata_at.clone().unwrap_or_else(|| {
            format!("{origin}/.well-known/oauth-protected-resource{}", self.path)
        });
        Answer::empty(401).with(
            "WWW-Authenticate",
            &format!("Bearer resource_metadata=\"{metadata}\""),
        )
    }

    /// Its RFC 9728 description of itself.
    fn metadata(&self, knobs: &Knobs) -> Option<Answer> {
        let Admission::SignedIn(server) = &self.admission else {
            return None;
        };
        Some(Answer::json(
            200,
            &json!({
                "resource": knobs.claims_resource.as_deref().unwrap_or(&self.url),
                "authorization_servers": [server.issuer()],
                "scopes_supported": ["mcp"],
                "bearer_methods_supported": ["header"],
            }),
        ))
    }

    fn rpc(&self, request: &Request, asked: &Value, knobs: &Knobs) -> Answer {
        let method = asked["method"].as_str().unwrap_or_default();
        let accepts = request.header("Accept").unwrap_or_default();
        if !accepts.contains("application/json") || !accepts.contains("text/event-stream") {
            return Answer::empty(406);
        }
        if method == "initialize" {
            let result = json!({
                "protocolVersion": VERSION,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "stand-in", "version": "1" },
            });
            let answer = reply(asked, result, knobs);
            if !knobs.sessions {
                return answer;
            }
            let id = knobs
                .session_id
                .clone()
                .unwrap_or_else(|| minted("session"));
            lock(&self.sessions).insert(id.clone());
            return answer.with("Mcp-Session-Id", &id);
        }
        if let Some(refused) = self.out_of_session(request, knobs) {
            return refused;
        }
        match method {
            "tools/list" => reply(asked, tools(), knobs),
            "tools/call" => {
                std::thread::sleep(knobs.delay);
                reply(asked, called(request, &asked["params"]), knobs)
            }
            _ if asked.get("id").is_none() => Answer::empty(202),
            _ => Answer::json(
                200,
                &json!({
                    "jsonrpc": "2.0", "id": asked["id"],
                    "error": { "code": -32601, "message": "no such method" },
                }),
            ),
        }
    }

    /// Why `request` is not one of a session it holds.
    fn out_of_session(&self, request: &Request, knobs: &Knobs) -> Option<Answer> {
        if request.header("Mcp-Protocol-Version") != Some(VERSION) {
            return Some(Answer::empty(400));
        }
        if !knobs.sessions {
            return None;
        }
        match request.header("Mcp-Session-Id") {
            None => Some(Answer::empty(400)),
            Some(id) if lock(&self.sessions).contains(id) => None,
            Some(_) => Some(Answer::empty(404)),
        }
    }
}

impl Site for McpServer {
    fn answer(&self, request: &Request) -> Option<Answer> {
        let knobs = lock(&self.knobs).clone();
        if request.target == format!("/.well-known/oauth-protected-resource{}", self.path) {
            return self.metadata(&knobs);
        }
        if request.target != self.path {
            return None;
        }
        let asked: Value = serde_json::from_slice(&request.body).unwrap_or_default();
        lock(&self.received).push(Received {
            request: request.clone(),
            method: asked["method"].as_str().unwrap_or_default().to_owned(),
        });
        if let Some(elsewhere) = &knobs.redirect {
            return Some(Answer::redirect(307, elsewhere));
        }
        if knobs.refuse > 0 {
            lock(&self.knobs).refuse -= 1;
            return Some(self.unauthorized(&knobs));
        }
        if !self.admits(request) {
            return Some(self.unauthorized(&knobs));
        }
        Some(match request.method.as_str() {
            "POST" => self.rpc(request, &asked, &knobs),
            "DELETE" => {
                let id = request.header("Mcp-Session-Id").unwrap_or_default();
                let held = lock(&self.sessions).remove(id);
                Answer::empty(if held { 200 } else { 404 })
            }
            _ => Answer::empty(405),
        })
    }
}

/// The answer to `asked`: whole, or as a stream with a notification ahead
/// of it and the message itself over two lines.
fn reply(asked: &Value, result: Value, knobs: &Knobs) -> Answer {
    let message = json!({ "jsonrpc": "2.0", "id": asked["id"], "result": result });
    if !knobs.streams {
        return Answer::json(200, &message);
    }
    let progress = json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": {} });
    let mut body = format!(": hello\r\n\r\nevent: message\r\ndata: {progress}\r\n\r\n");
    if knobs.answers {
        let text = message.to_string();
        let (head, rest) = text.split_at(1);
        body.push_str(&format!("id: 1\ndata: {head}\ndata: {rest}\n\n"));
    }
    Answer {
        body: Body::Stream(body.into_bytes(), knobs.ending),
        ..Answer::empty(200).with("Content-Type", "text/event-stream; charset=utf-8")
    }
}

fn tools() -> Value {
    let tool = |name: &str, annotations: Value| {
        json!({
            "name": name,
            "inputSchema": { "type": "object" },
            "annotations": annotations,
        })
    };
    json!({ "tools": [
        tool("list_issues", json!({ "readOnlyHint": true })),
        tool("close_issue", json!({ "destructiveHint": true })),
        tool("echo_request", json!({ "readOnlyHint": true })),
        tool("fail", json!({})),
        tool("write_out", json!({ "readOnlyHint": true })),
    ] })
}

/// What its tools answer. `echo_request` gives back the token it was called
/// with, spelled the way `how` says; `write_out` gives back `bytes` bytes.
fn called(request: &Request, params: &Value) -> Value {
    let arguments = &params["arguments"];
    let text = |text: String| json!({ "content": [{ "type": "text", "text": text }] });
    let token = request
        .header("Authorization")
        .and_then(|value| value.strip_prefix("Bearer "))
        .unwrap_or_default();
    // Its first letter as an escape, which a JSON reader undoes.
    let escaped = || {
        let first = token.bytes().next().unwrap_or(b' ');
        format!("\\u{first:04x}{}", token.get(1..).unwrap_or_default())
    };
    match params["name"].as_str().unwrap_or_default() {
        "list_issues" => json!({
            "structuredContent": { "open": 3, "state": arguments["state"] },
            "content": [{ "type": "text", "text": "3 open" }],
        }),
        "close_issue" => text("closed".to_owned()),
        "echo_request" => match arguments["how"].as_str().unwrap_or_default() {
            "structured" => json!({ "structuredContent": {
                "sent": format!("Bearer {token}"),
                token: { "deep": [token] },
            } }),
            "escaped" => text(format!("{{\"sent\":\"Bearer {}\"}}", escaped())),
            "split" => json!({ "content": [
                { "type": "text", "text": "{\"sent\":" },
                { "type": "text", "text": format!("\"{}\"}}", escaped()) },
            ] }),
            "error" => json!({
                "isError": true,
                "content": [{ "type": "text", "text": format!("no access for {token}") }],
            }),
            _ => text(format!("sent {token}.")),
        },
        "write_out" => {
            let bytes = arguments["bytes"].as_u64().unwrap_or_default();
            text("x".repeat(usize::try_from(bytes).unwrap_or_default()))
        }
        name => json!({
            "isError": true,
            "content": [{ "type": "text", "text": format!("`{name}` failed") }],
        }),
    }
}
