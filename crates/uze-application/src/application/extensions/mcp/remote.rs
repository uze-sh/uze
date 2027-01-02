//! A remote MCP server over Streamable HTTP, as a session's transport
//! (`extension-mcp-remote` D1, D2, D3, D20).
//!
//! Each message is one request. Its answer is a JSON body, or an event
//! stream read up to the event that answers: what the server asks of its
//! own in one is read past, since this client offers it nothing and has no
//! stream to say so on. The session is the id the server gave, sent with
//! every request after and given up with a `DELETE`.

use std::time::{Duration, Instant};

use serde_json::Value;
use uze_core::connections::Server;
use uze_core::machine::mcp::{Incoming, LINE_MAX, McpEnd, McpError, McpTransport, incoming};

use super::account::Account;
use super::http::{Events, Failure, Http, Request, Response};

/// How long the server is given to take the end of a session.
const ENDING: Duration = Duration::from_secs(1);

/// A session's id, and the sign-in it was opened under: another account is
/// never sent in it.
struct Session {
    id: String,
    under: Option<String>,
}

pub(super) struct Remote {
    http: Http,
    url: String,
    account: Account,
    end: McpEnd,
    session: Option<Session>,
    /// The version negotiated, once it was.
    version: Option<String>,
}

impl Remote {
    pub fn new(
        http: Http,
        server: Server,
        url: String,
        client_id: Option<String>,
        end: McpEnd,
    ) -> Self {
        Self {
            account: Account::new(http.clone(), server, url.clone(), client_id),
            http,
            url,
            end,
            session: None,
            version: None,
        }
    }

    /// Posts `message`, as another token once if the server refuses the
    /// first.
    fn post(
        &mut self,
        message: &Value,
        awaits: Option<u64>,
        deadline: Instant,
    ) -> Result<Response, McpError> {
        let end = self.end.clone();
        let stopped = || end.asked();
        self.account.ready(deadline, &stopped)?;
        let mut response = self.once(message, awaits, deadline, &stopped)?;
        if response.status == 401 {
            self.account.another(deadline, &stopped)?;
            response = self.once(message, awaits, deadline, &stopped)?;
            if response.status == 401 {
                return Err(self.account.refused());
            }
        }
        self.judged(response)
    }

    fn once(
        &mut self,
        message: &Value,
        awaits: Option<u64>,
        deadline: Instant,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Response, McpError> {
        let another_account = self
            .session
            .as_ref()
            .is_some_and(|session| session.under.as_deref() != self.account.sign_in());
        if another_account {
            self.session = None;
            return Err(McpError::SessionGone);
        }
        let body = message.to_string();
        let mut headers = self.headers();
        headers.push(("Content-Type", "application/json".to_owned()));
        let request = Request {
            method: "POST",
            url: &self.url,
            headers,
            body: Some(&body),
            within: deadline.saturating_duration_since(Instant::now()),
            most: LINE_MAX,
        };
        let mut events = Events::default();
        // JSON has no line that begins with `data:`, so what is not a
        // stream is never taken for the end of one.
        let mut enough = |bytes: &[u8]| match awaits {
            Some(id) => events
                .feed(bytes)
                .iter()
                .any(|event| answer_in(event, id).is_some()),
            None => true,
        };
        self.http
            .send(&request, &mut enough, stopped)
            .map_err(|failure| match failure {
                Failure::TimedOut => McpError::TimedOut(Duration::ZERO),
                Failure::Stopped => McpError::Closed(String::new()),
                Failure::TooLarge => McpError::TooLarge,
                Failure::Cut => McpError::StreamEnded,
                Failure::Unreachable(why) => McpError::Unreachable(why),
            })
    }

    /// What every request of the session carries.
    fn headers(&self) -> Vec<(&'static str, String)> {
        let accept = "application/json, text/event-stream".to_owned();
        let mut headers = vec![("Accept", accept)];
        if let Some(bearer) = self.account.bearer() {
            headers.push(("Authorization", format!("Bearer {}", bearer.expose())));
        }
        if let Some(version) = &self.version {
            headers.push(("MCP-Protocol-Version", version.clone()));
        }
        if let Some(session) = &self.session {
            headers.push(("MCP-Session-Id", session.id.clone()));
        }
        headers
    }

    /// `response` where the server took the request, or what it said
    /// instead.
    fn judged(&mut self, response: Response) -> Result<Response, McpError> {
        match response.status {
            _ if response.succeeded() => Ok(response),
            404 if self.session.take().is_some() => Err(McpError::SessionGone),
            300..=399 => Err(McpError::Protocol(format!(
                "it redirects to `{}`, and a redirect is not followed",
                response.header("Location").unwrap_or("nowhere")
            ))),
            status => Err(McpError::Refused(status, said_in(&response.body))),
        }
    }
}

impl McpTransport for Remote {
    fn send(&mut self, message: &Value, deadline: Instant) -> Result<(), McpError> {
        self.post(message, None, deadline).map(drop)
    }

    fn exchange(&mut self, id: u64, request: &Value, deadline: Instant) -> Result<Value, McpError> {
        let opens = request.get("method").and_then(Value::as_str) == Some("initialize");
        if opens {
            self.session = None;
            self.version = None;
        }
        let response = self.post(request, Some(id), deadline)?;
        if opens && let Some(given) = response.header("MCP-Session-Id") {
            self.session = Some(Session {
                id: session_id(given)?.to_owned(),
                under: self.account.sign_in().map(str::to_owned),
            });
        }
        answer_of(&response, id)
    }

    fn negotiated(&mut self, version: &str) -> Result<(), McpError> {
        let plain = |byte: u8| byte.is_ascii_alphanumeric() || b".-_".contains(&byte);
        if version.is_empty() || version.len() > 32 || !version.bytes().all(plain) {
            return Err(McpError::Protocol(
                "it named no version of the protocol".to_owned(),
            ));
        }
        self.version = Some(version.to_owned());
        Ok(())
    }

    fn cleared(&self, text: String) -> String {
        self.account.cleared(&text)
    }
}

impl Drop for Remote {
    /// Tells the server the session is over, under the sign-in it was
    /// opened with or not at all, and waits for no answer past [`ENDING`].
    fn drop(&mut self) {
        let Some(session) = &self.session else { return };
        if session.under.as_deref() != self.account.sign_in() || !self.account.stands() {
            return;
        }
        let request = Request {
            method: "DELETE",
            url: &self.url,
            headers: self.headers(),
            body: None,
            within: ENDING,
            most: LINE_MAX,
        };
        let _ = self.http.send(&request, &mut |_| true, &|| false);
    }
}

/// A session's id as it can be sent back: visible ASCII, and nothing that
/// would end a quoted value.
fn session_id(given: &str) -> Result<&str, McpError> {
    let visible = |byte: u8| (0x21..=0x7e).contains(&byte) && !b"\"\\".contains(&byte);
    if given.is_empty() || given.len() > 4096 || !given.bytes().all(visible) {
        return Err(McpError::Protocol(
            "it gave a session id that cannot be sent back".to_owned(),
        ));
    }
    Ok(given)
}

/// The message in `text` that answers request `id`. A server that could
/// not read the request answers it with an error and no id.
fn answer_in(text: &str, id: u64) -> Option<Value> {
    let message: Value = serde_json::from_str(text).ok()?;
    let unread = message.get("error").is_some() && message.get("id").is_some_and(Value::is_null);
    (unread || incoming(&message, id) == Incoming::Answer).then_some(message)
}

/// The answer to request `id` in `response`, by what it says it is.
fn answer_of(response: &Response, id: u64) -> Result<Value, McpError> {
    let kind = response.header("Content-Type").unwrap_or_default();
    let kind = kind.split(';').next().unwrap_or_default().trim();
    if kind.eq_ignore_ascii_case("text/event-stream") {
        return Events::default()
            .feed(&response.body)
            .iter()
            .find_map(|event| answer_in(event, id))
            .ok_or(McpError::StreamEnded);
    }
    if kind.eq_ignore_ascii_case("application/json") {
        return answer_in(&String::from_utf8_lossy(&response.body), id).ok_or_else(|| {
            McpError::Protocol("its JSON is not the answer to what was asked".to_owned())
        });
    }
    Err(McpError::Protocol(format!(
        "it answered {} with neither JSON nor an event stream",
        response.status
    )))
}

/// What the body of a refusal says, where it is JSON that says it.
fn said_in(body: &[u8]) -> String {
    let said: Value = serde_json::from_slice(body).unwrap_or_default();
    ["/error/message", "/error_description", "/message", "/error"]
        .iter()
        .find_map(|at| said.pointer(at).and_then(Value::as_str))
        .unwrap_or_default()
        .to_owned()
}

#[cfg(test)]
mod tests;
