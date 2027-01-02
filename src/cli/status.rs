//! Machine and project reports: doctor, harnesses, status, context.

use crate::*;
use uze_application::application::{DeclaredPlugins, Difference, HeldDifferently};

pub(crate) fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 { one } else { many }.to_owned()
}

/// What `uze doctor` found wrong, in the order it prints them: failures
/// (`×`) first, then what only needs attention (`!`).
pub(crate) struct DoctorFindings {
    pub(crate) problems: Vec<String>,
    pub(crate) warnings: Vec<String>,
}

pub(crate) fn doctor_findings(report: &DoctorReport) -> DoctorFindings {
    use uze_application::application::StoreHealth;
    let mut problems = Vec::new();
    let mut warnings = Vec::new();
    match &report.store {
        StoreHealth::Ready => {}
        StoreHealth::Quarantined(entries) => {
            for entry in entries {
                warnings.push(format!("store  {entry}"));
            }
        }
        StoreHealth::Blocked(reason) => problems.push(format!("store  {reason}")),
    }
    for package in &report.deliveries {
        for harness in &package.harnesses {
            // A package entry that fails fails every capability it carries
            // for one reason: said once, naming them all.
            for group in harness
                .findings
                .chunk_by(|left, right| left.kind == right.kind && left.detail == right.detail)
            {
                let names: Vec<&str> = group
                    .iter()
                    .map(|finding| finding.capability.as_str())
                    .collect();
                // Held back is in place and waiting on the person, not
                // broken: a warning, worded as the wait it is.
                if group[0].kind == uze_application::application::DeliveryFindingKind::HeldBack {
                    warnings.push(format!(
                        "{}  {} of {} held back\n  {}",
                        harness.display_name,
                        names.join(", "),
                        package.plugin,
                        progress::label(&group[0].detail)
                    ));
                    continue;
                }
                let kind = format!("{:?}", group[0].kind).to_lowercase();
                problems.push(format!(
                    "{}  {} of {} {kind}\n  {}",
                    harness.display_name,
                    names.join(", "),
                    package.plugin,
                    progress::label(&group[0].detail)
                ));
            }
        }
    }
    for plugin in &report.plugins {
        for gap in &plugin.requirement_gaps {
            let finding = format!("{}  {}", plugin.id, requirement_gap_text(gap));
            if gap.denies_while_unmet.is_empty() {
                warnings.push(finding);
            } else {
                problems.push(finding);
            }
        }
        for harness in &plugin.undelivered {
            warnings.push(format!(
                "{}  {} not delivered: {}",
                harness.display_name, plugin.id, harness.error
            ));
        }
    }
    for attachment in &report.attachments {
        let state = &attachment.state;
        let wrong = [
            (state.missing, "missing"),
            (state.drifted, "drifted"),
            (state.conflicts, "in conflict"),
            (state.blocked, "blocked"),
        ];
        for (n, what) in wrong {
            if n > 0 {
                problems.push(format!(
                    "{}  {} {what}",
                    attachment.plugin,
                    plural(n, "1 file", &format!("{n} files"))
                ));
            }
        }
        for hook in &attachment.hooks {
            if let Some(loss) = &hook.weakened {
                warnings.push(format!(
                    "{}  hook {} weakened on {}: {loss}",
                    attachment.plugin,
                    hook.hook,
                    harness_label_of(report, &hook.harness)
                ));
            }
        }
    }
    for harness in &report.harnesses {
        if let uze_application::PublicationStatus::Unpublished(reason) = &harness.publication {
            warnings.push(format!(
                "{}  package view not published: {reason}",
                harness.display_name
            ));
        }
    }
    if !report.git_found {
        problems.push(format!(
            "git  not found; marketplaces and agent checkouts need it ({})",
            uze_platform::git::INSTALL_HINT
        ));
    }
    if report.ssh_missing {
        problems.push(
            "ssh  not found; a marketplace is reached over SSH and cannot be refreshed".to_owned(),
        );
    }
    for concern in &report.machine_concerns {
        warnings.push(format!("{}  {}", concern.subject, concern.detail));
    }
    // What the workspace measured is a claim about its session: over
    // D28's budget is worth a look, never a failure of this machine.
    for cost in report
        .extension_costs
        .iter()
        .flat_map(|costs| &costs.extensions)
    {
        for over in cost.over_target() {
            warnings.push(format!("{}  {over}", cost.identity.id));
        }
    }
    if let Some(refusal) = &report.shell_refusal {
        problems.push(format!(
            "shell  {refusal}; setup steps, gates and hooks need it"
        ));
    }
    for finding in report
        .health
        .iter()
        .filter(|finding| !finding.has_own_row())
    {
        let line = health_finding_line(finding);
        match finding.severity {
            uze_application::application::Severity::Problem => problems.push(line),
            uze_application::application::Severity::Warning => warnings.push(line),
        }
    }
    if let Some(error) = &report.ledger_error {
        problems.push(format!("ledger  {error}"));
    }
    if let Some(error) = &report.provisioning_state_error {
        problems.push(format!("setup records  {error}"));
    }
    DoctorFindings { problems, warnings }
}

/// One catalogue finding as `doctor` lists it: what it is about, what is
/// wrong, and what to run about it when something does.
pub(crate) fn health_finding_line(finding: &uze_application::application::HealthFinding) -> String {
    let mut line = format!("{}  {}", finding.about, finding.detail);
    if let Some(action) = finding.action() {
        line.push_str(&format!("\n  {}", progress::next_step(action)));
    }
    line
}

pub(crate) fn render_doctor(report: &DoctorReport) -> String {
    let findings = doctor_findings(report);
    let store = match &report.store {
        uze_application::application::StoreHealth::Ready => {
            format!("{} {}", progress::success_icon(), progress::label("ready"))
        }
        uze_application::application::StoreHealth::Quarantined(_) => format!(
            "{} {}",
            progress::warning_icon(),
            progress::label("ready, some records unreadable")
        ),
        uze_application::application::StoreHealth::Blocked(_) => {
            format!("{} {}", progress::error_icon(), progress::label("blocked"))
        }
    };
    // What an extension's program reaches here: confined, or the
    // operator's own reach, said before anything of it runs.
    let confinement = &report.program_confinement;
    let programs = if confinement.confined {
        format!(
            "{} {}",
            progress::success_icon(),
            progress::label(&confinement.summary)
        )
    } else {
        format!(
            "{} {}",
            progress::warning_icon(),
            progress::label(format!("run as you: {}", confinement.summary))
        )
    };
    let mut head = vec![vec![
        progress::label("home"),
        progress::path(&report.uze_home),
    ]];
    // The size `doctor --repair` last measured: plain `doctor` walks
    // nothing to answer it.
    if let Some(collection) = &report.collection {
        head.push(vec![
            progress::label("size"),
            uze::size::bytes_to_say(collection.total()),
        ]);
    }
    head.extend([
        vec![progress::label("store"), store],
        vec![progress::label("plugins"), report.plugins.len().to_string()],
        vec![progress::label("programs"), programs],
    ]);
    let mut text = progress::aligned_rows(head);
    text.push_str("\n\n");
    // One row per agent: what it runs, whether it is set up, and how much
    // of every installed plugin reached it — summed, since a column per
    // plugin stops fitting at the third.
    let mut rows = vec![vec![
        String::new(),
        progress::label("version"),
        progress::label("setup"),
        progress::label("delivered"),
    ]];
    for (harness, mut row) in report.harnesses.iter().zip(harness_rows(&report.harnesses)) {
        let (present, expected, healthy) = report
            .deliveries
            .iter()
            .flat_map(|package| &package.harnesses)
            .filter(|delivery| delivery.integration == harness.integration)
            .fold((0, 0, true), |(present, expected, healthy), delivery| {
                (
                    present + delivery.present,
                    expected + delivery.expected,
                    healthy && delivery.healthy(),
                )
            });
        row.push(if !harness.detection.present || expected == 0 {
            String::new()
        } else if healthy {
            format!("{} {present}/{expected}", progress::success_icon())
        } else {
            format!("{} {present}/{expected}", progress::error_icon())
        });
        rows.push(row);
    }
    text.push_str(&progress::aligned_rows(rows));
    text.push('\n');
    if let Some(costs) = &report.extension_costs
        && !costs.extensions.is_empty()
    {
        text.push('\n');
        text.push_str(&render_extension_costs(costs));
    }
    if !findings.problems.is_empty() || !findings.warnings.is_empty() {
        text.push('\n');
    }
    for problem in &findings.problems {
        text.push_str(&format!("{} {problem}\n", progress::error_icon()));
    }
    for warning in &findings.warnings {
        text.push_str(&format!("{} {warning}\n", progress::warning_icon()));
    }
    // One line counting them, so an operator finds this right after an
    // update without reading the whole report, and the newest few beneath
    // it — a report that names forty is one nobody reads.
    if report.leftovers.total > 0 {
        text.push_str(&format!(
            "\n{}\n",
            progress::title(format!(
                "{} left by a previous version",
                plural(
                    report.leftovers.total,
                    "1 record",
                    &format!("{} records", report.leftovers.total)
                )
            ))
        ));
        for record in &report.leftovers.set_aside {
            text.push_str(&format!(
                "  {}\n  {}\n",
                progress::path(&record.path),
                progress::label(record.remedy)
            ));
        }
        let listed = report.leftovers.set_aside.len();
        if report.leftovers.total > listed {
            text.push_str(&format!(
                "  {}\n",
                progress::label(format!("and {} older", report.leftovers.total - listed))
            ));
        }
    }
    if !report.leftovers.unregistered_packages.is_empty() {
        text.push_str(&format!(
            "\n{}\n",
            progress::title("Package bytes no install records")
        ));
        for path in &report.leftovers.unregistered_packages {
            text.push_str(&format!("  {}\n", progress::path(path)));
        }
        text.push_str(&format!(
            "  {}\n",
            progress::label(
                "nothing installs, updates or removes them; delete one once you no longer want it"
            )
        ));
    }
    if !report.maintenance.outcomes.is_empty() {
        text.push_str(&format!("\n{}\n", progress::title("Maintenance")));
        for outcome in &report.maintenance.outcomes {
            text.push_str(&format!("  {outcome}\n"));
        }
    }
    let outcome = match (findings.problems.len(), findings.warnings.len()) {
        (0, 0) => format!("{} no problems found", progress::success_icon()),
        (0, warnings) => count(warnings, "warning"),
        (problems, 0) => count(problems, "problem"),
        (problems, warnings) => {
            format!(
                "{}, {}",
                count(problems, "problem"),
                count(warnings, "warning")
            )
        }
    };
    // The docs close the report, as they close `uze --help`: a finding is
    // where a person goes looking for what it means.
    format!(
        "{}\n{}\n",
        progress::change_report("doctor", &text, &outcome),
        progress::aligned_rows(vec![vec![
            progress::label("docs"),
            DOCUMENTATION_URL.to_owned()
        ]])
    )
}

/// What each declared extension cost the workspace that last measured it,
/// one row each, and when that was.
fn render_extension_costs(costs: &uze_application::MeasuredCosts) -> String {
    let mut rows = vec![vec![
        String::new(),
        progress::label("runs/min"),
        progress::label("p95"),
        progress::label("memory"),
    ]];
    for cost in &costs.extensions {
        rows.push(vec![
            cost.identity.id.clone(),
            format!("{:.1}", cost.runs_per_minute),
            cost.p95_ms
                .map_or_else(|| "–".to_owned(), |p95| format!("{p95:.1} ms")),
            uze_application::bytes_text(cost.memory_bytes),
        ]);
    }
    let age = costs.age().as_secs();
    let when = match age {
        0..60 => "just now".to_owned(),
        60..3600 => format!("{} min ago", age / 60),
        3600..86400 => format!("{} h ago", age / 3600),
        _ => format!("{} days ago", age / 86400),
    };
    format!(
        "{}\n  {}\n",
        progress::figure_groups(vec![rows]).concat(),
        progress::label(format!("extensions, as the workspace measured them {when}"))
    )
}

/// The label `DoctorReport.harnesses` carries for a hook row's stable
/// integration id — the id falls back to itself for any future id the
/// report doesn't describe.
pub(crate) fn harness_label_of(report: &DoctorReport, id: &str) -> String {
    report
        .harnesses
        .iter()
        .find(|harness| harness.integration == id)
        .map(|harness| harness.display_name.clone())
        .unwrap_or_else(|| id.to_owned())
}

pub(crate) fn render_market_list(marketplaces: &[MarketplaceSummary]) -> String {
    if marketplaces.is_empty() {
        return format!(
            "no marketplaces registered\n{}\n",
            progress::next_step("uze market add <owner/repo>")
        );
    }
    let rows = marketplaces
        .iter()
        .map(|market| {
            // Where it comes from goes last: it is the one column that can
            // be long, and last it pushes nothing else out of line.
            let source = match &market.linked_to {
                Some(checkout) => format!(
                    "{} {}",
                    progress::accent("linked"),
                    progress::label(progress::path(checkout))
                ),
                None if market.source.starts_with("embedded:") => progress::label("built in"),
                None => progress::label(&market.source),
            };
            vec![progress::title(&market.name), offered(market), source]
        })
        .collect();
    format!("{}\n", progress::aligned_rows(rows))
}

/// How much of each kind a marketplace offers, a kind it has none of left
/// out.
fn offered(market: &MarketplaceSummary) -> String {
    if market.extension_count == 0 {
        return count(market.plugin_count, "plugin");
    }
    let extensions = count(market.extension_count, "extension");
    if market.plugin_count == 0 {
        return extensions;
    }
    format!("{} · {extensions}", count(market.plugin_count, "plugin"))
}

/// The marketplace teardown's answer, in product terms: each package it
/// took off the machine, each block, and where the registry entry ended.
pub(crate) fn render_market_removal(report: &MarketplaceRemovalReport) -> String {
    use progress::Change;
    let mut lines = progress::change(Change::Removed, &report.marketplace, None);
    for package in &report.removed {
        lines.push_str(&progress::change(Change::Removed, package, None));
    }
    for block in &report.blocked {
        lines.push_str(&progress::change(
            Change::Failed,
            &block.package,
            Some(&block.reason),
        ));
    }
    let outcome = if report.record_removed && report.removed.is_empty() {
        "1 marketplace removed, nothing of it was installed".to_owned()
    } else if report.record_removed {
        format!(
            "1 marketplace removed, {} of its packages taken off the machine",
            report.removed.len()
        )
    } else {
        format!(
            "{} stays registered until these come off",
            report.marketplace
        )
    };
    progress::change_report("market remove", &lines, &outcome)
}

pub(crate) fn render_market_hosts(hosts: &[HostEntry]) -> String {
    let rows = hosts
        .iter()
        .map(|host| {
            let mark = if host.default {
                progress::accent(progress::glyph(uze_theme::Symbol::StatusSelected))
            } else {
                " ".repeat(progress::glyph_width(uze_theme::Symbol::StatusSelected))
            };
            vec![
                format!("{mark} {}", progress::title(&host.alias)),
                progress::label(&host.base),
            ]
        })
        .collect();
    format!(
        "{}\n\n{}\n",
        progress::aligned_rows(rows),
        progress::label(format!(
            "{} resolves owner/repo; the others answer alias:owner/repo",
            progress::glyph(uze_theme::Symbol::StatusSelected)
        ))
    )
}

pub(crate) fn render_market_detail(detail: &MarketplaceSummary) -> String {
    let source = match &detail.linked_to {
        Some(checkout) => format!("linked {}", progress::path(checkout)),
        None if detail.source.starts_with("embedded:") => "built in".to_owned(),
        None => detail.source.clone(),
    };
    let mut text = progress::report_title(&detail.name, Some(&source));
    text.push_str(&format!("  {}\n", offered(detail)));
    text
}

pub(crate) fn render_harness_list(harnesses: &[HarnessHealth]) -> String {
    if harnesses.is_empty() {
        return "no agents registered\n".to_owned();
    }
    let unverified: Vec<&str> = harnesses
        .iter()
        .filter(|harness| harness.detection.present && harness.setup != "installed / verified")
        .map(|harness| harness.integration.as_str())
        .collect();
    let mut text = format!("{}\n", progress::aligned_rows(harness_rows(harnesses)));
    if !unverified.is_empty() {
        text.push('\n');
        text.push_str(&progress::next_step(&format!(
            "uze setup {}",
            unverified.join(" ")
        )));
        text.push('\n');
    }
    text
}

/// One row per agent — name, version, setup — shared by `setup list` and
/// `doctor`, which answer the same question for it.
pub(crate) fn harness_rows(harnesses: &[HarnessHealth]) -> Vec<Vec<String>> {
    harnesses
        .iter()
        .map(|harness| {
            if !harness.detection.present {
                return vec![
                    progress::label(&harness.display_name),
                    progress::label(progress::glyph(uze_theme::Symbol::MarkUnsupported)),
                    progress::label("not found"),
                ];
            }
            vec![
                progress::title(&harness.display_name),
                harness.detection.version.clone().unwrap_or_default(),
                match &harness.below_minimum {
                    Some(minimum) => below_minimum(minimum),
                    None => setup_state(&harness.setup),
                },
            ]
        })
        .collect()
}

/// A harness older than its integration needs, with the version to update to.
fn below_minimum(minimum: &str) -> String {
    format!(
        "{} {}",
        progress::warning_icon(),
        progress::label(format!("needs {minimum} or newer"))
    )
}

/// A harness's setup as the mark and word a person reads.
pub(crate) fn setup_state(setup: &str) -> String {
    match setup {
        "installed / verified" => {
            format!("{} {}", progress::success_icon(), progress::label("set up"))
        }
        "installed / unverified" => {
            format!(
                "{} {}",
                progress::warning_icon(),
                progress::label("not verified")
            )
        }
        _ => progress::label("not set up"),
    }
}

pub(crate) fn render_harness_detail(harness: &HarnessHealth) -> String {
    let mut text =
        progress::report_title(&harness.display_name, harness.detection.version.as_deref());
    text.push('\n');
    let mut rows = Vec::new();
    if !harness.detection.present {
        rows.push(vec![
            progress::label("binary"),
            progress::label("not found"),
        ]);
    }
    rows.push(vec![progress::label("setup"), setup_state(&harness.setup)]);
    if let Some(minimum) = &harness.below_minimum {
        rows.push(vec![progress::label("version"), below_minimum(minimum)]);
    }
    if let Some(reason) = &harness.agent_context {
        rows.push(vec![
            progress::label("agent context"),
            progress::label(reason),
        ]);
    }
    if let Some(provisioning) = &harness.provisioning {
        rows.push(vec![
            progress::label("installed by"),
            progress::label(provisioning.method.replace('-', " ")),
        ]);
    }
    text.push_str(&progress::aligned_rows(rows));
    text.push('\n');
    text
}

/// Why `uze status` answered with the machine: `-m` asked for it, or there
/// was no project to answer about.
#[derive(Clone, Copy)]
pub(crate) enum MachineAsked {
    Explicitly,
    NoProjectHere,
}

/// `uze status -m`, or `uze status` outside a project: the machine read
/// model. The absence of a project is stated as the fact it is — and only
/// when it is one — and the packages answer follows.
pub(crate) fn render_machine_status(report: &MachineStatusReport, asked: MachineAsked) -> String {
    let mut text = String::new();
    if let MachineAsked::NoProjectHere = asked {
        text.push_str(&progress::label(
            "no project here, so this is the machine\n\n",
        ));
    }
    text.push_str(&render_plugin_list(&report.packages));
    text.push_str(&render_requirement_gaps(&report.packages));
    text.push_str(&render_held_back(&report.held_back));
    let extensions = render_extension_standings(&report.extensions, StandingScope::Machine);
    if !extensions.is_empty() {
        text.push('\n');
        text.push_str(&extensions);
    }
    text
}

/// What installed plugins need from this machine and do not find, one
/// entry per executable with the command that installs it. A gap that
/// keeps a guard denying is marked as the failure it is. Empty when
/// nothing is missing.
pub(crate) fn render_requirement_gaps(
    packages: &[uze_application::application::PluginSummary],
) -> String {
    render_gap_section(
        packages
            .iter()
            .flat_map(|package| {
                package
                    .requirement_gaps
                    .iter()
                    .map(move |gap| (package.id.as_str(), gap))
            })
            .collect(),
    )
}

/// [`render_requirement_gaps`] for packages a command just installed or
/// updated, asked of the machine now.
pub(crate) fn render_requirement_gaps_of<'a>(
    app: &UzeApplication,
    packages: impl IntoIterator<Item = &'a str>,
) -> String {
    let reports: Vec<_> = packages
        .into_iter()
        .filter_map(|package| app.plugins().requirements(package).ok())
        .collect();
    render_gap_section(
        reports
            .iter()
            .flat_map(|report| report.gaps().map(|gap| (report.package.as_str(), gap)))
            .collect(),
    )
}

fn render_gap_section(gaps: Vec<(&str, &uze_application::application::RequirementLine)>) -> String {
    if gaps.is_empty() {
        return String::new();
    }
    let mut text = format!("\n{}", progress::report_section("Missing on this machine"));
    for (package, gap) in gaps {
        let icon = if gap.denies_while_unmet.is_empty() {
            progress::warning_icon()
        } else {
            progress::error_icon()
        };
        text.push_str(&format!(
            "{icon} {package}  {}\n",
            requirement_gap_text(gap)
        ));
    }
    text
}

/// One unmet requirement as a person reads it: what is missing, who needs
/// it and why, what is denied meanwhile, and the command that installs it.
/// UZE never runs that command.
pub(crate) fn requirement_gap_text(gap: &uze_application::application::RequirementLine) -> String {
    use uze_application::application::RequirementStatus;
    let wanted = match &gap.minimum {
        Some(minimum) => format!("{} {minimum}", gap.executable),
        None => gap.executable.clone(),
    };
    let mut text = match &gap.status {
        RequirementStatus::TooOld { found, .. } => format!("{wanted} needed, {found} installed"),
        _ => format!("{wanted} not installed"),
    };
    let needed_by = gap.needed_by.join(", ");
    text.push_str(&match &gap.purpose {
        Some(purpose) => format!("\n  needed by {needed_by}: {purpose}"),
        None => format!("\n  needed by {needed_by}"),
    });
    if !gap.denies_while_unmet.is_empty() {
        let hooks: Vec<String> = gap
            .denies_while_unmet
            .iter()
            .map(|hook| format!("`{hook}`"))
            .collect();
        text.push_str(&format!(
            "\n  until it is, hook {} denies every call it matches",
            hooks.join(", ")
        ));
    }
    text.push_str(&match &gap.install_command {
        Some(command) => format!("\n  install it: {}", progress::label(command)),
        None => "\n  install it by hand: no package manager on this machine offers it".to_owned(),
    });
    text
}

/// What a harness holds back until the person acts in it: one line per
/// plugin on a harness, naming each capability that waits, and the action
/// under it. Empty when nothing waits.
pub(crate) fn render_held_back(notes: &[uze_application::application::HeldBackNote]) -> String {
    if notes.is_empty() {
        return String::new();
    }
    let mut text = format!("\n{}", progress::report_section("Waiting on you"));
    for group in notes.chunk_by(|left, right| {
        left.harness == right.harness && left.plugin == right.plugin && left.action == right.action
    }) {
        let one = &group[0];
        let names: Vec<&str> = group.iter().map(|note| note.name.as_str()).collect();
        text.push_str(&format!(
            "{} {}  {} of {} held back\n  {}\n",
            progress::warning_icon(),
            one.harness,
            names.join(", "),
            one.plugin,
            progress::label(&one.action)
        ));
    }
    text
}

pub(crate) fn render_status(status: &ProjectStatus) -> String {
    let report = &status.report;
    let name = report.root.file_name().map_or_else(
        || "project".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let mut text = progress::report_title(&name, Some(&progress::path(&report.root)));
    text.push_str(&format!("{}\n", status_headline(status)));
    if let Some(belongs) = &status.dots {
        text.push_str(&format!(
            "{}\n",
            progress::label(format!("· a project of the dots {}", belongs.dots))
        ));
        if let Some(problem) = &belongs.problem {
            text.push_str(&format!("{} {problem}\n", progress::warning_icon()));
        }
    }
    text.push('\n');

    text.push_str(&progress::report_section("Context"));
    let mut instructions = render_status_instructions(&report.instructions);
    if report.drift.stale_projection {
        instructions[1] = format!(
            "{} {}",
            progress::warning_icon(),
            progress::label("carries sections an earlier uze wrote; `uze install` removes them")
        );
    }
    let mut rows = vec![instructions];
    rows.extend(report.harnesses.iter().filter_map(|harness| {
        let delivery = harness.context.as_ref()?;
        Some(render_status_harness(&harness.display_name, delivery))
    }));
    let label = status_label_width(report, &rows);
    text.push_str(&progress::aligned_rows_from(rows, label));
    text.push('\n');
    text.push_str(&render_portability_gaps(&report.portability));

    let plugins = render_declared_plugins(
        &report.declared_plugins,
        &report.drift.held_differently,
        label,
    );
    if !plugins.is_empty() {
        text.push('\n');
        text.push_str(&progress::report_section("Plugins"));
        text.push_str(&plugins);
    }
    for file in &report.drift.unread_files {
        text.push_str(&format!(
            "{} {}\n",
            progress::label("·"),
            progress::label(format!(
                "{file} is {}",
                uze_application::application::UNREAD_FILE
            ))
        ));
    }
    if !report.drift.unreproducible_marketplaces.is_empty() {
        text.push('\n');
        text.push_str(&progress::report_section("Sources"));
        text.push_str(&progress::aligned_rows(
            report
                .drift
                .unreproducible_marketplaces
                .iter()
                .map(|market| {
                    vec![
                        market.clone(),
                        progress::label(
                            "a path only this machine has; will not reproduce elsewhere",
                        ),
                    ]
                })
                .collect(),
        ));
        text.push('\n');
    }
    text.push_str(&render_held_back(&report.held_back));
    if !report.memory.entries.is_empty()
        || !report.memory.proposals.is_empty()
        || !report.memory.unreadable.is_empty()
    {
        text.push('\n');
        text.push_str(&render_status_memory(report, label));
    }
    if let Some(rules) = report
        .rules
        .as_ref()
        .filter(|rules| rules.is_about_any() || !report.plugin_rules.plugins.is_empty())
    {
        text.push('\n');
        text.push_str(&render_status_rules(
            rules,
            &report.plugin_rules,
            &report.harnesses,
            label,
        ));
    }
    let extensions = render_extension_standings(&status.extensions, StandingScope::Here);
    if !extensions.is_empty() {
        text.push('\n');
        text.push_str(&extensions);
    }
    for harness in &report.harnesses {
        if let Some(reason) = &harness.agent_context {
            text.push_str(&format!(
                "{} {}: {reason}\n",
                progress::label("·"),
                harness.display_name
            ));
        }
    }
    for issue in status_issues(report) {
        text.push_str(&format!("{} {issue}\n", progress::warning_icon()));
    }
    for unspelled in &status.steps_not_spelled_here {
        let (step, consequence) = match unspelled.step {
            uze_application::PolicyStep::Setup => {
                ("setup", "skipped when a checkout is placed here")
            }
            uze_application::PolicyStep::Gate => ("gate", "every delivery from here is refused"),
        };
        text.push_str(&format!(
            "{} {step} `{}` has no `{}` spelling in agents.yaml: {consequence}\n",
            progress::warning_icon(),
            unspelled.command,
            unspelled.platform,
        ));
        if let Some(why) = &unspelled.not_portable {
            text.push_str(&format!(
                "  {} not portable: {why}; spell it under `posix` and `{}`\n",
                progress::label("·"),
                unspelled.platform,
            ));
        }
    }
    for only in &status.steps_only_in_sh {
        let step = match only.step {
            uze_application::PolicyStep::Setup => "setup",
            uze_application::PolicyStep::Gate => "gate",
        };
        text.push_str(&format!(
            "{} {step} `{}` runs only where `sh` does: {}; spell it under `posix` and `windows`\n",
            progress::label("·"),
            only.command,
            only.not_portable,
        ));
    }
    if let Some(awaiting) = &status.commands_awaiting_approval {
        text.push_str(&format!(
            "{} {} in agents.yaml {}: setup is skipped and delivery refused until you approve\n",
            progress::warning_icon(),
            count(awaiting.commands.len(), "command"),
            if awaiting.changed {
                "changed since you approved them"
            } else {
                "not approved on this machine"
            },
        ));
    }
    if let Some(step) = status_next_step(status) {
        text.push('\n');
        if step.starts_with("uze ") {
            text.push_str(&progress::next_step(step));
        } else {
            text.push_str(&progress::label(step));
        }
        text.push('\n');
    }
    text
}

/// The widest label of the sections that list one thing per row, so
/// Context, Plugins and Memory put their values in one column. Sources and
/// proposals are left out: a path or a fact's name would push every other
/// section's values off to the right.
fn status_label_width(report: &StatusReport, context: &[Vec<String>]) -> usize {
    let plugins = match &report.declared_plugins {
        DeclaredPlugins::Present { plugins } => plugins
            .iter()
            .map(|plugin| progress::width(&plugin.plugin))
            .max()
            .unwrap_or_default(),
        _ => 0,
    };
    context
        .iter()
        .filter_map(|row| row.first())
        .map(|cell| progress::width(cell))
        .chain([plugins, progress::width("machine")])
        .chain(
            report
                .rules
                .as_ref()
                .filter(|rules| rules.present)
                .map(|rules| progress::width(rules.directory)),
        )
        .chain(
            report
                .plugin_rules
                .plugins
                .iter()
                .map(|plugin| progress::width(&plugin.plugin)),
        )
        .chain(
            report
                .rules
                .iter()
                .flat_map(|rules| &rules.handed.from)
                .map(|from| progress::width(&from.name)),
        )
        .max()
        .unwrap_or_default()
}

pub(crate) fn status_headline(status: &ProjectStatus) -> String {
    let report = &status.report;
    let missing = report.declared_plugins.missing();
    let attention = |what: String| {
        format!(
            "{} {}",
            progress::warning_icon(),
            progress::warning_text(what)
        )
    };
    if !status_issues(report).is_empty() {
        return attention("context needs reconciling".to_owned());
    }
    if missing > 0 {
        return attention(format!("{} not installed", count(missing, "plugin")));
    }
    let differently = report.drift.held_differently.len();
    if differently > 0 {
        return attention(format!("{} not as declared", count(differently, "plugin")));
    }
    if !status.steps_not_spelled_here.is_empty() {
        return attention(format!(
            "{} not spelled for this machine",
            count(status.steps_not_spelled_here.len(), "command")
        ));
    }
    if status.commands_awaiting_approval.is_some() {
        return attention("commands await your approval".to_owned());
    }
    if let Some(rules) = report.rules.as_ref().filter(|rules| !rules.is_clean()) {
        if rules.not_rules.is_empty() {
            return attention(format!(
                "{} does not parse",
                uze_application::application::RULES_MANIFEST_FILE
            ));
        }
        return attention(format!(
            "{} in {} not delivered",
            count(rules.not_rules.len(), "file"),
            rules.directory
        ));
    }
    let differing: usize = report
        .plugin_rules
        .plugins
        .iter()
        .map(|plugin| plugin.files.len())
        .sum();
    if differing > 0 {
        return attention(format!(
            "{} out of step with the installed plugin",
            count(differing, "plugin rule file")
        ));
    }
    match &report.portability {
        Portability::Portable => format!(
            "{} {}",
            progress::success_icon(),
            progress::success_text("ready")
        ),
        Portability::NoContext => attention("no AGENTS.md yet".to_owned()),
        _ => attention("context does not reach every agent".to_owned()),
    }
}

/// The file the rows beneath it are about. A coverage list that never
/// names the document it covers reads as an answer to a question nobody
/// asked — and when the file is absent, its absence *is* the finding.
pub(crate) fn render_status_instructions(
    instructions: &uze_application::application::InstructionsFile,
) -> Vec<String> {
    let name = instructions.path.file_name().map_or_else(
        || instructions.path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let state = if instructions.exists {
        format!(
            "{} {}",
            progress::success_icon(),
            progress::label("present")
        )
    } else {
        format!("{} {}", progress::warning_icon(), progress::label("absent"))
    };
    vec![name, state]
}

/// Why this project is not portable, in the words the inspection already
/// found. `status` says "needs attention" on its own line; without this
/// it never says what about.
pub(crate) fn render_portability_gaps(portability: &Portability) -> String {
    let gaps: Vec<String> = match portability {
        Portability::Portable | Portability::NoContext => return String::new(),
        Portability::VendorLocked { files } => files
            .iter()
            .map(|path| {
                format!(
                    "{}: carries instructions no other harness reads",
                    path.file_name().map_or_else(
                        || path.display().to_string(),
                        |name| name.to_string_lossy().into_owned()
                    )
                )
            })
            .collect(),
    };
    gaps.iter()
        .map(|gap| format!("{} {gap}\n", progress::warning_icon()))
        .collect()
}

/// Every context problem the report names, in the order `uze status`
/// prints them: the project's own, then what keeps each harness from
/// reading it here, then the harnesses too old for their integration.
pub(crate) fn status_issues(report: &StatusReport) -> Vec<String> {
    let harnesses = &report.harnesses;
    report
        .issues
        .iter()
        .cloned()
        .chain(harnesses.iter().filter_map(|harness| {
            let reason = harness.context_unread.as_ref()?;
            Some(format!("{}: {reason}", harness.display_name))
        }))
        .chain(
            harnesses
                .iter()
                .filter_map(|harness| harness.outdated.clone()),
        )
        .collect()
}

/// What memory holds, one line per scope counted by who keeps it, and only
/// what waits on the operator by name: the facts themselves are the space
/// overview's and `--json`'s, and fifty of them would bury the report.
pub(crate) fn render_status_memory(report: &StatusReport, label: usize) -> String {
    use uze_application::application::memory::MemoryScope;
    let memory = &report.memory;
    let keeper = |origin: &str| {
        report
            .harnesses
            .iter()
            .find(|harness| harness.integration == origin)
            .map_or_else(|| origin.to_owned(), |harness| harness.display_name.clone())
    };
    let scope_row = |label: &str, scope: MemoryScope| {
        let mut kept: Vec<(String, usize)> = Vec::new();
        for entry in memory.entries.iter().filter(|entry| entry.scope == scope) {
            let by = keeper(&entry.origin);
            match kept.iter_mut().find(|(keeper, _)| *keeper == by) {
                Some((_, n)) => *n += 1,
                None => kept.push((by, 1)),
            }
        }
        kept.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        let total: usize = kept.iter().map(|(_, n)| n).sum();
        let summary = if total == 0 {
            progress::label("none")
        } else {
            std::iter::once(count(total, "fact"))
                .chain(kept.iter().map(|(keeper, n)| format!("{n} {keeper}")))
                .collect::<Vec<_>>()
                .join(&progress::label(" · "))
        };
        vec![progress::label(label), summary]
    };
    let mut text = progress::report_section("Memory");
    text.push_str(&progress::aligned_rows_from(
        vec![
            scope_row("project", MemoryScope::Project),
            scope_row("machine", MemoryScope::Machine),
        ],
        label,
    ));
    text.push('\n');
    if !memory.proposals.is_empty() {
        text.push_str(&format!(
            "\n{}",
            progress::report_section("Proposed, waiting for the operator")
        ));
        text.push_str(&progress::aligned_rows(
            memory
                .proposals
                .iter()
                .map(|entry| vec![entry.name.clone(), progress::path(&entry.path)])
                .collect(),
        ));
        text.push('\n');
    }
    for unreadable in &memory.unreadable {
        text.push_str(&format!(
            "{} {}: {}\n",
            progress::warning_icon(),
            unreadable.path.display(),
            uze_application::inert(&unreadable.reason)
        ));
    }
    // A section's end, as every other section here has before what
    // follows it.
    text.push('\n');
    text
}

/// The checkout's rules counted by trigger, and every file there that is
/// not delivered with the reason. Never a rule's body: the person asked
/// whether the project is ready, not for the instructions themselves.
pub(crate) fn render_status_rules(
    rules: &uze_application::application::RulesReport,
    plugin_rules: &uze_application::application::PluginRulesReport,
    harnesses: &[uze_application::application::StatusHarness],
    label: usize,
) -> String {
    let summary = |rules: usize, by_trigger: Vec<uze_application::application::TriggerCount>| {
        std::iter::once(count(rules, "rule"))
            .chain(
                by_trigger
                    .iter()
                    .map(|counted| format!("{} {}", counted.rules, counted.trigger)),
            )
            .collect::<Vec<_>>()
            .join(&progress::label(" · "))
    };
    let own = match rules.own().count() {
        0 => progress::label("none"),
        own => summary(own, rules.by_trigger()),
    };
    let mut text = progress::report_section("Rules");
    let mut rows = vec![vec![progress::label(rules.directory), own]];
    rows.extend(rules.handed.from.iter().map(|from| {
        vec![
            uze_application::inert(&from.name).into_owned(),
            summary(from.rules.len(), from.by_trigger()),
        ]
    }));
    rows.extend(plugin_rules.plugins.iter().map(|plugin| {
        let state = match (&plugin.unverified, plugin.files.is_empty()) {
            (Some(_), _) => format!(
                "{} {}",
                progress::warning_icon(),
                progress::label("unverified")
            ),
            (None, true) => format!(
                "{} {}",
                progress::success_icon(),
                progress::label("current")
            ),
            (None, false) => format!(
                "{} {}",
                progress::warning_icon(),
                progress::label(format!("{} not current", count(plugin.files.len(), "file")))
            ),
        };
        let shipped = plugin
            .rules
            .map(|rules| format!("{} · ", count(rules, "rule")))
            .unwrap_or_default();
        vec![plugin.plugin.clone(), format!("{shipped}{state}")]
    }));
    let some_need_the_launch =
        !rules.handed.from.is_empty() || rules.rules.iter().any(|rule| rule.trigger == "glob");
    rows.extend(harnesses.iter().filter_map(|harness| {
        let route = harness.rules.as_ref()?;
        let launch_stopped = harness.agent_context.is_some();
        let delivered = match route.route {
            _ if route.in_part_with_the_launch && some_need_the_launch && launch_stopped => {
                format!(
                    "{} {}",
                    progress::warning_icon(),
                    progress::label("only in part")
                )
            }
            "native" => format!("{} {}", progress::success_icon(), progress::label("native")),
            "engine" => format!(
                "{} {}",
                progress::success_icon(),
                progress::label("through the rules engine")
            ),
            _ => format!(
                "{} {}",
                progress::warning_icon(),
                progress::label(format!("not delivered: {}", route.reason))
            ),
        };
        Some(vec![harness.display_name.clone(), delivered])
    }));
    text.push_str(&progress::aligned_rows_from(rows, label));
    text.push('\n');
    for harness in harnesses {
        if let Some(route) = harness
            .rules
            .as_ref()
            .filter(|route| route.in_part_with_the_launch && some_need_the_launch)
        {
            text.push_str(&format!("{} {}\n", progress::label("·"), route.reason));
        }
    }
    text.push_str(&render_handed_stopped(&rules.handed));
    for left in &rules.handed.left_out {
        use uze_application::application::LeftOutBecause;
        let said = match left.because {
            LeftOutBecause::NobodyAddedIt => format!(
                "its rules do not reach this project; `uze add {} -m` brings them",
                left.plugin
            ),
            LeftOutBecause::NotOfTheDots => {
                "its rules are left out, since the dots does not declare it".to_owned()
            }
        };
        text.push_str(&format!(
            "{} {}: {said}\n",
            progress::label("·"),
            left.plugin
        ));
    }
    for file in rules.not_rules.iter().chain(&rules.handed.not_rules) {
        text.push_str(&format!(
            "{} {}: {}\n",
            progress::warning_icon(),
            file.path,
            uze_application::inert(&file.reason)
        ));
    }
    text.push_str(&super::agent::render_manifest_findings(rules));
    for plugin in &plugin_rules.plugins {
        if let Some(reason) = &plugin.unverified {
            text.push_str(&format!(
                "{} {}: rules not checked: {}\n",
                progress::warning_icon(),
                plugin.plugin,
                uze_application::inert(reason)
            ));
        }
        for file in &plugin.files {
            let said = match file.state {
                "drifted" => format!(
                    "differs from the installed {}; {}",
                    plugin.plugin,
                    super::report::COPY_RESTORED
                ),
                "missing" => "missing; `uze install` restores it".to_owned(),
                _ => format!("not a rule {} ships", plugin.plugin),
            };
            text.push_str(&format!(
                "{} {}: {said}\n",
                progress::warning_icon(),
                file.path
            ));
        }
    }
    for namespace in &plugin_rules.undeclared {
        text.push_str(&format!(
            "{} {namespace}: rules of a plugin this project does not declare\n",
            progress::warning_icon()
        ));
    }
    text.push('\n');
    text
}

/// What stops every rule from outside the checkout, when something does.
pub(crate) fn render_handed_stopped(handed: &uze_application::application::HandedReport) -> String {
    use uze_application::application::HandedStopped;
    let said = match &handed.stopped {
        None => return String::new(),
        Some(HandedStopped::UnreadableRecord) => {
            "no rule of a dots or a plugin reaches this project; `uze doctor` says why".to_owned()
        }
        Some(HandedStopped::HeldBy(holders)) => format!(
            "this clone is {}, so no rule of a dots or a plugin reaches it; take it out of one \
             `dots.yaml`",
            uze_application::inert(&holders.join(" and "))
        ),
    };
    format!("{} {said}\n", progress::warning_icon())
}

pub(crate) fn render_status_harness(
    display_name: &str,
    delivery: &HarnessContextDelivery,
) -> Vec<String> {
    let ok = |word: &str| format!("{} {}", progress::success_icon(), progress::label(word));
    let state = match delivery {
        HarnessContextDelivery::Native => ok("native"),
        HarnessContextDelivery::NotDetected => progress::label("not installed"),
        HarnessContextDelivery::ReadsNatively => ok("reads AGENTS.md natively"),
    };
    vec![display_name.to_owned(), state]
}

/// The one command this project is owed, in the words of somebody who
/// runs `uze status` and nothing else. `install` converges the manifest
/// and leaves the context reconciled, so it is the answer to everything a
/// command *can* answer — but a project with no `AGENTS.md` is owed a
/// decision about what goes in one, and naming a command there would
/// promise a repair that running it does not perform.
pub(crate) fn status_next_step(status: &ProjectStatus) -> Option<&'static str> {
    let report = &status.report;
    if !report.drift.is_clear() {
        return Some("uze install");
    }
    if report
        .drift
        .held_differently
        .iter()
        .any(|held| matches!(held.difference, Difference::Ref { .. }))
    {
        return Some("uze update");
    }
    if !status.steps_not_spelled_here.is_empty() {
        return Some("spell those commands for this machine's shell in agents.yaml");
    }
    if status.commands_awaiting_approval.is_some() {
        return Some("uze workspace allow");
    }
    match &report.portability {
        Portability::NoContext | Portability::VendorLocked { .. } => {
            Some("write an AGENTS.md; the uze:init skill drafts one with you")
        }
        Portability::Portable if status_issues(report).is_empty() => None,
        _ => Some("uze install"),
    }
}

pub(crate) fn render_declared_plugins(
    declared: &DeclaredPlugins,
    held_differently: &[HeldDifferently],
    label: usize,
) -> String {
    let plugins = match declared {
        DeclaredPlugins::Absent => return String::new(),
        // The reason already names the file and what is wrong with it.
        DeclaredPlugins::Malformed { reason } => {
            return format!("  {} {reason}\n", progress::warning_icon());
        }
        DeclaredPlugins::Present { plugins } if plugins.is_empty() => return String::new(),
        DeclaredPlugins::Present { plugins } => plugins,
    };
    let rows = plugins
        .iter()
        .map(|plugin| {
            let attention =
                |what: String| format!("{} {}", progress::warning_icon(), progress::label(what));
            let held = held_differently
                .iter()
                .find(|held| held.plugin == plugin.plugin);
            let state = match held {
                Some(held) => attention(held.summary()),
                None if plugin.not_a_plugin.is_some() => attention("not a plugin".to_owned()),
                None if plugin.installed => format!(
                    "{} {}",
                    progress::success_icon(),
                    progress::label("installed")
                ),
                None => attention("not installed".to_owned()),
            };
            vec![plugin.plugin.clone(), state]
        })
        .collect();
    let mut text = format!("{}\n", progress::aligned_rows_from(rows, label));
    for plugin in plugins {
        if let Some(reason) = &plugin.not_a_plugin {
            text.push_str(&format!(
                "{} {}: {}\n",
                progress::label("·"),
                plugin.plugin,
                progress::label(reason)
            ));
        }
    }
    for held in held_differently {
        text.push_str(&format!(
            "{} {}: {}\n",
            progress::label("·"),
            held.plugin,
            progress::label(held.action())
        ));
    }
    text
}

pub(crate) fn render_context_status(status: &ProjectContextStatus) -> String {
    let portable = match &status.portability {
        Portability::Portable => format!(
            "{} {}",
            progress::success_icon(),
            progress::label("portable")
        ),
        other => format!(
            "{} {}",
            progress::warning_icon(),
            progress::label(render_portability(other))
        ),
    };
    let mut text = format!(
        "{}  {}  {portable}\n\n",
        progress::title("context"),
        progress::label(progress::path(&status.canonical))
    );
    let mut rows: Vec<Vec<String>> = status
        .sources
        .iter()
        .map(|source| {
            if !source.exists {
                return vec![source.file_name.clone(), progress::label("absent")];
            }
            let regions = source.managed_region_identities.len();
            vec![
                source.file_name.clone(),
                format!(
                    "{} {}, {}",
                    regions,
                    plural(regions, "managed region", "managed regions"),
                    if source.has_user_content {
                        "with user text"
                    } else {
                        "no user text"
                    }
                ),
            ]
        })
        .collect();
    text.push_str(&progress::aligned_rows(std::mem::take(&mut rows)));
    text.push_str("\n\n");
    for harness in &status.harnesses {
        let delivery = match &harness.delivery {
            HarnessContextDelivery::Native => progress::success_text("native"),
            HarnessContextDelivery::NotDetected => progress::label("not installed"),
            HarnessContextDelivery::ReadsNatively => format!(
                "{}  {}",
                progress::success_text("native"),
                progress::label("no bridge needed")
            ),
        };
        rows.push(vec![harness.display_name.clone(), delivery]);
    }
    text.push_str(&progress::aligned_rows(rows));
    text.push('\n');
    let mut notes = String::new();
    if let Some(regions) = &status.leftover_regions {
        for row in leftover_plan_rows(regions) {
            notes.push_str(&format!(
                "{} {}   {}\n",
                progress::warning_icon(),
                row[1],
                row[2]
            ));
        }
    }
    for warning in &status.warnings {
        notes.push_str(&format!("{} {warning}\n", progress::warning_icon()));
    }
    if !notes.is_empty() {
        text.push('\n');
        text.push_str(&notes);
    }
    text
}

pub(crate) fn render_portability(portability: &Portability) -> String {
    match portability {
        Portability::NoContext => "no instructions file yet".to_owned(),
        Portability::Portable => "portable".to_owned(),
        Portability::VendorLocked { files } => format!(
            "locked to one vendor: {}",
            files
                .iter()
                .map(|path| progress::path(path))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn file_name_of(path: &std::path::Path) -> String {
    path.file_name().map_or_else(
        || progress::path(path),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// One row per region an earlier release wrote: the file, the region,
/// and what the cleanup will do with it.
fn leftover_plan_rows(regions: &RetiredRegionsPlan) -> Vec<Vec<String>> {
    let file = file_name_of(&regions.file);
    let mut rows = Vec::new();
    for identity in &regions.remove {
        rows.push(vec![
            file.clone(),
            identity.clone(),
            progress::warning_text("remove, written by an earlier release"),
        ]);
    }
    for (identity, reason) in &regions.keep {
        rows.push(vec![
            file.clone(),
            identity.clone(),
            progress::warning_text(format!("keep: {reason}")),
        ]);
    }
    for bridge in &regions.bridges {
        let fate = match &bridge.fate {
            BridgeFate::Region => progress::warning_text("remove, written by an earlier release"),
            BridgeFate::File => {
                progress::warning_text("delete the file, which holds nothing but this bridge")
            }
            BridgeFate::Kept(reason) => progress::warning_text(format!("keep: {reason}")),
        };
        rows.push(vec![
            file_name_of(&bridge.file),
            "@AGENTS.md bridge".to_owned(),
            fate,
        ]);
    }
    rows
}

pub(crate) fn render_context_plan(plan: &ContextPlan) -> String {
    let rows = plan
        .leftover_regions
        .as_ref()
        .map(leftover_plan_rows)
        .unwrap_or_default();
    let checked = rows.len();
    if !plan.has_changes() {
        return format!(
            "{} nothing to reconcile {}\n",
            progress::success_icon(),
            progress::label(format!(
                "· {} checked",
                plural(checked, "1 entry", &format!("{checked} entries"))
            ))
        );
    }
    format!(
        "{}\n\n{}\n",
        progress::aligned_rows(rows),
        progress::next_step("uze agent context reconcile")
    )
}

pub(crate) fn render_context_reconciliation(report: &ContextReconciliationReport) -> String {
    let mut rows = Vec::new();
    if let Some(regions) = &report.leftover_regions {
        let file = file_name_of(&regions.file);
        for identity in &regions.removed {
            rows.push(vec![
                file.clone(),
                identity.clone(),
                progress::label("removed, written by an earlier release"),
            ]);
        }
        for (identity, reason) in &regions.kept {
            rows.push(vec![
                file.clone(),
                identity.clone(),
                progress::warning_text(format!("kept: {reason}")),
            ]);
        }
        for bridge in &regions.bridges {
            let fate = match &bridge.fate {
                BridgeFate::Region => progress::label("removed, written by an earlier release"),
                BridgeFate::File => progress::label("deleted, it held nothing but this bridge"),
                BridgeFate::Kept(reason) => progress::warning_text(format!("kept: {reason}")),
            };
            rows.push(vec![
                file_name_of(&bridge.file),
                "@AGENTS.md bridge".to_owned(),
                fate,
            ]);
        }
    }
    let lines = if rows.is_empty() {
        String::new()
    } else {
        format!("{}\n", progress::aligned_rows(rows))
    };
    progress::change_report(
        "agent context reconcile",
        &lines,
        &format!("reconciled {}", progress::path(&report.agents_md)),
    )
}

pub(crate) fn render_managed_state(states: &[uze_application::AttachmentState]) -> String {
    let mut matched = 0;
    let mut missing = 0;
    let mut drifted = 0;
    let mut conflict = 0;
    let mut blocked = 0;
    for state in states {
        match state {
            uze_application::AttachmentState::Matched => matched += 1,
            uze_application::AttachmentState::Missing => missing += 1,
            uze_application::AttachmentState::Drifted => drifted += 1,
            uze_application::AttachmentState::Conflict => conflict += 1,
            uze_application::AttachmentState::Blocked => blocked += 1,
        }
    }
    format!(
        "{matched} matched, {missing} missing, {drifted} drifted, {conflict} conflicts, {blocked} blocked"
    )
}

#[cfg(test)]
mod requirement_gap_tests {
    use uze_application::application::{RequirementLine, RequirementStatus};

    use super::requirement_gap_text;

    fn gap(status: RequirementStatus) -> RequirementLine {
        RequirementLine {
            executable: "python3".to_owned(),
            minimum: Some(">=3.10".to_owned()),
            purpose: Some("the guard is Python".to_owned()),
            needed_by: vec!["the plugin".to_owned(), "hook `guard`".to_owned()],
            denies_while_unmet: vec!["guard".to_owned()],
            status,
            install_command: Some("sudo apt-get install -y python3".to_owned()),
        }
    }

    #[test]
    fn a_gap_says_what_is_missing_who_needs_it_what_it_denies_and_how_to_close_it() {
        let text =
            crate::progress::unpainted(&requirement_gap_text(&gap(RequirementStatus::Missing)));
        assert!(text.starts_with("python3 >=3.10 not installed"), "{text}");
        assert!(
            text.contains("needed by the plugin, hook `guard`: the guard is Python"),
            "{text}"
        );
        assert!(
            text.contains("hook `guard` denies every call it matches"),
            "{text}"
        );
        assert!(
            text.contains("install it: sudo apt-get install -y python3"),
            "{text}"
        );

        let old =
            crate::progress::unpainted(&requirement_gap_text(&gap(RequirementStatus::TooOld {
                found: "3.8.10".to_owned(),
                minimum: "3.10".to_owned(),
            })));
        assert!(
            old.starts_with("python3 >=3.10 needed, 3.8.10 installed"),
            "{old}"
        );

        let mut by_hand = gap(RequirementStatus::Missing);
        by_hand.install_command = None;
        by_hand.denies_while_unmet.clear();
        let text = crate::progress::unpainted(&requirement_gap_text(&by_hand));
        assert!(text.contains("install it by hand"), "{text}");
        assert!(!text.contains("denies"), "{text}");
    }
}

#[cfg(test)]
mod extension_cost_tests {
    use uze_application::{ExtensionIdentity, MeasuredCost, MeasuredCosts};

    use super::render_extension_costs;

    fn cost(id: &str, p95_ms: Option<f64>, memory_bytes: usize) -> MeasuredCost {
        MeasuredCost {
            identity: ExtensionIdentity {
                marketplace: "studio".to_owned(),
                id: id.to_owned(),
            },
            runs_per_minute: 6.25,
            p95_ms,
            memory_bytes,
        }
    }

    /// One row per extension, its figures under their headings, and when
    /// the workspace measured them (D28).
    #[test]
    fn each_extension_says_its_runs_p95_and_memory() {
        let costs = MeasuredCosts::now(vec![
            cost("gsd-band", Some(3.24), 300 * 1024),
            cost("chimes", None, 2 * 1024 * 1024),
        ]);
        let text = crate::progress::unpainted(&render_extension_costs(&costs));
        let lines: Vec<&str> = text.lines().collect();
        assert!(
            lines[0].contains("runs/min") && lines[0].contains("p95"),
            "{text}"
        );
        assert!(lines[0].trim_end().ends_with("memory"), "{text}");
        assert!(
            lines[1].contains("gsd-band") && lines[1].contains("6.2"),
            "{text}"
        );
        assert!(
            lines[1].contains("3.2 ms") && lines[1].ends_with("300 KiB"),
            "{text}"
        );
        assert!(
            lines[2].contains('–') && lines[2].ends_with("2.0 MiB"),
            "{text}"
        );
        assert!(
            lines[3].contains("as the workspace measured them just now"),
            "{text}"
        );
    }
}

#[cfg(test)]
mod held_back_tests {
    use uze_application::application::HeldBackNote;

    use super::render_held_back;

    #[test]
    fn each_hook_a_harness_holds_back_is_named_with_the_review_to_do() {
        let note = |name: &str| HeldBackNote {
            harness: "Codex".to_owned(),
            plugin: "guard@acme".to_owned(),
            capability: format!("package:guard@acme:hooks.json:{name}"),
            name: name.to_owned(),
            action: "open Codex and trust it on its hook review".to_owned(),
        };

        let text = render_held_back(&[note("protect-env"), note("format")]);

        assert!(text.contains("Waiting on you"), "{text}");
        assert!(
            text.contains("Codex  protect-env, format of guard@acme held back"),
            "{text}"
        );
        assert!(
            text.contains("open Codex and trust it on its hook review"),
            "{text}"
        );
        assert!(
            render_held_back(&[]).is_empty(),
            "nothing waits once trusted"
        );
    }
}
