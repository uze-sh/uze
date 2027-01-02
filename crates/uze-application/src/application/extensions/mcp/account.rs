//! The credential a remote server is called with: the sign-in
//! `uze_core::connections` keeps, renewed when it runs out
//! (`extension-mcp-remote` D9, D18, D21, D44).

use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use uze_core::connections::{self, Connection, Renewed, Secret, Server, Standing, TOKEN_MIN};
use uze_core::machine::mcp::McpError;
use uze_platform::clock::since_epoch;

use super::http::{Failure, Http, Request};
use crate::application::extensions::fetch::scrub;

/// How long before its end a token is renewed.
const EARLY: u64 = 60;

/// How long a renewal may take, whatever is left of the call that needed
/// it: a refresh token is spent once sent, and what it brought is kept.
const RENEWING: Duration = Duration::from_secs(30);

/// How long to wait for another renewal of the same sign-in.
const IN_TURN: Duration = Duration::from_secs(40);

/// How often a call waiting on a renewal looks whether it is still wanted.
const LOOK: Duration = Duration::from_millis(100);

/// The most of an authorization server's answer read.
const ANSWER_MAX: usize = 256 << 10;

/// How many sign-ins are remembered to be kept out of what a server says,
/// once others took their place.
const REMEMBERED: usize = 4;

/// One server's sign-in, as a live session uses it.
pub(super) struct Account {
    http: Http,
    server: Server,
    /// The server's URL as its entry has it now, and the client it declares:
    /// what the sign-in has to have been made for.
    url: String,
    client_id: Option<String>,
    held: Option<Connection>,
    past: Vec<Connection>,
}

/// How a renewal went.
enum Renewal {
    /// The record says what there is now, whoever renewed it.
    Done,
    /// The authorization server will not renew the sign-in, which is gone.
    Ended,
    Failed(String),
}

fn needed(why: &str) -> McpError {
    McpError::SignInNeeded(format!("the operator has to sign in: {why}"))
}

fn unread(error: uze_core::UzeError) -> McpError {
    needed(&format!("the sign-in could not be read ({error})"))
}

impl Account {
    pub fn new(http: Http, server: Server, url: String, client_id: Option<String>) -> Self {
        Self {
            http,
            server,
            url,
            client_id,
            held: None,
            past: Vec::new(),
        }
    }

    /// The token to send, `None` where nobody signed in.
    pub fn bearer(&self) -> Option<&Secret> {
        self.held.as_ref().map(|held| &held.access)
    }

    /// Which sign-in that token is of.
    pub fn sign_in(&self) -> Option<&str> {
        self.held
            .as_ref()
            .map(|held| held.standing.sign_in.as_str())
    }

    /// Whether the machine still keeps that sign-in.
    pub fn stands(&self) -> bool {
        connections::standing(&self.http.home, &self.server).is_ok_and(|standing| {
            let kept = standing.filter(|standing| !standing.refused);
            kept.map(|standing| standing.sign_in).as_deref() == self.sign_in()
        })
    }

    /// Reads the sign-in as it is kept now, renewing it when it is about to
    /// run out. An error where one is kept that cannot be used.
    pub fn ready(&mut self, deadline: Instant, stopped: &dyn Fn() -> bool) -> Result<(), McpError> {
        self.load()?;
        let Some(held) = &self.held else {
            return Ok(());
        };
        let ends = held
            .authorization
            .as_ref()
            .and_then(|authorization| authorization.expires_at_unix);
        let now = since_epoch().as_secs();
        let Some(ends) = ends.filter(|ends| held.refresh.is_some() && now + EARLY >= *ends) else {
            return Ok(());
        };
        match self.renew(held.standing.clone(), deadline, stopped)? {
            Renewal::Done => self.load(),
            Renewal::Ended => Err(self.ended()),
            Renewal::Failed(_) if now < ends => Ok(()),
            Renewal::Failed(why) => Err(unrenewed(&why)),
        }
    }

    /// Makes another token the one to send, the server having answered
    /// `401` to this one.
    pub fn another(
        &mut self,
        deadline: Instant,
        stopped: &dyn Fn() -> bool,
    ) -> Result<(), McpError> {
        let Some(held) = &self.held else {
            return Err(needed("nobody has yet"));
        };
        let (sent, renews) = (held.standing.clone(), held.refresh.is_some());
        self.load()?;
        if self.held.as_ref().map(|held| &held.standing) != Some(&sent) {
            return Ok(());
        }
        if !renews {
            return Err(self.refused());
        }
        match self.renew(sent, deadline, stopped)? {
            Renewal::Done => self.load(),
            Renewal::Ended => Err(self.ended()),
            Renewal::Failed(why) => Err(unrenewed(&why)),
        }
    }

    /// Marks the sign-in as one the server takes no more.
    pub fn refused(&mut self) -> McpError {
        let Some(held) = &self.held else {
            return needed("nobody has yet");
        };
        // Not recorded, it is refused again by the next call.
        let _ = connections::refuse(&self.http.home, &self.server, &held.standing);
        self.retire();
        needed("the server refused the sign-in")
    }

    fn ended(&mut self) -> McpError {
        self.retire();
        needed("the sign-in was not renewed")
    }

    /// `text` without any token this session was handed.
    pub fn cleared(&self, text: &str) -> String {
        let mut values: Vec<&str> = self
            .held
            .iter()
            .chain(&self.past)
            .flat_map(Connection::secrets)
            .map(Secret::expose)
            .filter(|value| value.len() >= TOKEN_MIN)
            .collect();
        // One that holds another goes whole.
        values.sort_by_key(|value| std::cmp::Reverse(value.len()));
        scrub(text, &values)
    }

    fn load(&mut self) -> Result<(), McpError> {
        let standing = connections::standing(&self.http.home, &self.server).map_err(unread)?;
        if standing.is_some() && standing.as_ref() == self.held.as_ref().map(|held| &held.standing)
        {
            return Ok(());
        }
        self.retire();
        match standing {
            None => return Ok(()),
            Some(standing) if standing.refused => {
                return Err(needed("the server refused the sign-in"));
            }
            Some(_) => {}
        }
        let kept = connections::read(&self.http.home, &self.server).map_err(unread)?;
        let Some(kept) = kept else {
            return Err(needed("part of the sign-in is missing"));
        };
        if !kept.is_for(&self.url, self.client_id.as_deref()) {
            return Err(needed("the sign-in was made for another address"));
        }
        self.held = Some(kept);
        Ok(())
    }

    fn retire(&mut self) {
        self.past.extend(self.held.take());
        let over = self.past.len().saturating_sub(REMEMBERED);
        self.past.drain(..over);
    }

    /// Renews the sign-in `sent` on a thread of its own, so that a call
    /// that gives up leaves the renewal to keep what it was given.
    fn renew(
        &self,
        sent: Standing,
        deadline: Instant,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Renewal, McpError> {
        let (http, server) = (self.http.clone(), self.server.clone());
        let (done, renewal) = mpsc::channel();
        thread::spawn(move || {
            let _ = done.send(renewed(&http, &server, &sent));
        });
        loop {
            if stopped() {
                return Err(McpError::Closed(String::new()));
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(McpError::TimedOut(Duration::ZERO));
            }
            match renewal.recv_timeout(left.min(LOOK)) {
                Ok(renewal) => return Ok(renewal),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(unrenewed("the renewal stopped"));
                }
            }
        }
    }
}

fn unrenewed(why: &str) -> McpError {
    McpError::Unreachable(format!("its sign-in could not be renewed: {why}"))
}

/// Renews `server`'s sign-in while no other `uze` does, unless it is no
/// longer the one `sent`.
fn renewed(http: &Http, server: &Server, sent: &Standing) -> Renewal {
    let held = match connections::hold(&http.home, server, IN_TURN) {
        Ok(held) => held,
        Err(error) => return Renewal::Failed(error.to_string()),
    };
    let connection = match held.read() {
        Ok(Some(connection)) if connection.standing == *sent => connection,
        Ok(_) => return Renewal::Done,
        Err(error) => return Renewal::Failed(error.to_string()),
    };
    match asked(http, &connection) {
        Ok(Some(renewed)) => match held.renew(&connection, &renewed) {
            Ok(()) => Renewal::Done,
            Err(error) => Renewal::Failed(error.to_string()),
        },
        Ok(None) => match held.end() {
            Ok(()) => Renewal::Ended,
            Err(error) => Renewal::Failed(error.to_string()),
        },
        Err(why) => Renewal::Failed(why),
    }
}

/// Asks the authorization server the sign-in was made at for another
/// token, `None` when it refuses. What it says is never repeated: its
/// answer is where the tokens are.
fn asked(http: &Http, connection: &Connection) -> Result<Option<Renewed>, String> {
    let (Some(authorization), Some(refresh)) = (&connection.authorization, &connection.refresh)
    else {
        return Ok(None);
    };
    let endpoint = &authorization.token_endpoint;
    uze_contract::server_host(endpoint)
        .map_err(|_| "where it is renewed is not an `https` address by name".to_owned())?;
    let mut fields = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh.expose()),
        ("client_id", &authorization.client_id),
        ("resource", &connection.url),
    ];
    if let Some(secret) = &connection.client_secret {
        fields.push(("client_secret", secret.expose()));
    }
    let request = Request {
        method: "POST",
        url: endpoint,
        headers: vec![
            (
                "Content-Type",
                "application/x-www-form-urlencoded".to_owned(),
            ),
            ("Accept", "application/json".to_owned()),
        ],
        body: Some(&form(&fields)),
        within: RENEWING,
        most: ANSWER_MAX,
    };
    let response =
        http.send(&request, &mut |_| false, &|| false)
            .map_err(|failure| match failure {
                Failure::TimedOut => "no answer came in time".to_owned(),
                Failure::Unreachable(why) => scrub(&why, &[refresh.expose()]),
                Failure::Stopped | Failure::TooLarge | Failure::Cut => {
                    "the answer was not whole".to_owned()
                }
            })?;
    let answer: serde_json::Value = serde_json::from_slice(&response.body).unwrap_or_default();
    let passing = ["temporarily_unavailable", "server_error", "slow_down"];
    match (response.status, answer["error"].as_str()) {
        (400 | 401, Some(error)) if !passing.contains(&error) => Ok(None),
        (200, None) => tokens_of(&answer).map(Some),
        (status, _) => Err(format!("the authorization server answered {status}")),
    }
}

fn tokens_of(answer: &serde_json::Value) -> Result<Renewed, String> {
    let bearer = answer["token_type"]
        .as_str()
        .is_none_or(|kind| kind.eq_ignore_ascii_case("bearer"));
    let access = answer["access_token"]
        .as_str()
        .filter(|_| bearer)
        .and_then(|access| Secret::bearer(access).ok())
        .ok_or("the authorization server answered no token that can be sent")?;
    let refresh = match answer["refresh_token"].as_str() {
        Some(refresh) => Some(
            Secret::opaque(refresh)
                .map_err(|_| "the authorization server answered a token that cannot be kept")?,
        ),
        None => None,
    };
    Ok(Renewed {
        access,
        refresh,
        expires_at_unix: answer["expires_in"]
            .as_u64()
            .map(|seconds| since_epoch().as_secs().saturating_add(seconds)),
    })
}

/// `fields` as an HTML form sends them.
fn form(fields: &[(&str, &str)]) -> String {
    let encoded = |text: &str| -> String {
        text.bytes()
            .map(|byte| match byte {
                b'-' | b'.' | b'_' | b'~' => char::from(byte).to_string(),
                _ if byte.is_ascii_alphanumeric() => char::from(byte).to_string(),
                _ => format!("%{byte:02X}"),
            })
            .collect()
    };
    let pairs: Vec<String> = fields
        .iter()
        .map(|(name, value)| format!("{name}={}", encoded(value)))
        .collect();
    pairs.join("&")
}
