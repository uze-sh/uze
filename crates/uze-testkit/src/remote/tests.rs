use std::process::Stdio;

use serde_json::{Value, json};

use super::{authorization::challenge_of, *};

const REDIRECT: &str = "http://127.0.0.1:4100/callback";

/// RFC 7636's own example.
#[test]
fn a_challenge_is_the_one_the_standard_gives() {
    assert_eq!(
        challenge_of("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

struct World {
    _scratch: crate::temp::TempDir,
    market: Market,
    curl: StandInCurl,
    authorization: Arc<AuthorizationServer>,
    server: Arc<McpServer>,
}

impl World {
    /// A server at `mcp.tracker.example`, signed in to at
    /// `auth.tracker.example`.
    fn new(label: &str) -> Self {
        let scratch = crate::temp::TempDir::new(label);
        let market = Market::open();
        let curl = market.curl(scratch.path());
        let authorization = Arc::new(AuthorizationServer::at("auth.tracker.example"));
        let server = Arc::new(McpServer::at(
            "https://mcp.tracker.example/mcp",
            Admission::SignedIn(Arc::clone(&authorization)),
        ));
        market.serve("auth.tracker.example", authorization.clone());
        market.serve("mcp.tracker.example", server.clone());
        Self {
            _scratch: scratch,
            market,
            curl,
            authorization,
            server,
        }
    }

    /// The status and the body `args` bring, `config` on standard input.
    fn ask(&self, args: &[&str], config: &str) -> (u16, Value) {
        let mut child = std::process::Command::new(&self.curl.path)
            .args(["-q", "--proto", "=https", "--silent", "--config", "-"])
            .args(["--write-out", "\n%{http_code}"])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(config.as_bytes()).unwrap();
        drop(stdin);
        let output = child.wait_with_output().unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        let (body, status) = text.rsplit_once('\n').unwrap();
        (
            status.parse().unwrap(),
            serde_json::from_str(body).unwrap_or_default(),
        )
    }

    fn token(&self, fields: &[(&str, &str)]) -> (u16, Value) {
        let body: Vec<String> = fields
            .iter()
            .map(|(name, value)| format!("{name}={}", authorization::encoded(value)))
            .collect();
        self.ask(
            &[&self.authorization.token_endpoint()],
            &format!("data-raw = \"{}\"", body.join("&")),
        )
    }
}

// The stand-in `curl` is a `/bin/sh` script, which only a Unix runs.
#[cfg(unix)]
#[test]
fn a_client_is_registered_approved_and_given_tokens_the_server_takes() {
    let world = World::new("market-sign-in");
    let (status, described) = world.ask(
        &["https://mcp.tracker.example/.well-known/oauth-protected-resource/mcp"],
        "",
    );
    assert_eq!(status, 200);
    assert_eq!(described["resource"], world.server.url());
    assert_eq!(
        described["authorization_servers"],
        json!(["https://auth.tracker.example"])
    );
    let (_, metadata) = world.ask(
        &["https://auth.tracker.example/.well-known/oauth-authorization-server"],
        "",
    );
    assert_eq!(
        metadata["code_challenge_methods_supported"],
        json!(["S256"])
    );
    let (status, client) = world.ask(
        &[metadata["registration_endpoint"].as_str().unwrap()],
        &format!("data-raw = \"{{\\\"redirect_uris\\\":[\\\"{REDIRECT}\\\"]}}\""),
    );
    assert_eq!(status, 201, "{client}");
    let client = client["client_id"].as_str().unwrap();

    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let approve = |redirect: &str| {
        world.market.browse(&format!(
            "{}?response_type=code&client_id={client}&redirect_uri={}&state=s1\
             &code_challenge={}&code_challenge_method=S256&resource={}",
            metadata["authorization_endpoint"].as_str().unwrap(),
            authorization::encoded(redirect),
            challenge_of(verifier),
            authorization::encoded(world.server.url()),
        ))
    };
    assert_eq!(approve("https://elsewhere.example/callback"), (400, None));
    let code = || {
        let (status, back) = approve("http://127.0.0.1:5200/callback");
        let back = back.unwrap();
        assert_eq!(status, 302);
        assert!(
            back.ends_with("&state=s1&iss=https%3A%2F%2Fauth.tracker.example"),
            "{back}"
        );
        let code = back.split(['?', '&']).nth(1).unwrap();
        code.strip_prefix("code=").unwrap().to_owned()
    };
    let exchange = |code: &str, verifier: &str| {
        world.token(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", client),
            ("redirect_uri", "http://127.0.0.1:5200/callback"),
            ("code_verifier", verifier),
            ("resource", world.server.url()),
        ])
    };
    let refused = exchange(&code(), "another-verifier");
    assert_eq!(refused, (400, json!({ "error": "invalid_grant" })));
    let code = code();
    let (status, tokens) = exchange(&code, verifier);
    assert_eq!(status, 200);
    let access = tokens["access_token"].as_str().unwrap();
    assert!(world.authorization.admits(access, world.server.url()));
    assert!(
        !world
            .authorization
            .admits(access, "https://other.example/mcp")
    );
    assert_eq!(exchange(&code, verifier).0, 400, "a code is used once");
}

// The stand-in `curl` is a `/bin/sh` script, which only a Unix runs.
#[cfg(unix)]
#[test]
fn a_refresh_token_rotates_and_a_spent_one_ends_the_sign_in() {
    let world = World::new("market-rotation");
    let issued = world.authorization.issue("client-1", world.server.url());
    let refresh = |token: &str| {
        world.token(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", token),
            ("client_id", "client-1"),
            ("resource", world.server.url()),
        ])
    };
    let (status, renewed) = refresh(&issued.refresh);
    assert_eq!(status, 200);
    let access = renewed["access_token"].as_str().unwrap();
    assert!(world.authorization.admits(access, world.server.url()));
    assert!(
        !world
            .authorization
            .admits(&issued.access, world.server.url())
    );

    assert_eq!(refresh(&issued.refresh).0, 400);
    assert!(!world.authorization.admits(access, world.server.url()));
    let latest = renewed["refresh_token"].as_str().unwrap();
    assert_eq!(refresh(latest).0, 400, "the whole grant ended");
}

/// The server is a strict one, so a client that passes here speaks the
/// protocol: see each thing it refuses.
// The stand-in `curl` is a `/bin/sh` script, which only a Unix runs.
#[cfg(unix)]
#[test]
fn the_server_holds_a_client_to_the_protocol() {
    let world = World::new("market-protocol");
    let issued = world.authorization.issue("client-1", world.server.url());
    let bearer = format!("header = \"Authorization: Bearer {}\"", issued.access);
    let accept = "header = \"Accept: application/json, text/event-stream\"";
    let version = "header = \"MCP-Protocol-Version: 2025-06-18\"";
    let call = "data-raw = \"{\\\"id\\\":1,\\\"method\\\":\\\"tools/list\\\"}\"";
    let post = |lines: &[&str]| world.ask(&[world.server.url()], &lines.join("\n")).0;
    assert_eq!(post(&[accept, version, call]), 401);
    assert_eq!(post(&[&bearer, version, call]), 406);
    assert_eq!(post(&[&bearer, accept, call]), 400);
    assert_eq!(post(&[&bearer, accept, version, call]), 400);
    let unknown = "header = \"MCP-Session-Id: nobody\"";
    assert_eq!(post(&[&bearer, accept, version, unknown, call]), 404);
    assert_eq!(world.server.received().len(), 5);
}

// The stand-in `curl` is a `/bin/sh` script, which only a Unix runs.
#[cfg(unix)]
#[test]
fn nothing_but_https_goes_through_and_no_name_leaves_the_machine() {
    let world = World::new("market-names");
    assert_eq!(world.ask(&["https://nobody.invalid/"], "").0, 404);
    assert!(world.curl.args().contains("https://nobody.invalid/"));
    let plain = std::process::Command::new(&world.curl.path)
        .arg("http://mcp.tracker.example/mcp")
        .output()
        .unwrap();
    assert!(!plain.status.success());
}

/// A vendor whose server signs in on its own host, and each way a server or
/// its authorization server can be told to be wrong.
// The stand-in `curl` is a `/bin/sh` script, which only a Unix runs.
#[cfg(unix)]
#[test]
fn one_host_serves_both_and_each_describes_itself_wrongly_when_told() {
    let world = World::new("market-one-host");
    let authorization = Arc::new(AuthorizationServer::at("forge.example"));
    let server = Arc::new(McpServer::at(
        "https://forge.example/api/v4/mcp",
        Admission::SignedIn(Arc::clone(&authorization)),
    ));
    world.market.serve("forge.example", authorization.clone());
    world.market.serve("forge.example", server.clone());
    let get = |path: &str| world.ask(&[&format!("https://forge.example{path}")], "");
    let resource = "/.well-known/oauth-protected-resource/api/v4/mcp";
    let metadata = "/.well-known/oauth-authorization-server";

    assert_eq!(get(resource).1["resource"], server.url());
    assert_eq!(get(metadata).1["issuer"], "https://forge.example");
    server.set(|knobs| knobs.claims_resource = Some("https://other.example/mcp".to_owned()));
    assert_eq!(get(resource).1["resource"], "https://other.example/mcp");
    authorization.set(|knobs| {
        knobs.claims_issuer = Some("https://other.example".to_owned());
        knobs.lists_s256 = false;
        knobs.registers = false;
    });
    let described = get(metadata).1;
    assert_eq!(described["issuer"], "https://other.example");
    assert_eq!(
        described["code_challenge_methods_supported"],
        json!(["plain"])
    );
    assert_eq!(described.get("registration_endpoint"), None);
    authorization.set(|knobs| knobs.oidc_only = true);
    assert_eq!(get(metadata).0, 404);
    assert_eq!(get("/.well-known/openid-configuration").0, 200);

    let approve = |client: &str| {
        let query = format!(
            "response_type=code&client_id={client}&redirect_uri={}&state=s&resource=r\
             &code_challenge_method=S256&code_challenge={}",
            authorization::encoded(REDIRECT),
            challenge_of("verifier")
        );
        let url = format!("https://forge.example/oauth/authorize?{query}");
        world.market.browse(&url).0
    };
    assert_eq!(approve("declared"), 400);
    authorization.knows_client("declared", REDIRECT);
    assert_eq!(approve("declared"), 302);

    let issued = authorization.issue("declared", server.url());
    assert!(authorization.admits(&issued.access, server.url()));
    let revoked = world.ask(
        &[&authorization.revocation_endpoint()],
        &format!("data-raw = \"token={}\"", issued.refresh),
    );
    assert_eq!(revoked.0, 200);
    assert!(!authorization.admits(&issued.access, server.url()));
}
