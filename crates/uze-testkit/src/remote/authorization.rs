//! An OAuth 2.1 authorization server: RFC 8414 metadata (or OIDC's), Dynamic
//! Client Registration, the authorization-code flow with PKCE `S256` and a
//! `resource`, refresh tokens that rotate and end their whole grant when a
//! spent one comes back, and revocation.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use super::{Answer, Site, lock, minted};
use crate::http::{Request, base64};

/// How it differs from a server that does everything right.
#[derive(Clone, Debug)]
pub struct Knobs {
    /// Whether its metadata lists `S256`.
    pub lists_s256: bool,
    /// Whether it registers clients.
    pub registers: bool,
    /// Its metadata is OIDC's, and RFC 8414's is not served.
    pub oidc_only: bool,
    /// The issuer its metadata claims, in place of its own.
    pub claims_issuer: Option<String>,
    /// How long an access token lasts, in seconds.
    pub access_life: u64,
    /// Answers every token request with this status and no OAuth error.
    pub token_outage: Option<u16>,
    /// How long it takes over a token request.
    pub token_delay: Duration,
}

impl Default for Knobs {
    fn default() -> Self {
        Self {
            lists_s256: true,
            registers: true,
            oidc_only: false,
            claims_issuer: None,
            access_life: 3_600,
            token_outage: None,
            token_delay: Duration::ZERO,
        }
    }
}

/// What a token request brings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issued {
    pub access: String,
    pub refresh: String,
    pub expires_in: u64,
}

struct Client {
    redirects: Vec<String>,
}

struct Code {
    client: String,
    redirect: String,
    challenge: String,
    resource: String,
}

/// One sign-in's tokens.
struct Grant {
    client: String,
    resource: String,
    access: String,
    expires: Instant,
    refresh: String,
    spent: Vec<String>,
    ended: bool,
}

#[derive(Default)]
struct State {
    knobs: Knobs,
    clients: HashMap<String, Client>,
    codes: HashMap<String, Code>,
    grants: Vec<Grant>,
    /// Each token request's form, the values an operator keeps left out.
    asked: Vec<String>,
}

pub struct AuthorizationServer {
    issuer: String,
    state: Mutex<State>,
}

impl AuthorizationServer {
    /// A server whose issuer is `https://<host>`.
    pub fn at(host: &str) -> Self {
        Self {
            issuer: format!("https://{host}"),
            state: Mutex::default(),
        }
    }

    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    pub fn token_endpoint(&self) -> String {
        format!("{}/oauth/token", self.issuer)
    }

    pub fn revocation_endpoint(&self) -> String {
        format!("{}/oauth/revoke", self.issuer)
    }

    pub fn set(&self, change: impl FnOnce(&mut Knobs)) {
        change(&mut lock(&self.state).knobs);
    }

    /// Declares the client `id`, as its owner registers one by hand.
    pub fn knows_client(&self, id: &str, redirect: &str) {
        lock(&self.state).clients.insert(
            id.to_owned(),
            Client {
                redirects: vec![redirect.to_owned()],
            },
        );
    }

    /// A sign-in that already happened: the tokens `client` holds for
    /// `resource`.
    pub fn issue(&self, client: &str, resource: &str) -> Issued {
        let mut state = lock(&self.state);
        let life = state.knobs.access_life;
        let grant = Grant {
            client: client.to_owned(),
            resource: resource.to_owned(),
            access: minted("at"),
            expires: Instant::now() + Duration::from_secs(life),
            refresh: minted("rt"),
            spent: Vec::new(),
            ended: false,
        };
        let issued = issued(&grant, life);
        state.grants.push(grant);
        issued
    }

    /// Whether `access` is a live token for `resource`.
    pub fn admits(&self, access: &str, resource: &str) -> bool {
        lock(&self.state).grants.iter().any(|grant| {
            !grant.ended
                && grant.access == access
                && grant.resource == resource
                && grant.expires > Instant::now()
        })
    }

    /// Stops taking `access`, whatever time it had left.
    pub fn expire(&self, access: &str) {
        for grant in &mut lock(&self.state).grants {
            if grant.access == access {
                grant.expires = Instant::now();
            }
        }
    }

    /// Ends every sign-in, as a person revoking them on the vendor's page.
    pub fn end_every_grant(&self) {
        for grant in &mut lock(&self.state).grants {
            grant.ended = true;
        }
    }

    /// The `grant_type` and the other plain fields of each token request.
    pub fn token_requests(&self) -> Vec<String> {
        lock(&self.state).asked.clone()
    }

    fn metadata(&self) -> Value {
        let state = lock(&self.state);
        let knobs = &state.knobs;
        let mut metadata = json!({
            "issuer": knobs.claims_issuer.as_deref().unwrap_or(&self.issuer),
            "authorization_endpoint": format!("{}/oauth/authorize", self.issuer),
            "token_endpoint": self.token_endpoint(),
            "revocation_endpoint": self.revocation_endpoint(),
            "response_types_supported": ["code"],
            "grant_types_supported": ["authorization_code", "refresh_token"],
            "token_endpoint_auth_methods_supported": ["none"],
            "code_challenge_methods_supported": if knobs.lists_s256 { vec!["S256"] } else { vec!["plain"] },
            "authorization_response_iss_parameter_supported": true,
            "scopes_supported": ["mcp"],
        });
        if knobs.registers {
            metadata["registration_endpoint"] = json!(format!("{}/oauth/register", self.issuer));
        }
        metadata
    }

    fn register(&self, request: &Request) -> Answer {
        let asked: Value = serde_json::from_slice(&request.body).unwrap_or_default();
        let redirects: Vec<String> = asked["redirect_uris"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|redirect| redirect.as_str().map(str::to_owned))
            .collect();
        let mut state = lock(&self.state);
        if !state.knobs.registers {
            return Answer::empty(404);
        }
        if redirects.is_empty() {
            return refused("invalid_redirect_uri");
        }
        let id = minted("client");
        state.clients.insert(
            id.clone(),
            Client {
                redirects: redirects.clone(),
            },
        );
        Answer::json(
            201,
            &json!({
                "client_id": id,
                "client_name": asked["client_name"],
                "redirect_uris": redirects,
                "token_endpoint_auth_method": "none",
            }),
        )
    }

    /// The page where a person approves, who here always does.
    fn authorize(&self, query: &str) -> Answer {
        let asked = form(query);
        let field = |name: &str| asked.get(name).cloned().unwrap_or_default();
        let (client, redirect) = (field("client_id"), field("redirect_uri"));
        let mut state = lock(&self.state);
        let registered = state.clients.get(&client).is_some_and(|known| {
            known
                .redirects
                .iter()
                .any(|known| same_redirect(known, &redirect))
        });
        // Nothing is sent to a redirect nobody registered.
        if !registered {
            return Answer::empty(400);
        }
        let back = |outcome: &str| {
            let (issuer, state) = (encoded(&self.issuer), encoded(&field("state")));
            Answer::redirect(
                302,
                &format!("{redirect}?{outcome}&state={state}&iss={issuer}"),
            )
        };
        if field("response_type") != "code"
            || field("code_challenge_method") != "S256"
            || field("code_challenge").len() != 43
            || field("resource").is_empty()
        {
            return back("error=invalid_request");
        }
        let code = minted("code");
        state.codes.insert(
            code.clone(),
            Code {
                client,
                redirect: redirect.clone(),
                challenge: field("code_challenge"),
                resource: field("resource"),
            },
        );
        back(&format!("code={code}"))
    }

    fn token(&self, request: &Request) -> Answer {
        let asked = form(&String::from_utf8_lossy(&request.body));
        let field = |name: &str| asked.get(name).cloned().unwrap_or_default();
        let knobs = {
            let mut state = lock(&self.state);
            state.asked.push(format!(
                "{} client={} resource={}",
                field("grant_type"),
                field("client_id"),
                field("resource")
            ));
            state.knobs.clone()
        };
        std::thread::sleep(knobs.token_delay);
        if let Some(status) = knobs.token_outage {
            return Answer::empty(status);
        }
        if request.header("Content-Type") != Some("application/x-www-form-urlencoded") {
            return refused("invalid_request");
        }
        match field("grant_type").as_str() {
            "authorization_code" => self.exchange(&field),
            "refresh_token" => self.refresh(&field),
            _ => refused("unsupported_grant_type"),
        }
    }

    fn exchange(&self, field: &dyn Fn(&str) -> String) -> Answer {
        let code = lock(&self.state).codes.remove(&field("code"));
        let Some(code) = code else {
            return refused("invalid_grant");
        };
        if code.client != field("client_id")
            || code.redirect != field("redirect_uri")
            || code.resource != field("resource")
            || code.challenge != challenge_of(&field("code_verifier"))
        {
            return refused("invalid_grant");
        }
        answered(&self.issue(&code.client, &code.resource))
    }

    fn refresh(&self, field: &dyn Fn(&str) -> String) -> Answer {
        let sent = field("refresh_token");
        let mut state = lock(&self.state);
        let life = state.knobs.access_life;
        for grant in &mut state.grants {
            if grant.spent.contains(&sent) {
                grant.ended = true;
            }
            if grant.refresh != sent || grant.ended {
                continue;
            }
            if grant.client != field("client_id") || grant.resource != field("resource") {
                return refused("invalid_grant");
            }
            grant
                .spent
                .push(std::mem::replace(&mut grant.refresh, minted("rt")));
            grant.access = minted("at");
            grant.expires = Instant::now() + Duration::from_secs(life);
            return answered(&issued(grant, life));
        }
        refused("invalid_grant")
    }

    fn revoke(&self, request: &Request) -> Answer {
        let asked = form(&String::from_utf8_lossy(&request.body));
        let token = asked.get("token").cloned().unwrap_or_default();
        for grant in &mut lock(&self.state).grants {
            if grant.access == token || grant.refresh == token {
                grant.ended = true;
            }
        }
        Answer::empty(200)
    }
}

impl Site for AuthorizationServer {
    fn answer(&self, request: &Request) -> Option<Answer> {
        let (path, query) = request
            .target
            .split_once('?')
            .unwrap_or((&request.target, ""));
        let oidc_only = lock(&self.state).knobs.oidc_only;
        Some(match (request.method.as_str(), path) {
            ("GET", "/.well-known/oauth-authorization-server") if !oidc_only => {
                Answer::json(200, &self.metadata())
            }
            ("GET", "/.well-known/openid-configuration") if oidc_only => {
                Answer::json(200, &self.metadata())
            }
            ("POST", "/oauth/register") => self.register(request),
            ("GET", "/oauth/authorize") => self.authorize(query),
            ("POST", "/oauth/token") => self.token(request),
            ("POST", "/oauth/revoke") => self.revoke(request),
            _ => return None,
        })
    }
}

fn issued(grant: &Grant, expires_in: u64) -> Issued {
    Issued {
        access: grant.access.clone(),
        refresh: grant.refresh.clone(),
        expires_in,
    }
}

fn answered(issued: &Issued) -> Answer {
    Answer::json(
        200,
        &json!({
            "access_token": issued.access,
            "token_type": "Bearer",
            "expires_in": issued.expires_in,
            "refresh_token": issued.refresh,
            "scope": "mcp",
        }),
    )
}

fn refused(error: &str) -> Answer {
    Answer::json(400, &json!({ "error": error }))
}

/// RFC 8252: a loopback redirect matches whatever its port.
fn same_redirect(known: &str, asked: &str) -> bool {
    let portless = |url: &str| {
        let rest = url.strip_prefix("http://127.0.0.1")?;
        let path = rest.find('/').map_or("", |at| &rest[at..]);
        Some(path.to_owned())
    };
    known == asked || (portless(known).is_some() && portless(known) == portless(asked))
}

/// The `S256` challenge a verifier answers.
pub(super) fn challenge_of(verifier: &str) -> String {
    base64(&Sha256::digest(verifier.as_bytes()))
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_")
}

/// The fields of an `application/x-www-form-urlencoded` text.
fn form(text: &str) -> HashMap<String, String> {
    text.split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (decoded(name), decoded(value)))
        .collect()
}

fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let escaped = (bytes[at] == b'%')
            .then(|| text.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(if bytes[at] == b'+' { b' ' } else { bytes[at] });
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(super) fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}
