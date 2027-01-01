//! Package reports: updates, listings, inspections, deliveries, installs.

use crate::*;

/// The one word each freshness state reads as, everywhere.
///
/// "not checked" is spelled out rather than left blank: a listing that says
/// nothing about a plugin reads as a plugin with nothing to say, which is
/// exactly the collapse this replaces — `update_available: None` drew the
/// same as "current".
pub(crate) fn freshness_label(freshness: &uze_application::application::Freshness) -> String {
    use uze_application::application::FreshnessState;
    match &freshness.state {
        FreshnessState::UpToDate => "up to date".to_owned(),
        FreshnessState::Behind { commits: None } => "behind".to_owned(),
        FreshnessState::Behind {
            commits: Some(commits),
        } => format!("{commits} behind"),
        FreshnessState::Linked { checkout } => format!("linked to {}", checkout.display()),
        FreshnessState::Unpinned => "unpinned".to_owned(),
        FreshnessState::NotChecked => "not checked".to_owned(),
    }
}

/// An update as a line per plugin that moved or could not, with the ones
/// already current counted rather than listed.
pub(crate) fn render_update_summary(report: &uze_application::application::UpdateReport) -> String {
    use progress::Change;
    use uze_application::application::{UpdateOutcome, UpdateScope};
    let mut lines = String::new();
    let mut moved = Vec::new();
    for outcome in &report.outcomes {
        match outcome {
            UpdateOutcome::Moved {
                plugin,
                revision,
                deliveries,
            } => {
                moved.push(plugin.as_str());
                lines.push_str(&progress::change(
                    Change::Updated,
                    plugin,
                    Some(short_commit(revision)),
                ));
                lines.push_str(&delivery_issues(deliveries).0);
            }
            UpdateOutcome::FollowedLink {
                plugin,
                linked_source: checkout,
                deliveries,
            } => {
                moved.push(plugin.as_str());
                let detail = format!(
                    "updated from the linked working tree at {}",
                    checkout.display()
                );
                lines.push_str(&progress::change(Change::Updated, plugin, Some(&detail)));
                lines.push_str(&delivery_issues(deliveries).0);
            }
            // What a current plugin lacks on a harness is not news: its
            // install said so, and `uze status -m` still does.
            UpdateOutcome::AlreadyCurrent { .. } => {}
            UpdateOutcome::Held { plugin, reason } => {
                lines.push_str(&progress::change(Change::Attention, plugin, Some(reason)));
            }
            UpdateOutcome::Blocked { plugin, reason } => {
                lines.push_str(&progress::change(
                    Change::Failed,
                    plugin,
                    Some(&format!("blocked: {reason}")),
                ));
            }
        }
    }
    lines.push_str(&render_rule_copies(&report.rules, Declaration::Kept));
    let outcome = if report.outcomes.is_empty() {
        match report.scope {
            UpdateScope::Project => "this project declares no plugins".to_owned(),
            UpdateScope::Dots => "this dots declares no plugins".to_owned(),
            UpdateScope::Machine => "no plugins installed on this machine".to_owned(),
        }
    } else if moved.is_empty() {
        let considered = report.outcomes.iter().map(UpdateOutcome::plugin);
        format!(
            "{} up to date {}",
            progress::success_icon(),
            progress::label(format!(
                "· {}",
                counted_by_kind(considered, &report.extensions)
            ))
        )
    } else {
        format!(
            "{} updated",
            counted_by_kind(moved.into_iter(), &report.extensions)
        )
    };
    progress::change_report("update", &lines, &outcome)
}

/// `names` counted as plugins, or as extensions where `extensions` says
/// they carry only that.
fn counted_by_kind<'a>(names: impl Iterator<Item = &'a str>, extensions: &[String]) -> String {
    let (extensions, plugins): (Vec<&str>, Vec<&str>) =
        names.partition(|name| extensions.iter().any(|extension| extension == name));
    progress::count_packages(plugins.len(), extensions.len())
}

/// The noun one package is reported under.
fn kind_noun(kind: uze_application::application::PackageKind) -> &'static str {
    match kind {
        uze_application::application::PackageKind::Plugin => "plugin",
        uze_application::application::PackageKind::Extension => "extension",
    }
}

/// What `uze update` moved, and what it deliberately did not.
///
/// A plugin already at its ref's head is said out loud rather than left
/// out: "nothing moved" and "this plugin was not considered" are different
/// answers, and a report that shows only what changed cannot tell them
/// apart.
pub(crate) fn render_update_report(report: &uze_application::application::UpdateReport) -> String {
    use uze_application::application::{UpdateOutcome, UpdateScope};
    let (scope, nothing_considered) = match report.scope {
        UpdateScope::Project => (
            "What this project declares",
            "This project declares no plugins",
        ),
        UpdateScope::Dots => ("What this dots declares", "This dots declares no plugins"),
        UpdateScope::Machine => (
            "Packages on this machine",
            "No packages installed on this machine",
        ),
    };
    let title = progress::report_title("Update", Some(scope));
    if report.outcomes.is_empty() {
        return format!("{title}\n  {nothing_considered}\n");
    }
    let rows = report
        .outcomes
        .iter()
        .map(|outcome| match outcome {
            UpdateOutcome::Moved {
                plugin, revision, ..
            } => vec![
                progress::title(plugin),
                progress::label(format!("moved to {}", abbreviated(revision, 12))),
            ],
            UpdateOutcome::FollowedLink {
                plugin,
                linked_source: checkout,
                ..
            } => vec![
                progress::title(plugin),
                progress::label(format!(
                    "updated from the linked working tree at {}",
                    checkout.display()
                )),
            ],
            UpdateOutcome::AlreadyCurrent { plugin, .. } => {
                vec![progress::title(plugin), progress::label("already current")]
            }
            UpdateOutcome::Held { plugin, reason } => {
                vec![progress::title(plugin), progress::label(reason)]
            }
            UpdateOutcome::Blocked { plugin, reason } => vec![
                progress::title(plugin),
                progress::warning_text(format!("blocked — {reason}")),
            ],
        })
        .collect();
    let mut text = format!("{title}\n{}\n", progress::aligned_rows(rows));
    let delivered: Vec<_> = report
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            UpdateOutcome::Moved {
                plugin, deliveries, ..
            }
            | UpdateOutcome::FollowedLink {
                plugin, deliveries, ..
            }
            | UpdateOutcome::AlreadyCurrent { plugin, deliveries }
                if !deliveries.is_empty() =>
            {
                Some((plugin, deliveries))
            }
            _ => None,
        })
        .collect();
    if !delivered.is_empty() {
        text.push_str(&format!("\n{}", progress::report_section("Delivery")));
        for (plugin, deliveries) in delivered {
            text.push_str(&format!("  {}\n", progress::title(plugin)));
            text.push_str(&render_deliveries(deliveries, false, "    "));
        }
    }
    if !report.rules.is_empty() {
        text.push_str(&format!("\n{}", progress::report_section("Rules")));
        text.push_str(&render_rule_copies(&report.rules, Declaration::Kept));
    }
    text
}

pub(crate) fn render_plugin_list(
    plugins: &[uze_application::application::PluginSummary],
) -> String {
    if plugins.is_empty() {
        return "no plugins installed on this machine\n".to_owned();
    }
    let rows = plugins
        .iter()
        .map(|plugin| {
            let state = match &plugin.freshness.state {
                uze_application::application::FreshnessState::UpToDate => format!(
                    "{} {}",
                    progress::success_icon(),
                    progress::label("up to date")
                ),
                uze_application::application::FreshnessState::Linked { checkout } => format!(
                    "{} {}",
                    progress::accent("linked"),
                    progress::label(progress::path(checkout))
                ),
                uze_application::application::FreshnessState::Behind { .. } => format!(
                    "{} {}",
                    progress::warning_icon(),
                    progress::label(freshness_label(&plugin.freshness))
                ),
                _ => progress::label(freshness_label(&plugin.freshness)),
            };
            let delivery = if plugin.undelivered.is_empty() {
                String::new()
            } else {
                progress::warning_text("partially delivered")
            };
            vec![
                progress::title(&plugin.id),
                progress::label(format!(
                    "{} {}",
                    plugin.capability_count,
                    plural(plugin.capability_count, "capability", "capabilities")
                )),
                state,
                delivery,
            ]
        })
        .collect();
    let mut text = format!("{}\n", progress::aligned_rows(rows));
    let undelivered = render_undelivered(plugins);
    if !undelivered.is_empty() {
        text.push('\n');
        text.push_str(&undelivered);
    }
    text
}

/// Each package the listing calls partially delivered, with the harness it
/// did not reach and why — a word in a table row names the state, and
/// this is what a person acts on.
pub(crate) fn render_undelivered(
    plugins: &[uze_application::application::PluginSummary],
) -> String {
    let mut text = String::new();
    for plugin in plugins {
        for harness in &plugin.undelivered {
            text.push_str(&format!(
                "  {} {} not delivered to {}: {}\n",
                progress::warning_icon(),
                progress::title(&plugin.active_name),
                harness.display_name,
                harness.error
            ));
        }
    }
    text
}

pub(crate) fn render_inspection(report: &PluginInspection, verbose: bool) -> String {
    use uze_application::CompatibilityRoute;
    let source = if report.plugin.source.starts_with('/') {
        progress::path(Path::new(&report.plugin.source))
    } else {
        report.plugin.source.clone()
    };
    let mut text = progress::report_title(&report.plugin.id, Some(&source));
    text.push('\n');
    // Narrowed to one agent, each capability gets a row of its own and
    // says the name a session there sees it under. Across agents there is
    // a row per agent and a column per capability kind: the agents are as
    // many as are installed, the kinds are five.
    match report.deliveries.as_slice() {
        [only] => text.push_str(&progress::aligned_rows(capability_rows(report, only))),
        deliveries => {
            text.push_str(&progress::aligned_rows_wrapped(
                capability_names(report, deliveries),
                progress::terminal_width(),
            ));
            text.push_str("\n\n");
            text.push_str(&progress::aligned_rows(harness_rows(report, deliveries)));
        }
    }
    let mut notes = String::new();
    for delivery in &report.deliveries {
        for capability in &report.capabilities {
            let Some(one) = delivered(delivery, capability) else {
                continue;
            };
            let lost = match (&one.blocked, one.route) {
                (Some(reason), _) => Some(format!("blocked: {reason}")),
                (None, CompatibilityRoute::Native) => None,
                (None, route) => Some(format!(
                    "{}: {}",
                    route_word(route),
                    leading_sentence(&one.evidence)
                )),
            };
            if let Some(lost) = lost {
                notes.push_str(&progress::change(
                    progress::Change::Attention,
                    &delivery.display_name,
                    Some(&format!(
                        "{} {} {lost}",
                        capability_word(capability.kind),
                        capability.name
                    )),
                ));
            }
        }
    }
    text.push_str("\n\n");
    for delivery in &report.deliveries {
        for withheld in &delivery.withheld {
            notes.push_str(&progress::change(
                progress::Change::Attention,
                &delivery.display_name,
                Some(&format!(
                    "{} not delivered: {}",
                    withheld.path, withheld.reason
                )),
            ));
        }
    }
    text.push_str(&notes);
    if !report.plugin.undelivered.is_empty() {
        text.push_str(&render_undelivered(std::slice::from_ref(&report.plugin)));
    }
    let state = &report.managed_state;
    let wrong = state.missing + state.drifted + state.conflicts + state.blocked;
    if wrong == 0 {
        text.push_str(&format!(
            "{} {} in place, none drifted\n",
            progress::success_icon(),
            plural(state.matched, "1 file", &format!("{} files", state.matched))
        ));
    } else {
        text.push_str(&format!(
            "{} {} missing, {} drifted, {} in conflict, {} blocked\n",
            progress::error_icon(),
            state.missing,
            state.drifted,
            state.conflicts,
            state.blocked
        ));
    }
    if let Some(error) = &state.ledger_error {
        text.push_str(&format!(
            "{} ledger blocked: {error}\n",
            progress::error_icon()
        ));
    }
    if verbose {
        for delivery in &report.deliveries {
            text.push_str(&render_effective_delivery(delivery, verbose));
        }
    }
    text.push_str(&super::status::render_requirement_gaps(
        std::slice::from_ref(&report.plugin),
    ));
    text.push_str(&super::status::render_held_back(&report.held_back));
    let scope = if report.extensions_project.is_some() {
        super::extensions::StandingScope::Here
    } else {
        super::extensions::StandingScope::Machine
    };
    let extensions = super::extensions::render_extension_standings(&report.extensions, scope);
    if !extensions.is_empty() {
        text.push('\n');
        text.push_str(&extensions);
    }
    text
}

/// How far one capability reaches one harness, ordered so the worst of a
/// kind is the one its cell shows.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Reach {
    Delivered,
    Adapted,
    Unsupported,
    Blocked,
}

impl Reach {
    fn of(delivered: Option<&uze_application::application::CapabilityDelivery>) -> Self {
        use uze_application::CompatibilityRoute;
        match delivered {
            None => Reach::Unsupported,
            Some(one) if one.blocked.is_some() => Reach::Blocked,
            Some(one) => match one.route {
                CompatibilityRoute::Native => Reach::Delivered,
                CompatibilityRoute::Adaptable | CompatibilityRoute::Degraded => Reach::Adapted,
                CompatibilityRoute::Unsupported => Reach::Unsupported,
            },
        }
    }

    fn mark(self) -> String {
        match self {
            Reach::Delivered => progress::success_icon(),
            Reach::Adapted => {
                progress::warning_text(progress::glyph(uze_theme::Symbol::MarkAdapted))
            }
            Reach::Unsupported => {
                progress::label(progress::glyph(uze_theme::Symbol::MarkUnsupported))
            }
            Reach::Blocked => progress::error_icon(),
        }
    }
}

fn delivered<'a>(
    delivery: &'a uze_application::application::HarnessDelivery,
    capability: &uze_application::application::PluginCapability,
) -> Option<&'a uze_application::application::CapabilityDelivery> {
    delivery
        .capabilities
        .iter()
        .find(|delivered| delivered.identity == capability.identity)
}

fn route_label(route: &uze_application::application::DeliveryRoute) -> String {
    progress::label(match route {
        uze_application::application::DeliveryRoute::Package { .. } => "package",
        uze_application::application::DeliveryRoute::CapabilityByCapability { .. } => "per item",
    })
}

/// One harness's inspection: a row per capability, its mark and the name a
/// session there sees it under, closed by the route the package takes.
fn capability_rows(
    report: &PluginInspection,
    delivery: &uze_application::application::HarnessDelivery,
) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = report
        .capabilities
        .iter()
        .map(|capability| {
            let one = delivered(delivery, capability);
            let seen_as = one
                .map(|one| {
                    format!(
                        " {}",
                        one.exposed_name.as_deref().unwrap_or(one.identity.as_str())
                    )
                })
                .unwrap_or_default();
            vec![
                format!(
                    "{} {}",
                    progress::label(capability_word(capability.kind)),
                    capability.name
                ),
                Reach::of(one).mark() + &seen_as,
            ]
        })
        .collect();
    rows.push(vec![
        progress::label("delivery"),
        route_label(&delivery.route),
    ]);
    rows
}

/// The plugin's capabilities named once, a line per kind, so the matrix
/// below can count them. The kind is padded to the widest harness name, so
/// the names start in the matrix's own second column.
fn capability_names(
    report: &PluginInspection,
    deliveries: &[uze_application::application::HarnessDelivery],
) -> Vec<Vec<String>> {
    let lead = deliveries
        .iter()
        .map(|delivery| progress::width(&delivery.display_name))
        .max()
        .unwrap_or_default();
    capability_kinds(report)
        .into_iter()
        .map(|kind| {
            let names: Vec<&str> = report
                .capabilities
                .iter()
                .filter(|capability| capability.kind == kind)
                .map(|capability| capability.name.as_str())
                .collect();
            let word = capability_word(kind);
            vec![progress::label(format!("{word:<lead$}")), names.join(", ")]
        })
        .collect()
}

fn capability_kinds(
    report: &PluginInspection,
) -> std::collections::BTreeSet<uze_application::CapabilityKind> {
    report
        .capabilities
        .iter()
        .map(|capability| capability.kind)
        .collect()
}

/// A row per harness: the route the package takes, then for each kind how
/// many of its capabilities arrive whole, marked by the worst of them.
fn harness_rows(
    report: &PluginInspection,
    deliveries: &[uze_application::application::HarnessDelivery],
) -> Vec<Vec<String>> {
    let kinds = capability_kinds(report);
    let mut header = vec![String::new(), progress::label("delivery")];
    header.extend(
        kinds
            .iter()
            .map(|kind| progress::label(capability_word(*kind))),
    );
    let mut rows = vec![header];
    for delivery in deliveries {
        let mut row = vec![
            progress::title(&delivery.display_name),
            route_label(&delivery.route),
        ];
        for kind in &kinds {
            let reaches: Vec<Reach> = report
                .capabilities
                .iter()
                .filter(|capability| capability.kind == *kind)
                .map(|capability| Reach::of(delivered(delivery, capability)))
                .collect();
            let whole = reaches
                .iter()
                .filter(|reach| **reach == Reach::Delivered)
                .count();
            let worst = reaches.iter().copied().max().unwrap_or(Reach::Delivered);
            row.push(if worst == Reach::Delivered {
                format!("{} {whole}", worst.mark())
            } else {
                format!("{} {whole}/{}", worst.mark(), reaches.len())
            });
        }
        rows.push(row);
    }
    rows
}

/// A capability kind as one short word: the matrix row names it beside
/// the capability's own name.
pub(crate) fn capability_word(kind: uze_application::CapabilityKind) -> &'static str {
    use uze_application::CapabilityKind;
    match kind {
        CapabilityKind::AgentSkill => "skill",
        CapabilityKind::Mcp => "mcp",
        CapabilityKind::Agent => "agent",
        CapabilityKind::Hook => "hook",
    }
}

/// One harness's effective view: the route the install report would name,
/// then every capability with the name a session sees it under, its route
/// and where it lands, and what a capability short of native loses.
pub(crate) fn render_effective_delivery(
    delivery: &uze_application::application::HarnessDelivery,
    verbose: bool,
) -> String {
    use uze_application::CompatibilityRoute;
    let mut out = String::new();
    let (headline, why) = describe_route(&delivery.route);
    let detected = if delivery.detected {
        String::new()
    } else {
        format!("  {}", progress::label("(not detected)"))
    };
    out.push_str(&format!(
        "\n{}  {headline}{detected}\n",
        progress::title(&delivery.display_name)
    ));
    out.push_str(&format!("  {}\n", progress::label(format!("why: {why}"))));
    for capability in &delivery.capabilities {
        let kind = capability_word(capability.kind);
        let name = capability
            .exposed_name
            .as_deref()
            .unwrap_or(capability.identity.as_str());
        if let Some(reason) = &capability.blocked {
            out.push_str(&format!(
                "  {kind:<10}  {name}  {}\n",
                progress::warning_text(format!("blocked — {reason}"))
            ));
            continue;
        }
        let route = route_word(capability.route);
        let route = if capability.route == CompatibilityRoute::Native {
            progress::success_text(route)
        } else {
            progress::warning_text(route)
        };
        let carrier = if capability.provided_by_package {
            " in the package"
        } else {
            ""
        };
        let location = capability
            .location
            .as_ref()
            .map(|location| format!("  {}", progress::label(location.display().to_string())))
            .unwrap_or_default();
        out.push_str(&format!(
            "  {kind:<10}  {name}  {route}{carrier}{location}\n"
        ));
        if capability.route != CompatibilityRoute::Native || verbose {
            let evidence = if verbose {
                capability.evidence.as_str()
            } else {
                leading_sentence(&capability.evidence)
            };
            out.push_str(&format!("              {}\n", progress::label(evidence)));
        }
    }
    out
}

/// Compact per-harness report for an install/add: one line per harness with
/// its route and — when an attachment was recorded — where. Evidence
/// sentences and full attachment details are `--verbose`-only; `doctor`/
/// `uze inspect` states the same facts read-only. Harness rows carry the
/// human label (`app.integration_label`) — the report's own keys stay the
/// stable ids, which is what `--format json` emits.
/// A capability whose vendor-visible name is held by something UZE does not
/// own is warned about, never raised: the package is installed and its other
/// capabilities are delivered, which is the same shape a failed publication
/// already has (`PublicationOutcome::error`). Silence is what the naming
/// rule forbids — an explicit conflict the operator can act on is what it
/// asks for, and that is a sentence, not an exit code.
pub(crate) fn warn_blocked(report: &AddPluginReport, app: &UzeApplication) {
    for one in &report.blocked {
        progress::warn(&format!(
            "{}: {} was not delivered — {}",
            app.health().integration_label(&one.integration),
            one.capability,
            one.reason
        ));
    }
}

/// An add as a line per package and a closing count, the way a package
/// manager reports one: a harness is named only when it did not receive the
/// whole package. Everything else waits for `--verbose` and `uze inspect`.
pub(crate) fn render_add_summary(report: &AddPluginReport) -> String {
    use progress::Change;
    let commit = report.plugin.commit.as_deref().map(short_commit);
    let mut lines = progress::change(Change::Added, &report.plugin.id, commit);
    lines.push_str(&render_rule_copies(
        report.rules.as_slice(),
        Declaration::Kept,
    ));
    let (issues, _) = delivery_issues(&report.deliveries);
    if !issues.is_empty() {
        lines.push('\n');
        lines.push_str(&issues);
    }
    let noun = kind_noun(report.plugin.kind);
    let scope = if let Some(dots) = &report.dots {
        format!("1 {noun} added to the dots {dots}")
    } else if report.declared {
        format!("1 {noun} added to this project")
    } else {
        format!("1 {noun} installed on this machine only")
    };
    progress::change_report("add", &lines, &scope)
}

/// Whether the project still declares the plugin whose copies a report
/// names, which decides what a person can do about one left as it is.
#[derive(Clone, Copy)]
pub(crate) enum Declaration {
    Kept,
    Removed,
}

/// What puts a copy that differs back to what the plugin ships, when that is
/// what the person wants: nothing overwrites one.
pub(crate) const COPY_RESTORED: &str = "delete it and `uze install` writes it again";

/// What a lifecycle operation did to each plugin's rules in the checkout:
/// a line per copy written or removed, and one per copy it refused to touch
/// or did not recognise, with why. Paths are the checkout's, so a person
/// can open each one.
pub(crate) fn render_rule_copies(
    copies: &[uze_application::application::RuleCopies],
    declaration: Declaration,
) -> String {
    use progress::Change;
    use uze_application::application::{RULES_MANIFEST_FILE, RulesManifestChange};
    let mut lines = String::new();
    for plugin in copies {
        match &plugin.manifest {
            RulesManifestChange::Unchanged => {}
            RulesManifestChange::Registered => lines.push_str(&progress::change(
                Change::Updated,
                RULES_MANIFEST_FILE,
                Some(&format!("registers {}'s folder", plugin.plugin)),
            )),
            RulesManifestChange::Unregistered => lines.push_str(&progress::change(
                Change::Updated,
                RULES_MANIFEST_FILE,
                Some(&format!("no longer registers {}'s folder", plugin.plugin)),
            )),
            RulesManifestChange::Removed => lines.push_str(&progress::change(
                Change::Removed,
                RULES_MANIFEST_FILE,
                Some("nothing else was left in it"),
            )),
            RulesManifestChange::Unreadable(reason) => lines.push_str(&progress::change(
                Change::Attention,
                RULES_MANIFEST_FILE,
                Some(&format!(
                    "does not parse, so it was left as it is, and {}'s rules with it: {reason}",
                    plugin.plugin
                )),
            )),
        }
        for path in &plugin.written {
            lines.push_str(&progress::change(Change::Added, path, None));
        }
        for path in &plugin.removed {
            lines.push_str(&progress::change(Change::Removed, path, None));
        }
        for path in &plugin.drifted {
            lines.push_str(&progress::change(
                Change::Attention,
                path,
                Some(&format!(
                    "left as it is: differs from the installed {}; {}",
                    plugin.plugin,
                    match declaration {
                        Declaration::Kept => COPY_RESTORED,
                        Declaration::Removed => "delete it if you do not want it",
                    }
                )),
            ));
        }
        for path in &plugin.extra {
            lines.push_str(&progress::change(
                Change::Attention,
                path,
                Some(&format!(
                    "not a rule {} ships; left in place",
                    plugin.plugin
                )),
            ));
        }
        if let Some(reason) = &plugin.unverified {
            lines.push_str(&progress::change(
                Change::Attention,
                &plugin.plugin,
                Some(&match declaration {
                    Declaration::Kept => format!("rules not checked: {reason}"),
                    Declaration::Removed => format!(
                        "rules left as they are: {reason}; delete \
                         `.agents/rules/{}` if you do not want them",
                        plugin.plugin
                    ),
                }),
            ));
        }
    }
    lines
}

/// A commit as a person compares two of them.
pub(crate) fn short_commit(commit: &str) -> &str {
    abbreviated(commit, 7)
}

/// The first `length` digits of a hash, or the revision whole when it is
/// not one: a moved plugin's revision is its source when that changed — a
/// path or a URL — and a prefix of either names nothing.
fn abbreviated(revision: &str, length: usize) -> &str {
    if revision.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        &revision[..revision.len().min(length)]
    } else {
        revision
    }
}

/// Each harness that did not receive a package whole, one line per thing
/// it lacks, and how many harnesses the package reached out of those it
/// was delivered to.
pub(crate) fn delivery_issues(
    deliveries: &[uze_application::application::HarnessDeliveryReport],
) -> (String, String) {
    use progress::Change;
    use uze_application::application::HarnessDeliveryOutcome;
    let width = deliveries
        .iter()
        .map(|delivery| delivery.display_name.chars().count())
        .max()
        .unwrap_or_default();
    let mut lines = String::new();
    let mut reached = 0;
    for delivery in deliveries {
        let harness = format!("{:<width$}", delivery.display_name);
        match &delivery.outcome {
            HarnessDeliveryOutcome::Delivered {
                blocked,
                shortfalls,
                ..
            } => {
                reached += 1;
                for one in blocked {
                    lines.push_str(&progress::change(
                        Change::Attention,
                        &harness,
                        Some(&format!("{} not delivered: {}", one.capability, one.reason)),
                    ));
                }
                for one in shortfalls {
                    lines.push_str(&progress::change(
                        Change::Attention,
                        &harness,
                        Some(&format!(
                            "{} {}: {}",
                            one.capability,
                            route_word(one.route),
                            leading_sentence(&one.evidence)
                        )),
                    ));
                }
            }
            HarnessDeliveryOutcome::Failed { .. } => {
                lines.push_str(&progress::change(
                    Change::Failed,
                    &harness,
                    Some("not delivered"),
                ));
            }
        }
    }
    let harnesses = match (reached, deliveries.len()) {
        (_, 0) => "no harness detected".to_owned(),
        (1, 1) => "1 harness".to_owned(),
        (reached, total) if reached == total => format!("{total} harnesses"),
        (reached, total) => format!("{reached} of {total} harnesses"),
    };
    (lines, harnesses)
}

pub(crate) fn render_add_report(report: &AddPluginReport, verbose: bool) -> String {
    let mut out = format!("\n{}", progress::report_section("Delivery"));
    if report.deliveries.is_empty() {
        out.push_str(&format!(
            "  {}\n",
            progress::label("no harness detected; nothing was delivered")
        ));
    }
    out.push_str(&render_deliveries(&report.deliveries, verbose, "  "));
    out.push_str(&super::status::render_held_back(&report.held_back));
    out
}

/// Every harness a delivery reached or failed on: one header line each —
/// its route — with why that route and every artifact recorded under it.
/// Nothing is collapsed per harness: a package entry and the capabilities
/// delivered beside it are all listed, since a duplicate delivery is
/// exactly what a collapsed report used to hide.
pub(crate) fn render_deliveries(
    deliveries: &[uze_application::application::HarnessDeliveryReport],
    verbose: bool,
    indent: &str,
) -> String {
    use uze_application::application::HarnessDeliveryOutcome;
    let mut out = String::new();
    for delivery in deliveries {
        let harness = progress::title(&delivery.display_name);
        match &delivery.outcome {
            HarnessDeliveryOutcome::Delivered {
                route,
                attachments,
                blocked,
                shortfalls,
            } => {
                let (headline, why) = describe_route(route);
                out.push_str(&format!("{indent}{harness}  {headline}\n"));
                out.push_str(&format!(
                    "{indent}  {}\n",
                    progress::label(format!("why: {why}"))
                ));
                if verbose
                    && let uze_application::application::DeliveryRoute::Package { evidence, .. } =
                        route
                {
                    out.push_str(&format!("{indent}  {}\n", progress::label(evidence)));
                }
                for location in attachments {
                    out.push_str(&format!("{indent}  {}\n", location.display()));
                }
                for one in blocked {
                    out.push_str(&format!(
                        "{indent}  {}\n",
                        progress::warning_text(format!(
                            "{} not delivered — {}",
                            one.capability, one.reason
                        ))
                    ));
                }
                for one in shortfalls {
                    let evidence = if verbose {
                        one.evidence.as_str()
                    } else {
                        leading_sentence(&one.evidence)
                    };
                    out.push_str(&format!(
                        "{indent}  {}\n",
                        progress::warning_text(format!(
                            "{} {} — {evidence}",
                            one.capability,
                            route_word(one.route),
                        ))
                    ));
                }
            }
            HarnessDeliveryOutcome::Failed { error } => {
                out.push_str(&format!(
                    "{indent}{harness}  {}\n",
                    progress::error_text("failed")
                ));
                out.push_str(&format!("{indent}  {error}\n"));
                out.push_str(&format!(
                    "{indent}  {}\n",
                    progress::label("nothing was left attached to this harness")
                ));
            }
        }
    }
    out
}

/// A shortfall's evidence leads with what the capability lost; the rest
/// explains the mechanism and waits for `--verbose`.
pub(crate) fn leading_sentence(evidence: &str) -> &str {
    evidence
        .find(". ")
        .map_or(evidence, |end| &evidence[..=end])
}

/// How a capability's route reads beside it when it is less than native.
pub(crate) fn route_word(route: uze_application::CompatibilityRoute) -> &'static str {
    use uze_application::CompatibilityRoute;
    match route {
        CompatibilityRoute::Native => "native",
        CompatibilityRoute::Adaptable => "adapted",
        CompatibilityRoute::Degraded => "degraded",
        CompatibilityRoute::Unsupported => "unsupported",
    }
}

/// A route as its header reads, and the reason it was taken.
pub(crate) fn describe_route(
    route: &uze_application::application::DeliveryRoute,
) -> (String, String) {
    use uze_application::{PackageEnvelope, application::DeliveryRoute};
    match route {
        DeliveryRoute::Package {
            envelope, route, ..
        } => {
            let route = format!("{route:?}").to_lowercase();
            match envelope {
                PackageEnvelope::Own => (
                    format!("{route} package, its own manifest"),
                    "the plugin ships a manifest this harness reads".to_owned(),
                ),
                PackageEnvelope::Generated => (
                    format!("{route} package, generated manifest"),
                    "the plugin ships no manifest this harness reads, so UZE wrote one from \
                     its capabilities"
                        .to_owned(),
                ),
            }
        }
        DeliveryRoute::CapabilityByCapability { reason } => {
            ("capability by capability".to_owned(), reason.clone())
        }
    }
}

/// The ending an install that stayed installed on some harnesses and not
/// others deserves: the report is on screen, and the exit status says the
/// install did not do everything it was asked.
pub(crate) fn undelivered_failure<'a>(
    undelivered: impl Iterator<
        Item = (
            &'a str,
            &'a uze_application::application::HarnessDeliveryReport,
        ),
    >,
) -> Option<uze_application::UzeError> {
    let lines: Vec<String> = undelivered
        .map(|(package, delivery)| {
            format!(
                "  `{package}` to {}: {}",
                delivery.display_name,
                delivery.error().unwrap_or_default()
            )
        })
        .collect();
    (!lines.is_empty()).then(|| {
        uze_application::UzeError::DeliveryFailed(format!(
            "installed, but not delivered everywhere:\n{}\nonce the cause is fixed, `uze setup` \
             delivers them again; until then `uze status -m` lists each as partially delivered",
            lines.join("\n")
        ))
    })
}

pub(crate) fn render_remove(report: &RemovePluginReport) -> String {
    match report {
        RemovePluginReport::AlreadyAbsent { plugin } => progress::change_report(
            "remove",
            "",
            &format!("nothing to remove: no uze state remains for {plugin}"),
        ),
        RemovePluginReport::Removed {
            plugin,
            kind,
            unforgotten,
            ..
        } => {
            let mut text = progress::change_report(
                "remove",
                &progress::change(progress::Change::Removed, plugin, None),
                &format!("1 {} removed from this machine", kind_noun(*kind)),
            );
            if let Some(why) = unforgotten {
                text.push_str(&format!(
                    "{}\n",
                    progress::warning_text(format!(
                        "what its extensions were given or kept was not all forgotten: {why}"
                    ))
                ));
            }
            text
        }
        RemovePluginReport::Blocked { report, plan } => {
            let mut text = progress::report_title("Removal blocked", Some(&report.package_id));
            text.push_str(&format!(
                "{}\n\n",
                progress::warning_text(format!("Plan: {plan:?}"))
            ));
            text.push_str(&progress::report_section("Managed state"));
            text.push_str(&format!(
                "{}\n",
                render_managed_state(
                    &report
                        .receipts
                        .iter()
                        .map(|receipt| receipt.inspection.state)
                        .collect::<Vec<_>>(),
                )
            ));
            text
        }
    }
}

/// A project install as a line per plugin it placed, with the revision each
/// is at, and one it could not reach named with why — never merely absent,
/// since an environment missing a plugin that says nothing looks complete.
pub(crate) fn render_install(report: &uze_application::application::InstallReport) -> String {
    use uze_application::application::InstallReport;
    match report {
        InstallReport::NoChanges => progress::change_report(
            "install",
            "",
            &format!(
                "{} up to date {}",
                progress::success_icon(),
                progress::label("· `uze update` moves what is installed")
            ),
        ),
        InstallReport::NoProject => progress::change_report(
            "install",
            "",
            "no project here, so nothing was declared to install",
        ),
        InstallReport::Installed(done) => {
            let mut outcome = installed_outcome(done)
                .unwrap_or_else(|| format!("{} up to date", progress::success_icon()));
            if done.already_installed > 0 {
                outcome.push_str(&format!(
                    " {}",
                    progress::label(format!("· {} already here", done.already_installed))
                ));
            }
            progress::change_report("install", &installed_plugins(done), &outcome)
        }
    }
}

/// A line per plugin an install placed, skipped, or found held otherwise
/// than declared.
pub(crate) fn installed_plugins(done: &uze_application::application::InstalledProject) -> String {
    use progress::Change;
    use uze_application::application::InstalledProject;
    let InstalledProject {
        plugins,
        updated,
        revisions,
        skipped,
        held_differently,
        unread_files,
        reconciled,
        rules,
        ..
    } = done;
    let revision = |plugin: &String| revisions.get(plugin).map(|at| short_commit(at));
    let mut lines = String::new();
    for plugin in plugins {
        lines.push_str(&progress::change(Change::Added, plugin, revision(plugin)));
    }
    for plugin in updated {
        lines.push_str(&progress::change(Change::Updated, plugin, revision(plugin)));
    }
    for one in skipped {
        lines.push_str(&progress::change(
            Change::Attention,
            &one.plugin,
            Some(&one.reason),
        ));
    }
    for held in held_differently {
        lines.push_str(&progress::change(
            Change::Attention,
            &held.plugin,
            Some(&format!("{}; {}", held.summary(), held.action())),
        ));
    }
    lines.push_str(&render_rule_copies(rules, Declaration::Kept));
    if *reconciled {
        lines.push_str(&progress::change(
            Change::Updated,
            "AGENTS.md",
            Some("reconciled"),
        ));
    }
    for file in unread_files {
        lines.push_str(&progress::change(
            Change::Attention,
            file,
            Some(uze_application::application::UNREAD_FILE),
        ));
    }
    lines
}

/// How many plugins an install placed or brought up; nothing when none.
pub(crate) fn installed_outcome(
    done: &uze_application::application::InstalledProject,
) -> Option<String> {
    let outcome: Vec<String> = [(&done.plugins, "installed"), (&done.updated, "updated")]
        .into_iter()
        .filter(|(names, _)| !names.is_empty())
        .map(|(names, did)| {
            let names = names.iter().map(String::as_str);
            format!("{} {did}", counted_by_kind(names, &done.extensions))
        })
        .collect();
    (!outcome.is_empty()).then(|| outcome.join(", "))
}

#[cfg(test)]
mod tests {
    use uze_application::application::{UpdateOutcome, UpdateReport, UpdateScope};

    use super::*;

    fn moved_to(revision: &str) -> UpdateReport {
        UpdateReport {
            scope: UpdateScope::Project,
            outcomes: vec![UpdateOutcome::Moved {
                plugin: "lint".to_owned(),
                revision: revision.to_owned(),
                deliveries: Vec::new(),
            }],
            extensions: Vec::new(),
            rules: Vec::new(),
        }
    }

    #[test]
    fn a_hash_is_shortened_and_a_source_is_said_whole() {
        assert_eq!(short_commit("0123456789abcdef"), "0123456");
        assert_eq!(short_commit("/home/émilie/market"), "/home/émilie/market");
        assert_eq!(
            short_commit("https://example.com/m.git@0123456789"),
            "https://example.com/m.git@0123456789"
        );
    }

    /// What a person does about a copy left alone depends on whether the
    /// project still declares its plugin: an install writes one again only
    /// while it does.
    #[test]
    fn a_copy_left_alone_names_what_the_person_can_do_about_it() {
        let copies = [uze_application::application::RuleCopies {
            plugin: "lint@ai".to_owned(),
            drifted: vec![".agents/rules/lint@ai/ui.md".to_owned()],
            unverified: Some("the plugin is not installed on this machine".to_owned()),
            ..Default::default()
        }];
        let kept = progress::unpainted(&render_rule_copies(&copies, Declaration::Kept));
        assert!(
            kept.contains("delete it and `uze install` writes it again"),
            "{kept}"
        );
        assert!(kept.contains("rules not checked"), "{kept}");

        let removed = progress::unpainted(&render_rule_copies(&copies, Declaration::Removed));
        assert!(!removed.contains("uze install"), "{removed}");
        assert!(
            removed.contains("delete `.agents/rules/lint@ai`"),
            "{removed}"
        );
    }

    /// The command that moves a plugin is said once, by the row that needs
    /// it, and not again in the summary under it.
    #[test]
    fn an_install_names_what_moves_a_plugin_once() {
        use uze_application::application::{
            Difference, HeldDifferently, InstallReport, InstalledProject,
        };
        let report = InstallReport::Installed(Box::new(InstalledProject {
            plugins: Vec::new(),
            updated: Vec::new(),
            revisions: Default::default(),
            already_installed: 1,
            skipped: Vec::new(),
            held_differently: vec![HeldDifferently {
                plugin: "lint".to_owned(),
                marketplace: "ai".to_owned(),
                difference: Difference::Ref {
                    held: Some("v1".to_owned()),
                    declared: None,
                },
            }],
            unread_files: vec!["agents.lock".to_owned()],
            reconciled: false,
            undelivered: Vec::new(),
            rules: Vec::new(),
            extensions: Vec::new(),
        }));

        let text = progress::unpainted(&render_install(&report));

        assert_eq!(text.matches("uze update").count(), 1, "{text}");
        assert!(text.contains("1 already here"), "{text}");
        assert!(text.contains("no longer read"), "{text}");
        assert!(text.contains("`ref:`"), "{text}");
    }

    /// A package of extensions only is said to be one wherever a report
    /// names what it changed; the rest stay plugins.
    #[test]
    fn a_package_of_extensions_only_is_reported_as_an_extension() {
        use uze_application::application::{PackageKind, RemovePluginReport};
        let mut report = moved_to("0123456789abcdef");
        report.extensions = vec!["lint".to_owned()];
        assert!(
            progress::unpainted(&render_update_summary(&report)).contains("1 extension updated")
        );
        report.outcomes.push(UpdateOutcome::Moved {
            plugin: "git".to_owned(),
            revision: "fedcba9876543210".to_owned(),
            deliveries: Vec::new(),
        });
        assert!(
            progress::unpainted(&render_update_summary(&report))
                .contains("1 plugin and 1 extension updated")
        );

        let removed = |kind| RemovePluginReport::Removed {
            plugin: "focus@uze".to_owned(),
            kind,
            detached_receipts: Vec::new(),
            already_missing_receipts: Vec::new(),
            unforgotten: None,
        };
        assert!(
            progress::unpainted(&render_remove(&removed(PackageKind::Extension)))
                .contains("1 extension removed from this machine")
        );
        assert!(
            progress::unpainted(&render_remove(&removed(PackageKind::Plugin)))
                .contains("1 plugin removed from this machine")
        );
    }

    #[test]
    fn packages_are_counted_by_what_they_are() {
        assert_eq!(progress::count_packages(2, 0), "2 plugins");
        assert_eq!(progress::count_packages(0, 1), "1 extension");
        assert_eq!(progress::count_packages(1, 2), "1 plugin and 2 extensions");
        assert_eq!(progress::count_packages(0, 0), "0 plugins");
    }

    #[test]
    fn an_update_that_moved_a_plugin_to_a_non_ascii_path_reports_it() {
        let report = moved_to("/home/émilie/market");
        assert!(render_update_summary(&report).contains("/home/émilie/market"));
        assert!(render_update_report(&report).contains("/home/émilie/market"));
    }
}
