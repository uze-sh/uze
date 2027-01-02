use super::*;

#[test]
fn a_session_id_that_would_bend_the_request_is_refused() {
    assert_eq!(session_id("a-1.b~!"), Ok("a-1.b~!"));
    let long = "a".repeat(5_000);
    for refused in [
        "",
        "two words",
        "line\nbreak",
        "carriage\rreturn",
        "quo\"te",
        "back\\slash",
        "\u{e7}",
        &long,
    ] {
        assert!(
            matches!(session_id(refused), Err(McpError::Protocol(_))),
            "{refused:?}"
        );
    }
}

#[test]
fn a_refusal_is_told_in_the_servers_words_where_it_has_any() {
    for (body, said) in [
        (
            r#"{"error":{"message":"no such project"}}"#,
            "no such project",
        ),
        (
            r#"{"error":"invalid","error_description":"too old"}"#,
            "too old",
        ),
        (r#"{"message":"slow down"}"#, "slow down"),
        ("<html>", ""),
    ] {
        assert_eq!(said_in(body.as_bytes()), said);
    }
}

// The stand-in `curl` is a `/bin/sh` script, which only a Unix runs.
#[cfg(unix)]
mod over_loopback {
    use std::path::Path;
    use std::sync::Arc;

    use serde_json::json;
    use uze_core::UzeHome;
    use uze_core::machine::mcp::{McpSession, RESULT_MAX};
    use uze_core::store::PackageId;
    use uze_testkit::remote::{
        Admission, AuthorizationServer, Ending, Market, McpServer, StandInCurl,
    };

    use super::*;

    const URL: &str = "https://mcp.tracker.example/mcp";
    const WITHIN: Duration = Duration::from_secs(20);

    struct World {
        _scratch: uze_testkit::temp::TempDir,
        _market: Market,
        curl: StandInCurl,
        http: Http,
        server: Arc<McpServer>,
        authorization: Arc<AuthorizationServer>,
    }

    fn tracker() -> Server {
        Server {
            plugin: PackageId::from_qualified("forge@market", Path::new("plugin.json")).unwrap(),
            name: "tracker".to_owned(),
        }
    }

    fn transport(http: &Http, end: McpEnd) -> Remote {
        Remote::new(http.clone(), tracker(), URL.to_owned(), None, end)
    }

    impl World {
        fn new(label: &str, admission: fn(&Arc<AuthorizationServer>) -> Admission) -> Self {
            let scratch = uze_testkit::temp::TempDir::new(label);
            let market = Market::open();
            let curl = market.curl(scratch.path());
            let authorization = Arc::new(AuthorizationServer::at("auth.tracker.example"));
            let server = Arc::new(McpServer::at(URL, admission(&authorization)));
            market.serve("mcp.tracker.example", server.clone());
            market.serve("auth.tracker.example", authorization.clone());
            let http = Http {
                home: UzeHome::at(scratch.join("uze")),
                curl: curl.path.clone(),
                helper: None,
            };
            Self {
                _scratch: scratch,
                _market: market,
                curl,
                http,
                server,
                authorization,
            }
        }

        fn open(label: &str) -> Self {
            Self::new(label, |_| Admission::Anyone)
        }

        fn session(&self) -> Result<McpSession, McpError> {
            McpSession::over(Box::new(transport(&self.http, McpEnd::default())), WITHIN)
        }
    }

    #[test]
    fn a_session_is_held_to_what_the_server_negotiated() {
        for streams in [false, true] {
            let world = World::open("remote-session");
            world.server.set(|knobs| knobs.streams = streams);
            let mut session = world.session().unwrap();
            for state in ["opened", "closed"] {
                let answered = session.call("list_issues", json!({ "state": state }), WITHIN);
                assert_eq!(answered, Ok(json!({ "open": 3, "state": state })));
            }
            assert_eq!(world.server.sessions(), 1);
            drop(session);
            assert_eq!(world.server.sessions(), 0);

            let received = world.server.received();
            let first = &received[0].request;
            assert_eq!(first.header("MCP-Session-Id"), None);
            assert_eq!(first.header("MCP-Protocol-Version"), None);
            for later in &received[1..] {
                let header = |name| later.request.header(name);
                assert_eq!(header("MCP-Protocol-Version"), Some("2025-06-18"));
                assert!(header("MCP-Session-Id").is_some());
                assert_eq!(header("Authorization"), None);
            }
        }
    }

    #[test]
    fn a_server_that_gives_no_session_is_asked_to_end_none() {
        let world = World::open("remote-sessionless");
        world.server.set(|knobs| knobs.sessions = false);
        let mut session = world.session().unwrap();
        assert!(session.call("list_issues", json!({}), WITHIN).is_ok());
        drop(session);
        assert!(!world.server.methods().contains(&"DELETE".to_owned()));
    }

    /// The stream is not waited on past the event that answers, and one
    /// that ends without it is a failure rather than an empty result.
    #[test]
    fn a_stream_is_read_up_to_its_answer() {
        let world = World::open("remote-stream");
        world.server.set(|knobs| knobs.streams = true);
        for ending in [Ending::Holds, Ending::Breaks, Ending::Closes] {
            world.server.set(|knobs| knobs.ending = ending);
            let mut session = world.session().unwrap();
            let answered = session.call("list_issues", json!({}), WITHIN);
            assert!(answered.is_ok(), "{ending:?}: {answered:?}");
        }
        for ending in [Ending::Breaks, Ending::Closes] {
            let mut session = world.session().unwrap();
            world.server.set(|knobs| {
                knobs.answers = false;
                knobs.ending = ending;
            });
            let answered = session.call("list_issues", json!({}), WITHIN);
            assert_eq!(answered, Err(McpError::StreamEnded), "{ending:?}");
            world.server.set(|knobs| knobs.answers = true);
        }
    }

    #[test]
    fn a_call_ends_with_its_time_or_when_nobody_wants_it() {
        let world = World::open("remote-slow");
        world.server.set(|knobs| {
            knobs.streams = true;
            knobs.ending = Ending::Holds;
        });
        let end = McpEnd::default();
        let remote = transport(&world.http, end.clone());
        let mut session = McpSession::over(Box::new(remote), WITHIN).unwrap();
        world.server.set(|knobs| knobs.answers = false);
        let within = Duration::from_millis(300);
        assert_eq!(
            session.call("list_issues", json!({}), within),
            Err(McpError::TimedOut(within))
        );
        end.end();
        let started = Instant::now();
        let answered = session.call("list_issues", json!({}), WITHIN);
        assert!(matches!(answered, Err(McpError::Closed(_))), "{answered:?}");
        assert!(started.elapsed() < WITHIN);
    }

    #[test]
    fn a_session_the_server_forgot_is_opened_again_once() {
        let world = World::open("remote-forgotten");
        let mut session = world.session().unwrap();
        world.server.forget_sessions();
        assert!(session.call("list_issues", json!({}), WITHIN).is_ok());
        let round = ["initialize", "notifications/initialized", "tools/call"];
        assert_eq!(world.server.methods()[2], "tools/call");
        assert_eq!(world.server.methods()[3..], round);
    }

    #[test]
    fn a_redirect_is_followed_nowhere() {
        let world = World::open("remote-redirect");
        let elsewhere = Arc::new(McpServer::at(
            "https://other.example/mcp",
            Admission::Anyone,
        ));
        world._market.serve("other.example", elsewhere.clone());
        world
            .server
            .set(|knobs| knobs.redirect = Some(elsewhere.url().to_owned()));
        let refused = world.session().unwrap_err();
        assert!(refused.to_string().contains("redirect"), "{refused}");
        assert!(elsewhere.received().is_empty());
    }

    #[test]
    fn a_result_is_held_to_its_bound_and_a_long_request_goes_whole() {
        let world = World::open("remote-bounds");
        let mut session = world.session().unwrap();
        let written = |session: &mut McpSession, bytes: usize| {
            session.call("write_out", json!({ "bytes": bytes }), WITHIN)
        };
        let most = RESULT_MAX - 2;
        assert_eq!(written(&mut session, most), Ok("x".repeat(most).into()));
        assert_eq!(written(&mut session, most + 1), Err(McpError::TooLarge));
        assert_eq!(written(&mut session, LINE_MAX), Err(McpError::TooLarge));

        let state = "a \"long\"\n".repeat(40_000);
        let answered = session.call("list_issues", json!({ "state": state }), WITHIN);
        assert_eq!(answered.unwrap()["state"], state);
    }

    #[test]
    fn a_session_id_that_cannot_be_sent_back_ends_the_session() {
        let world = World::open("remote-session-id");
        world
            .server
            .set(|knobs| knobs.session_id = Some("quo\"te".to_owned()));
        let refused = world.session().unwrap_err();
        assert!(matches!(refused, McpError::Protocol(_)), "{refused:?}");
        assert_eq!(world.server.methods(), ["initialize"]);
    }

    #[test]
    fn a_host_nobody_answers_for_is_unreachable() {
        let scratch = uze_testkit::temp::TempDir::new("remote-nobody");
        let curl = scratch.join("curl");
        let script = b"#!/bin/sh\necho 'curl: (6) Could not resolve host' >&2\nexit 6\n";
        uze_testkit::process::install_executable(&curl, script);
        let http = Http {
            home: UzeHome::at(scratch.join("uze")),
            curl,
            helper: None,
        };
        let refused = McpSession::over(Box::new(transport(&http, McpEnd::default())), WITHIN);
        let refused = refused.unwrap_err().to_string();
        assert!(refused.contains("Could not resolve host"), "{refused}");
    }

    // Only where secrets are kept in a file: on macOS a sign-in would go to
    // the operator's own Keychain.
    #[cfg(not(target_os = "macos"))]
    mod signed_in {
        use uze_core::connections::{self, Authorization, Secret, SignIn, Standing};
        use uze_platform::clock::since_epoch;

        use super::*;

        const CLIENT: &str = "client-1";

        /// Where the process a test starts again finds its world.
        const AGAIN: &str = "UZE_TEST_RENEWING_HOME";

        fn keep(home: &UzeHome, url: &str, access: &str, oauth: Option<(&str, u64)>) {
            let sign_in = SignIn {
                url: url.to_owned(),
                authorization: oauth.map(|(_, lasts)| Authorization {
                    issuer: "https://auth.tracker.example".to_owned(),
                    token_endpoint: "https://auth.tracker.example/oauth/token".to_owned(),
                    revocation_endpoint: None,
                    client_id: CLIENT.to_owned(),
                    client_declared: false,
                    scopes: vec!["mcp".to_owned()],
                    expires_at_unix: Some(since_epoch().as_secs() + lasts),
                }),
                access: Secret::bearer(access).unwrap(),
                refresh: oauth.map(|(refresh, _)| Secret::opaque(refresh).unwrap()),
                client_secret: None,
            };
            connections::keep(home, &tracker(), &sign_in).unwrap();
        }

        impl World {
            fn guarded(label: &str) -> Self {
                Self::new(label, |server| Admission::SignedIn(Arc::clone(server)))
            }

            /// Signs the operator in, for a token that says it lasts `lasts`
            /// seconds.
            fn sign_in(&self, lasts: u64) -> uze_testkit::remote::Issued {
                let issued = self.authorization.issue(CLIENT, URL);
                keep(
                    &self.http.home,
                    URL,
                    &issued.access,
                    Some((&issued.refresh, lasts)),
                );
                issued
            }

            fn standing(&self) -> Option<Standing> {
                connections::standing(&self.http.home, &tracker()).unwrap()
            }

            fn access(&self) -> String {
                let kept = connections::read(&self.http.home, &tracker()).unwrap();
                kept.unwrap().access.expose().to_owned()
            }

            fn renewals(&self) -> usize {
                self.authorization.token_requests().len()
            }

            /// The bearer token of each request the server received.
            fn bearers(&self) -> Vec<Option<String>> {
                let received = self.server.received();
                let bearer = |one: &uze_testkit::remote::Received| one.bearer().map(str::to_owned);
                received.iter().map(bearer).collect()
            }
        }

        fn needs_sign_in(error: &McpError) -> bool {
            matches!(error, McpError::SignInNeeded(_))
        }

        #[test]
        fn a_call_carries_the_sign_in_where_no_other_program_sees_it() {
            let world = World::guarded("remote-signed-in");
            let issued = world.sign_in(3_600);
            let mut session = world.session().unwrap();
            assert!(session.call("list_issues", json!({}), WITHIN).is_ok());
            drop(session);
            assert_eq!(world.server.sessions(), 0, "its end was authorized too");
            assert_eq!(world.renewals(), 0);
            for bearer in world.bearers() {
                assert_eq!(bearer.as_deref(), Some(issued.access.as_str()));
            }
            for seen in [world.curl.args(), world.curl.environment()] {
                assert!(seen.contains("https") || seen.contains("PATH"));
                assert!(!seen.contains(&issued.access) && !seen.contains(&issued.refresh));
            }
        }

        #[test]
        fn a_server_nobody_signed_in_to_says_so_and_is_sent_no_credential() {
            let world = World::guarded("remote-nobody-signed-in");
            let refused = world.session().unwrap_err();
            assert!(needs_sign_in(&refused), "{refused:?}");
            assert_eq!(world.bearers(), [None]);
            assert_eq!(world.renewals(), 0);
        }

        #[test]
        fn a_sign_in_made_for_another_address_or_client_is_sent_nowhere() {
            let world = World::guarded("remote-elsewhere");
            let issued = world.authorization.issue(CLIENT, URL);
            let oauth = Some((issued.refresh.as_str(), 3_600));
            keep(
                &world.http.home,
                "https://old.tracker.example/mcp",
                &issued.access,
                oauth,
            );
            assert!(needs_sign_in(&world.session().unwrap_err()));

            keep(&world.http.home, URL, &issued.access, oauth);
            let declares = Remote::new(
                world.http.clone(),
                tracker(),
                URL.to_owned(),
                Some("another-client".to_owned()),
                McpEnd::default(),
            );
            let refused = McpSession::over(Box::new(declares), WITHIN).unwrap_err();
            assert!(needs_sign_in(&refused), "{refused:?}");
            assert!(world.server.received().is_empty());
            assert_eq!(world.renewals(), 0);
        }

        /// However the tool spells what it was sent: as it is, as the name
        /// of a field, escaped in JSON text, or that text in two blocks.
        #[test]
        fn no_answer_and_no_error_gives_the_token_back() {
            let world = World::guarded("remote-echo");
            let issued = world.sign_in(3_600);
            let mut session = world.session().unwrap();
            for how in ["plain", "structured", "escaped", "split", "error"] {
                let said = match session.call("echo_request", json!({ "how": how }), WITHIN) {
                    Ok(value) => value.to_string(),
                    Err(error) => error.to_string(),
                };
                assert!(said.contains("[secret]"), "{how}: {said}");
                assert!(!said.contains(&issued.access[1..]), "{how}: {said}");
            }
        }

        /// A server can hand back a token it was sent before this one.
        #[test]
        fn a_token_whose_place_another_took_is_still_cleared() {
            let world = World::guarded("remote-past");
            let (first, mut remote) = (
                world.sign_in(3_600),
                transport(&world.http, McpEnd::default()),
            );
            let soon = Instant::now() + WITHIN;
            remote.account.ready(soon, &|| false).unwrap();
            let second = world.sign_in(3_600);
            remote.account.ready(soon, &|| false).unwrap();
            let said = format!("{} then {}", first.access, second.access);
            assert_eq!(remote.cleared(said), "[secret] then [secret]");
        }

        #[test]
        fn a_token_about_to_run_out_is_renewed_before_it_is_sent() {
            let world = World::guarded("remote-early");
            let issued = world.sign_in(30);
            let mut session = world.session().unwrap();
            assert!(session.call("list_issues", json!({}), WITHIN).is_ok());
            assert_eq!(world.renewals(), 1);
            let asked = &world.authorization.token_requests()[0];
            assert_eq!(
                *asked,
                format!("refresh_token client={CLIENT} resource={URL}")
            );
            assert!(!world.bearers().contains(&Some(issued.access.clone())));
            assert_ne!(world.access(), issued.access);
            let args = world.curl.args();
            assert!(!args.contains(&issued.refresh), "{args}");
        }

        #[test]
        fn a_refused_token_is_renewed_once_and_the_call_repeated() {
            let world = World::guarded("remote-refused-once");
            let issued = world.sign_in(3_600);
            let mut session = world.session().unwrap();
            world.authorization.expire(&issued.access);
            assert!(session.call("list_issues", json!({}), WITHIN).is_ok());
            assert_eq!(world.renewals(), 1);
            let echoed = session.call("echo_request", json!({}), WITHIN).unwrap();
            assert_eq!(echoed, json!("sent [secret]."));

            world.server.set(|knobs| knobs.refuse = 2);
            let refused = session.call("list_issues", json!({}), WITHIN).unwrap_err();
            assert!(needs_sign_in(&refused), "{refused:?}");
            assert_eq!(world.renewals(), 2);
            assert!(world.standing().unwrap().refused);
            drop(session);
            let received = world.server.received().len();
            assert!(needs_sign_in(&world.session().unwrap_err()));
            assert_eq!(world.server.received().len(), received, "nothing was sent");
            let args = world.curl.args();
            assert!(!args.contains(".well-known"), "no discovery: {args}");
        }

        /// What another process renewed is used as it is: the refresh token
        /// this one remembers is spent.
        #[test]
        fn a_token_another_renewed_is_used_without_renewing_again() {
            let world = World::guarded("remote-renewed-elsewhere");
            let first = world.sign_in(3_600);
            let mut session = world.session().unwrap();
            let remote = transport(&world.http, McpEnd::default());
            let mut elsewhere = McpSession::over(Box::new(remote), WITHIN).unwrap();
            world.authorization.expire(&first.access);
            assert!(elsewhere.call("list_issues", json!({}), WITHIN).is_ok());
            assert!(session.call("list_issues", json!({}), WITHIN).is_ok());
            assert_eq!(world.renewals(), 1);
        }

        #[test]
        fn a_refused_refresh_token_ends_the_sign_in() {
            let world = World::guarded("remote-ended");
            world.sign_in(0);
            world.authorization.end_every_grant();
            let refused = world.session().unwrap_err();
            assert!(needs_sign_in(&refused), "{refused:?}");
            assert_eq!(world.standing(), None, "the tokens are gone");
            assert!(world.server.received().is_empty());
        }

        #[test]
        fn an_authorization_server_that_is_down_costs_no_sign_in() {
            let world = World::guarded("remote-down");
            let issued = world.sign_in(30);
            world
                .authorization
                .set(|knobs| knobs.token_outage = Some(503));
            let mut session = world.session().unwrap();
            assert!(session.call("list_issues", json!({}), WITHIN).is_ok());
            assert_eq!(world.access(), issued.access);

            keep(
                &world.http.home,
                URL,
                &issued.access,
                Some((&issued.refresh, 0)),
            );
            let refused = world.session().unwrap_err();
            assert!(matches!(refused, McpError::Unreachable(_)), "{refused:?}");
            assert!(refused.to_string().contains("503"), "{refused}");
            world.authorization.set(|knobs| knobs.token_outage = None);
            assert!(world.session().is_ok());
        }

        /// A call that gives up does not take back a refresh token already
        /// spent: what it bought is kept.
        #[test]
        fn a_renewal_outlives_the_call_that_asked_for_it() {
            let world = World::guarded("remote-outlived");
            let issued = world.sign_in(0);
            world
                .authorization
                .set(|knobs| knobs.token_delay = Duration::from_millis(500));
            let remote = transport(&world.http, McpEnd::default());
            let refused = McpSession::over(Box::new(remote), Duration::from_millis(200));
            assert!(matches!(refused, Err(McpError::TimedOut(_))), "{refused:?}");
            // The next waits for that renewal to be kept, and uses it.
            assert!(world.session().is_ok());
            assert_eq!(world.renewals(), 1);
            assert_ne!(world.access(), issued.access);
        }

        #[test]
        fn a_pasted_token_is_sent_as_it_is_and_refused_for_good() {
            let world = World::new("remote-pasted", |_| {
                Admission::Token("glpat-0123456789abc".to_owned())
            });
            keep(&world.http.home, URL, "glpat-0123456789abc", None);
            let mut session = world.session().unwrap();
            assert!(session.call("list_issues", json!({}), WITHIN).is_ok());
            drop(session);
            keep(&world.http.home, URL, "glpat-of-somebody-else", None);
            assert!(needs_sign_in(&world.session().unwrap_err()));
            assert!(world.standing().unwrap().refused);
        }

        /// A session belongs to the account it was opened with: signing in
        /// as another opens another, and signing out sends nothing more in
        /// either's name.
        #[test]
        fn another_sign_in_is_another_session() {
            let world = World::guarded("remote-another");
            world.sign_in(3_600);
            let mut session = world.session().unwrap();
            let second = world.sign_in(3_600);
            assert!(session.call("list_issues", json!({}), WITHIN).is_ok());
            let received = world.server.received();
            let last = received.last().unwrap();
            assert_eq!(last.bearer(), Some(second.access.as_str()));
            let first_id = received[1].request.header("MCP-Session-Id");
            assert_ne!(last.request.header("MCP-Session-Id"), first_id);

            connections::forget(&world.http.home, &tracker()).unwrap();
            drop(session);
            assert!(!world.server.methods().contains(&"DELETE".to_owned()));
        }

        /// Run by [`two_processes_renew_a_sign_in_once`] in a process of
        /// its own; on its own it has no world and does nothing.
        #[test]
        fn one_process_of_several_renewing() {
            let Some(home) = std::env::var_os(AGAIN) else {
                return;
            };
            let home = std::path::PathBuf::from(home);
            let http = Http {
                curl: home.with_file_name("curl"),
                home: UzeHome::at(home),
                helper: None,
            };
            let remote = transport(&http, McpEnd::default());
            let mut session = McpSession::over(Box::new(remote), WITHIN).unwrap();
            assert!(session.call("list_issues", json!({}), WITHIN).is_ok());
        }

        #[test]
        fn two_processes_renew_a_sign_in_once() {
            let world = World::guarded("remote-processes");
            world.sign_in(0);
            // Long enough for every process to find the same stale token.
            world
                .authorization
                .set(|knobs| knobs.token_delay = Duration::from_millis(700));
            let path = module_path!().split_once("::").unwrap().1;
            let name = format!("{path}::one_process_of_several_renewing");
            let started: Vec<_> = (0..3)
                .map(|_| {
                    std::process::Command::new(std::env::current_exe().unwrap())
                        .args(["--exact", &name])
                        .env(AGAIN, world.http.home.root())
                        .stdout(std::process::Stdio::piped())
                        .spawn()
                        .unwrap()
                })
                .collect();
            for process in started {
                let output = process.wait_with_output().unwrap();
                let said = String::from_utf8_lossy(&output.stdout).into_owned();
                assert!(output.status.success(), "{said}");
                assert!(said.contains("1 passed"), "{said}");
            }
            assert_eq!(world.renewals(), 1);
            assert!(!world.standing().unwrap().refused);
        }
    }
}
