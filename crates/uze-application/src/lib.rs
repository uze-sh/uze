//! Package-centric product operations over UZE Core and peer integrations.

#![forbid(unsafe_code)]

pub mod application;
pub mod bootstrap;

pub use application::UzeApplication;
pub use application::services::{
    ActionEntry, AgentIdentity, AgentPlacement, AgentView, BareLaunch, Carry, CheckedOverride,
    CheckoutOwner, CheckoutView, CheckoutsView, CommandsAwaitingApproval, DeclarationApplied,
    DeclarationChoices, DeclarationEntry, DeclarationView, DeclaredDirectory, DeliveryOutcome,
    DeliveryPolicyView, DeliveryReport, DirectorySpace, DiskView, Evaluation, HomeTier, JoinedWork,
    NamedTask, OverrideCatalog, OverrideFlag, OverrideKind, OverrideMark, OverrideValue, Placement,
    PlacementKind, PreservedWork, ProjectArtifacts, ProjectSpace, PullReport, Reconciliation,
    ReleasedTask, RequestQuestion, ShownCommand, SpaceMemory, SpaceOverview, SpacePlugin,
    SpacePlugins, SplitWork, StandingOverrides, SubagentCheckout, TargetSyncReport, UpstreamSync,
    WorkStateView, WorkspaceEntry, project_artifacts, skill_invocation,
};

/// Types the read models above are made of. Presentation consumes these
/// through this crate rather than reaching into the domain for them: a
/// status that carries an `AttachmentState` has to name that type, and
/// making the caller find it elsewhere is what put `uze_core::` in the
/// TUI's imports.
pub use uze_core::{
    Result, UzeError, UzeHome,
    anchor::anchor_root_or_self,
    capability::CapabilityKind,
    hosts::HostEntry,
    integration::{AttachmentState, HarnessDetection, PublicationStatus, RulesRoute, WithheldPath},
    naming::{
        FixedResolution, NameCollisionAuthority, NameCollisionRequest, NameCollisionResolution,
        NoNameCollisionAuthority,
    },
    router::{CompatibilityRoute, HarnessCapabilities},
    store::{parse_plugin_marketplace_spec, typed_name},
    trust::{
        AlwaysTrust, CodeIdentity, ExecutableCapability, ExecutionKind, NoTrustAuthority,
        SourceOrigin, TrustAuthority, TrustOutcome, TrustRequest,
    },
};

/// A declared extension as the workspace hosts it: who it is, what it
/// compiled to, and what was wrong with it when it did not.
pub use application::{
    Asker, AutoUpdateOutcome, CheckedExtension, Consented, ExtensionCheckout, ExtensionCondition,
    ExtensionConsent, ExtensionCost, ExtensionLoad, ExtensionOverlay, ExtensionPlace,
    ExtensionReport, ExtensionRun, ExtensionRunner, ExtensionStanding, ExtensionState,
    ExtensionSummary, FIXTURE_LIMIT, InstalledExtension, MEMORY_TARGET, MeasuredCost,
    MeasuredCosts, NEEDS_A_CHECKOUT, NotACheckout, P95_TARGET, PreferenceRow, ProgramPin,
    RunOutcome, SiteRefused, SourceData, Switched, WATCH_DEPTH, WATCH_ENTRIES, bytes_text,
    confinement, enabled_per_project, extension_stamp, grant_meaning, needs_a_checkout,
    paths_digest, secrets_kept_in,
};
pub use uze_contract::{CompiledExtension, Identity as ExtensionIdentity, Slot as ExtensionSlot};
pub use uze_core::capability::extension::Diagnostic as ExtensionDiagnostic;
/// Where the cursor is in an extension's file, for an editor.
pub use uze_core::capability::extension::locate as extension_locate;
/// An extension as its manifest describes it, and one place it takes.
pub use uze_core::capability::extension::{ListedSurface, Listing as ExtensionListing};
pub use uze_core::manifest::BUILT_IN_MARKETPLACE;
/// The extensions a project recommends.
pub use uze_workspace::declaration::Recommended as RecommendedExtensions;

/// The shell a project's plain setup and gate lines run in, which
/// `uze shell -c` is.
pub use uze_core::portable_shell;
/// A setup or gate command as a declaration edit carries it: a line, or a
/// spelling per platform.
pub use uze_core::shell::ShellCommand;

/// The vocabulary for declaring support for what an earlier release left,
/// and this crate's entries: the one door to it from `src/`.
pub use application::earlier;

/// An adaptive theme selection, and the observation it is decided by.
pub use uze_core::appearance::{ADAPTIVE, Background};

/// How text somebody else wrote reaches a terminal: inert.
pub use uze_core::authored::{inert, inert_line, is_terminal_control};

/// The authoring surface's check report: vocabulary a read model is made
/// of, so the CLI answers the same thing a `check` verb asks.
pub use uze_core::authoring::{ScaffoldCapabilities, ValidationReport};

/// Which manifest a package-level delivery handed the harness, as the
/// install report names it.
pub use uze_core::exposure::PackageEnvelope;

/// Paths as the platform compares them: what a root shown or compared in
/// the TUI must agree with, since the domain hands it roots this way.
/// What the machine Overview shows: the read model `src/` draws, so it
/// never names `uze_core`.
pub mod machine_overview {
    pub use uze_core::inventory::{
        HarnessReport, Location, MachineOverview, Origin, OverviewResource, ResourceKind,
        SessionCounts, Status,
    };
    pub use uze_core::usage::{COUNTED, Uses};
}
pub use uze_core::path;

/// The one writer for anything UZE owns. The binary writes its own update
/// ledger, and doing that with a second atomic-rename of its own is how
/// two conventions for one thing start.
pub use uze_core::persistence::{FileLock, write_atomic, write_atomic_preserving};

/// What one `setup` did to a harness, as `SetupResult` reports it.
pub use uze_core::provisioning::{
    ProcessOutput, ProcessResult, ProcessRunner, ProcessSpec, ProvisionAction, ProvisionStatus,
    ProvisioningResult, SystemProcessRunner, run_provisioning,
};

/// What a blocked removal or update carries, so a surface can say which
/// receipt stood in the way.
pub use uze_core::reconciliation::ReconciliationReport;

pub use uze_workspace::{
    checkout::SETUP_AWAITS_APPROVAL,
    client_layout::{
        ClientLayout, FirstStepsLayout, ManagementLayout, SidebarLayout, WorkspaceLayout,
    },
    conversation::Claim,
    declaration::{ActionState, DeclarationKey, DeclarationProblem, DeclaredValue, Edit},
    notifications::{Chime, WrittenChime},
    overrides::record::RecentEntry as RecentOverride,
    overrides::{Unterminated as OverrideLineOpen, Verdict as OverrideVerdict},
    project_labels::{ProjectLabels, directory_name},
    prompt_history::{PromptAge, PromptClock, PromptEntry, PromptOrigin},
    reports::Cursor as AgentReportCursor,
    reports::Report as AgentReport,
    review::{
        Comment as ReviewComment, CommentStatus as ReviewCommentStatus, ReviewRecord,
        Row as ReviewRow, RowKind as ReviewRowKind,
    },
    worktree::{CompletionBehavior, PolicyStep, isolated_checkout},
};

/// The repository a directory's tasks hang off, resolved lexically.
///
/// Every slot of a repository answers with that repository's primary
/// checkout, so two agents of one project are one answer rather than two;
/// anything else answers itself. Lexical on purpose — this is the key a
/// caller reserves *before* paying for the real read, and the real read is
/// what asking Git would be. Coarse (two subdirectories of one primary
/// answer separately), never wrong.
pub fn slot_key(cwd: &std::path::Path) -> std::path::PathBuf {
    isolated_checkout(cwd)
        .map(|checkout| checkout.primary.to_path_buf())
        .unwrap_or_else(|| cwd.to_path_buf())
}

/// The isolated checkout a directory lies in, by its own directory, or
/// `None` in the operator's own tree. Lexical, like [`slot_key`].
pub fn isolated_checkout_root(cwd: &std::path::Path) -> Option<std::path::PathBuf> {
    isolated_checkout(cwd).map(|checkout| checkout.directory())
}

/// Whether a directory is one of the isolated checkouts UZE places agents
/// in, rather than the operator's own tree.
///
/// The distinction the workspace draws an agent's caption by: work in a
/// slot is contained, work outside one is on the operator's own branch and
/// is the thing they have to know about.
pub fn is_isolated_checkout(cwd: &std::path::Path) -> bool {
    isolated_checkout(cwd).is_some()
}

/// Why Git may not be run under `path` on the workspace's behalf, or
/// `None` when it may.
///
/// Only an isolated checkout is ever refused: one whose `.git` no longer
/// names the project's repository, which is how whoever works in it would
/// have the workspace — a process outside their sandbox — run a program
/// their own repository configures. One with no `.git` at all is not
/// refused: Git walks up from it to the project's own repository.
pub fn unanchored_checkout(path: &std::path::Path) -> Option<String> {
    uze_workspace::checkout::guard(path).err()
}

/// The project a directory belongs to.
///
/// A slot is never a project of its own. It is a checkout of the project,
/// so it carries the project's own anchor files, and asking the workspace
/// resolver alone answers the slot itself — a second project over one
/// repository, rooted inside `.worktrees`. An agent's checkout belongs to
/// the project its repository is.
pub fn project_root_of(cwd: &std::path::Path) -> std::path::PathBuf {
    anchor_root_or_self(&slot_key(cwd))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    fn slot() -> PathBuf {
        Path::new("work")
            .join("acme")
            .join(uze_workspace::worktree::WORKTREES_DIRECTORY)
            .join("a1")
    }

    /// A directory inside a slot is in an isolated checkout, whose own
    /// directory is the slot's; the operator's own tree is in none.
    #[test]
    fn a_slot_is_an_isolated_checkout_and_the_primary_is_not() {
        let inside = slot().join("src");
        assert!(super::is_isolated_checkout(&inside));
        assert_eq!(super::isolated_checkout_root(&inside), Some(slot()));
        let own = Path::new("work").join("acme").join("src");
        assert!(!super::is_isolated_checkout(&own));
        assert_eq!(super::isolated_checkout_root(&own), None);
    }

    /// Only a slot whose `.git` names something other than the project's
    /// repository is refused, and the refusal says why; the operator's own
    /// tree and a slot with no `.git` are not.
    #[test]
    fn a_slot_whose_git_names_another_repository_is_refused() {
        let root = uze_testkit::temp::scratch("unanchored-checkout");
        let slot = root.join(slot());
        std::fs::create_dir_all(&slot).unwrap();
        assert_eq!(super::unanchored_checkout(&slot), None, "no .git at all");
        assert_eq!(super::unanchored_checkout(&root), None, "not a slot");

        let elsewhere = root.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::write(
            slot.join(".git"),
            format!("gitdir: {}\n", elsewhere.display()),
        )
        .unwrap();
        let refused = super::unanchored_checkout(&slot).expect("refused");
        assert!(!refused.trim().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
