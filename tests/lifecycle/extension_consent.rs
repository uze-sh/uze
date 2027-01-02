//! Consent to the `gsd` extensions, from install to removal, on
//! real files: the band wants `read:checkout` and declares a script, so it
//! asks for consent and then for enabling in each project; the panel draws
//! from fixtures alone and asks for nothing. Saves in the linked working
//! tree are updates, judged by grant set.

use std::fs;
use std::path::{Path, PathBuf};

use uze_application::{
    Asker, ExtensionIdentity, ExtensionState, InstalledExtension, UzeApplication,
};
use uze_contract::Grant;
use uze_core::UzeHome;
use uze_testkit::temp::TestEnvironment;

const MARKET: &str = "studio";

fn installed_from_a_linked_marketplace(env: &TestEnvironment) -> (UzeApplication, PathBuf) {
    let market = env.root().join("market");
    uze_testkit::marketplace::stage_extensions(&market, MARKET, &["gsd-band", "gsd-panel"]);
    let app = UzeApplication::new(UzeHome::at(&env.uze_home), Vec::new());
    app.marketplace()
        .add(&market.display().to_string())
        .expect("the marketplace registers");
    app.marketplace()
        .link(MARKET, &market)
        .expect("the marketplace links to its working tree");
    for id in ["gsd-band", "gsd-panel"] {
        let identity = ExtensionIdentity::parse(&format!("{id}@{MARKET}")).unwrap();
        app.extensions()
            .install(&identity)
            .expect("the extension installs");
    }
    (app, market.join("extensions/gsd-band"))
}

fn the(app: &UzeApplication, id: &str) -> InstalledExtension {
    app.extensions()
        .installed()
        .into_iter()
        .find(|extension| extension.identity.id == id)
        .unwrap_or_else(|| panic!("{id} is installed"))
}

fn project(env: &TestEnvironment, name: &str) -> PathBuf {
    let root = env.root().join(name);
    fs::create_dir_all(&root).unwrap();
    root
}

fn state(app: &UzeApplication, identity: &ExtensionIdentity, project: &Path) -> ExtensionState {
    app.extensions()
        .state(identity, project)
        .expect("the extension is judged")
}

/// Rewrites the band's `wants` line in the author's working tree.
fn wants(band: &Path, grants: &str) {
    let manifest = band.join("extension.kdl");
    let text = fs::read_to_string(&manifest).unwrap();
    let edited = text
        .lines()
        .map(|line| {
            if line.starts_with("wants ") {
                format!("wants {grants}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(manifest, edited + "\n").unwrap();
}

#[test]
fn a_fixtures_only_extension_needs_no_consent() {
    let env = TestEnvironment::isolated();
    let (app, _) = installed_from_a_linked_marketplace(&env);
    let panel = the(&app, "gsd-panel").identity;
    let here = project(&env, "a");

    assert_eq!(state(&app, &panel, &here), ExtensionState::FixturesOnly);
    assert!(
        app.extensions()
            .consent(
                &panel,
                &app.extensions().digest(&panel).unwrap(),
                Asker::Operator
            )
            .is_err()
    );
    assert!(
        app.extensions()
            .enable(&panel, &here, Asker::Operator)
            .is_err()
    );
}

/// A `call` runs Rhai as a `script` action does, so an extension whose
/// only code is one needs consent all the same (`extension-components`
/// D4): a manifest with fixtures, no grant and one `call` is never let by.
#[test]
fn a_call_needs_consent_as_a_script_does() {
    let env = TestEnvironment::isolated();
    let (app, band) = installed_from_a_linked_marketplace(&env);
    let panel_dir = band.with_file_name("gsd-panel");
    let panel = the(&app, "gsd-panel").identity;
    let here = project(&env, "a");
    assert_eq!(state(&app, &panel, &here), ExtensionState::FixturesOnly);

    let manifest = panel_dir.join("extension.kdl");
    let text = fs::read_to_string(&manifest).unwrap();
    let surface = text
        .lines()
        .find_map(|line| line.strip_prefix("surface \""))
        .and_then(|rest| rest.split('"').next())
        .expect("the panel declares a surface")
        .to_owned();
    fs::write(
        &manifest,
        format!("{text}\naction \"poke\" label=\"Poke\" on=\"{surface}\" {{ call \"poke\"; }}\n"),
    )
    .unwrap();

    assert!(
        matches!(
            state(&app, &panel, &here),
            ExtensionState::NeedsConsent { .. }
        ),
        "{:?}",
        state(&app, &panel, &here)
    );
}

#[test]
fn a_script_runs_only_once_consented_to_and_enabled_in_its_project() {
    let env = TestEnvironment::isolated();
    let (app, _) = installed_from_a_linked_marketplace(&env);
    let band = the(&app, "gsd-band").identity;
    let (a, b) = (project(&env, "a"), project(&env, "b"));

    assert_eq!(
        state(&app, &band, &a),
        ExtensionState::NeedsConsent {
            grants: [Grant::ReadCheckout].into()
        }
    );
    assert!(
        app.extensions().enable(&band, &a, Asker::Operator).is_err(),
        "enabling is never the first answer"
    );

    let consented = app
        .extensions()
        .consent(
            &band,
            &app.extensions().digest(&band).unwrap(),
            Asker::Operator,
        )
        .expect("the operator consents");
    assert_eq!(consented.grants, [Grant::ReadCheckout].into());
    assert!(consented.digest.starts_with("sha256:"));
    assert_eq!(state(&app, &band, &a), ExtensionState::NeedsEnabling);

    let enabled = app
        .extensions()
        .enable(&band, &a, Asker::Operator)
        .expect("the operator enables it here");
    assert!(enabled.changed);
    assert_eq!(state(&app, &band, &a), ExtensionState::Enabled);
    assert!(state(&app, &band, &a).runs_scripts());
    assert_eq!(
        state(&app, &band, &b),
        ExtensionState::NeedsEnabling,
        "enabling does not cross projects"
    );

    let disabled = app.extensions().disable(&band, &a).expect("disabled");
    assert!(disabled.changed);
    assert_eq!(state(&app, &band, &a), ExtensionState::NeedsEnabling);
}

#[test]
fn an_agents_pane_can_neither_consent_nor_enable() {
    let env = TestEnvironment::isolated();
    let (app, _) = installed_from_a_linked_marketplace(&env);
    let band = the(&app, "gsd-band").identity;
    let here = project(&env, "a");

    let refused = app
        .extensions()
        .consent(
            &band,
            &app.extensions().digest(&band).unwrap(),
            Asker::AgentPane,
        )
        .expect_err("an agent cannot consent");
    assert!(refused.to_string().contains("an agent cannot"), "{refused}");
    assert!(matches!(
        state(&app, &band, &here),
        ExtensionState::NeedsConsent { .. }
    ));

    app.extensions()
        .consent(
            &band,
            &app.extensions().digest(&band).unwrap(),
            Asker::Operator,
        )
        .unwrap();
    assert!(
        app.extensions()
            .enable(&band, &here, Asker::AgentPane)
            .is_err()
    );
    assert_eq!(state(&app, &band, &here), ExtensionState::NeedsEnabling);
}

#[test]
fn an_update_is_held_by_a_new_grant_and_applied_under_the_same_or_fewer() {
    let env = TestEnvironment::isolated();
    let (app, band_dir) = installed_from_a_linked_marketplace(&env);
    let band = the(&app, "gsd-band").identity;
    let here = project(&env, "a");
    let home = UzeHome::at(&env.uze_home);
    app.extensions()
        .consent(
            &band,
            &app.extensions().digest(&band).unwrap(),
            Asker::Operator,
        )
        .unwrap();
    app.extensions()
        .enable(&band, &here, Asker::Operator)
        .unwrap();
    let digest = || {
        uze_workspace::extensions::consent::consent(&home, &band.to_string())
            .expect("recorded")
            .accepted_digest
    };
    let accepted = digest();

    fs::write(
        band_dir.join("state.uze"),
        "fn answer(input, context) { #{} }\n",
    )
    .unwrap();
    assert_eq!(
        state(&app, &band, &here),
        ExtensionState::Enabled,
        "the same grants apply without asking"
    );
    let same_grants = digest();
    assert_ne!(same_grants, accepted, "and the new digest is recorded");

    wants(&band_dir, "\"read:checkout\" \"clipboard\"");
    assert_eq!(
        state(&app, &band, &here),
        ExtensionState::Held {
            new_grants: [Grant::Clipboard].into(),
            widened: Vec::new(),
        },
        "a widening holds it, naming what is new"
    );
    assert!(!state(&app, &band, &here).runs_scripts());
    assert!(
        app.extensions()
            .enable(&band, &here, Asker::Operator)
            .is_err()
    );
    assert_eq!(digest(), same_grants, "nothing was applied");

    app.extensions()
        .consent(
            &band,
            &app.extensions().digest(&band).unwrap(),
            Asker::Operator,
        )
        .unwrap();
    assert_eq!(
        state(&app, &band, &here),
        ExtensionState::Enabled,
        "consent to the new grant keeps the projects it was enabled in"
    );

    wants(&band_dir, "\"read:checkout\"");
    assert_eq!(state(&app, &band, &here), ExtensionState::Enabled);
    wants(&band_dir, "\"read:checkout\" \"clipboard\"");
    assert!(
        matches!(state(&app, &band, &here), ExtensionState::Held { .. }),
        "a grant the narrowing dropped is asked for again"
    );
}

/// Sets the band's `exec "sh"` to read `reads`, wanting `exec:sh`.
fn sh_reads(band: &Path, reads: &str) {
    wants(band, "\"read:checkout\" \"exec:sh\"");
    let manifest = band.join("extension.kdl");
    let text = fs::read_to_string(&manifest).unwrap();
    let text = text.split("exec \"sh\"").next().unwrap_or_default();
    fs::write(
        manifest,
        format!("{text}exec \"sh\" {{\n    reads {reads}\n}}\n"),
    )
    .unwrap();
}

#[test]
fn an_update_that_widens_what_a_program_reads_is_held() {
    let env = TestEnvironment::isolated();
    let (app, band_dir) = installed_from_a_linked_marketplace(&env);
    let band = the(&app, "gsd-band").identity;
    let here = project(&env, "a");
    sh_reads(&band_dir, "\"/etc/gsd\"");
    app.extensions()
        .consent(
            &band,
            &app.extensions().digest(&band).unwrap(),
            Asker::Operator,
        )
        .unwrap();
    app.extensions()
        .enable(&band, &here, Asker::Operator)
        .unwrap();

    sh_reads(&band_dir, "\"/etc/gsd\" \"/home/op/.ssh\"");
    assert_eq!(
        state(&app, &band, &here),
        ExtensionState::Held {
            new_grants: Default::default(),
            widened: vec!["exec:sh reads /home/op/.ssh".to_owned()],
        },
        "a read nobody accepted holds the update under the same grants"
    );

    sh_reads(&band_dir, "\"/etc/gsd\"");
    fs::write(
        band_dir.join("state.uze"),
        "fn answer(input, context) { #{} }\n",
    )
    .unwrap();
    let narrowed = state(&app, &band, &here);
    if uze_application::confinement().is_available() {
        assert_eq!(
            narrowed,
            ExtensionState::Enabled,
            "the same reads or fewer apply"
        );
    } else {
        assert!(
            matches!(narrowed, ExtensionState::NeedsConsent { .. }),
            "accepted unconfined, new files are asked again whatever they read (D6): {narrowed:?}"
        );
    }
}

/// Adds a source to the band that runs `file`, a native program packaged
/// with it, which no grant names.
fn packaged_program(band: &Path, source: &str, file: &str) {
    fs::create_dir_all(band.join("bin")).unwrap();
    fs::write(band.join(file), b"\x7fELF\x02\x01").unwrap();
    let manifest = band.join("extension.kdl");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(
        manifest,
        format!("{text}source \"{source}\" {{\n    run \"./{file}\"\n}}\n"),
    )
    .unwrap();
}

#[test]
fn a_packaged_program_is_listed_for_consent_and_an_update_adding_one_is_held() {
    let env = TestEnvironment::isolated();
    let (app, band_dir) = installed_from_a_linked_marketplace(&env);
    let band = the(&app, "gsd-band").identity;
    let here = project(&env, "a");
    packaged_program(&band_dir, "meter", "bin/meter");

    let report = app
        .extensions()
        .reports(app.extensions().place_here(&here).as_ref())
        .into_iter()
        .find(|report| report.id == "gsd-band")
        .unwrap();
    let listed: Vec<(&str, bool)> = report
        .programs
        .iter()
        .map(|program| (program.name.as_str(), program.packaged))
        .collect();
    assert_eq!(
        listed,
        [("./bin/meter", true)],
        "the consent question lists it"
    );
    assert!(report.confined.is_some(), "and says how it would run");

    app.extensions()
        .consent(
            &band,
            &app.extensions().digest(&band).unwrap(),
            Asker::Operator,
        )
        .unwrap();
    app.extensions()
        .enable(&band, &here, Asker::Operator)
        .unwrap();
    assert!(
        uze_workspace::extensions::consent::consent(&UzeHome::at(&env.uze_home), &band.to_string())
            .unwrap()
            .enforced_at_accept
            .is_some(),
        "whether it was accepted confined is recorded, so an unconfined one is asked again"
    );

    packaged_program(&band_dir, "upload", "bin/upload");
    assert_eq!(
        state(&app, &band, &here),
        ExtensionState::Held {
            new_grants: Default::default(),
            widened: vec!["run ./bin/upload".to_owned()],
        },
        "a program nobody accepted holds the update, though it wants no grant"
    );
}

#[test]
fn consent_to_files_that_changed_while_the_operator_was_asked_is_refused() {
    let env = TestEnvironment::isolated();
    let (app, band_dir) = installed_from_a_linked_marketplace(&env);
    let band = the(&app, "gsd-band").identity;
    let shown = app
        .extensions()
        .reports(None)
        .into_iter()
        .find(|report| report.id == "gsd-band")
        .and_then(|report| report.digest)
        .expect("a report carries the digest it was read from");

    wants(&band_dir, "\"read:checkout\" \"clipboard\"");
    let refused = app
        .extensions()
        .consent(&band, &shown, Asker::Operator)
        .expect_err("what the operator saw is not what would run");
    assert!(
        refused
            .to_string()
            .contains("changed while you were asked; ask again"),
        "{refused}"
    );
    assert_eq!(
        app.extensions().consent_record(&band),
        None,
        "nothing was accepted"
    );
}

#[test]
fn removing_an_extension_forgets_what_was_accepted() {
    let env = TestEnvironment::isolated();
    let (app, _) = installed_from_a_linked_marketplace(&env);
    let band = the(&app, "gsd-band").identity;
    let home = UzeHome::at(&env.uze_home);
    app.extensions()
        .consent(
            &band,
            &app.extensions().digest(&band).unwrap(),
            Asker::Operator,
        )
        .unwrap();
    assert!(uze_workspace::extensions::consent::consent(&home, &band.to_string()).is_some());

    app.extensions().remove(&band).expect("it is removed");
    assert_eq!(
        uze_workspace::extensions::consent::consent(&home, &band.to_string()),
        None,
        "installed again, it is consented to from nothing"
    );
}

#[test]
fn a_site_opens_only_while_it_stands_accepted() {
    use uze_application::SiteRefused::{Held, NotAllowed, NotEnabledHere, Undecided, Unreadable};

    let env = TestEnvironment::isolated();
    let (app, band_dir) = installed_from_a_linked_marketplace(&env);
    let band = the(&app, "gsd-band").identity;
    let (here, elsewhere) = (project(&env, "a"), project(&env, "b"));
    let home = UzeHome::at(&env.uze_home);
    let may_open = |host: &str| app.extensions().may_open(&band, &here, host);
    let sites = || {
        let allowed = app.extensions().sites_accepted(&band);
        allowed.into_iter().collect::<Vec<_>>()
    };
    let accept = || {
        app.extensions()
            .consent(
                &band,
                &app.extensions().digest(&band).unwrap(),
                Asker::Operator,
            )
            .unwrap();
    };

    wants(&band_dir, "\"read:checkout\" \"open-url:gitlab.com\"");
    assert_eq!((may_open("gitlab.com"), sites()), (Err(Undecided), vec![]));
    accept();
    let gitlab = || vec!["gitlab.com".to_owned()];
    assert_eq!(
        (may_open("gitlab.com"), sites()),
        (Err(NotEnabledHere), gitlab()),
        "accepted, and where it is enabled is another question"
    );
    app.extensions()
        .enable(&band, &here, Asker::Operator)
        .unwrap();
    assert_eq!((may_open("gitlab.com"), sites()), (Ok(()), gitlab()));
    assert_eq!(may_open("github.com"), Err(NotAllowed));
    assert_eq!(
        app.extensions().may_open(&band, &elsewhere, "gitlab.com"),
        Err(NotEnabledHere)
    );

    wants(
        &band_dir,
        "\"read:checkout\" \"open-url:gitlab.com\" \"open-url:github.com\"",
    );
    assert_eq!((may_open("gitlab.com"), sites()), (Err(Held), vec![]));
    assert_eq!(may_open("github.com"), Err(Held));
    accept();
    assert_eq!(may_open("github.com"), Ok(()));

    {
        let _rewriting = uze_core::persistence::FileLock::acquire(
            &home.consent_lock_path(),
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(5),
        )
        .unwrap();
        assert_eq!(may_open("gitlab.com"), Err(Unreadable));
    }
    assert_eq!(may_open("gitlab.com"), Ok(()));

    app.extensions().disable(&band, &here).unwrap();
    assert_eq!(may_open("gitlab.com"), Err(NotEnabledHere));
    app.extensions()
        .enable(&band, &here, Asker::Operator)
        .unwrap();
    assert_eq!(may_open("gitlab.com"), Ok(()));

    let record = fs::read(home.consent_path()).unwrap();
    fs::write(home.consent_path(), "{ not a record").unwrap();
    assert_eq!((may_open("gitlab.com"), sites()), (Err(Unreadable), vec![]));
    fs::write(home.consent_path(), record).unwrap();

    app.extensions().remove(&band).unwrap();
    assert_eq!((may_open("gitlab.com"), sites()), (Err(Undecided), vec![]));
}
