//! The installed extensions as `uze status` lists them. Consent and enabling
//! are answered in the workspace alone (`extension-consent`).

use uze_application::{ExtensionCondition, ExtensionReport};

use crate::*;

/// Where a report's states are judged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StandingScope {
    /// In the place the command runs in: its project, or the folder
    /// itself where it is in none.
    Here,
    /// On the machine: enabled in which places, with no `here`.
    Machine,
}

/// The `Extensions` section of a report: one row per extension, its state
/// and what it wants, and a row below for each place it is enabled in
/// (machine scope), and for what of it needs a checkout. Empty when no
/// extension is installed.
pub(crate) fn render_extension_standings(
    reports: &[ExtensionReport],
    scope: StandingScope,
) -> String {
    if reports.is_empty() {
        return String::new();
    }
    let mut rows = Vec::new();
    for report in reports {
        rows.push(vec![
            report.identity().to_string(),
            condition_said(report.condition),
            condition_detail(report),
        ]);
        let below = |detail: String| vec![String::new(), String::new(), detail];
        if report.enabled_everywhere {
            rows.push(below(progress::label("enabled everywhere")));
        } else if scope == StandingScope::Machine {
            for project in &report.enabled_in {
                rows.push(below(format!(
                    "{} {}",
                    progress::label("enabled in"),
                    progress::path(project)
                )));
            }
        } else if report.condition == ExtensionCondition::Enabled && report.enabled_in.len() > 1 {
            rows.push(below(progress::label(format!(
                "also enabled in {}",
                count(report.enabled_in.len() - 1, "other place")
            ))));
        }
        if !report.needs_checkout.is_empty() {
            rows.push(below(format!(
                "{} {}",
                progress::label(format!("{}:", uze_application::NEEDS_A_CHECKOUT)),
                report.needs_checkout.join(", ")
            )));
        }
        if let Some(reason) = &report.checkout_refused {
            rows.push(below(progress::label(format!("absent here: {reason}"))));
        }
        for program in &report.programs {
            rows.push(below(match &program.path {
                Some(path) => format!("{} {}", program.name, progress::path(path)),
                None if program.packaged => {
                    format!("{} {}", program.name, progress::label(PACKAGED))
                }
                None => format!(
                    "{} {} {}",
                    progress::warning_icon(),
                    program.name,
                    progress::label(program.unresolved.as_deref().unwrap_or("not found"))
                ),
            }));
        }
        for host in report
            .grants
            .iter()
            .filter_map(|grant| grant.strip_prefix("net:"))
        {
            rows.push(below(format!("{} {host}", progress::label("reaches"))));
        }
        match report.confined {
            Some(true) => rows.push(below(progress::label("its programs run confined"))),
            Some(false) => rows.push(below(format!(
                "{} {}",
                progress::warning_icon(),
                progress::label("its programs run as you: this machine cannot confine them")
            ))),
            None => {}
        }
    }
    let mut text = progress::report_section("Extensions");
    text.push_str(&progress::aligned_rows(rows));
    text.push('\n');
    text
}

fn condition_said(condition: ExtensionCondition) -> String {
    let said = condition.said();
    match condition {
        ExtensionCondition::Enabled | ExtensionCondition::Consented => {
            format!("{} {said}", progress::success_icon())
        }
        ExtensionCondition::NotInstalled
        | ExtensionCondition::NeedsConsent
        | ExtensionCondition::NeedsEnabling
        | ExtensionCondition::Held => format!("{} {said}", progress::warning_icon()),
        ExtensionCondition::Broken => format!("{} {said}", progress::error_icon()),
        ExtensionCondition::FixturesOnly => progress::label(said),
    }
}

/// What a row adds to its state: the grants it wants, or wants anew, the
/// day a same-grant update was applied, or the first thing wrong with it.
fn condition_detail(report: &ExtensionReport) -> String {
    let grants = |grants: &[String]| grants.join(", ");
    match report.condition {
        ExtensionCondition::Held => {
            progress::label(format!("its update wants {}", grants(&report.new_grants)))
        }
        ExtensionCondition::Broken => {
            progress::label(report.errors.first().cloned().unwrap_or_default())
        }
        ExtensionCondition::FixturesOnly => String::new(),
        _ => {
            let mut detail = if report.grants.is_empty() {
                "runs a script".to_owned()
            } else {
                format!("wants {}", grants(&report.grants))
            };
            if let Some(day) = report.updated_on() {
                detail.push_str(&format!(" · updated {day}, same grants"));
            }
            progress::label(detail)
        }
    }
}

/// Where a program packaged with the extension is, as a row says it.
const PACKAGED: &str = "packaged with it";
