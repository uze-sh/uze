//! What a harness is handed of a plugin that brings it nothing to read: the
//! plugin is stored and never delivered, what an earlier release delivered
//! of it is taken back off through its receipts and only through them, and
//! one that brings skills, or the harness's own envelope, is delivered.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use uze_application::{UzeApplication, application::AddPluginReport};
use uze_core::{
    PackageSource, Result, UzeHome,
    capability::Resource,
    exposure::{ExposureMechanism, ExposurePlan, ManagedArtifact, PackageExposurePlan},
    integration::{AttachmentReceipt, HarnessDetection, IntegrationPort},
    router::{CompatibilityRoute, HarnessCapabilities},
    state,
    store::StoredPackage,
    trust::AlwaysTrust,
};
use uze_testkit::temp::TempDir;

/// A harness that would take any package as a plugin it generates, as one
/// real harness does: a file per package, counted.
struct EveryPackageAPlugin {
    root: PathBuf,
    attached: Arc<AtomicUsize>,
}

impl EveryPackageAPlugin {
    fn plugin_file(&self, package: &StoredPackage) -> PathBuf {
        self.root
            .join(format!("{}.plugin", package.id.plugin_name()))
    }

    fn receipt(&self, package: &StoredPackage) -> AttachmentReceipt {
        AttachmentReceipt {
            package_id: package.id.as_str().to_owned(),
            resource_identity: None,
            integration: self.id().to_owned(),
            artifact: ManagedArtifact::GeneratedFile {
                path: self.plugin_file(package),
                content: format!("plugin {}", package.id.as_str()),
            },
        }
    }
}

impl IntegrationPort for EveryPackageAPlugin {
    fn id(&self) -> &'static str {
        "every-package"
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
            route: CompatibilityRoute::Unsupported,
            mechanism: ExposureMechanism::Unsupported {
                rationale: "delivered in the plugin".to_owned(),
            },
            evidence: "test".to_owned(),
        }
    }
    fn package_exposure_plan(
        &self,
        package: &StoredPackage,
        resources: &[&Resource],
    ) -> Option<PackageExposurePlan> {
        // A package that brings this harness's own envelope (here, a
        // marker file) is that plugin; any other is one it would generate.
        let envelope = match package.root.join("harness-envelope").exists() {
            true => uze_core::exposure::PackageEnvelope::Own,
            false => uze_core::exposure::PackageEnvelope::Generated,
        };
        Some(PackageExposurePlan {
            package_id: package.id.clone(),
            route: CompatibilityRoute::Native,
            envelope,
            provided_resource_identities: resources.iter().map(|r| r.identity()).collect(),
            evidence: "a plugin".to_owned(),
        })
    }
    fn attach_package(
        &self,
        package: &StoredPackage,
        _plan: &PackageExposurePlan,
    ) -> Result<Option<AttachmentReceipt>> {
        self.attached.fetch_add(1, Ordering::SeqCst);
        let receipt = self.receipt(package);
        receipt.artifact.attach_standard()?;
        Ok(Some(receipt))
    }
}

struct World {
    _scratch: TempDir,
    home: UzeHome,
    harness_root: PathBuf,
    attached: Arc<AtomicUsize>,
    app: UzeApplication,
}

fn world(label: &str) -> World {
    let scratch = TempDir::new(label);
    let home = UzeHome::at(scratch.join("home"));
    let harness_root = scratch.join("harness");
    fs::create_dir_all(&harness_root).unwrap();
    let attached = Arc::new(AtomicUsize::new(0));
    let app = UzeApplication::new(
        home.clone(),
        vec![Box::new(EveryPackageAPlugin {
            root: harness_root.clone(),
            attached: attached.clone(),
        })],
    );
    World {
        _scratch: scratch,
        home,
        harness_root,
        attached,
        app,
    }
}

impl World {
    /// The plugin an earlier release generated of `plugin`, with its
    /// receipt.
    fn deliver_as_an_earlier_release(&self, plugin: &str) {
        let harness = EveryPackageAPlugin {
            root: self.harness_root.clone(),
            attached: Arc::default(),
        };
        let receipt = harness.receipt(&self.stored(plugin).expect("it is installed"));
        receipt.artifact.attach_standard().unwrap();
        state::record_receipt(&self.home, receipt).unwrap();
    }

    fn install(&self, source: &Path) -> AddPluginReport {
        self.app
            .plugins()
            .add(PackageSource::local(source), &AlwaysTrust)
            .expect("the plugin installs")
    }

    fn stored(&self, name: &str) -> Option<StoredPackage> {
        uze_core::UzeStore::new(self.home.clone())
            .packages()
            .unwrap()
            .into_iter()
            .find(|package| package.id.plugin_name() == name)
    }

    fn receipts(&self) -> Vec<AttachmentReceipt> {
        state::receipts(&self.home, None).unwrap()
    }

    fn harness_files(&self) -> Vec<PathBuf> {
        fs::read_dir(&self.harness_root)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect()
    }
}

/// A plugin carrying nothing a harness reads: a manifest and the
/// `extensions/` an earlier release's packages held.
fn nothing_for_a_harness(world: &World) -> PathBuf {
    let source = world._scratch.join("carried");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("plugin.json"), r#"{"name":"carried"}"#).unwrap();
    with_an_extension(&source);
    source
}

fn with_an_extension(plugin: &Path) {
    uze_testkit::fixtures::copy_tree(
        &uze_testkit::fixtures::extension("gsd-band"),
        &plugin.join("extensions/gsd-band"),
    );
}

#[test]
fn a_plugin_with_nothing_for_a_harness_is_stored_and_reaches_none() {
    let world = world("nothing-to-deliver");

    let report = world.install(&nothing_for_a_harness(&world));

    assert!(world.stored("carried").is_some());
    assert!(report.deliveries.is_empty(), "{:?}", report.deliveries);
    assert_eq!(world.attached.load(Ordering::SeqCst), 0);
    assert!(world.receipts().is_empty(), "{:?}", world.receipts());
}

/// One an earlier release delivered as a plugin it generated is taken back
/// off, whichever lifecycle operation reaches it first.
#[test]
fn what_an_earlier_release_delivered_of_one_is_taken_off() {
    type Operation = fn(&World, &Path);
    let operations: [(&str, Operation); 3] = [
        ("install", |world, source| {
            world.install(source);
        }),
        ("update", |world, _| {
            let plugins = world.app.plugins();
            plugins.update("carried", &AlwaysTrust).unwrap();
        }),
        ("remove", |world, _| {
            world.app.plugins().remove("carried").unwrap();
        }),
    ];
    for (name, operation) in operations {
        let world = world(&format!("nothing-to-deliver-{name}"));
        let source = nothing_for_a_harness(&world);
        world.install(&source);
        world.deliver_as_an_earlier_release("carried");
        assert_eq!(world.harness_files().len(), 1, "{name}");

        operation(&world, &source);

        assert!(world.receipts().is_empty(), "{name}");
        assert!(world.harness_files().is_empty(), "{name}");
        assert_eq!(world.attached.load(Ordering::SeqCst), 0, "{name}");
    }
}

#[test]
fn what_someone_edited_since_stays_with_its_receipt() {
    let world = world("nothing-to-deliver-edited");
    let source = nothing_for_a_harness(&world);
    world.install(&source);
    world.deliver_as_an_earlier_release("carried");
    let edited = world.harness_files().remove(0);
    fs::write(&edited, "edited by someone").unwrap();

    world.install(&source);

    assert_eq!(world.receipts().len(), 1);
    assert_eq!(fs::read_to_string(&edited).unwrap(), "edited by someone");
}

#[test]
fn a_plugin_with_skills_is_delivered_though_it_carries_an_extension() {
    let world = world("skills-and-extension");
    let source = world._scratch.join("both");
    uze_testkit::fixtures::copy_tree(&uze_testkit::fixtures::canonical("skill-plugin"), &source);
    with_an_extension(&source);

    let report = world.install(&source);

    assert_eq!(report.deliveries.len(), 1);
    assert_eq!(world.attached.load(Ordering::SeqCst), 1);
    assert_eq!(world.receipts().len(), 1);
}

/// A plugin of the harness's own envelope is that harness's plugin though
/// it carries nothing UZE reads: what it holds is the harness's to know.
#[test]
fn a_plugin_of_its_own_envelope_is_delivered_with_nothing_uze_reads() {
    let world = world("own-envelope");
    let source = nothing_for_a_harness(&world);
    fs::write(source.join("harness-envelope"), "").unwrap();

    world.install(&source);

    assert_eq!(world.attached.load(Ordering::SeqCst), 1);
    assert_eq!(world.harness_files().len(), 1);
}
