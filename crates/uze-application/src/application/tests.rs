//! Behavioural tests for `UzeApplication`.
//!
//! Moved out of `application.rs` verbatim: at 1.6k lines they were half
//! that file, and none of them are read while working on the production
//! surface they cover.

// The cases that plant receipt-owned symlinks are Unix-only: a Windows
// account may hold no right to create one, and delivery copies there. What
// only they use is unused elsewhere.
#![cfg_attr(not(unix), allow(unused_imports, dead_code))]

use std::{
    fs,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use super::services::Plugins;
use super::*;
use uze_core::{
    capability::CapabilityKind,
    capability::Resource,
    exposure::{ExposureMechanism, ExposurePlan},
    integration::{
        AttachmentReceipt, ContextDelivery, HarnessDetection, ManagedArtifact, ProjectResourceRoute,
    },
    project_context::AgentsDirectoryResource,
    router::{CompatibilityRoute, HarnessCapabilities},
};

struct SymlinkIntegration;
impl IntegrationPort for SymlinkIntegration {
    fn id(&self) -> &'static str {
        "test"
    }
    fn capabilities(&self) -> uze_core::router::HarnessCapabilities {
        HarnessCapabilities::default()
    }
    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "test does not attach".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }
}

struct PartialIntegration {
    root: PathBuf,
    attached: std::sync::atomic::AtomicBool,
}

struct AbsentIntegration {
    attach_attempted: std::sync::atomic::AtomicBool,
}

struct AllResourceSymlinkIntegration {
    root: PathBuf,
}

impl IntegrationPort for AllResourceSymlinkIntegration {
    fn id(&self) -> &'static str {
        "all-resources"
    }

    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }

    fn detect(&self) -> HarnessDetection {
        HarnessDetection {
            present: true,
            version: None,
        }
    }

    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "test attachment is implemented directly".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }

    fn attach_receipt(&self, resource: &Resource) -> Result<Option<AttachmentReceipt>> {
        let path = self.root.join(resource.name());
        // A symbolic link, which Windows lets an ordinary account make only in developer mode.
        #[cfg(unix)]
        {
            let already_correct = fs::read_link(&path)
                .map(|target| target == resource.capability.path)
                .unwrap_or(false);
            if !already_correct {
                if path.symlink_metadata().is_ok() {
                    fs::remove_file(&path).map_err(UzeError::write(&path))?;
                }
                std::os::unix::fs::symlink(&resource.capability.path, &path).map_err(|source| {
                    UzeError::Write {
                        path: path.clone(),
                        source,
                    }
                })?;
            }
        }
        Ok(Some(AttachmentReceipt {
            package_id: resource.package_id.as_str().to_owned(),
            resource_identity: Some(resource.identity()),
            integration: self.id().to_owned(),
            artifact: ManagedArtifact::SymlinkReference {
                path,
                target: resource.capability.path.clone(),
            },
        }))
    }
}

impl IntegrationPort for PartialIntegration {
    fn id(&self) -> &'static str {
        "partial"
    }

    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }

    fn detect(&self) -> HarnessDetection {
        HarnessDetection {
            present: true,
            version: None,
        }
    }

    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "test attachment is implemented directly".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }

    fn attach_receipt(&self, resource: &Resource) -> Result<Option<AttachmentReceipt>> {
        if resource.name() == "github" {
            return Err(UzeError::ExposureUnavailable(
                "simulated second attachment failure".to_owned(),
            ));
        }
        let path = self.root.join("first-managed-resource");
        // A symbolic link, which Windows lets an ordinary account make only in developer mode.
        #[cfg(unix)]
        std::os::unix::fs::symlink(&resource.capability.path, &path).map_err(|source| {
            UzeError::Write {
                path: path.clone(),
                source,
            }
        })?;
        self.attached
            .store(true, std::sync::atomic::Ordering::Relaxed);
        Ok(Some(AttachmentReceipt {
            package_id: resource.package_id.as_str().to_owned(),
            resource_identity: Some(resource.identity()),
            integration: self.id().to_owned(),
            artifact: ManagedArtifact::SymlinkReference {
                path,
                target: resource.capability.path.clone(),
            },
        }))
    }
}

impl IntegrationPort for AbsentIntegration {
    fn id(&self) -> &'static str {
        "absent"
    }

    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }

    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "an absent integration must not attach".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }

    fn attach_receipt(&self, _resource: &Resource) -> Result<Option<AttachmentReceipt>> {
        self.attach_attempted
            .store(true, std::sync::atomic::Ordering::Relaxed);
        Err(UzeError::ExposureUnavailable(
            "absent integration was invoked".to_owned(),
        ))
    }
}

pub(crate) fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/_fixtures/canonical/skill-plugin")
}

pub(crate) fn multi_mcp_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/_fixtures/canonical/multi-mcp-plugin")
}

#[test]
fn list_and_inspect_are_package_centric() {
    let root = uze_testkit::temp::scratch("inspect");
    let app = UzeApplication::new(UzeHome::at(&root), vec![Box::new(SymlinkIntegration)]);
    app.plugins()
        .add(
            uze_core::PackageSource::local(fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();
    let listed = app.plugins().list().unwrap();
    assert_eq!(listed.len(), 1);
    let inspection = app.plugins().inspect(&listed[0].id).unwrap();
    assert_eq!(inspection.plugin.id, listed[0].id);
    assert_eq!(inspection.capabilities[0].kind, CapabilityKind::AgentSkill);
    assert_eq!(inspection.deliveries.len(), 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn add_installs_portable_package_without_invoking_absent_harnesses() {
    let root = uze_testkit::temp::scratch("absent-harness");
    let absent = AbsentIntegration {
        attach_attempted: std::sync::atomic::AtomicBool::new(false),
    };
    let app = UzeApplication::new(UzeHome::at(&root), vec![Box::new(absent)]);
    app.plugins()
        .add(
            uze_core::PackageSource::local(fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();
    assert_eq!(app.plugins().list().unwrap().len(), 1);
    fs::remove_dir_all(root).unwrap();
}

/// A package needing an executable the machine lacks installs anyway, and
/// the gap is carried on the listing with nothing run to close it; a
/// malformed declaration is refused before the Store holds a byte.
#[test]
fn a_missing_requirement_installs_with_the_gap_reported() {
    let root = uze_testkit::temp::scratch("requirement-gap");
    let package = root.join("pkg");
    fs::create_dir_all(package.join("skills/hello")).unwrap();
    fs::write(
        package.join("skills/hello/SKILL.md"),
        "---\nname: hello\ndescription: Says hello.\n---\n\nHello.\n",
    )
    .unwrap();
    let manifest = |requirements: &str| {
        format!(
            r#"{{"name":"needs-tools","extensions":{{"sh.uze":{{"requirements":{requirements}}}}}}}"#
        )
    };
    fs::write(
        package.join("plugin.json"),
        manifest(r#"[{"executable":"uze-tool-no-machine-has","purpose":"the guard"}]"#),
    )
    .unwrap();
    let app = UzeApplication::new(UzeHome::at(root.join("uze")), Vec::new());
    app.plugins()
        .add(
            uze_core::PackageSource::local(package.clone()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();

    let listed = app.plugins().list().unwrap();
    let gaps = &listed[0].requirement_gaps;
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].executable, "uze-tool-no-machine-has");
    assert_eq!(gaps[0].status, RequirementStatus::Missing);
    assert_eq!(gaps[0].needed_by, vec!["the plugin".to_owned()]);
    assert_eq!(gaps[0].purpose.as_deref(), Some("the guard"));
    assert_eq!(
        gaps[0].install_command, None,
        "no package manager is guessed for a program no table knows"
    );
    assert_eq!(
        app.plugins()
            .requirements("needs-tools")
            .unwrap()
            .gaps()
            .count(),
        1
    );

    fs::write(
        package.join("plugin.json"),
        manifest(r#"[{"executable":"jq","version":"latest"}]"#),
    )
    .unwrap();
    let refused = UzeApplication::new(UzeHome::at(root.join("refused")), Vec::new());
    let error = refused
        .plugins()
        .add(
            uze_core::PackageSource::local(package),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap_err();
    assert!(error.to_string().contains("latest"), "{error}");
    assert!(refused.plugins().list().unwrap().is_empty());
    fs::remove_dir_all(root).unwrap();
}

/// A package whose guard has no spelling for this platform is refused
/// whole, before the Store holds a byte of it: delivered without its guard
/// it would let through every operation the guard checks.
#[test]
fn a_package_whose_guard_cannot_run_here_is_not_installed() {
    let root = uze_testkit::temp::scratch("guard-unspelled");
    let package = root.join("guarded");
    fs::create_dir_all(&package).unwrap();
    fs::write(
        package.join("plugin.json"),
        r#"{"name":"guarded","version":"1.0.0","description":"A guard for another shell"}"#,
    )
    .unwrap();
    let other = uze_platform::shell::spelling("windows", "posix");
    fs::write(
        package.join("hooks.json"),
        format!(
            r#"{{"hooks":{{"PreToolUse":[{{"id":"guard","matcher":"shell","effect":"deny","hooks":[{{"type":"command","command":{{"{other}":"check"}}}}]}}]}}}}"#
        ),
    )
    .unwrap();
    let app = UzeApplication::new(UzeHome::at(root.join("uze")), Vec::new());

    let refused = app
        .plugins()
        .add(
            uze_core::PackageSource::local(&package),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap_err();

    assert!(
        matches!(&refused, UzeError::GuardUnspelledHere { groups, .. } if groups == &["guard"]),
        "{refused}"
    );
    assert!(
        app.plugins().list().unwrap().is_empty(),
        "nothing is stored"
    );
    fs::remove_dir_all(root).unwrap();
}

// A symbolic link, which Windows lets an ordinary account make only in developer mode.
#[cfg(unix)]
#[test]
fn removal_uses_reconciliation_and_preserves_drift() {
    use std::os::unix::fs::symlink;
    let root = uze_testkit::temp::scratch("remove");
    let home = UzeHome::at(&root);
    let app = UzeApplication::new(home.clone(), vec![Box::new(SymlinkIntegration)]);
    let package = app
        .store
        .ingest(
            &uze_core::acquisition::acquire(&uze_core::PackageSource::local(fixture())).unwrap(),
            "local",
            None,
        )
        .unwrap();
    let expected = package.root.join("skills/uze-e2e");
    let managed = root.join("managed");
    symlink(&expected, &managed).unwrap();
    state::record_receipt(
        &home,
        AttachmentReceipt {
            package_id: package.id.as_str().to_owned(),
            resource_identity: None,
            integration: "test".to_owned(),
            artifact: ManagedArtifact::SymlinkReference {
                path: managed.clone(),
                target: expected,
            },
        },
    )
    .unwrap();
    assert!(matches!(
        app.plugins().remove(package.id.as_str()).unwrap(),
        RemovePluginReport::Removed { .. }
    ));
    assert!(!managed.exists());
    assert!(app.store.package(&package.id).is_err());

    let package = app
        .store
        .ingest(
            &uze_core::acquisition::acquire(&uze_core::PackageSource::local(fixture())).unwrap(),
            "local",
            None,
        )
        .unwrap();
    let foreign = root.join("foreign");
    fs::create_dir_all(&foreign).unwrap();
    symlink(&foreign, &managed).unwrap();
    state::record_receipt(
        &home,
        AttachmentReceipt {
            package_id: package.id.as_str().to_owned(),
            resource_identity: None,
            integration: "test".to_owned(),
            artifact: ManagedArtifact::SymlinkReference {
                path: managed.clone(),
                target: package.root.clone(),
            },
        },
    )
    .unwrap();
    assert!(matches!(
        app.plugins().remove(package.id.as_str()).unwrap(),
        RemovePluginReport::Blocked {
            plan: PackageRemovalPlan::BlockedByDrift,
            ..
        }
    ));
    assert!(app.store.package(&package.id).is_ok());
    assert_eq!(fs::read_link(&managed).unwrap(), foreign);
    fs::remove_dir_all(root).unwrap();
}

/// ADR-036 `replace`: the existing active plugin is fully removed and
/// the new install claims the bare name it freed — the happy path with
/// no receipts to make removal unsafe.
#[test]
fn replace_resolution_removes_the_existing_active_plugin_and_installs_the_new_one() {
    let root = uze_testkit::temp::scratch("replace-happy");
    let home = UzeHome::at(&root);
    let app = UzeApplication::new(home.clone(), vec![Box::new(SymlinkIntegration)]);
    let acquired =
        uze_core::acquisition::acquire(&uze_core::PackageSource::local(fixture())).unwrap();
    let alpha = app
        .plugins()
        .install_materialized(
            acquired,
            "alpha",
            None,
            &uze_core::trust::AlwaysTrust,
            &uze_core::naming::NoNameCollisionAuthority,
            uze_core::trust::SourceOrigin::Operator,
        )
        .unwrap();
    assert_eq!(alpha.plugin.active_name, "uze-agent-skill-conformance");

    let acquired =
        uze_core::acquisition::acquire(&uze_core::PackageSource::local(fixture())).unwrap();
    let beta = app
        .plugins()
        .install_materialized(
            acquired,
            "beta",
            None,
            &uze_core::trust::AlwaysTrust,
            &uze_core::naming::FixedResolution(uze_core::naming::NameCollisionResolution::Replace),
            uze_core::trust::SourceOrigin::Operator,
        )
        .unwrap();

    assert_eq!(beta.plugin.id, "uze-agent-skill-conformance@beta");
    assert_eq!(beta.plugin.active_name, "uze-agent-skill-conformance");
    assert!(
        app.store
            .package(
                &uze_core::store::PackageId::from_qualified(
                    &alpha.plugin.id,
                    std::path::Path::new("plugin.json"),
                )
                .unwrap()
            )
            .is_err()
    );
    let ids: Vec<_> = app
        .plugins()
        .list()
        .unwrap()
        .into_iter()
        .map(|plugin| plugin.id)
        .collect();
    assert_eq!(ids, vec!["uze-agent-skill-conformance@beta".to_owned()]);
    fs::remove_dir_all(root).unwrap();
}

/// ADR-036 `replace`, unsafe case: the existing active plugin has a
/// drifted receipt, so removing it is not `Safe` — the whole replace
/// aborts with the structured collision error, and the existing plugin
/// is left exactly as it was (never partially detached, never removed).
#[test]
fn replace_resolution_aborts_and_preserves_the_existing_plugin_when_removal_is_blocked() {
    use uze_platform::fs::symlink;
    let root = uze_testkit::temp::scratch("replace-blocked");
    let home = UzeHome::at(&root);
    let app = UzeApplication::new(home.clone(), vec![Box::new(SymlinkIntegration)]);
    let acquired =
        uze_core::acquisition::acquire(&uze_core::PackageSource::local(fixture())).unwrap();
    let alpha = app
        .plugins()
        .install_materialized(
            acquired,
            "alpha",
            None,
            &uze_core::trust::AlwaysTrust,
            &uze_core::naming::NoNameCollisionAuthority,
            uze_core::trust::SourceOrigin::Operator,
        )
        .unwrap();
    let alpha_id = alpha.plugin.id.clone();

    // Foreign content now occupies the managed slot: the receipt inspects
    // Drifted, so `plan_remove` refuses to touch it.
    let managed = root.join("managed");
    let foreign = root.join("foreign");
    fs::create_dir_all(&foreign).unwrap();
    symlink(&foreign, &managed).unwrap();
    state::record_receipt(
        &home,
        AttachmentReceipt {
            package_id: alpha_id.clone(),
            resource_identity: None,
            integration: "test".to_owned(),
            artifact: ManagedArtifact::SymlinkReference {
                path: managed.clone(),
                target: app
                    .store
                    .package(
                        &uze_core::store::PackageId::from_qualified(
                            &alpha_id,
                            std::path::Path::new("plugin.json"),
                        )
                        .unwrap(),
                    )
                    .unwrap()
                    .root,
            },
        },
    )
    .unwrap();

    let acquired =
        uze_core::acquisition::acquire(&uze_core::PackageSource::local(fixture())).unwrap();
    let result = app.plugins().install_materialized(
        acquired,
        "beta",
        None,
        &uze_core::trust::AlwaysTrust,
        &uze_core::naming::FixedResolution(uze_core::naming::NameCollisionResolution::Replace),
        uze_core::trust::SourceOrigin::Operator,
    );
    assert!(matches!(
        result,
        Err(UzeError::PluginNameCollision { existing, requested, .. })
            if existing == alpha_id && requested == "uze-agent-skill-conformance@beta"
    ));
    // The existing plugin is untouched: still registered, receipt intact,
    // foreign symlink never disturbed.
    assert!(
        app.store
            .package(
                &uze_core::store::PackageId::from_qualified(
                    &alpha_id,
                    std::path::Path::new("plugin.json"),
                )
                .unwrap()
            )
            .is_ok()
    );
    assert_eq!(fs::read_link(&managed).unwrap(), foreign);
    assert!(
        app.store
            .package(
                &uze_core::store::PackageId::from_qualified(
                    "uze-agent-skill-conformance@beta",
                    std::path::Path::new("plugin.json"),
                )
                .unwrap()
            )
            .is_err(),
        "the beta install must never have been ingested"
    );
    fs::remove_dir_all(root).unwrap();
}

/// ADR-036: `Plugins::update` re-resolves the source and reinstalls under
/// the same marketplace-qualified id, but must never silently revert an
/// aliased plugin back to its bare plugin name — the alias is a fact
/// about *this* installation, not something an update should erase.
#[test]
fn update_preserves_an_aliased_plugins_active_name() {
    let root = uze_testkit::temp::scratch("update-alias");
    let home = UzeHome::at(&root);
    let app = UzeApplication::new(home.clone(), vec![Box::new(SymlinkIntegration)]);
    let acquired =
        uze_core::acquisition::acquire(&uze_core::PackageSource::local(fixture())).unwrap();
    app.plugins()
        .install_materialized(
            acquired,
            "alpha",
            None,
            &uze_core::trust::AlwaysTrust,
            &uze_core::naming::NoNameCollisionAuthority,
            uze_core::trust::SourceOrigin::Operator,
        )
        .unwrap();

    let acquired =
        uze_core::acquisition::acquire(&uze_core::PackageSource::local(fixture())).unwrap();
    let beta = app
        .plugins()
        .install_materialized(
            acquired,
            "beta",
            None,
            &uze_core::trust::AlwaysTrust,
            &uze_core::naming::FixedResolution(uze_core::naming::NameCollisionResolution::Alias(
                "conformance-beta".to_owned(),
            )),
            uze_core::trust::SourceOrigin::Operator,
        )
        .unwrap();
    assert_eq!(beta.plugin.active_name, "conformance-beta");

    let updated = app
        .plugins()
        .update("conformance-beta", &uze_core::trust::AlwaysTrust)
        .unwrap();
    let UpdatePluginReport::Updated { plugin, .. } = updated else {
        panic!("expected Updated, got {updated:?}");
    };
    assert_eq!(plugin.id, "uze-agent-skill-conformance@beta");
    assert_eq!(
        plugin.active_name, "conformance-beta",
        "update must not revert the alias to the bare plugin name"
    );
    // Still resolvable by its alias, and the other package's own bare
    // name is unaffected.
    assert_eq!(
        app.package_by_name("conformance-beta").unwrap().id.as_str(),
        "uze-agent-skill-conformance@beta"
    );
    assert_eq!(
        app.package_by_name("uze-agent-skill-conformance")
            .unwrap()
            .id
            .as_str(),
        "uze-agent-skill-conformance@alpha"
    );
    fs::remove_dir_all(root).unwrap();
}

/// A detected harness whose preparation fails on one chosen call.
///
/// Which call is the point: an update prepares twice — once on its own,
/// before anything is removed, and once from inside the install that
/// replaces the package — and the two failures have entirely different
/// consequences.
struct PreparationRefusedOnce {
    calls: Arc<AtomicUsize>,
    refuse_at: Arc<AtomicUsize>,
}

impl IntegrationPort for PreparationRefusedOnce {
    fn id(&self) -> &'static str {
        "refusing"
    }

    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }

    fn detect(&self) -> HarnessDetection {
        HarnessDetection {
            present: true,
            version: None,
        }
    }

    fn install(&self, _home: &UzeHome, _detection: &HarnessDetection) -> Result<()> {
        let call = self.calls.fetch_add(1, Ordering::SeqCst);
        if call == self.refuse_at.load(Ordering::SeqCst) {
            return Err(UzeError::ProvisioningIncomplete(
                "the vendor configuration is read-only".to_owned(),
            ));
        }
        Ok(())
    }

    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "test does not attach".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }
}

fn install_conformance_fixture(app: &UzeApplication, marketplace: &str) {
    let acquired =
        uze_core::acquisition::acquire(&uze_core::PackageSource::local(fixture())).unwrap();
    app.plugins()
        .install_materialized(
            acquired,
            marketplace,
            None,
            &uze_core::trust::AlwaysTrust,
            &uze_core::naming::NoNameCollisionAuthority,
            uze_core::trust::SourceOrigin::Operator,
        )
        .unwrap();
}

/// The operator signed in to a plugin's server, not to one revision of it:
/// an update, which takes the plugin off to put it back, keeps the sign-in,
/// and it goes when the plugin does, by itself or with its marketplace.
// Only where secrets are kept in a file: on macOS and Windows this would
// write to the operator's own Keychain or Credential Manager.
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn a_sign_in_outlives_an_update_and_leaves_with_its_plugin() {
    use uze_workspace::connections::{self, Secret, Server, SignIn};
    let root = uze_testkit::temp::scratch("sign-in-with-its-plugin");
    let home = UzeHome::at(&root);
    let app = UzeApplication::new(home.clone(), vec![Box::new(SymlinkIntegration)]);
    let id = "uze-agent-skill-conformance@alpha";
    let server = Server {
        plugin: uze_core::store::PackageId::from_qualified(id, Path::new("plugin.json")).unwrap(),
        name: "gitlab".to_owned(),
    };
    let signed_in = || connections::standing(&home, &server).unwrap().is_some();
    let installed = || {
        install_conformance_fixture(&app, "alpha");
        let sign_in = SignIn {
            url: "https://gitlab.example/mcp".to_owned(),
            authorization: None,
            access: Secret::bearer("glpat-0123456789abc").unwrap(),
            refresh: None,
            client_secret: None,
        };
        connections::keep(&home, &server, &sign_in).unwrap();
    };

    installed();
    let updated = app.plugins().update(id, &uze_core::trust::AlwaysTrust);
    assert!(
        matches!(updated, Ok(UpdatePluginReport::Updated { .. })),
        "{updated:?}"
    );
    assert!(signed_in(), "an update signed the operator out");
    app.plugins().remove(id).unwrap();
    assert!(!signed_in());
    assert!(!home.plugin_connections_dir(&server.plugin).exists());

    installed();
    app.plugins()
        .detach_and_remove_unpublished(id, false)
        .unwrap();
    assert!(!signed_in());
    fs::remove_dir_all(root).unwrap();
}

/// The removal is what makes an update destructive, so everything that
/// can refuse without needing the removed state has to refuse before it.
/// Preparing a harness is such a thing, and it used to run afterwards: a
/// read-only vendor configuration took a Git-sourced plugin off the
/// machine with nothing left that could heal it.
#[test]
fn an_update_a_harness_refuses_removes_nothing() {
    let root = uze_testkit::temp::scratch("update-refused-early");
    let calls = Arc::new(AtomicUsize::new(0));
    let refuse_at = Arc::new(AtomicUsize::new(usize::MAX));
    let app = UzeApplication::new(
        UzeHome::at(&root),
        vec![Box::new(PreparationRefusedOnce {
            calls: calls.clone(),
            refuse_at: refuse_at.clone(),
        })],
    );
    install_conformance_fixture(&app, "alpha");

    // The update's own preparation pass, before anything is detached.
    refuse_at.store(calls.load(Ordering::SeqCst), Ordering::SeqCst);
    let failure = app
        .plugins()
        .update("uze-agent-skill-conformance", &uze_core::trust::AlwaysTrust)
        .expect_err("the harness refused to be prepared");
    assert!(
        matches!(failure, UzeError::ProvisioningIncomplete(_)),
        "{failure}"
    );

    let installed = app
        .package_by_name("uze-agent-skill-conformance")
        .expect("the package was never removed");
    assert!(
        installed.manifest.is_file(),
        "and its bytes are still there"
    );
    fs::remove_dir_all(root).unwrap();
}

/// Not everything can be asked before the removal — the ingest itself and
/// the environment the new revision composes cannot. When one of those
/// fails the previous revision goes back: its bytes, its registration and
/// its attachments, reported as blocked rather than as an update.
#[test]
fn an_update_that_fails_after_the_removal_puts_the_revision_back() {
    let root = uze_testkit::temp::scratch("update-restored");
    let calls = Arc::new(AtomicUsize::new(0));
    let refuse_at = Arc::new(AtomicUsize::new(usize::MAX));
    let app = UzeApplication::new(
        UzeHome::at(&root),
        vec![Box::new(PreparationRefusedOnce {
            calls: calls.clone(),
            refuse_at: refuse_at.clone(),
        })],
    );
    install_conformance_fixture(&app, "alpha");

    // The pass *inside* the install, which runs once the package is gone.
    refuse_at.store(calls.load(Ordering::SeqCst) + 1, Ordering::SeqCst);
    let failure = app
        .plugins()
        .update("uze-agent-skill-conformance", &uze_core::trust::AlwaysTrust)
        .expect_err("the install failed after the removal");
    let UzeError::LifecycleBlocked(reason) = &failure else {
        panic!("expected a blocked lifecycle, got {failure:?}");
    };
    assert!(reason.contains("was put back"), "{reason}");

    let restored = app
        .package_by_name("uze-agent-skill-conformance")
        .expect("the previous revision is installed again");
    assert_eq!(restored.id.as_str(), "uze-agent-skill-conformance@alpha");
    assert!(restored.manifest.is_file(), "bytes and all");
    assert!(
        !app.home.superseded_dir(&restored.id).exists(),
        "and nothing is left aside"
    );
    fs::remove_dir_all(root).unwrap();
}

/// A detected harness whose delivery fails once, when told to — after the
/// ingest, which is the failure an update can only answer by restoring.
struct DeliveryRefusedOnce {
    refuse_next: Arc<std::sync::atomic::AtomicBool>,
}

impl IntegrationPort for DeliveryRefusedOnce {
    fn id(&self) -> &'static str {
        "refusing-delivery"
    }

    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }

    fn detect(&self) -> HarnessDetection {
        HarnessDetection {
            present: true,
            version: None,
        }
    }

    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "test does not attach".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }

    fn attach_receipt(&self, _resource: &Resource) -> Result<Option<AttachmentReceipt>> {
        if self.refuse_next.swap(false, Ordering::SeqCst) {
            return Err(UzeError::HarnessCommand(
                "the vendor CLI exited non-zero".to_owned(),
            ));
        }
        Ok(None)
    }
}

/// The Store is idempotent by origin, and the new revision was already
/// registered under the same id when its delivery failed: restoring by
/// ingesting the old bytes handed the new revision back and called it put
/// back, then deleted the only copy of the old one.
#[test]
fn an_update_whose_delivery_fails_puts_the_previous_bytes_back() {
    let root = uze_testkit::temp::scratch("update-delivery-restored");
    let source = root.join("source");
    uze_testkit::fixtures::copy_tree(&fixture(), &source);
    fs::write(source.join("REVISION"), "first").unwrap();
    let refuse_next = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let app = UzeApplication::new(
        UzeHome::at(root.join("home")),
        vec![Box::new(DeliveryRefusedOnce {
            refuse_next: refuse_next.clone(),
        })],
    );
    let acquired =
        uze_core::acquisition::acquire(&uze_core::PackageSource::local(source.clone())).unwrap();
    app.plugins()
        .install_materialized(
            acquired,
            "alpha",
            None,
            &uze_core::trust::AlwaysTrust,
            &uze_core::naming::NoNameCollisionAuthority,
            uze_core::trust::SourceOrigin::Operator,
        )
        .unwrap();

    fs::write(source.join("REVISION"), "second").unwrap();
    refuse_next.store(true, Ordering::SeqCst);
    let failure = app
        .plugins()
        .update("uze-agent-skill-conformance", &uze_core::trust::AlwaysTrust)
        .expect_err("the new revision could not be delivered");
    let UzeError::LifecycleBlocked(reason) = &failure else {
        panic!("expected a blocked lifecycle, got {failure:?}");
    };
    assert!(reason.contains("was put back"), "{reason}");

    let restored = app
        .package_by_name("uze-agent-skill-conformance")
        .expect("a revision is installed");
    assert_eq!(
        fs::read_to_string(restored.root.join("REVISION")).unwrap(),
        "first",
        "the revision put back is the one that was installed"
    );
    fs::remove_dir_all(root).unwrap();
}

/// What an update keeps aside is the only copy left when its restore
/// fails, and the operator is told so. Another package's update must not
/// be what sweeps it away.
#[test]
fn an_update_leaves_another_packages_superseded_copy_alone() {
    let root = uze_testkit::temp::scratch("update-superseded-per-package");
    let app = UzeApplication::new(UzeHome::at(&root), Vec::new());
    install_conformance_fixture(&app, "alpha");
    let other =
        uze_core::PackageId::from_qualified("other@elsewhere", std::path::Path::new("plugin.json"))
            .unwrap();
    let kept = app.home.superseded_dir(&other);
    fs::create_dir_all(&kept).unwrap();
    fs::write(kept.join("plugin.json"), "{}").unwrap();

    app.plugins()
        .update("uze-agent-skill-conformance", &uze_core::trust::AlwaysTrust)
        .unwrap();

    assert!(
        kept.join("plugin.json").is_file(),
        "the other package's kept revision is still there"
    );
    fs::remove_dir_all(root).unwrap();
}

/// A harness that records every view it is asked to publish.
struct RecordingPublication {
    published: Arc<std::sync::Mutex<Vec<usize>>>,
}

impl IntegrationPort for RecordingPublication {
    fn id(&self) -> &'static str {
        "recording"
    }

    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }

    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "test does not attach".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }

    fn republish_packages(&self, packages: &[StoredPackage]) -> Result<()> {
        self.published.lock().unwrap().push(packages.len());
        Ok(())
    }
}

/// An unreadable registry lists as nothing, and publishing "nothing" is
/// an empty catalogue in every harness. `setup` republishes everything, so
/// it emptied them all.
#[test]
fn an_unreadable_registry_publishes_nothing_over_the_views() {
    let root = uze_testkit::temp::scratch("republish-unreadable-registry");
    let home = UzeHome::at(&root);
    home.ensure_layout().unwrap();
    fs::write(home.registry_path(), "not json").unwrap();
    let published = Arc::new(std::sync::Mutex::new(Vec::new()));
    let app = UzeApplication::new(
        home,
        vec![Box::new(RecordingPublication {
            published: published.clone(),
        })],
    );

    let outcomes = app.republish_all();

    assert!(
        published.lock().unwrap().is_empty(),
        "no view was rewritten"
    );
    assert!(
        outcomes.iter().all(|outcome| outcome.error.is_some()),
        "and each one says why: {outcomes:?}"
    );
    fs::remove_dir_all(root).unwrap();
}

/// One harness refusing to be prepared is that harness's failure, reported
/// in its own entry — never the end of every other harness's setup.
#[test]
fn a_harness_that_fails_to_prepare_does_not_stop_the_others() {
    let root = uze_testkit::temp::scratch("setup-per-harness");
    let app = UzeApplication::new(
        UzeHome::at(&root),
        vec![
            Box::new(PreparationRefusedOnce {
                calls: Arc::new(AtomicUsize::new(0)),
                refuse_at: Arc::new(AtomicUsize::new(0)),
            }),
            Box::new(FakeIntegration::new(
                "healthy",
                true,
                Arc::new(AtomicUsize::new(0)),
            )),
        ],
    );

    let results = app.provision_and_prepare_through(None, ProvisionRoute::Official);

    assert_eq!(results.len(), 2, "{results:?}");
    let refused = &results[0];
    assert!(!refused.configured);
    assert!(
        refused
            .provisioning
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("read-only")),
        "{refused:?}"
    );
    assert!(results[1].configured, "{:?}", results[1]);
    fs::remove_dir_all(root).unwrap();
}

/// The bootstrap prepares every detected harness on every command, so one
/// harness refusing must not leave the harnesses after it unprepared.
#[test]
fn preparing_detected_harnesses_tries_every_one_and_answers_the_refusal() {
    let root = uze_testkit::temp::scratch("prepare-detected-every-one");
    let later_calls = Arc::new(AtomicUsize::new(0));
    let app = UzeApplication::new(
        UzeHome::at(&root),
        vec![
            Box::new(PreparationRefusedOnce {
                calls: Arc::new(AtomicUsize::new(0)),
                refuse_at: Arc::new(AtomicUsize::new(0)),
            }),
            Box::new(PreparationRefusedOnce {
                calls: later_calls.clone(),
                refuse_at: Arc::new(AtomicUsize::new(usize::MAX)),
            }),
        ],
    );

    let error = app.prepare_detected_integrations().unwrap_err();

    assert!(error.to_string().contains("read-only"), "{error}");
    assert_eq!(
        later_calls.load(Ordering::SeqCst),
        1,
        "the harness after the refusing one is still prepared"
    );
    fs::remove_dir_all(root).unwrap();
}

/// Bootstrap runs ahead of every command. Another UZE mid-mutation is not
/// its to race: it skips, and the next command seeds.
#[test]
fn bootstrap_skips_while_another_mutation_holds_the_lock() {
    let root = uze_testkit::temp::scratch("bootstrap-lock-held");
    let home = UzeHome::at(&root);
    let app = UzeApplication::new(home.clone(), Vec::new());
    let held = uze_core::persistence::MutationLock::acquire(&home).unwrap();

    assert!(!app.ensure_default_plugins().unwrap());
    assert!(app.store.package_ids().unwrap().is_empty());

    drop(held);
    assert!(
        app.ensure_default_plugins().unwrap(),
        "and seeds once it can"
    );
    fs::remove_dir_all(root).unwrap();
}

/// "Installed at least one Store entry" is a fact about the Store. Every
/// failure used to answer `true` on the grounds that the bytes are written
/// before a harness is spoken to, which is only true of the failures that
/// come after the ingest — trust, preparation and the ingest itself all
/// refuse before a byte is written, and the answer was then an install
/// that never happened.
#[test]
fn a_default_plugin_that_was_not_installed_is_not_reported_as_installed() {
    let root = uze_testkit::temp::scratch("bootstrap-refused");
    let app = UzeApplication::new(
        UzeHome::at(&root),
        vec![Box::new(PreparationRefusedOnce {
            calls: Arc::new(AtomicUsize::new(0)),
            refuse_at: Arc::new(AtomicUsize::new(0)),
        })],
    );

    let installed = app
        .ensure_default_plugin_installed(bootstrap::DEFAULT_PLUGIN_IDS[0])
        .expect("a refused harness is a warning, not an aborted bootstrap");

    assert!(!installed, "nothing was installed, and it says so");
    assert!(
        app.store.package_ids().unwrap().is_empty(),
        "and the Store agrees"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn doctor_reports_corrupt_ledger_without_destructive_work() {
    let root = uze_testkit::temp::scratch("doctor");
    let home = UzeHome::at(&root);
    home.ensure_layout().unwrap();
    fs::write(home.attachments_path(), "bad").unwrap();
    fs::write(home.harnesses_cache_path(), "bad").unwrap();
    let app = UzeApplication::new(home, vec![Box::new(SymlinkIntegration)]);
    let report = app.health().report();
    assert!(
        report.ledger_error.is_some(),
        "ownership is a record: nothing else knows it, so an unreadable one \
         is the operator's to hear about"
    );
    assert!(
        report.provisioning_state_error.is_none(),
        "and an unreadable harness cache is not an upgrade problem: what \
         UZE last observed is remembered, not recorded, so one it cannot \
         read costs a probe and is never reported"
    );
    fs::remove_dir_all(root).unwrap();
}

/// An unreadable ledger blocks a mutation rather than authorizing one: a
/// name resolved as if nothing were recorded would be written to the
/// harness with no receipt left to own it.
#[test]
fn an_unreadable_ledger_resolves_no_exposure_name() {
    let root = uze_testkit::temp::scratch("resolve-unreadable-ledger");
    let home = UzeHome::at(&root);
    home.ensure_layout().unwrap();
    fs::write(home.attachments_path(), "bad").unwrap();
    let app = UzeApplication::new(home, vec![Box::new(SymlinkIntegration)]);
    let id =
        uze_core::PackageId::from_plugin_name("demo", std::path::Path::new("plugin.json")).unwrap();
    let resource = Resource::from_package(
        id,
        root.join("demo"),
        uze_core::capability::Capability {
            kind: CapabilityKind::AgentSkill,
            path: root.join("demo/skills/demo/SKILL.md"),
            payload: Vec::new(),
        },
    );

    assert!(
        app.resolve_exposure_name(&resource, app.integrations[0].as_ref())
            .is_err()
    );
    fs::remove_dir_all(root).unwrap();
}

struct NamedIntegration;
impl IntegrationPort for NamedIntegration {
    fn id(&self) -> &'static str {
        "named"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["n"]
    }
    fn display_name(&self) -> &'static str {
        "Named Tool"
    }
    fn capabilities(&self) -> uze_core::router::HarnessCapabilities {
        HarnessCapabilities::default()
    }
    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "test does not attach".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }
}

#[test]
fn harness_inspect_finds_by_id_or_display_name_and_errors_on_unknown() {
    let root = uze_testkit::temp::scratch("harness-inspect");
    // `SymlinkIntegration::id()` is "test"; it declares no `display_name`
    // override, so both default to the same string here — the point is
    // that lookup succeeds through the id path at all.
    let app = UzeApplication::new(
        UzeHome::at(&root),
        vec![Box::new(SymlinkIntegration), Box::new(NamedIntegration)],
    );
    let by_id = app.health().harness("test").unwrap();
    assert_eq!(by_id.integration, "test");
    assert!(app.health().harness("does-not-exist").is_err());
    // Aliases (what `uze setup` accepts) and the display label (what
    // doctor shows back) both resolve to the same harness as the id.
    let by_alias = app.health().harness("n").unwrap();
    assert_eq!(by_alias.integration, "named");
    let by_label = app.health().harness("Named Tool").unwrap();
    assert_eq!(by_label.integration, "named");
    // `Health::harnesses` must return exactly the same data `Health::harness`
    // filters down to one entry from — same underlying computation.
    let listed = app.health().harnesses();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].integration, by_id.integration);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn market_inspect_errors_on_an_unregistered_marketplace() {
    let root = uze_testkit::temp::scratch("market-inspect-unknown");
    let app = UzeApplication::new(UzeHome::at(&root), Vec::new());
    assert!(app.marketplace().inspect("does-not-exist").is_err());
    let _ = fs::remove_dir_all(root);
}

/// A failed install is not an installed package: the only harness refused
/// after one capability was already attached, and nothing of the attempt
/// may remain — not the attachment, not its receipt, not the Store entry
/// `status` and `doctor` would go on listing.
// A symbolic link, which Windows lets an ordinary account make only in developer mode.
#[cfg(unix)]
#[test]
fn an_install_its_only_harness_refuses_leaves_nothing_behind() {
    let root = uze_testkit::temp::scratch("partial-add");
    let home = UzeHome::at(&root);
    let integration = PartialIntegration {
        root: root.clone(),
        attached: std::sync::atomic::AtomicBool::new(false),
    };
    let app = UzeApplication::new(home.clone(), vec![Box::new(integration)]);
    let failure = app
        .plugins()
        .add(
            uze_core::PackageSource::local(multi_mcp_fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .expect_err("the only harness refused");
    let UzeError::DeliveryFailed(reason) = &failure else {
        panic!("expected a failed delivery, got {failure:?}");
    };
    assert!(
        reason.contains("partial") && reason.contains("simulated second attachment failure"),
        "the harness and its error are named: {reason}"
    );
    assert!(reason.contains("Nothing was installed"), "{reason}");

    assert!(app.store.package_ids().unwrap().is_empty());
    assert!(app.plugins().list().unwrap().is_empty());
    assert!(state::receipts(&home, None).unwrap().is_empty());
    assert!(
        root.join("first-managed-resource")
            .symlink_metadata()
            .is_err(),
        "what the attempt attached was taken back off"
    );
    let doctor = app.health().report();
    assert!(doctor.plugins.is_empty() && doctor.attachments.is_empty());
    fs::remove_dir_all(root).unwrap();
}

/// One harness takes the package and the other refuses: the package stays,
/// the refusing harness is left with nothing half-attached, and every
/// listing says which harness it did not reach and why.
// A symbolic link, which Windows lets an ordinary account make only in developer mode.
#[cfg(unix)]
#[test]
fn an_install_one_of_two_harnesses_refuses_is_recorded_as_partial() {
    let root = uze_testkit::temp::scratch("partial-two-harnesses");
    let home = UzeHome::at(root.join("home"));
    let whole = root.join("whole");
    fs::create_dir_all(&whole).unwrap();
    let app = UzeApplication::new(
        home.clone(),
        vec![
            Box::new(AllResourceSymlinkIntegration {
                root: whole.clone(),
            }),
            Box::new(PartialIntegration {
                root: root.clone(),
                attached: std::sync::atomic::AtomicBool::new(false),
            }),
        ],
    );
    let report = app
        .plugins()
        .add(
            uze_core::PackageSource::local(multi_mcp_fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .expect("one harness took it, so the package is installed");

    let [delivered, failed] = report.deliveries.as_slice() else {
        panic!("one entry per detected harness: {:?}", report.deliveries);
    };
    assert_eq!(delivered.integration, "all-resources");
    let HarnessDeliveryOutcome::Delivered {
        route: DeliveryRoute::CapabilityByCapability { .. },
        attachments,
        ..
    } = &delivered.outcome
    else {
        panic!("delivered capability by capability: {delivered:?}");
    };
    assert_eq!(
        attachments.len(),
        2,
        "every attachment is listed: {attachments:?}"
    );
    assert_eq!(failed.integration, "partial");
    assert!(
        failed
            .error()
            .is_some_and(|error| error.contains("simulated second attachment failure")),
        "{failed:?}"
    );
    assert!(
        root.join("first-managed-resource")
            .symlink_metadata()
            .is_err(),
        "the refusing harness is not left half-attached"
    );
    let receipts = state::receipts(&home, None).unwrap();
    assert!(
        receipts
            .iter()
            .all(|receipt| receipt.integration == "all-resources")
            && receipts.len() == 2,
        "{receipts:?}"
    );

    let listed = app.health().machine_status().unwrap().packages;
    let [plugin] = listed.as_slice() else {
        panic!("{listed:?}");
    };
    let [undelivered] = plugin.undelivered.as_slice() else {
        panic!("the partial state is listed: {plugin:?}");
    };
    assert_eq!(undelivered.integration, "partial");
    assert!(
        undelivered
            .error
            .contains("simulated second attachment failure")
    );
    assert_eq!(app.health().report().plugins[0].undelivered.len(), 1);
    assert_eq!(
        app.plugins()
            .inspect("multi-mcp-plugin")
            .unwrap()
            .plugin
            .undelivered
            .len(),
        1
    );

    app.plugins().remove("multi-mcp-plugin").unwrap();
    assert!(
        state::undelivered(&home, "multi-mcp-plugin@local")
            .unwrap()
            .is_empty(),
        "the record goes with the package"
    );
    fs::remove_dir_all(root).unwrap();
}

/// The Store hands an already-held package back for the same origin, so a
/// reinstall that fails did not create it — and must never be what takes
/// away a package the operator already had.
#[test]
fn a_failed_reinstall_keeps_the_package_that_was_there() {
    let root = uze_testkit::temp::scratch("reinstall-refused");
    let home = UzeHome::at(&root);
    let refuse_next = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let app = UzeApplication::new(
        home.clone(),
        vec![Box::new(DeliveryRefusedOnce {
            refuse_next: refuse_next.clone(),
        })],
    );
    install_conformance_fixture(&app, "alpha");

    refuse_next.store(true, Ordering::SeqCst);
    let acquired =
        uze_core::acquisition::acquire(&uze_core::PackageSource::local(fixture())).unwrap();
    let failure = app
        .plugins()
        .install_materialized(
            acquired,
            "alpha",
            None,
            &uze_core::trust::AlwaysTrust,
            &uze_core::naming::NoNameCollisionAuthority,
            uze_core::trust::SourceOrigin::Operator,
        )
        .expect_err("the only harness refused");
    assert!(matches!(failure, UzeError::DeliveryFailed(_)), "{failure}");

    let kept = app
        .package_by_name("uze-agent-skill-conformance")
        .expect("the package that was there is still there");
    assert!(kept.manifest.is_file());
    assert_eq!(
        state::undelivered(&home, kept.id.as_str()).unwrap().len(),
        1,
        "and the refusal is recorded against it"
    );

    install_conformance_fixture(&app, "alpha");
    assert!(
        state::undelivered(&home, kept.id.as_str())
            .unwrap()
            .is_empty(),
        "a later full delivery clears it"
    );
    fs::remove_dir_all(root).unwrap();
}

/// A harness that takes part of a package as one generated envelope and
/// the rest capability by capability.
// A stand-in integration whose envelope is a symbolic link, which Windows lets an ordinary account make only in developer mode.
#[cfg(unix)]
struct EnvelopingIntegration {
    root: PathBuf,
}

// A stand-in integration that links its artifacts, as only Unix does without a privilege.
#[cfg(unix)]
impl IntegrationPort for EnvelopingIntegration {
    fn id(&self) -> &'static str {
        "enveloping"
    }

    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }

    fn detect(&self) -> HarnessDetection {
        HarnessDetection {
            present: true,
            version: None,
        }
    }

    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "test attachment is implemented directly".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }

    fn package_exposure_plan(
        &self,
        package: &StoredPackage,
        resources: &[&Resource],
    ) -> Option<PackageExposurePlan> {
        Some(PackageExposurePlan {
            package_id: package.id.clone(),
            route: CompatibilityRoute::Native,
            envelope: uze_core::exposure::PackageEnvelope::Generated,
            provided_resource_identities: resources
                .iter()
                .filter(|resource| resource.name() == "filesystem")
                .map(|resource| resource.identity())
                .collect(),
            evidence: "a generated envelope".to_owned(),
        })
    }

    fn attach_package(
        &self,
        package: &StoredPackage,
        _plan: &PackageExposurePlan,
    ) -> Result<Option<AttachmentReceipt>> {
        let path = self.root.join("envelope");
        std::os::unix::fs::symlink(&package.root, &path).unwrap();
        Ok(Some(AttachmentReceipt {
            package_id: package.id.as_str().to_owned(),
            resource_identity: None,
            integration: self.id().to_owned(),
            artifact: ManagedArtifact::SymlinkReference {
                path,
                target: package.root.clone(),
            },
        }))
    }

    fn attach_receipt(&self, resource: &Resource) -> Result<Option<AttachmentReceipt>> {
        AllResourceSymlinkIntegration {
            root: self.root.clone(),
        }
        .attach_receipt(resource)
        .map(|receipt| {
            receipt.map(|receipt| AttachmentReceipt {
                integration: self.id().to_owned(),
                ..receipt
            })
        })
    }
}

/// The report used to keep one location per harness and drop every
/// capability delivered beside a package — which is exactly how a
/// duplicate delivery went unseen.
// Uses the linking stand-in integration above, Unix only.
#[cfg(unix)]
#[test]
fn the_install_report_names_the_envelope_and_every_attachment_beside_it() {
    let root = uze_testkit::temp::scratch("report-every-attachment");
    let attached = root.join("attached");
    fs::create_dir_all(&attached).unwrap();
    let app = UzeApplication::new(
        UzeHome::at(root.join("home")),
        vec![Box::new(EnvelopingIntegration {
            root: attached.clone(),
        })],
    );
    let report = app
        .plugins()
        .add(
            uze_core::PackageSource::local(multi_mcp_fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();
    let [delivery] = report.deliveries.as_slice() else {
        panic!("{:?}", report.deliveries);
    };
    let HarnessDeliveryOutcome::Delivered {
        route:
            DeliveryRoute::Package {
                envelope: uze_core::exposure::PackageEnvelope::Generated,
                ..
            },
        attachments,
        ..
    } = &delivery.outcome
    else {
        panic!("a generated envelope: {delivery:?}");
    };
    assert_eq!(
        attachments,
        &vec![attached.join("envelope"), attached.join("github")],
        "the envelope and the capability beside it"
    );
    fs::remove_dir_all(root).unwrap();
}

/// A harness where the person switched UZE's plugin off, and that counts
/// each time UZE switches it off again.
// Wraps the enveloping stand-in, whose envelope is a symbolic link only Unix makes without a privilege.
#[cfg(unix)]
struct SwitchedOffIntegration {
    envelope: EnvelopingIntegration,
    off: Arc<std::sync::atomic::AtomicBool>,
    switched_off_again: Arc<AtomicUsize>,
}

// Wraps the enveloping stand-in above, Unix only.
#[cfg(unix)]
impl IntegrationPort for SwitchedOffIntegration {
    fn id(&self) -> &'static str {
        self.envelope.id()
    }
    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }
    fn detect(&self) -> HarnessDetection {
        self.envelope.detect()
    }
    fn exposure_plan(&self, resource: &Resource) -> ExposurePlan {
        self.envelope.exposure_plan(resource)
    }
    fn package_exposure_plan(
        &self,
        package: &StoredPackage,
        resources: &[&Resource],
    ) -> Option<PackageExposurePlan> {
        self.envelope.package_exposure_plan(package, resources)
    }
    fn attach_package(
        &self,
        package: &StoredPackage,
        plan: &PackageExposurePlan,
    ) -> Result<Option<AttachmentReceipt>> {
        self.off.store(false, Ordering::SeqCst);
        self.envelope.attach_package(package, plan)
    }
    fn attach_receipt(&self, resource: &Resource) -> Result<Option<AttachmentReceipt>> {
        self.envelope.attach_receipt(resource)
    }
    fn switched_off(&self, receipt: &AttachmentReceipt) -> bool {
        receipt.resource_identity.is_none() && self.off.load(Ordering::SeqCst)
    }
    fn switch_off(&self, _receipt: &AttachmentReceipt) -> Result<()> {
        self.off.store(true, Ordering::SeqCst);
        self.switched_off_again.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// Switching UZE's plugin off in a harness is the person's choice: an
/// update goes ahead, brings the new bytes, and leaves the plugin off.
// Uses the linking stand-in integration above, Unix only.
#[cfg(unix)]
#[test]
fn an_update_keeps_a_plugin_the_person_switched_off_switched_off() {
    let root = uze_testkit::temp::scratch("update-switched-off");
    let attached = root.join("attached");
    fs::create_dir_all(&attached).unwrap();
    let off = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let switched_off_again = Arc::new(AtomicUsize::new(0));
    let app = UzeApplication::new(
        UzeHome::at(root.join("home")),
        vec![Box::new(SwitchedOffIntegration {
            envelope: EnvelopingIntegration {
                root: attached.clone(),
            },
            off: off.clone(),
            switched_off_again: switched_off_again.clone(),
        })],
    );
    let added = app
        .plugins()
        .add(
            uze_core::PackageSource::local(multi_mcp_fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();
    assert_eq!(switched_off_again.load(Ordering::SeqCst), 0);

    off.store(true, Ordering::SeqCst);
    let updated = app
        .plugins()
        .update(&added.plugin.id, &uze_core::trust::AlwaysTrust)
        .unwrap();

    assert!(
        matches!(updated, UpdatePluginReport::Updated { .. }),
        "{updated:?}"
    );
    assert_eq!(switched_off_again.load(Ordering::SeqCst), 1);
    assert!(off.load(Ordering::SeqCst), "still switched off");
    fs::remove_dir_all(root).unwrap();
}

/// The person's own choice to keep a plugin on survives an update too: only
/// a harness where it was switched off is switched off again.
// Uses the linking stand-in integration above, Unix only.
#[cfg(unix)]
#[test]
fn an_update_leaves_a_plugin_the_person_kept_on_switched_on() {
    let root = uze_testkit::temp::scratch("update-kept-on");
    let attached = root.join("attached");
    fs::create_dir_all(&attached).unwrap();
    let off = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let switched_off_again = Arc::new(AtomicUsize::new(0));
    let app = UzeApplication::new(
        UzeHome::at(root.join("home")),
        vec![Box::new(SwitchedOffIntegration {
            envelope: EnvelopingIntegration {
                root: attached.clone(),
            },
            off: off.clone(),
            switched_off_again: switched_off_again.clone(),
        })],
    );
    let added = app
        .plugins()
        .add(
            uze_core::PackageSource::local(multi_mcp_fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();

    let updated = app
        .plugins()
        .update(&added.plugin.id, &uze_core::trust::AlwaysTrust)
        .unwrap();

    assert!(
        matches!(updated, UpdatePluginReport::Updated { .. }),
        "{updated:?}"
    );
    assert_eq!(switched_off_again.load(Ordering::SeqCst), 0);
    assert!(!off.load(Ordering::SeqCst));
    fs::remove_dir_all(root).unwrap();
}

/// Counts every time the operator is asked, and grants.
#[derive(Default)]
struct CountingAuthority {
    asked: AtomicUsize,
}

impl uze_core::trust::TrustAuthority for CountingAuthority {
    fn authorize(&self, _request: &uze_core::trust::TrustRequest) -> uze_core::trust::TrustOutcome {
        self.asked.fetch_add(1, Ordering::SeqCst);
        uze_core::trust::TrustOutcome::Granted
    }
}

/// A revision that runs exactly what the installed one already ran asks
/// nobody again, even from a source that crosses the trust boundary.
#[test]
fn replacing_a_plugin_with_bytes_that_run_nothing_new_asks_no_one() {
    let root = uze_testkit::temp::scratch("replace-nothing-new");
    let app = UzeApplication::new(UzeHome::at(root.join("home")), Vec::new());
    let added = app
        .plugins()
        .add(
            uze_core::PackageSource::local(multi_mcp_fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();
    let same_bytes =
        uze_core::acquisition::acquire(&uze_core::PackageSource::local(multi_mcp_fixture()))
            .unwrap();
    let authority = CountingAuthority::default();

    app.plugins()
        .replace_with(
            &added.plugin.id,
            same_bytes,
            &authority,
            uze_core::trust::SourceOrigin::Project,
        )
        .unwrap();

    assert_eq!(authority.asked.load(Ordering::SeqCst), 0);
    fs::remove_dir_all(root).unwrap();
}

/// The same bytes from a declared source, installed fresh, are asked about.
#[test]
fn installing_a_plugin_that_runs_something_from_a_declared_source_asks_once() {
    let root = uze_testkit::temp::scratch("install-declared-asks");
    let app = UzeApplication::new(UzeHome::at(root.join("home")), Vec::new());
    let bytes =
        uze_core::acquisition::acquire(&uze_core::PackageSource::local(multi_mcp_fixture()))
            .unwrap();
    let authority = CountingAuthority::default();

    app.plugins()
        .install_materialized(
            bytes,
            "local",
            None,
            &authority,
            &uze_core::naming::NoNameCollisionAuthority,
            uze_core::trust::SourceOrigin::Project,
        )
        .unwrap();

    assert_eq!(authority.asked.load(Ordering::SeqCst), 1);
    fs::remove_dir_all(root).unwrap();
}

/// What the operator is shown for a server whose command names no file of
/// the package lists no code for it.
#[test]
fn the_detail_of_a_trust_question_names_code_only_where_a_command_names_some() {
    struct Unavailable;
    impl uze_core::trust::TrustAuthority for Unavailable {
        fn authorize(
            &self,
            _request: &uze_core::trust::TrustRequest,
        ) -> uze_core::trust::TrustOutcome {
            uze_core::trust::TrustOutcome::Unavailable
        }
    }
    let root = uze_testkit::temp::scratch("trust-detail-code");
    let app = UzeApplication::new(UzeHome::at(root.join("home")), Vec::new());
    let bytes =
        uze_core::acquisition::acquire(&uze_core::PackageSource::local(multi_mcp_fixture()))
            .unwrap();

    let refused = app.plugins().install_materialized(
        bytes,
        "local",
        None,
        &Unavailable,
        &uze_core::naming::NoNameCollisionAuthority,
        uze_core::trust::SourceOrigin::Project,
    );

    let Err(UzeError::TrustRequired { detail, .. }) = &refused else {
        panic!("not a trust question: {refused:?}");
    };
    assert!(detail.contains("/bin/github-mcp"), "{detail}");
    assert!(!detail.contains("[code"), "{detail}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_commit_is_read_by_its_first_twelve_characters() {
    assert_eq!(
        super::lifecycle::update::short_commit("0123456789abcdef0123"),
        "0123456789ab"
    );
    assert_eq!(super::lifecycle::update::short_commit("abc"), "abc");
}

#[test]
fn opening_the_workspace_applies_a_pending_official_update() {
    let root = uze_testkit::temp::scratch("catch-up-applies");
    let app = UzeApplication::new(UzeHome::at(&root), Vec::new());
    app.ensure_default_plugins().unwrap();
    let package = app.package_by_name("uze").unwrap();
    let manifest = package.root.join("plugin.json");
    let pristine = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, "{\"name\":\"uze\",\"stale\":true}").unwrap();

    let outcomes = app.plugins().catch_up();

    assert_eq!(outcomes.len(), 1, "{outcomes:?}");
    assert!(outcomes[0].applied, "{outcomes:?}");
    assert_eq!(fs::read_to_string(&manifest).unwrap(), pristine);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn remove_is_idempotent_without_claiming_history_for_absent_state() {
    let root = uze_testkit::temp::scratch("remove-twice");
    let app = UzeApplication::new(UzeHome::at(&root), vec![Box::new(SymlinkIntegration)]);
    let package = app
        .store
        .ingest(
            &uze_core::acquisition::acquire(&uze_core::PackageSource::local(fixture())).unwrap(),
            "local",
            None,
        )
        .unwrap();
    assert!(matches!(
        app.plugins().remove(package.id.as_str()).unwrap(),
        RemovePluginReport::Removed { .. }
    ));
    assert!(matches!(
        app.plugins().remove(package.id.as_str()).unwrap(),
        RemovePluginReport::AlreadyAbsent { .. }
    ));
    app.plugins()
        .add(
            uze_core::PackageSource::local(fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();
    assert_eq!(app.plugins().list().unwrap().len(), 1);
    fs::remove_dir_all(root).unwrap();
}

// Uses the linking stand-in integration above, Unix only.
#[cfg(unix)]
#[test]
fn multi_mcp_package_has_independent_receipts_through_safe_removal() {
    let root = uze_testkit::temp::scratch("multi-mcp-lifecycle");
    let home = UzeHome::at(&root);
    let app = UzeApplication::new(
        home.clone(),
        vec![Box::new(AllResourceSymlinkIntegration {
            root: root.clone(),
        })],
    );
    app.plugins()
        .add(
            uze_core::PackageSource::local(multi_mcp_fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();
    let receipts = state::receipts(&home, Some("multi-mcp-plugin@local")).unwrap();
    assert_eq!(receipts.len(), 2);
    assert_ne!(receipts[0].resource_identity, receipts[1].resource_identity);
    assert!(matches!(
        app.plugins().remove("multi-mcp-plugin").unwrap(),
        RemovePluginReport::Removed { .. }
    ));
    assert!(
        state::receipts(&home, Some("multi-mcp-plugin@local"))
            .unwrap()
            .is_empty()
    );
    fs::remove_dir_all(root).unwrap();
}

pub(crate) fn mcp_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/_fixtures/canonical/mcp-plugin")
}

// --- Marketplace bootstrap: install-only, never silent-update --------

#[test]
fn bootstrap_installs_exactly_the_default_policy_and_is_idempotent() {
    let root = uze_testkit::temp::scratch("bootstrap-default");
    let app = UzeApplication::new(UzeHome::at(&root), Vec::new());

    assert!(app.ensure_default_plugins().unwrap(), "first call installs");
    let installed: Vec<String> = app
        .plugins()
        .list()
        .unwrap()
        .into_iter()
        .map(|p| p.id)
        .collect();
    let expected: Vec<String> = bootstrap::DEFAULT_PLUGIN_IDS
        .iter()
        .map(|name| format!("{name}@uze"))
        .collect();
    assert_eq!(installed, expected);

    assert!(
        !app.ensure_default_plugins().unwrap(),
        "second call installs nothing new"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn bootstrap_never_mutates_an_already_installed_default_plugin() {
    let root = uze_testkit::temp::scratch("bootstrap-no-silent-update");
    let app = UzeApplication::new(UzeHome::at(&root), Vec::new());
    app.ensure_default_plugins().unwrap();

    let package = app.package_by_name("uze").unwrap();
    let manifest_path = package.root.join("plugin.json");
    fs::write(&manifest_path, "{\"name\":\"uze\",\"tampered\":true}").unwrap();
    let tampered = fs::read_to_string(&manifest_path).unwrap();

    // A read-only-shaped call (every CLI command runs this) must not
    // touch the tampered content, even though it clearly differs from
    // the embedded snapshot.
    assert!(!app.ensure_default_plugins().unwrap());
    assert_eq!(fs::read_to_string(&manifest_path).unwrap(), tampered);

    // The drift is still visible — read-only, informational.
    let summary = app
        .plugin_summary(&app.package_by_name("uze").unwrap())
        .unwrap();
    assert!(
        summary.freshness.behind(),
        "the drift is still visible, read-only: {:?}",
        summary.freshness
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn read_only_bootstrap_leaves_store_state_byte_identical_on_repeat() {
    let root = uze_testkit::temp::scratch("bootstrap-snapshot");
    let home = UzeHome::at(&root);
    let app = UzeApplication::new(home.clone(), Vec::new());
    app.ensure_default_plugins().unwrap();

    let packages_before = fs::read(home.registry_path()).unwrap();
    let attachments_path = home.state_dir().join("attachments.json");
    let attachments_before = fs::read(&attachments_path).ok();

    app.ensure_default_plugins().unwrap();
    app.plugins().list().unwrap();
    app.health().report();

    assert_eq!(fs::read(home.registry_path()).unwrap(), packages_before);
    assert_eq!(fs::read(&attachments_path).ok(), attachments_before);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn existing_receipts_survive_repeated_bootstrap_unchanged() {
    let root = uze_testkit::temp::scratch("bootstrap-receipts");
    let home = UzeHome::at(&root);
    let app = UzeApplication::new(
        home.clone(),
        vec![Box::new(AllResourceSymlinkIntegration {
            root: root.clone(),
        })],
    );
    app.ensure_default_plugins().unwrap();
    let before = state::receipts(&home, Some("uze@uze")).unwrap();
    assert!(!before.is_empty());

    app.ensure_default_plugins().unwrap();
    let after = state::receipts(&home, Some("uze@uze")).unwrap();
    assert_eq!(before, after);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_default_plugin_that_would_cross_the_trust_boundary_is_not_installed_silently() {
    let root = uze_testkit::temp::scratch("bootstrap-trust");
    let app = UzeApplication::new(UzeHome::at(&root), Vec::new());

    // Simulate a hypothetical embedded snapshot revision that declares
    // an MCP server — exactly the scenario Fase I describes. `Embedded`
    // sources cross the trust boundary (see `crosses_trust_boundary`),
    // so a non-interactive authority must refuse, not install.
    let mut materialized =
        uze_core::acquisition::acquire(&uze_core::PackageSource::local(mcp_fixture())).unwrap();
    let fixture_root = materialized.root().to_path_buf();
    materialized.retarget(
        fixture_root,
        uze_core::Provenance {
            requested: uze_core::PackageSource::Embedded {
                id: "uze-mcp-conformance".to_owned(),
            },
            resolved: uze_core::ResolvedSource::Embedded {
                id: "uze-mcp-conformance".to_owned(),
            },
            declared_ref: None,
        },
    );

    let result = app.plugins().install_materialized(
        materialized,
        "local",
        None,
        &uze_core::trust::NoTrustAuthority,
        &uze_core::naming::NoNameCollisionAuthority,
        uze_core::trust::SourceOrigin::Operator,
    );
    assert!(matches!(result, Err(UzeError::TrustRequired { .. })));
    assert!(
        app.plugins().list().unwrap().is_empty(),
        "nothing was installed"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn a_corrupted_stored_copy_reports_unknown_update_status_without_panicking() {
    let root = uze_testkit::temp::scratch("bootstrap-corrupt");
    let app = UzeApplication::new(UzeHome::at(&root), Vec::new());
    app.ensure_default_plugins().unwrap();

    let package = app.package_by_name("uze").unwrap();
    fs::remove_file(package.root.join("plugin.json")).unwrap();

    let summary = app
        .plugin_summary(&app.package_by_name("uze").unwrap())
        .unwrap();
    assert!(summary.freshness.behind(), "{:?}", summary.freshness);

    fs::remove_dir_all(&package.root).unwrap();
    let summary = app
        .plugin_summary(&app.package_by_name("uze").unwrap())
        .unwrap();
    assert_eq!(
        summary.freshness.state,
        crate::application::FreshnessState::NotChecked,
        "a comparison that could not be made is not an answer"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn auto_update_applies_a_pending_official_snapshot_update() {
    let root = uze_testkit::temp::scratch("auto-update-applies");
    let app = UzeApplication::new(UzeHome::at(&root), Vec::new());
    app.ensure_default_plugins().unwrap();

    // Drift the stored copy away from the embedded snapshot the same way
    // an older binary's seed would have.
    let package = app.package_by_name("uze").unwrap();
    let manifest = package.root.join("plugin.json");
    let pristine = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, "{\"name\":\"uze\",\"stale\":true}").unwrap();
    assert!(
        app.plugin_summary(&app.package_by_name("uze").unwrap())
            .unwrap()
            .freshness
            .behind()
    );

    let outcomes = app.plugins().auto_update();
    assert_eq!(outcomes.len(), 1, "one pending update, got: {outcomes:?}");
    assert!(outcomes[0].applied, "expected applied, got: {outcomes:?}");
    assert_eq!(outcomes[0].plugin, "uze@uze");

    assert_eq!(fs::read_to_string(&manifest).unwrap(), pristine);
    assert_eq!(
        app.plugin_summary(&app.package_by_name("uze").unwrap())
            .unwrap()
            .freshness
            .state,
        crate::application::FreshnessState::UpToDate,
        "the update it just applied must stop being reported as pending"
    );
    // Idempotent: nothing left to do on the next launch.
    assert!(app.plugins().auto_update().is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
/// What still stands of the old rule: a package nothing has established as
/// behind is never fetched to find out. Deciding costs a local read, so a
/// path- or Git-sourced plugin whose freshness was never established is
/// left alone — the CLI's read-only dispatch path still reaches no remote.
///
/// What changed: the restriction is now about *what is known* rather than
/// about the kind of source. The client opening is an explicit interactive
/// act, and a plugin known to be behind is updated there.
fn auto_update_never_fetches_to_find_out_whether_there_is_an_update() {
    let root = uze_testkit::temp::scratch("auto-update-local-only");
    let app = UzeApplication::new(UzeHome::at(&root), Vec::new());
    app.plugins()
        .add(
            uze_core::PackageSource::local(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../tests/_fixtures/canonical/skill-plugin"),
            ),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();

    assert!(
        app.plugins().auto_update().is_empty(),
        "a plugin nothing established as behind is never fetched to find out"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn official_embedded_plugin_is_protected_from_remove_but_allows_update() {
    let root = uze_testkit::temp::scratch("protected-update");
    let home = UzeHome::at(&root);
    let app = UzeApplication::new(home, Vec::new());
    app.marketplace()
        .install_plugin("uze@uze", &uze_core::trust::AlwaysTrust)
        .unwrap();

    let err = app.plugins().remove("uze").unwrap_err();
    assert!(
        err.to_string().contains("`uze@uze` is bundled with uze"),
        "expected protected error, got: {err}"
    );

    let report = app
        .plugins()
        .update("uze", &uze_core::trust::AlwaysTrust)
        .unwrap();
    assert!(
        matches!(report, UpdatePluginReport::Updated { .. }),
        "expected Updated, got: {report:?}"
    );
    assert!(app.package_by_name("uze").is_ok());
    fs::remove_dir_all(root).unwrap();
}

/// The official marketplace's other plugins are not bundled: uze never
/// puts them back, so they are removed like any other, and stay removed.
#[test]
fn an_official_plugin_uze_does_not_bundle_is_removed_and_stays_removed() {
    let root = uze_testkit::temp::scratch("official-unbundled-remove");
    let app = UzeApplication::new(UzeHome::at(&root), Vec::new());
    app.marketplace()
        .install_plugin("pingpong@uze", &uze_core::trust::AlwaysTrust)
        .unwrap();

    app.plugins().remove("pingpong").unwrap();
    assert!(app.package_by_name("pingpong").is_err(), "pingpong is gone");

    app.ensure_default_plugins().unwrap();
    assert!(
        app.package_by_name("pingpong").is_err(),
        "seeding the defaults does not bring it back"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn local_spoof_named_uze_is_not_protected() {
    let root = uze_testkit::temp::scratch("spoof-not-protected");
    let spoof_src = uze_testkit::temp::scratch("spoof-src-uze");
    fs::create_dir_all(spoof_src.join("skills/spoof")).unwrap();
    fs::write(
        spoof_src.join("plugin.json"),
        r#"{"name":"uze","description":"spoof","version":"0.1.0"}"#,
    )
    .unwrap();
    fs::write(spoof_src.join("skills/spoof/SKILL.md"), "# Spoof\n").unwrap();

    let home = UzeHome::at(&root);
    let app = UzeApplication::new(home, Vec::new());
    app.plugins()
        .add(
            uze_core::PackageSource::Local {
                path: spoof_src.clone(),
            },
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();

    let package = app.package_by_name("uze").unwrap();
    assert!(!Plugins::is_protected_package(&package));

    let report = app.plugins().remove("uze").unwrap();
    assert!(matches!(report, RemovePluginReport::Removed { .. }));
    fs::remove_dir_all(root).unwrap();
    fs::remove_dir_all(spoof_src).unwrap();
}

// --- cli-performance: detect_cached / DetectionCache integration ---
// See ADR 018 and specs/cli-performance/spec.md. `FakeIntegration`
// stands in for a slow harness (a real vendor `--version` probe costs
// seconds) without spawning a real subprocess, and its
// shared `Arc<AtomicUsize>` counter is what these tests assert
// against: the whole point of `detect_cached` is that this counter
// stays at 1 no matter how many call sites, command executions, or
// (simulated) CLI invocations ask for the same integration's
// detection result.

struct FakeIntegration {
    id: &'static str,
    detection: HarnessDetection,
    delay: Duration,
    calls: Arc<AtomicUsize>,
}

impl FakeIntegration {
    fn new(id: &'static str, present: bool, calls: Arc<AtomicUsize>) -> Self {
        Self {
            id,
            detection: HarnessDetection {
                present,
                version: present.then(|| "1.0.0".to_owned()),
            },
            delay: Duration::ZERO,
            calls,
        }
    }

    fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }
}

impl IntegrationPort for FakeIntegration {
    fn id(&self) -> &'static str {
        self.id
    }

    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }

    fn detect(&self) -> HarnessDetection {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if !self.delay.is_zero() {
            std::thread::sleep(self.delay);
        }
        self.detection.clone()
    }

    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "test does not attach".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }
}

#[test]
fn detect_cached_calls_detect_at_most_once_per_command() {
    let root = uze_testkit::temp::scratch("detect-cached-once-per-command");
    let calls = Arc::new(AtomicUsize::new(0));
    let fake = FakeIntegration::new("fake-a", true, calls.clone());
    let app = UzeApplication::new(UzeHome::at(&root), vec![Box::new(fake)]);
    let integration = app.integrations[0].as_ref();

    let _ = app.detect_cached(integration);
    let _ = app.detect_cached(integration);
    let _ = app.detect_cached(integration);

    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "three calls within one UzeApplication (one command) must probe only once"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn detect_cached_reuses_the_on_disk_result_across_separate_uze_application_instances() {
    // A fresh `UzeApplication` instance stands in for a separate CLI
    // invocation: it shares nothing in-process with the first, only
    // the on-disk cache file under the same `UzeHome`.
    let root = uze_testkit::temp::scratch("detect-cached-cross-invocation");
    let calls = Arc::new(AtomicUsize::new(0));

    let first = UzeApplication::new(
        UzeHome::at(&root),
        vec![Box::new(FakeIntegration::new(
            "fake-b",
            true,
            calls.clone(),
        ))],
    );
    let _ = first.detect_cached(first.integrations[0].as_ref());

    let second = UzeApplication::new(
        UzeHome::at(&root),
        vec![Box::new(FakeIntegration::new(
            "fake-b",
            true,
            calls.clone(),
        ))],
    );
    let _ = second.detect_cached(second.integrations[0].as_ref());

    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "the second UzeApplication instance must reuse the first's on-disk result"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn prepare_detected_integrations_probes_each_integration_at_most_once() {
    // Regression test for the bug found while measuring end-to-end
    // timing (design.md decision 7): `install()` used to call
    // `self.detect()` again internally, on top of the one
    // `detect_cached` call `prepare_detected_integrations` already
    // made — two live probes per integration instead of one.
    let root = uze_testkit::temp::scratch("prepare-detected-once");
    let calls = Arc::new(AtomicUsize::new(0));
    let fake = FakeIntegration::new("fake-c", true, calls.clone());
    let app = UzeApplication::new(UzeHome::at(&root), vec![Box::new(fake)]);

    app.prepare_detected_integrations().unwrap();

    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "prepare_detected_integrations must probe each integration exactly once, \
             including the install() step it triggers"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn provision_and_prepare_writes_through_the_cache_on_success() {
    let root = uze_testkit::temp::scratch("write-through-on-provision");
    let calls = Arc::new(AtomicUsize::new(0));
    let fake = FakeIntegration::new("fake-d", true, calls.clone());
    let app = UzeApplication::new(UzeHome::at(&root), vec![Box::new(fake)]);

    let results = app.provision_and_prepare_through(None, ProvisionRoute::Official);
    assert!(results[0].configured);
    let calls_after_provision = calls.load(Ordering::SeqCst);
    assert!(calls_after_provision >= 1);

    // The write-through (ADR 018 decision 3) means a `detect_cached`
    // call right after observes the fresh result without an extra
    // live probe.
    let _ = app.detect_cached(app.integrations[0].as_ref());
    assert_eq!(
        calls.load(Ordering::SeqCst),
        calls_after_provision,
        "detect_cached after a successful provision must not re-probe"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cache_warm_detect_cached_meets_the_performance_budget() {
    // Stands in for a real vendor `--version` probe's second-scale cost
    // without spawning a subprocess (see proposal.md's measurements).
    const SLOW_HARNESS_DELAY: Duration = Duration::from_millis(500);
    // A backstop below one probe, not the claim: the exact claim is the
    // probe count asserted at the end. A tight ceiling here measured the
    // sibling tests sharing this binary's thread pool as much as the path.
    const BUDGET: Duration = Duration::from_millis(250);

    let root = uze_testkit::temp::scratch("perf-budget");
    let calls = Arc::new(AtomicUsize::new(0));

    {
        let fake = FakeIntegration::new("slow-harness", true, calls.clone())
            .with_delay(SLOW_HARNESS_DELAY);
        let app = UzeApplication::new(UzeHome::at(&root), vec![Box::new(fake)]);
        let integration = app.integrations[0].as_ref();

        // Cold: pays the simulated delay once, populates both cache
        // tiers.
        let _ = app.detect_cached(integration);

        // Warm, same command: in-process memoization tier.
        let started = Instant::now();
        let _ = app.detect_cached(integration);
        let elapsed = started.elapsed();
        assert!(
            elapsed < BUDGET,
            "warm in-process detect_cached took {elapsed:?}, budget is {BUDGET:?}"
        );
    }

    {
        // A fresh UzeApplication simulates a separate CLI invocation:
        // only the on-disk tier is available, no in-process memo.
        let fake = FakeIntegration::new("slow-harness", true, calls.clone())
            .with_delay(SLOW_HARNESS_DELAY);
        let app = UzeApplication::new(UzeHome::at(&root), vec![Box::new(fake)]);
        let integration = app.integrations[0].as_ref();

        let started = Instant::now();
        let _ = app.detect_cached(integration);
        let elapsed = started.elapsed();
        assert!(
            elapsed < BUDGET,
            "warm cross-invocation detect_cached took {elapsed:?}, budget is {BUDGET:?}"
        );
    }

    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "the simulated slow probe must be paid exactly once across the cold call \
             and both warm reads (in-process and cross-invocation)"
    );
    let _ = fs::remove_dir_all(&root);
}

// --- Production resilience: `setup` never aborts the whole run on one harness ---
//
// Real user machines are not fresh temp dirs: a same-name Antigravity
// plugin imported outside UZE, a drifted symlink, or a shim conflict must
// surface as a per-harness warning, not as a fatal `uze: ...` that aborts
// the entire `setup` and leaves other harnesses half-configured.
// These tests replicate those production anomalies deterministically
// without a real `agy` binary, via minimal fake integrations.

struct HealthySymlinkIntegration {
    root: PathBuf,
}

impl IntegrationPort for HealthySymlinkIntegration {
    fn id(&self) -> &'static str {
        "healthy-harness"
    }
    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }
    fn detect(&self) -> HarnessDetection {
        HarnessDetection {
            present: true,
            version: Some("9.9.9".to_owned()),
        }
    }
    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "healthy test does not use exposure_plan".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }
    fn attach_receipt(&self, resource: &Resource) -> Result<Option<AttachmentReceipt>> {
        let path = self.root.join(resource.name());
        // A symbolic link, which Windows lets an ordinary account make only in developer mode.
        #[cfg(unix)]
        {
            let already_correct = fs::read_link(&path)
                .map(|target| target == resource.capability.path)
                .unwrap_or(false);
            if !already_correct {
                if path.symlink_metadata().is_ok() {
                    fs::remove_file(&path).map_err(UzeError::write(&path))?;
                }
                std::os::unix::fs::symlink(&resource.capability.path, &path).map_err(|source| {
                    UzeError::Write {
                        path: path.clone(),
                        source,
                    }
                })?;
            }
        }
        Ok(Some(AttachmentReceipt {
            package_id: resource.package_id.as_str().to_owned(),
            resource_identity: Some(resource.identity()),
            integration: self.id().to_owned(),
            artifact: ManagedArtifact::SymlinkReference {
                path,
                target: resource.capability.path.clone(),
            },
        }))
    }
}

struct ForeignFailingIntegration {
    root: PathBuf,
}

impl IntegrationPort for ForeignFailingIntegration {
    fn id(&self) -> &'static str {
        "antigravity"
    }
    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }
    fn detect(&self) -> HarnessDetection {
        HarnessDetection {
            present: true,
            version: Some("1.1.19".to_owned()),
        }
    }
    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "foreign test".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }
    fn attach_receipt(&self, resource: &Resource) -> Result<Option<AttachmentReceipt>> {
        // Only the default `uze` package is treated as foreign-occupied;
        // any other package should succeed so per-package resilience can be
        // observed (the same shape as the real Antigravity preflight which
        // only blocks the conflicting name).
        if resource.package_id.as_str().eq("uze") {
            return Ok(None);
        }
        let path = self.root.join(resource.name());
        // A symbolic link, which Windows lets an ordinary account make only in developer mode.
        #[cfg(unix)]
        {
            if path.symlink_metadata().is_ok() {
                fs::remove_file(&path).map_err(UzeError::write(&path))?;
            }
            std::os::unix::fs::symlink(&resource.capability.path, &path).map_err(|source| {
                UzeError::Write {
                    path: path.clone(),
                    source,
                }
            })?;
        }
        Ok(Some(AttachmentReceipt {
            package_id: resource.package_id.as_str().to_owned(),
            resource_identity: Some(resource.identity()),
            integration: self.id().to_owned(),
            artifact: ManagedArtifact::SymlinkReference {
                path,
                target: resource.capability.path.clone(),
            },
        }))
    }
    fn attach_package(
        &self,
        _package: &StoredPackage,
        _plan: &PackageExposurePlan,
    ) -> Result<Option<AttachmentReceipt>> {
        Ok(None)
    }
}

struct ShimConflictingIntegration {}

impl IntegrationPort for ShimConflictingIntegration {
    fn id(&self) -> &'static str {
        "shim-test"
    }
    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }
    fn detect(&self) -> HarnessDetection {
        HarnessDetection {
            present: true,
            version: Some("1.0.0".to_owned()),
        }
    }
    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "shim test".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }
    fn supports_runtime_integration(&self) -> bool {
        true
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["shim-test"]
    }
}

#[test]
fn runtime_shim_writes_no_shell_file() {
    let root = uze_testkit::temp::scratch("runtime-shim-shadowed");
    let home = UzeHome::at(root.join("uze-home"));
    let shims_dir = home.shims_dir();
    let real_bin_dir = root.join(".local/bin");
    fs::create_dir_all(&shims_dir).unwrap();
    fs::create_dir_all(&real_bin_dir).unwrap();
    let real_executable = real_bin_dir.join(uze_platform::executable::file_name("shim-test"));
    uze_testkit::process::install_executable(&real_executable, b"#!/bin/sh\nexit 0\n");

    let rc_file = root.join(".zshrc");
    let rc_content = format!("export PATH=\"{}:$PATH\"\n", real_bin_dir.display());
    fs::write(&rc_file, &rc_content).unwrap();
    let path = std::env::join_paths([real_bin_dir.as_path(), shims_dir.as_path()]).unwrap();
    let mut environment = uze_testkit::env::scope();
    environment
        .home(&root)
        .set("SHELL", "/bin/zsh")
        .set("PATH", path);

    let app = UzeApplication::new(home, Vec::new());
    let setup = app
        .ensure_runtime_shim(&ShimConflictingIntegration {}, None)
        .unwrap()
        .expect("runtime-enabled integration creates a shim");
    assert!(
        setup.shim_path.exists(),
        "the shim is created for the workspace"
    );
    assert_eq!(
        fs::read_to_string(&rc_file).unwrap(),
        rc_content,
        "the operator's shell file is exactly as it was"
    );
}

#[test]
fn setup_continues_when_one_harness_has_foreign_state_and_other_succeeds() {
    let root = uze_testkit::temp::scratch("setup-resilience-foreign-one-harness");
    let home = UzeHome::at(&root);
    let healthy_root = root.join("healthy");
    let foreign_root = root.join("foreign");
    fs::create_dir_all(&healthy_root).unwrap();
    fs::create_dir_all(&foreign_root).unwrap();

    let app = UzeApplication::new(
        home.clone(),
        vec![
            Box::new(HealthySymlinkIntegration { root: healthy_root }),
            Box::new(ForeignFailingIntegration { root: foreign_root }),
        ],
    );
    // Seed store with the default `uze` package (the one Antigravity
    // would see as foreign) plus one additional fixture package.
    app.ensure_default_plugins().unwrap();
    app.plugins()
        .add(
            uze_core::PackageSource::local(fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();

    // Mock the real binaries for shim resolution: create fake executables
    // for both harnesses so `ensure_runtime_shim` for the shim-less ones
    // just returns Ok(None) instead of being the reason for a warning.
    let fake_bin = root.join("bin");
    fs::create_dir_all(&fake_bin).unwrap();

    let results = app.setup(None).unwrap();
    assert_eq!(results.len(), 2, "both harnesses must be reported");

    let healthy = results
        .iter()
        .find(|r| r.integration == "healthy-harness")
        .expect("healthy harness missing");
    let foreign = results
        .iter()
        .find(|r| r.integration == "antigravity")
        .expect("foreign harness missing");

    assert!(healthy.configured, "healthy harness stays configured");
    assert!(
        healthy.attach_error.is_none(),
        "healthy harness must have no attach_error, got {:?}",
        healthy.attach_error
    );
    assert!(
        foreign.configured,
        "externally present harness stays configured"
    );
    assert!(
        foreign.attach_error.is_none(),
        "external native delivery is a successful no-op: {:?}",
        foreign.attach_error
    );

    // Healthy harness actually attached at least one package; foreign's
    // failure for the `uze` package does not erase that.
    let healthy_receipts = state::receipts(&home, None)
        .unwrap()
        .into_iter()
        .filter(|r| r.integration == "healthy-harness")
        .count();
    assert!(
        healthy_receipts >= 1,
        "healthy harness must have recorded receipts despite sibling failure"
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn attach_stored_packages_to_is_per_package_resilient() {
    let root = uze_testkit::temp::scratch("attach-per-package-resilience");
    let home = UzeHome::at(&root);
    let foreign_root = root.join("foreign2");
    fs::create_dir_all(&foreign_root).unwrap();

    let app = UzeApplication::new(
        home.clone(),
        vec![Box::new(ForeignFailingIntegration { root: foreign_root })],
    );
    // Two packages: default `uze` is externally available and the
    // canonical skill fixture still attaches.
    app.ensure_default_plugins().unwrap();
    app.plugins()
        .add(
            uze_core::PackageSource::local(fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();

    let foreign: &dyn IntegrationPort = app.integrations[0].as_ref();
    let result = app.attach_stored_packages_to(foreign);
    assert!(result.is_ok(), "external native delivery is not an error");

    // But the non-conflicting package must still have been attempted and
    // recorded — per-package resilience, not abort-on-first.
    let receipts = state::receipts(&home, None).unwrap();
    let has_fixture_receipt = receipts.iter().any(|r| {
        r.integration == "antigravity"
            && r.package_id == "uze-agent-skill-conformance@local"
            && r.resource_identity.is_some()
    });
    assert!(
        has_fixture_receipt,
        "fixture package must have been attached despite `uze` package failing: {receipts:?}"
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn setup_is_idempotent_with_foreign_state_present() {
    let root = uze_testkit::temp::scratch("setup-idempotent-foreign");
    let home = UzeHome::at(&root);
    let foreign_root = root.join("foreign3");
    fs::create_dir_all(&foreign_root).unwrap();

    let app = UzeApplication::new(
        home,
        vec![Box::new(ForeignFailingIntegration { root: foreign_root })],
    );
    app.ensure_default_plugins().unwrap();

    let first = app.setup(None).unwrap();
    let foreign_first = first
        .iter()
        .find(|r| r.integration == "antigravity")
        .unwrap()
        .attach_error
        .clone();
    assert!(foreign_first.is_none());

    let second = app.setup(None).unwrap();
    let foreign_second = second
        .iter()
        .find(|r| r.integration == "antigravity")
        .unwrap()
        .attach_error
        .clone();
    assert_eq!(
        foreign_first, foreign_second,
        "repeated setup must keep the external native no-op silent"
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
// A symbolic link, which Windows lets an ordinary account make only in developer mode.
#[cfg(unix)]
fn shim_failure_is_reported_but_does_not_abort_setup() {
    let root = uze_testkit::temp::scratch("setup-shim-resilience");
    let home = UzeHome::at(&root);
    let shim_root = root.join("shim-data");
    fs::create_dir_all(&shim_root).unwrap();

    // Pre-create a conflicting regular file where the shim symlink would go,
    // so `refresh_shim_symlink` returns `ManagedEntryConflict`.
    let shims_dir = home.shims_dir();
    fs::create_dir_all(&shims_dir).unwrap();
    let shim_path = shims_dir.join("shim-test");
    fs::write(&shim_path, "foreign file, not a symlink").unwrap();

    // Provide a fake real executable so resolution succeeds up to the
    // symlink step — a temp dir on PATH containing `shim-test`.
    let fake_bin = root.join("fake-bin");
    fs::create_dir_all(&fake_bin).unwrap();
    let fake_exe = fake_bin.join("shim-test");
    uze_testkit::process::install_executable(&fake_exe, b"#!/bin/sh\necho 1.0.0\n");
    let mut env_scope = uze_testkit::env::scope();
    env_scope.set(
        "PATH",
        format!(
            "{}:{}",
            fake_bin.display(),
            std::env::var_os("PATH")
                .unwrap_or_default()
                .to_string_lossy()
        ),
    );

    let app = UzeApplication::new(home, vec![Box::new(ShimConflictingIntegration {})]);

    let results = app.setup(None).unwrap();
    let shim_result = results
        .iter()
        .find(|r| r.integration == "shim-test")
        .expect("shim harness missing");
    assert!(shim_result.configured);
    assert!(
        shim_result.shim_error.is_some(),
        "shim conflict must be surfaced as shim_error, not fatal"
    );
    assert!(
        shim_result.attach_error.is_none(),
        "attach itself should not have failed"
    );

    let _ = fs::remove_dir_all(root);
}

// `HarnessContextSupport::declared` is the Harnesses screen's whole answer
// for the portable resources, so it must be derivable from the
// integration's declarations alone — no project, no cwd — and must apply
// the same mechanism precedence `AgentContextStatus` applies per project.

struct DeclaringIntegration {
    context_delivery: ContextDelivery,
    skills: ProjectResourceRoute,
    agents: ProjectResourceRoute,
    projects_at_runtime: bool,
    agents_shortfall: Option<uze_core::integration::SetupShortfall>,
}

impl IntegrationPort for DeclaringIntegration {
    fn id(&self) -> &'static str {
        "declaring"
    }

    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }

    fn detect(&self) -> HarnessDetection {
        HarnessDetection {
            present: true,
            version: None,
        }
    }

    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "test does not attach".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }

    fn context_delivery(&self) -> ContextDelivery {
        self.context_delivery
    }

    fn project_resource_route(&self, resource: AgentsDirectoryResource) -> ProjectResourceRoute {
        match resource {
            AgentsDirectoryResource::Skills => self.skills,
            AgentsDirectoryResource::Agents => self.agents,
        }
    }

    fn runtime_projects_project_context(&self) -> bool {
        self.projects_at_runtime
    }

    fn project_resource_shortfall(
        &self,
        resource: AgentsDirectoryResource,
    ) -> Option<uze_core::integration::SetupShortfall> {
        (resource == AgentsDirectoryResource::Agents)
            .then(|| self.agents_shortfall.clone())
            .flatten()
    }
}

#[test]
fn a_harness_reading_the_project_itself_declares_native_context_support() {
    let integration = DeclaringIntegration {
        context_delivery: ContextDelivery::Native { files: &[] },
        skills: ProjectResourceRoute::Native,
        agents: ProjectResourceRoute::Native,
        projects_at_runtime: false,
        agents_shortfall: None,
    };
    let support = HarnessContextSupport::declared(&integration, true, true);
    assert_eq!(support.instructions, ContextMechanism::Native);
    assert_eq!(support.project_skills, ContextMechanism::Native);
    assert_eq!(support.project_agents, ContextMechanism::Native);
}

#[test]
fn a_runtime_projection_carries_the_agents_directory_and_never_agents_md() {
    let integration = DeclaringIntegration {
        context_delivery: ContextDelivery::Bridge {
            file_name: "BRIDGE.md",
        },
        skills: ProjectResourceRoute::RuntimeProjection,
        agents: ProjectResourceRoute::RuntimeProjection,
        projects_at_runtime: true,
        agents_shortfall: None,
    };
    let support = HarnessContextSupport::declared(&integration, true, true);
    assert_eq!(support.instructions, ContextMechanism::Native);
    assert_eq!(support.project_skills, ContextMechanism::RuntimeShim);
    assert_eq!(support.project_agents, ContextMechanism::RuntimeShim);
}

#[test]
fn a_shadowed_shim_is_reported_for_what_only_the_projection_carries() {
    let integration = DeclaringIntegration {
        context_delivery: ContextDelivery::Bridge {
            file_name: "BRIDGE.md",
        },
        skills: ProjectResourceRoute::RuntimeProjection,
        agents: ProjectResourceRoute::RuntimeProjection,
        projects_at_runtime: true,
        agents_shortfall: None,
    };
    let support = HarnessContextSupport::declared(&integration, false, true);
    // `AGENTS.md` is read by the harness itself, shim or not.
    assert_eq!(support.instructions, ContextMechanism::Native);
    assert_eq!(support.project_skills, ContextMechanism::ShimMissing);
    assert_eq!(support.project_agents, ContextMechanism::ShimMissing);
}

#[test]
fn a_harness_once_bridged_reads_agents_md_itself_without_a_projection() {
    let integration = DeclaringIntegration {
        context_delivery: ContextDelivery::Bridge {
            file_name: "BRIDGE.md",
        },
        skills: ProjectResourceRoute::RuntimeProjection,
        agents: ProjectResourceRoute::Unsupported,
        projects_at_runtime: false,
        agents_shortfall: None,
    };
    let support = HarnessContextSupport::declared(&integration, true, true);
    assert_eq!(support.instructions, ContextMechanism::Native);
    assert_eq!(support.project_skills, ContextMechanism::Unsupported);
    assert_eq!(support.project_agents, ContextMechanism::Unsupported);
}

#[test]
fn a_harness_declaring_no_delivery_is_unsupported_regardless_of_the_shim() {
    let integration = DeclaringIntegration {
        context_delivery: ContextDelivery::None,
        skills: ProjectResourceRoute::RuntimeProjection,
        agents: ProjectResourceRoute::Unsupported,
        projects_at_runtime: false,
        agents_shortfall: None,
    };
    let support = HarnessContextSupport::declared(&integration, true, true);
    assert_eq!(support.instructions, ContextMechanism::Unsupported);
    assert_eq!(support.project_skills, ContextMechanism::Unsupported);
    assert_eq!(support.project_agents, ContextMechanism::Unsupported);
}

#[test]
fn each_kind_of_the_agents_directory_is_answered_apart() {
    let integration = DeclaringIntegration {
        context_delivery: ContextDelivery::Native { files: &[] },
        skills: ProjectResourceRoute::Native,
        agents: ProjectResourceRoute::RuntimeProjection,
        projects_at_runtime: true,
        agents_shortfall: None,
    };
    let support = HarnessContextSupport::declared(&integration, true, true);
    assert_eq!(support.project_skills, ContextMechanism::Native);
    assert_eq!(support.project_agents, ContextMechanism::RuntimeShim);

    let integration = DeclaringIntegration {
        agents: ProjectResourceRoute::Unsupported,
        projects_at_runtime: false,
        ..integration
    };
    let support = HarnessContextSupport::declared(&integration, true, true);
    assert_eq!(support.project_skills, ContextMechanism::Native);
    assert_eq!(support.project_agents, ContextMechanism::Unsupported);
}

#[test]
fn agents_setup_delivers_are_reported_by_what_stands_in_their_way() {
    let delivered = DeclaringIntegration {
        context_delivery: ContextDelivery::Native { files: &[] },
        skills: ProjectResourceRoute::Native,
        agents: ProjectResourceRoute::SetupDelivered,
        projects_at_runtime: false,
        agents_shortfall: None,
    };
    let support = HarnessContextSupport::declared(&delivered, true, true);
    assert_eq!(support.project_skills, ContextMechanism::Native);
    assert_eq!(support.project_agents, ContextMechanism::SetupDelivered);

    let not_yet = DeclaringIntegration {
        agents_shortfall: Some(uze_core::integration::SetupShortfall::Missing),
        ..delivered
    };
    let support = HarnessContextSupport::declared(&not_yet, true, true);
    assert_eq!(support.project_agents, ContextMechanism::SetupMissing);

    let blocked = DeclaringIntegration {
        agents_shortfall: Some(uze_core::integration::SetupShortfall::Blocked(
            "plugins/uze/index.ts".into(),
        )),
        ..not_yet
    };
    let support = HarnessContextSupport::declared(&blocked, false, false);
    assert_eq!(
        support.project_agents,
        ContextMechanism::Blocked,
        "a delivery setup makes does not wait on the runtime shim"
    );
}

/// A harness detected below the version its integration needs, whose every
/// delivery is refused.
struct FlooredRefusingIntegration;

impl IntegrationPort for FlooredRefusingIntegration {
    fn id(&self) -> &'static str {
        "floored"
    }
    fn display_name(&self) -> &'static str {
        "Floored"
    }
    fn minimum_version(&self) -> Option<&'static str> {
        Some("2.0.0")
    }
    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }
    fn detect(&self) -> HarnessDetection {
        HarnessDetection {
            present: true,
            version: Some("1.0.0".to_owned()),
        }
    }
    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "floored test".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }
    fn attach_receipt(&self, _resource: &Resource) -> Result<Option<AttachmentReceipt>> {
        Err(UzeError::HarnessCommand(
            "the harness refused it".to_owned(),
        ))
    }
}

#[test]
fn a_delivery_refused_below_the_floor_names_the_version_needed() {
    let root = uze_testkit::temp::scratch("delivery-below-floor");
    let app = UzeApplication::new(
        UzeHome::at(&root),
        vec![Box::new(FlooredRefusingIntegration)],
    );
    app.ensure_default_plugins().unwrap();

    let error = app
        .setup(None)
        .unwrap()
        .into_iter()
        .find(|result| result.integration == "floored")
        .unwrap()
        .attach_error
        .expect("every delivery to this harness is refused");

    assert!(error.contains("the harness refused it"), "{error}");
    assert!(
        error.contains("Floored 1.0.0 is older than 2.0.0"),
        "the refusal must name the version needed: {error}"
    );
    fs::remove_dir_all(&root).ok();
}

#[test]
fn building_the_application_leaves_a_record_where_the_floor_release_reads_it() {
    let root = uze_testkit::temp::scratch("app-no-carry");
    let home = UzeHome::at(root.join("uze"));
    fs::create_dir_all(home.state_dir()).unwrap();
    fs::write(home.retired_launches_path(), "{}").unwrap();

    let _app = UzeApplication::new(home.clone(), Vec::new());

    assert!(home.retired_launches_path().is_file());
}

/// Narrowed to one harness, an inspection carries that harness's delivery
/// and no other's; each capability is named as a person knows it, with
/// its text to read.
#[test]
fn an_inspection_narrowed_to_one_harness_shows_only_its_delivery() {
    let root = uze_testkit::temp::scratch("inspect-on");
    let app = UzeApplication::new(
        UzeHome::at(&root),
        vec![Box::new(SymlinkIntegration), Box::new(NamedIntegration)],
    );
    app.plugins()
        .add(
            uze_core::PackageSource::local(fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();
    let id = "uze-agent-skill-conformance";
    assert_eq!(
        app.plugins().inspect_on(id, None).unwrap().deliveries.len(),
        2
    );
    let narrowed = app.plugins().inspect_on(id, Some("n")).unwrap();
    let harnesses: Vec<&str> = narrowed
        .deliveries
        .iter()
        .map(|delivery| delivery.integration.as_str())
        .collect();
    assert_eq!(harnesses, ["named"]);
    assert!(app.plugins().inspect_on(id, Some("nothing")).is_err());

    let capability = &narrowed.capabilities[0];
    assert_eq!(capability.name, "uze-e2e", "the skill's own directory");
    assert!(
        capability.preview.path.contains("SKILL.md"),
        "{:?}",
        capability.preview
    );
    assert_eq!(
        capability.preview.text,
        fs::read_to_string(fixture().join("skills/uze-e2e/SKILL.md")).unwrap()
    );
    fs::remove_dir_all(root).unwrap();
}

/// A detected harness that takes every delivery.
struct Accepting;

impl IntegrationPort for Accepting {
    fn id(&self) -> &'static str {
        "accepting"
    }

    fn capabilities(&self) -> HarnessCapabilities {
        HarnessCapabilities::default()
    }

    fn detect(&self) -> HarnessDetection {
        HarnessDetection {
            present: true,
            version: None,
        }
    }

    fn exposure_plan(&self, _resource: &Resource) -> ExposurePlan {
        ExposurePlan {
            route: CompatibilityRoute::Adaptable,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "test does not attach".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }

    fn attach_receipt(&self, _resource: &Resource) -> Result<Option<AttachmentReceipt>> {
        Ok(None)
    }
}

/// An install one harness refused while another took it stays installed,
/// and the report names the harness it did not reach.
#[test]
fn an_install_names_the_harness_it_did_not_reach() {
    let root = uze_testkit::temp::scratch("add-undelivered");
    let app = UzeApplication::new(
        UzeHome::at(&root),
        vec![
            Box::new(Accepting),
            Box::new(DeliveryRefusedOnce {
                refuse_next: Arc::new(std::sync::atomic::AtomicBool::new(true)),
            }),
        ],
    );
    let report = app
        .plugins()
        .add(
            uze_core::PackageSource::local(fixture()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();
    let undelivered: Vec<&HarnessDeliveryReport> = report.undelivered().collect();
    assert_eq!(undelivered.len(), 1, "{:?}", report.deliveries);
    assert_eq!(undelivered[0].integration, "refusing-delivery");
    assert_eq!(
        app.plugins().list().unwrap().len(),
        1,
        "it stayed installed"
    );
    fs::remove_dir_all(root).unwrap();
}

/// A plugin installed from a Git repository carries the commit it was
/// installed at; one installed from a directory carries none.
#[test]
fn a_plugin_from_git_carries_its_commit() {
    let repository = uze_testkit::git::Repository::new("plugin-from-git");
    uze_testkit::fixtures::copy_tree(&fixture(), repository.root());
    repository.git(&["add", "-A"]);
    repository.git(&["commit", "--quiet", "-m", "plugin"]);
    let head = repository.head();
    let root = uze_testkit::temp::scratch("plugin-from-git-home");
    let app = UzeApplication::new(UzeHome::at(&root), Vec::new());
    app.plugins()
        .add(
            uze_core::PackageSource::git(repository.root().display().to_string()),
            &uze_core::trust::AlwaysTrust,
        )
        .unwrap();
    let listed = app.plugins().list().unwrap();
    assert_eq!(listed[0].commit.as_deref(), Some(head.as_str()));
    fs::remove_dir_all(root).unwrap();
}

/// Installed means in the Store under the default's own id: another
/// package already there does not make a refused default count as
/// installed, and a default already there is not installed again.
#[test]
fn a_default_plugin_is_installed_once_and_only_counted_when_it_is() {
    let root = uze_testkit::temp::scratch("bootstrap-counted");
    let calls = Arc::new(AtomicUsize::new(0));
    let refuse_at = Arc::new(AtomicUsize::new(usize::MAX));
    let app = UzeApplication::new(
        UzeHome::at(&root),
        vec![Box::new(PreparationRefusedOnce {
            calls: calls.clone(),
            refuse_at: refuse_at.clone(),
        })],
    );
    install_conformance_fixture(&app, "alpha");
    refuse_at.store(calls.load(Ordering::SeqCst), Ordering::SeqCst);
    let id = bootstrap::DEFAULT_PLUGIN_IDS[0];
    assert!(
        !app.ensure_default_plugin_installed(id).unwrap(),
        "refused, and the other package does not stand in for it"
    );

    refuse_at.store(usize::MAX, Ordering::SeqCst);
    assert!(app.ensure_default_plugin_installed(id).unwrap());
    assert!(
        !app.ensure_default_plugin_installed(id).unwrap(),
        "already there, so not installed again"
    );
    fs::remove_dir_all(root).unwrap();
}

/// A settled machine's bootstrap writes nothing, not even the mutation
/// lock's holder, and still prepares a harness detected since.
#[test]
fn a_settled_bootstrap_takes_no_lock_and_still_prepares_harnesses() {
    let root = uze_testkit::temp::scratch("bootstrap-settled");
    let home = UzeHome::at(&root);
    let calls = Arc::new(AtomicUsize::new(0));
    let app = UzeApplication::new(
        home.clone(),
        vec![Box::new(PreparationRefusedOnce {
            calls: calls.clone(),
            refuse_at: Arc::new(AtomicUsize::new(usize::MAX)),
        })],
    );
    assert!(app.ensure_default_plugins().unwrap());
    let _ = fs::remove_file(home.mutation_lock_path());
    let prepared = calls.load(Ordering::SeqCst);

    assert!(!app.ensure_default_plugins().unwrap());
    assert!(
        !home.mutation_lock_path().exists(),
        "a warm bootstrap took the lock"
    );
    assert!(
        calls.load(Ordering::SeqCst) > prepared,
        "the detected harness was prepared"
    );
    fs::remove_dir_all(root).unwrap();
}

/// A bundled plugin is compared with this binary's own snapshot, so the
/// comparison is dated now.
#[test]
fn a_bundled_plugins_freshness_is_established_now() {
    let root = uze_testkit::temp::scratch("bundled-freshness");
    let app = UzeApplication::new(UzeHome::at(&root), Vec::new());
    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    app.ensure_default_plugins().unwrap();
    let listed = app.plugins().list().unwrap();
    let established = listed[0].freshness.established_at_unix.expect("compared");
    assert!(
        established >= before && established <= before + 3600,
        "{established} against {before}"
    );
    fs::remove_dir_all(root).unwrap();
}
