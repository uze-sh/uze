use std::path::Path;

use super::*;

fn forge() -> Server {
    server("forge@market", "gitlab")
}

fn server(plugin: &str, name: &str) -> Server {
    Server {
        plugin: PackageId::from_qualified(plugin, Path::new("plugin.json")).unwrap(),
        name: name.to_owned(),
    }
}

fn authorization() -> Authorization {
    Authorization {
        issuer: "https://gitlab.example".to_owned(),
        token_endpoint: "https://gitlab.example/oauth/token".to_owned(),
        revocation_endpoint: None,
        client_id: "registered".to_owned(),
        client_declared: false,
        scopes: vec!["mcp".to_owned()],
        expires_at_unix: Some(1_000),
    }
}

fn sign_in(access: &str, refresh: &str) -> SignIn {
    SignIn {
        url: "https://gitlab.example/api/v4/mcp".to_owned(),
        authorization: Some(authorization()),
        access: Secret::bearer(access).unwrap(),
        refresh: Some(Secret::opaque(refresh).unwrap()),
        client_secret: None,
    }
}

#[test]
fn a_bearer_token_is_one_word_of_a_header() {
    for taken in ["glpat-0123456789abc", "aZ09-._~+/aZ09-._~+/=="] {
        assert_eq!(Secret::bearer(taken).unwrap().expose(), taken);
    }
    let longest = "a".repeat(TOKEN_MAX);
    assert!(Secret::bearer(&longest).is_ok());
    for refused in [
        "",
        "====================",
        "short-token-123",
        "two words of a token",
        "line\nbreak-in-a-token",
        "quote\"in-a-token-value",
        "back\\slash-in-a-token",
        "pad=in-the-middle-of-it",
        "acentua\u{e7}\u{e3}o-in-a-token",
        &format!("{longest}a"),
    ] {
        assert!(Secret::bearer(refused).is_err(), "{refused:?}");
    }
}

#[test]
fn what_is_handed_back_to_its_server_is_printable_ascii() {
    assert!(Secret::opaque("a refresh \"token\"").is_ok());
    for refused in ["", "line\nbreak", "del\u{7f}", "\u{e9}"] {
        assert!(Secret::opaque(refused).is_err(), "{refused:?}");
    }
}

#[test]
fn a_secret_is_never_written_out() {
    let written = format!("{:?}", sign_in("glpat-0123456789abc", "refresh-value"));
    assert!(
        !written.contains("0123456789") && !written.contains("refresh-value"),
        "{written}"
    );
}

#[test]
fn a_value_is_split_to_what_the_smallest_store_holds() {
    let long: String = ('a'..='z').cycle().take(6_000).collect();
    let parts = parts_of(&long);
    assert_eq!(parts.len(), 3);
    assert!(parts.iter().all(|part| part.len() <= 2_560));
    assert_eq!(parts.concat(), long);
    assert_eq!(parts_of(&"a".repeat(PART)).len(), 1);
}

/// A sign-in is for the server its entry names now, with the client the
/// entry declares now.
#[test]
fn a_sign_in_is_for_its_own_url_and_client() {
    let connection = |authorization| Connection {
        standing: Standing {
            sign_in: "a".to_owned(),
            generation: 1,
            refused: false,
        },
        url: "https://gitlab.example/mcp".to_owned(),
        authorization,
        access: Secret::bearer("glpat-0123456789abc").unwrap(),
        refresh: None,
        client_secret: None,
    };
    let here = "https://gitlab.example/mcp";

    let registered = connection(Some(authorization()));
    assert!(registered.is_for(here, None));
    assert!(!registered.is_for("https://gitlab.example/other", None));
    assert!(!registered.is_for(here, Some("registered")));

    let declared = connection(Some(Authorization {
        client_declared: true,
        ..authorization()
    }));
    assert!(declared.is_for(here, Some("registered")));
    assert!(!declared.is_for(here, Some("another")));
    assert!(!declared.is_for(here, None));

    let pasted = connection(None);
    assert!(pasted.is_for(here, None) && pasted.is_for(here, Some("any")));
}

// Only where secrets are kept in a file: on macOS and Windows these would
// write to the operator's own Keychain or Credential Manager.
#[cfg(all(unix, not(target_os = "macos")))]
mod kept {
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;

    const ACCESS: &str = "access-token-0123456789";
    const LATER: &str = "access-token-9876543210";

    fn home(label: &str) -> (uze_testkit::temp::TempDir, UzeHome) {
        let scratch = uze_testkit::temp::TempDir::new(label);
        let home = UzeHome::at(scratch.join("uze"));
        (scratch, home)
    }

    /// Every file under `dir`, by its path from there, with its content.
    fn files(dir: &Path) -> Vec<(String, String)> {
        fn walk(root: &Path, dir: &Path, found: &mut Vec<(String, String)>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(root, &path, found);
                } else {
                    let name = path.strip_prefix(root).unwrap().display().to_string();
                    found.push((name, std::fs::read_to_string(&path).unwrap()));
                }
            }
        }
        let mut found = Vec::new();
        walk(dir, dir, &mut found);
        found.sort();
        found
    }

    fn tokens(home: &UzeHome, server: &Server) -> Vec<String> {
        let corner = Corner::of(home, server);
        let any = home.connection_secret_path(&server.plugin, &corner.name, "x");
        files(any.parent().unwrap())
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    fn renewed(access: &str, refresh: Option<&str>) -> Renewed {
        Renewed {
            access: Secret::bearer(access).unwrap(),
            refresh: refresh.map(|value| Secret::opaque(value).unwrap()),
            expires_at_unix: Some(9_000),
        }
    }

    #[test]
    fn a_sign_in_is_kept_apart_from_its_tokens_which_only_the_operator_reads() {
        let (_scratch, home) = home("connections-kept");
        assert!(read(&home, &forge()).unwrap().is_none());
        assert_eq!(standing(&home, &forge()).unwrap(), None);

        keep(&home, &forge(), &sign_in(ACCESS, "refresh-one")).unwrap();

        let kept = read(&home, &forge()).unwrap().expect("signed in");
        assert_eq!(kept.access.expose(), ACCESS);
        assert_eq!(kept.refresh.as_ref().unwrap().expose(), "refresh-one");
        assert_eq!(kept.authorization, Some(authorization()));
        assert_eq!(kept.url, "https://gitlab.example/api/v4/mcp");
        assert!(!kept.standing.refused);
        assert_eq!(
            standing(&home, &forge()).unwrap().as_ref(),
            Some(&kept.standing)
        );

        let corner = Corner::of(&home, &forge()).name;
        let plugin = &forge().plugin;
        for (name, content) in files(home.root()) {
            let holds = content.contains(ACCESS) || content.contains("refresh-one");
            assert_eq!(holds, name.contains("/tokens/"), "{name}");
        }
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let record = home.connection_path(plugin, &corner);
        assert_eq!(mode(&record), 0o600);
        for entry in tokens(&home, &forge()) {
            let file = home.connection_secret_path(plugin, &corner, &entry);
            assert_eq!(mode(&file), 0o600, "{entry}");
        }
    }

    #[test]
    fn a_token_longer_than_an_entry_comes_back_whole() {
        let (_scratch, home) = home("connections-long");
        let long: String = ('a'..='z').cycle().take(6_000).collect();
        keep(&home, &forge(), &sign_in(&long, "refresh-one")).unwrap();
        let corner = Corner::of(&home, &forge()).name;
        for entry in tokens(&home, &forge()) {
            let file = home.connection_secret_path(&forge().plugin, &corner, &entry);
            assert!(std::fs::metadata(&file).unwrap().len() <= 2_560, "{entry}");
        }
        assert_eq!(
            read(&home, &forge()).unwrap().unwrap().access.expose(),
            long
        );

        keep(&home, &forge(), &sign_in(ACCESS, "refresh-one")).unwrap();
        assert_eq!(
            tokens(&home, &forge()),
            ["2-access-0", "2-refresh-0"],
            "the longer token left no part behind"
        );
    }

    #[test]
    fn each_server_of_each_plugin_has_its_own_sign_in() {
        let (_scratch, home) = home("connections-apart");
        let others = [
            server("forge@market", "GitLab"),
            server("forge@market", "../gitlab"),
            server("other@market", "gitlab"),
        ];
        keep(&home, &forge(), &sign_in(ACCESS, "refresh-one")).unwrap();
        for other in &others {
            assert!(read(&home, other).unwrap().is_none(), "{other:?}");
            keep(&home, other, &sign_in(LATER, "refresh-two")).unwrap();
        }
        assert_eq!(
            read(&home, &forge()).unwrap().unwrap().access.expose(),
            ACCESS
        );
        for (name, _) in files(home.root()) {
            assert!(name.starts_with("state/connections/"), "{name}");
        }

        forget_plugin(&home, &forge().plugin).unwrap();
        for gone in [&forge(), &others[0], &others[1]] {
            assert!(read(&home, gone).unwrap().is_none(), "{gone:?}");
        }
        assert!(!home.plugin_connections_dir(&forge().plugin).exists());
        assert!(read(&home, &others[2]).unwrap().is_some());
        forget_plugin(&home, &forge().plugin).unwrap();
    }

    #[test]
    fn a_renewal_keeps_the_sign_in_and_what_it_was_not_given() {
        let (_scratch, home) = home("connections-renewed");
        let first = SignIn {
            client_secret: Some(Secret::opaque("client-secret").unwrap()),
            ..sign_in(ACCESS, "refresh-one")
        };
        keep(&home, &forge(), &first).unwrap();
        let before = read(&home, &forge()).unwrap().unwrap();

        let server = forge();
        let held = hold(&home, &server, LOCK_PATIENCE).unwrap();
        held.renew(&before, &renewed(LATER, Some("refresh-two")))
            .unwrap();
        let after = held.read().unwrap().unwrap();
        held.renew(&after, &renewed(ACCESS, None)).unwrap();
        drop(held);

        assert_eq!(after.access.expose(), LATER);
        assert_eq!(after.standing.sign_in, before.standing.sign_in);
        assert_ne!(after.standing, before.standing);
        assert_eq!(after.authorization.unwrap().expires_at_unix, Some(9_000));
        let last = read(&home, &forge()).unwrap().unwrap();
        assert_eq!(last.refresh.unwrap().expose(), "refresh-two");
        assert_eq!(last.client_secret.unwrap().expose(), "client-secret");
        assert_eq!(
            tokens(&home, &forge()),
            ["3-access-0", "3-client-0", "3-refresh-0"]
        );

        keep(&home, &forge(), &sign_in(ACCESS, "refresh-one")).unwrap();
        let again = standing(&home, &forge()).unwrap().unwrap();
        assert_ne!(again.sign_in, before.standing.sign_in);
    }

    /// A process killed between the tokens and the record leaves the
    /// sign-in as it was, and its leftovers go with the next write.
    #[test]
    fn a_replacement_that_did_not_finish_changes_nothing() {
        let (_scratch, home) = home("connections-killed");
        keep(&home, &forge(), &sign_in(ACCESS, "refresh-one")).unwrap();
        let server = forge();
        let corner = Corner::of(&home, &server);
        let long = Secret::bearer(&"k".repeat(5_000)).unwrap();
        corner.store(2, Kind::Access, Some(&long)).unwrap();

        let kept = read(&home, &forge()).unwrap().unwrap();
        assert_eq!(kept.access.expose(), ACCESS);

        keep(&home, &forge(), &sign_in(LATER, "refresh-two")).unwrap();
        let kept = read(&home, &forge()).unwrap().unwrap();
        assert_eq!(kept.access.expose(), LATER);
        assert_eq!(tokens(&home, &forge()), ["2-access-0", "2-refresh-0"]);
    }

    #[test]
    fn a_sign_in_replaced_while_it_is_read_is_read_again() {
        let (_scratch, home) = home("connections-moved");
        keep(&home, &forge(), &sign_in(ACCESS, "refresh-one")).unwrap();
        let server = forge();
        let corner = Corner::of(&home, &server);

        let mut replaced = false;
        let found = read_between(&corner, || {
            if !std::mem::replace(&mut replaced, true) {
                keep(&home, &server, &sign_in(LATER, "refresh-two")).unwrap();
            }
        });
        let found = found.unwrap().unwrap();
        assert_eq!(found.access.expose(), LATER);
        assert_eq!(found.refresh.unwrap().expose(), "refresh-two");

        let gone = read_between(&corner, || forget(&home, &server).unwrap());
        assert!(gone.unwrap().is_none());
    }

    #[test]
    fn a_sign_in_with_a_token_missing_is_none() {
        let (_scratch, home) = home("connections-missing");
        for missing in ["access", "refresh"] {
            keep(&home, &forge(), &sign_in(ACCESS, "refresh-one")).unwrap();
            let corner = Corner::of(&home, &forge()).name;
            let entry = tokens(&home, &forge())
                .into_iter()
                .find(|entry| entry.contains(missing))
                .unwrap();
            let file = home.connection_secret_path(&forge().plugin, &corner, &entry);
            std::fs::remove_file(file).unwrap();
            assert!(read(&home, &forge()).unwrap().is_none(), "{missing}");
        }
    }

    #[test]
    fn a_sign_out_leaves_no_token_and_holds_off_a_renewal() {
        let (_scratch, home) = home("connections-out");
        forget(&home, &forge()).unwrap();
        keep(&home, &forge(), &sign_in(ACCESS, "refresh-one")).unwrap();
        forget(&home, &forge()).unwrap();
        assert!(read(&home, &forge()).unwrap().is_none());
        for (name, content) in files(home.root()) {
            assert!(
                name.ends_with("signin.lock") && content.is_empty(),
                "{name}"
            );
        }

        let server = forge();
        let held = hold(&home, &server, LOCK_PATIENCE).unwrap();
        assert!(held.read().unwrap().is_none());
        assert!(
            hold(&home, &server, Duration::ZERO).is_err(),
            "one at a time"
        );
    }

    /// Only the sign-in the server refused is marked, never the one that
    /// took its place.
    #[test]
    fn a_refusal_is_of_the_sign_in_it_was_given_for() {
        let (_scratch, home) = home("connections-refused");
        keep(&home, &forge(), &sign_in(ACCESS, "refresh-one")).unwrap();
        let first = standing(&home, &forge()).unwrap().unwrap();
        refuse(&home, &forge(), &first).unwrap();
        assert!(standing(&home, &forge()).unwrap().unwrap().refused);

        keep(&home, &forge(), &sign_in(LATER, "refresh-two")).unwrap();
        refuse(&home, &forge(), &first).unwrap();
        assert!(!standing(&home, &forge()).unwrap().unwrap().refused);
    }

    #[test]
    fn a_record_nobody_can_read_is_no_sign_in_and_does_not_hold_the_next() {
        let (_scratch, home) = home("connections-unreadable");
        keep(&home, &forge(), &sign_in(ACCESS, "refresh-one")).unwrap();
        let corner = Corner::of(&home, &forge()).name;
        let record = home.connection_path(&forge().plugin, &corner);
        std::fs::write(&record, "{").unwrap();
        assert!(read(&home, &forge()).is_err());
        keep(&home, &forge(), &sign_in(LATER, "refresh-two")).unwrap();
        assert_eq!(
            read(&home, &forge()).unwrap().unwrap().access.expose(),
            LATER
        );

        std::fs::write(&record, "{").unwrap();
        forget_plugin(&home, &forge().plugin).unwrap();
        assert!(files(home.root()).is_empty());
    }
}
