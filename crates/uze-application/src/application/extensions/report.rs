//! Each declared extension as the operator's surfaces report it: whose it
//! is, what it wants, and where it stands, on the machine or in one
//! project (`extension-consent`, "The operator can see each extension's
//! state"). The Marketplace, `uze status`, `uze inspect` and the
//! workspace's offer all read this one shape, so they say the same thing.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Serialize;
use uze_contract::{Clean, Identity};
use uze_core::acquisition::marketplace::Kind;
use uze_workspace::extensions::consent;

use super::{ExtensionPlace, ExtensionState, ProgramPin};
use crate::application::services::Extensions;

/// Where an extension stands, as one word a report prints.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExtensionCondition {
    /// Recommended by the project asked about and not on this machine. Only
    /// [`Extensions::offers`] says it: what is installed never does.
    NotInstalled,
    /// Runs nothing and reaches nothing: draws from its fixtures.
    FixturesOnly,
    /// Runs code nobody on this machine accepted.
    NeedsConsent,
    /// Consented to, and not switched on in the project asked about.
    NeedsEnabling,
    /// Consented to and switched on in the project asked about.
    Enabled,
    /// Consented to: the machine's answer, with no project asked about.
    Consented,
    /// An update wants grants nobody accepted.
    Held,
    /// Does not compile, so wants nothing anybody could accept.
    Broken,
}

impl ExtensionCondition {
    /// What a person reads for it.
    pub fn said(self) -> &'static str {
        match self {
            Self::NotInstalled => "not installed",
            Self::FixturesOnly => "runs nothing",
            Self::NeedsConsent => "needs consent",
            Self::NeedsEnabling => "needs enabling here",
            Self::Enabled => "enabled",
            Self::Consented => "consented",
            Self::Held => "held",
            Self::Broken => "does not compile",
        }
    }

    /// Whether the operator has something to answer for it here.
    pub fn awaits_the_operator(self) -> bool {
        matches!(
            self,
            Self::NotInstalled | Self::NeedsConsent | Self::NeedsEnabling | Self::Held
        )
    }
}

/// One declared extension, reported. Every text is its author's, cleaned
/// to be printed or drawn.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ExtensionReport {
    pub id: String,
    pub marketplace: String,
    /// What its manifest calls it, or its id when it does not compile.
    pub name: String,
    /// What it wants, as a manifest spells each grant.
    pub grants: Vec<String>,
    pub condition: ExtensionCondition,
    /// What a held update wants beyond what was accepted: its grants, then
    /// the rest of its reach (`exec:sh reads /etc/gsd`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub new_grants: Vec<String>,
    /// The places it is enabled in, by canonical root: a project's, or a
    /// folder's that belongs to none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub enabled_in: Vec<PathBuf>,
    /// Whether it is enabled everywhere, `enabled_in` or not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub enabled_everywhere: bool,
    /// Whether it wants a grant that reaches agents, which keeps it to the
    /// places named: it is never enabled everywhere.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reaches_agents: bool,
    /// Whether a source or an action of it is a script, which is what the
    /// operator is told allowing it runs.
    #[serde(skip)]
    pub runs_scripts: bool,
    /// When an update that wanted no new grant was last applied, in
    /// seconds since the epoch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<u64>,
    /// What of it needs a checkout, as its manifest spells each: read from
    /// the manifest, since only a run knows what a script reads.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs_checkout: Vec<String>,
    /// Why the place asked about is no checkout it may read, when some of
    /// it needs one: that part does not apply there, and the rest runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkout_refused: Option<String>,
    /// The operator put away the workspace's offer to enable it in the
    /// project asked about.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub offer_declined: bool,
    /// What its last compile said was wrong, one problem a line.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
    /// Each program its `exec:` grants name, pinned where it was consented
    /// to and as it would be pinned where it was not, then each program
    /// packaged with it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub programs: Vec<ProgramPin>,
    /// Whether those programs run confined, when it has any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confined: Option<bool>,
    /// Each preference it declares, at its value now.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub preferences: Vec<PreferenceRow>,
    /// The rows its bands take over each agent's pane, together, when it
    /// declares any: what enabling it costs every agent of the project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub band_rows: Option<u8>,
    /// The digest of the files this report was read from, when they
    /// compile: what a surface showing it hands to
    /// [`Extensions::consent`], so consent covers what was shown.
    #[serde(skip)]
    pub digest: Option<String>,
    /// Where its marketplace is read from, when the project declares one
    /// this machine does not know: installing it registers that.
    #[serde(skip)]
    pub registers: Option<String>,
}

/// One preference as the Marketplace lists and edits it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PreferenceRow {
    pub name: String,
    pub label: String,
    /// `text`, `number`, `toggle`, `choice` or `secret`, whose value is
    /// only whether it is set.
    pub kind: &'static str,
    pub value: serde_json::Value,
    /// A choice's values, in order; empty for any other kind.
    pub values: Vec<String>,
    /// What it holds until the operator says otherwise; nothing for a
    /// secret, which has no default to show.
    pub default: serde_json::Value,
    /// A number's bounds, when it declares them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
}

impl PreferenceRow {
    /// The value as the screen says it.
    pub fn said(&self) -> String {
        if self.is_secret() {
            return if self.value == serde_json::Value::Bool(true) {
                "set".to_owned()
            } else {
                "not set".to_owned()
            };
        }
        match &self.value {
            serde_json::Value::Bool(true) => "on".to_owned(),
            serde_json::Value::Bool(false) => "off".to_owned(),
            serde_json::Value::String(text) => text.clone(),
            other => other.to_string(),
        }
    }

    /// What the next press makes it, when one press is the whole answer:
    /// a toggle flipped, a choice moved on to its next value. `None` for a
    /// text or a number, which is typed.
    pub fn pressed(&self) -> Option<serde_json::Value> {
        match self.kind {
            "toggle" => Some(serde_json::Value::Bool(
                !self.value.as_bool().unwrap_or(false),
            )),
            "choice" => {
                let at = self
                    .values
                    .iter()
                    .position(|value| Some(value.as_str()) == self.value.as_str())
                    .map_or(0, |at| (at + 1) % self.values.len().max(1));
                self.values.get(at).cloned().map(serde_json::Value::String)
            }
            _ => None,
        }
    }

    /// Whether it is a secret: typed masked, never shown again.
    pub fn is_secret(&self) -> bool {
        self.kind == "secret"
    }

    /// What one step makes it, `forward` or back: a number one up or down,
    /// held within its bounds, a choice its next or previous value, a
    /// toggle flipped. `None` when the step changes nothing — a number at
    /// its bound — or the kind is typed rather than stepped.
    pub fn stepped(&self, forward: bool) -> Option<serde_json::Value> {
        match self.kind {
            "toggle" => self.pressed(),
            "choice" => {
                let count = self.values.len();
                if count == 0 {
                    return None;
                }
                let at = self
                    .values
                    .iter()
                    .position(|value| Some(value.as_str()) == self.value.as_str());
                let next = match (at, forward) {
                    (None, _) => 0,
                    (Some(at), true) => (at + 1) % count,
                    (Some(at), false) => (at + count - 1) % count,
                };
                (Some(next) != at).then(|| serde_json::Value::String(self.values[next].clone()))
            }
            "number" => {
                let now = self
                    .value
                    .as_f64()
                    .or_else(|| self.default.as_f64())
                    .unwrap_or(0.0);
                let next = self.clamped(if forward { now + 1.0 } else { now - 1.0 });
                (next != now).then(|| as_number(next))
            }
            _ => None,
        }
    }

    /// `number` held within this preference's bounds.
    fn clamped(&self, number: f64) -> f64 {
        let number = self.min.map_or(number, |min| number.max(min as f64));
        self.max.map_or(number, |max| number.min(max as f64))
    }

    /// `typed` as this preference's value: a number read as one, held
    /// within its bounds.
    pub fn typed(&self, typed: &str) -> Option<serde_json::Value> {
        match self.kind {
            "number" => {
                let typed = typed.trim();
                typed
                    .parse::<i64>()
                    .ok()
                    .map(|whole| whole as f64)
                    .or_else(|| typed.parse::<f64>().ok())
                    .filter(|number| number.is_finite())
                    .map(|number| as_number(self.clamped(number)))
            }
            "text" | "secret" => Some(serde_json::Value::String(typed.to_owned())),
            _ => None,
        }
    }
}

/// `value` as JSON, a whole number when it has no fraction.
fn as_number(value: f64) -> serde_json::Value {
    if value.fract() == 0.0 && value.abs() < i64::MAX as f64 {
        serde_json::Value::from(value as i64)
    } else {
        serde_json::Value::from(value)
    }
}

/// What of `manifest` works in a checkout alone: a program, which reads and
/// starts in it, the grants that are about its files, and each path an
/// `applies-when` looks for there.
fn needs_checkout(manifest: &uze_contract::Manifest) -> Vec<String> {
    use uze_contract::Grant;
    let grants = manifest.wants.iter().filter(|grant| {
        matches!(
            grant,
            Grant::ReadCheckout | Grant::OpenPath | Grant::Exec(_)
        )
    });
    let packaged = manifest.packaged_programs();
    let markers = manifest
        .surfaces
        .iter()
        .map(|surface| surface.applies_when.as_ref())
        .chain(
            manifest
                .sources
                .iter()
                .map(|source| source.applies_when.as_ref()),
        )
        .flatten();
    let mut parts: Vec<String> = Vec::new();
    for part in grants
        .map(|grant| grant.name().into_owned())
        .chain(packaged.into_iter().map(|file| format!("run ./{file}")))
        .chain(markers.map(|path| format!("applies-when {path}")))
        .map(|part| Clean::label(&part).into_string())
    {
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    parts
}

/// The rows `manifest`'s bands take over each agent's pane, together;
/// `None` when it declares none.
fn band_rows(manifest: &uze_contract::Manifest) -> Option<u8> {
    let rows = manifest
        .surfaces
        .iter()
        .filter_map(|surface| surface.band)
        .fold(0u8, |rows, band| rows.saturating_add(band.rows));
    (rows > 0).then_some(rows)
}

impl ExtensionReport {
    /// `identity` standing at `condition`, with nothing more known of it.
    fn named(identity: &Identity, condition: ExtensionCondition) -> Self {
        Self {
            name: Clean::label(&identity.id).into_string(),
            id: identity.id.clone(),
            marketplace: identity.marketplace.clone(),
            grants: Vec::new(),
            condition,
            new_grants: Vec::new(),
            enabled_in: Vec::new(),
            enabled_everywhere: false,
            reaches_agents: false,
            runs_scripts: false,
            updated_at: None,
            needs_checkout: Vec::new(),
            checkout_refused: None,
            offer_declined: false,
            errors: Vec::new(),
            programs: Vec::new(),
            confined: None,
            preferences: Vec::new(),
            band_rows: None,
            digest: None,
            registers: None,
        }
    }

    pub fn identity(&self) -> Identity {
        Identity {
            marketplace: self.marketplace.clone(),
            id: self.id.clone(),
        }
    }

    /// The day an update that wanted no new grant was applied, as
    /// `2026-10-26` in UTC.
    pub fn updated_on(&self) -> Option<String> {
        self.updated_at.map(utc_day)
    }
}

/// Where this machine keeps an extension's secrets, as the operator reads
/// it where they type one.
pub fn secrets_kept_in() -> &'static str {
    uze_workspace::extensions::secrets::kept_in()
}

/// What a grant lets an extension do, as the operator reads it before
/// accepting it.
pub fn grant_meaning(grant: &str) -> &'static str {
    match uze_contract::Grant::parse(grant) {
        Some(uze_contract::Grant::ReadCheckout) => "reads the checkout's files",
        Some(uze_contract::Grant::Clipboard) => "copies what you choose",
        Some(uze_contract::Grant::OpenPath) => "opens a checkout's file in its program",
        Some(uze_contract::Grant::Store) => "keeps state for this project or folder",
        Some(uze_contract::Grant::StoreGlobal) => "keeps state for this machine",
        Some(uze_contract::Grant::Exec(_)) => "runs this program on your machine",
        Some(uze_contract::Grant::Net(_)) => "HTTPS to this host, and no other",
        Some(uze_contract::Grant::OpenUrl(host)) => {
            if uze_contract::web::is_in_another_script(&host) {
                "a name in another script; opens in your browser when you press; the address may carry what it reads"
            } else {
                "opens in your browser when you press; the address may carry what it reads"
            }
        }
        Some(uze_contract::Grant::Resident) => "stays running while open, reads your keys",
        Some(uze_contract::Grant::AgentObserve) => "sees the agents and what they do",
        Some(uze_contract::Grant::AgentPrompt) => "prompts an agent when you press it, shown first",
        Some(uze_contract::Grant::AgentPromptAuto) => "prompts an agent alone, a few times an hour",
        Some(uze_contract::Grant::AgentRestart) => "restarts an agent, after asking you",
        Some(uze_contract::Grant::Notify) => "notifies you, a few times a minute",
        Some(uze_contract::Grant::Mcp { .. }) => "calls this tool of a plugin's MCP server",
        None => "a grant this build does not know",
    }
}

/// `seconds` since the epoch as its UTC day, `YYYY-MM-DD`.
fn utc_day(seconds: u64) -> String {
    // Howard Hinnant's civil-from-days, March-based so the leap day ends
    // the year.
    let days = (seconds / 86_400) as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

impl Extensions<'_> {
    /// Every extension installed here, reported for
    /// where an agent stands (`here`, from [`Self::place_here`]), or for the
    /// machine with `None`. Applies an update that wants no new grant as it
    /// finds one, as [`Self::standings`] does.
    #[tracing::instrument(name = "extensions.reports", skip_all)]
    pub fn reports(&self, here: Option<&ExtensionPlace>) -> Vec<ExtensionReport> {
        let project = here.map(|here| here.root.as_path());
        self.installed()
            .into_iter()
            .map(|installed| {
                let identity = installed.identity.clone();
                let key = identity.to_string();
                let mut report = ExtensionReport::named(&identity, ExtensionCondition::Broken);
                report.offer_declined = project
                    .is_some_and(|project| consent::offer_declined(&self.0.home, &key, project));
                let load = match self.load(&installed) {
                    Ok(load) => load,
                    Err(diagnostics) => {
                        report.errors = diagnostics
                            .iter()
                            .map(|diagnostic| Clean::text(&diagnostic.to_string()).into_string())
                            .collect();
                        return report;
                    }
                };
                let manifest = &load.compiled.manifest;
                if !manifest.name.trim().is_empty() {
                    report.name = Clean::label(&manifest.name).into_string();
                }
                report.band_rows = band_rows(manifest);
                report.digest = Some(load.digest.clone());
                report.grants = manifest
                    .wants
                    .iter()
                    .map(|grant| grant.name().into_owned())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect();
                // With no project asked about, a path that is no project
                // is judged: enabled nowhere, so consented is all it says.
                let judged_in = project.unwrap_or_else(|| Path::new(""));
                report.condition = match self.judged(&load, judged_in) {
                    Ok(ExtensionState::FixturesOnly) => ExtensionCondition::FixturesOnly,
                    Ok(ExtensionState::NeedsConsent { .. }) => ExtensionCondition::NeedsConsent,
                    Ok(held @ ExtensionState::Held { .. }) => {
                        report.new_grants = held.wanted_anew();
                        ExtensionCondition::Held
                    }
                    Ok(ExtensionState::NeedsEnabling | ExtensionState::Enabled)
                        if project.is_none() =>
                    {
                        ExtensionCondition::Consented
                    }
                    Ok(ExtensionState::NeedsEnabling) => ExtensionCondition::NeedsEnabling,
                    Ok(ExtensionState::Enabled) => ExtensionCondition::Enabled,
                    Err(error) => {
                        report.errors = vec![Clean::text(&error.to_string()).into_string()];
                        ExtensionCondition::Broken
                    }
                };
                report.preferences = super::preferences::rows(
                    &self.0.home,
                    &key,
                    &manifest.preferences,
                    &uze_workspace::extensions::secrets::set_names(&self.0.home, &identity),
                );
                report.reaches_agents = super::consent::reaches_agents(manifest);
                report.runs_scripts = super::consent::runs_scripts(manifest);
                let recorded = consent::consent(&self.0.home, &key);
                if super::consent::runs_programs(manifest) {
                    let consented = recorded
                        .as_ref()
                        .is_some_and(|consent| consent.exec_paths.is_some())
                        && report.condition != ExtensionCondition::NeedsConsent;
                    report.programs = if consented {
                        self.pinned_programs(&identity).unwrap_or_default()
                    } else {
                        super::consent::resolve_programs(manifest, &self.0.home)
                    };
                    let confines = super::confinement().is_available();
                    report.confined = Some(match &recorded {
                        Some(consent) if consented => {
                            consent.enforced_at_accept == Some(true) && confines
                        }
                        _ => confines,
                    });
                }
                if let Some(recorded) = recorded {
                    report.enabled_everywhere = recorded.enabled_everywhere;
                    report.enabled_in = recorded.enabled_in.into_iter().collect();
                    report.updated_at = recorded.updated_at;
                }
                report.needs_checkout = needs_checkout(manifest);
                if let Some(here) = here.filter(|_| !report.needs_checkout.is_empty()) {
                    report.checkout_refused = here
                        .checkout_for(|owner| self.runs_in(&load, owner))
                        .err()
                        .map(|refused| refused.reason());
                }
                report
            })
            .collect()
    }

    /// The extensions the project rooted at `root` recommends, and what it
    /// wrote that names none. Nothing when its file cannot be read, which
    /// whatever reads that file says.
    pub fn recommended(&self, root: &Path) -> uze_workspace::declaration::Recommended {
        uze_workspace::declaration::recommended(root).unwrap_or_default()
    }

    /// What the workspace offers where a project opens, `here` being where an
    /// agent stands in it: each extension the project recommends that is not
    /// installed or not enabled there, unless the operator put the offer away
    /// there before.
    #[tracing::instrument(name = "extensions.offers", skip_all)]
    pub fn offers(&self, here: &ExtensionPlace) -> Vec<ExtensionReport> {
        let recommended = self.recommended(&here.root).extensions;
        if recommended.is_empty() {
            return Vec::new();
        }
        let mut offers = self.reports(Some(here));
        for identity in &recommended {
            if !offers.iter().any(|report| report.identity() == *identity) {
                offers.push(self.to_install(identity, &here.root));
            }
        }
        offers.retain(|offer| {
            recommended.contains(&offer.identity())
                && offer.condition.awaits_the_operator()
                && !offer.offer_declined
        });
        offers
    }

    /// `identity`, which `project` recommends and this machine lacks, as its
    /// marketplace describes it: by name alone while no marketplace here
    /// offers it.
    fn to_install(&self, identity: &Identity, project: &Path) -> ExtensionReport {
        let mut offer = ExtensionReport::named(identity, ExtensionCondition::NotInstalled);
        offer.offer_declined =
            consent::offer_declined(&self.0.home, &identity.to_string(), project);
        offer.registers = self
            .0
            .project()
            .unknown_marketplace(project, &identity.marketplace);
        let listing = self
            .0
            .marketplace()
            .offered(&[Kind::Extension], |marketplace| {
                marketplace == identity.marketplace
            })
            .ok()
            .and_then(|mut offered| offered.pop()?.listings.extensions.remove(&identity.id));
        if let Some(listing) = listing {
            if !listing.name.is_empty() {
                offer.name = listing.name;
            }
            offer.grants = listing.wants;
        }
        offer
    }

    /// Records that the operator put away the offer of `identity`
    /// in the project rooted at `project`: the workspace does not make it
    /// there again, and the Marketplace still does.
    #[tracing::instrument(name = "extensions.decline_offer", skip_all, fields(extension = %identity), err)]
    pub fn decline_offer(&self, identity: &Identity, project: &Path) -> uze_core::Result<bool> {
        consent::decline_offer(&self.0.home, &identity.to_string(), project)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::Asker;
    use crate::application::extensions::runner::World;

    fn report_of(world: &World, directory: Option<&Path>) -> ExtensionReport {
        let here = directory.map(|directory| world.stands(directory));
        world
            .app
            .extensions()
            .reports(here.as_ref())
            .into_iter()
            .find(|report| report.id == "gsd-band")
            .unwrap()
    }

    fn offered(world: &World) -> Vec<String> {
        world
            .app
            .extensions()
            .offers(&world.stands(&world.checkout))
            .iter()
            .map(|report| report.identity().to_string())
            .collect()
    }

    fn recommend_the_band(world: &World) {
        fs::write(
            world.checkout.join("agents.yaml"),
            "workspace:\n  recommends: [gsd-band@studio]\nmarketplaces:\n  studio:\n    path: ../market\n",
        )
        .unwrap();
    }

    #[test]
    fn an_update_is_dated_by_its_utc_day() {
        assert_eq!(utc_day(0), "1970-01-01");
        assert_eq!(utc_day(1_830_297_600), "2028-01-01");
        assert_eq!(utc_day(1_835_395_200), "2028-02-29");
        assert_eq!(utc_day(1_792_972_800), "2026-10-26");
    }

    #[test]
    fn a_report_follows_the_extension_from_consent_to_enabled() {
        let world = World::new("report-states");
        let here = report_of(&world, Some(&world.checkout));
        assert_eq!(here.condition, ExtensionCondition::NeedsConsent);
        assert_eq!(here.grants, ["read:checkout"]);
        assert_eq!(here.identity().to_string(), "gsd-band@studio");
        assert_eq!(here.name, "GSD");

        world
            .app
            .extensions()
            .consent(
                &world.band(),
                &world.app.extensions().digest(&world.band()).unwrap(),
                Asker::Operator,
            )
            .unwrap();
        assert_eq!(
            report_of(&world, Some(&world.checkout)).condition,
            ExtensionCondition::NeedsEnabling
        );
        assert_eq!(
            report_of(&world, None).condition,
            ExtensionCondition::Consented,
            "the machine has no `here`"
        );

        world
            .app
            .extensions()
            .enable(&world.band(), &world.checkout, Asker::Operator)
            .unwrap();
        let enabled = report_of(&world, Some(&world.checkout));
        assert_eq!(enabled.condition, ExtensionCondition::Enabled);
        assert_eq!(enabled.enabled_in.len(), 1);
        assert_eq!(enabled.checkout_refused, None);
        assert!(enabled.runs_scripts);
        let fixtures_only = world
            .app
            .extensions()
            .reports(None)
            .into_iter()
            .find(|report| report.id == "gsd-panel")
            .unwrap();
        assert_eq!(fixtures_only.condition, ExtensionCondition::FixturesOnly);
        assert!(!fixtures_only.runs_scripts);
    }

    #[test]
    fn a_widened_update_is_held_naming_the_new_grant_and_a_same_set_one_says_when() {
        let world = World::new("report-held");
        world.enabled();
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();

        fs::write(
            world.band.join("state.uze"),
            "<script>\nfn answer(i, c) { #{ data: #{} } }\n</script>\n",
        )
        .unwrap();
        let updated = report_of(&world, Some(&world.checkout));
        assert_eq!(updated.condition, ExtensionCondition::Enabled);
        assert!(updated.updated_at.is_some(), "{updated:?}");

        fs::write(
            &manifest,
            text.replace(
                "wants \"read:checkout\"",
                "wants \"read:checkout\" \"clipboard\"",
            ),
        )
        .unwrap();
        let held = report_of(&world, Some(&world.checkout));
        assert_eq!(held.condition, ExtensionCondition::Held);
        assert_eq!(held.new_grants, ["clipboard"]);
    }

    #[test]
    fn a_home_directory_is_no_checkout_and_the_report_says_so() {
        let world = World::new("report-home");
        world.enabled();
        let mut world = world;
        world.around.home = Some(world.checkout.clone());
        let report = report_of(&world, Some(&world.checkout));
        assert_eq!(
            report.checkout_refused.as_deref(),
            Some("your home directory is not a checkout")
        );
    }

    /// The report judges the directory an agent stands in, as the runner
    /// does, never the root of the place it belongs to: under an
    /// `agents.yaml` in the home directory, a repository is still read.
    #[test]
    fn the_report_says_of_a_directory_what_the_runner_does_there() {
        let world = World::new("report-as-runner");
        let home = world.folder("");
        fs::write(home.join("agents.yaml"), "plugins: {}\n").unwrap();
        let api = world.folder("src/api");
        fs::create_dir_all(api.join(".planning")).unwrap();
        fs::write(api.join(".planning/STATE.md"), "one").unwrap();
        uze_testkit::git::isolated_git_in(&api, &["init", "-q"]);
        let (docs, nested) = (world.folder("docs"), world.nested());
        world.enabled_in(&home);
        world.enabled_in(&nested);

        let runner = crate::ExtensionRunner::new();
        for directory in [&api, &docs, &nested] {
            let refused = match world.ask(&runner, &world.state_from(directory)) {
                uze_contract::Answer::Answered { .. } => None,
                uze_contract::Answer::NotHere { reason } => Some(reason),
                other => panic!("{other:?}"),
            };
            assert_eq!(refused.is_none(), directory == &api, "{refused:?}");
            assert_eq!(
                report_of(&world, Some(directory)).checkout_refused,
                refused,
                "{}",
                directory.display()
            );
        }
    }

    /// The sentence is said only of an extension with a part that needs a
    /// checkout, and that part is named.
    #[test]
    fn what_needs_a_checkout_is_read_from_the_manifest() {
        let world = World::new("report-needs");
        world.enabled();
        let folder = world.scratch.join("folder");
        fs::create_dir_all(&folder).unwrap();
        let here = report_of(&world, Some(&folder));
        assert_eq!(here.needs_checkout, ["read:checkout"]);
        assert!(here.checkout_refused.is_some());
        assert_eq!(
            report_of(&world, None).checkout_refused,
            None,
            "the machine is no place"
        );

        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            text.replace(
                "wants \"read:checkout\"",
                "wants \"store\" \"open-url:gitlab.com\"",
            ),
        )
        .unwrap();
        let fetches = report_of(&world, Some(&folder));
        assert!(fetches.needs_checkout.is_empty(), "{fetches:?}");
        assert_eq!(fetches.checkout_refused, None);
    }

    #[test]
    fn the_offer_is_made_where_it_is_recommended_until_it_is_put_away() {
        let world = World::new("report-offers");
        assert!(offered(&world).is_empty(), "the project recommends nothing");

        recommend_the_band(&world);
        assert_eq!(offered(&world), ["gsd-band@studio"]);

        assert!(
            world
                .app
                .extensions()
                .decline_offer(&world.band(), &world.checkout)
                .unwrap()
        );
        assert!(
            offered(&world).is_empty(),
            "not again after it was put away"
        );
        assert!(report_of(&world, Some(&world.checkout)).offer_declined);
    }

    /// One the machine lacks is offered with what its catalogue says it asks
    /// for, and is as quiet once put away.
    #[test]
    fn a_recommended_extension_that_is_not_installed_is_offered() {
        let world = World::new("report-offer-missing");
        recommend_the_band(&world);
        let extensions = world.app.extensions();
        extensions.remove(&world.band()).unwrap();

        let offers = extensions.offers(&world.stands(&world.checkout));
        let [offer] = offers.as_slice() else {
            panic!("{offers:?}");
        };
        assert_eq!(offer.condition, ExtensionCondition::NotInstalled);
        assert_eq!(offer.name, "GSD");
        assert_eq!(offer.grants, ["read:checkout"]);
        assert_eq!(offer.registers, None, "its marketplace is known");

        extensions
            .decline_offer(&world.band(), &world.checkout)
            .unwrap();
        assert!(offered(&world).is_empty());
    }

    /// A project that means another repository by a name this machine knows
    /// installs from neither.
    #[test]
    fn a_recommendation_never_overrules_the_marketplace_this_machine_knows() {
        let world = World::new("report-offer-conflict");
        let extensions = world.app.extensions();
        extensions.remove(&world.band()).unwrap();
        fs::write(
            world.checkout.join("agents.yaml"),
            "workspace:\n  recommends: [gsd-band@studio]\nmarketplaces:\n  studio:\n    git: https://example.com/other.git\n",
        )
        .unwrap();

        let refused = extensions.install_recommended(&world.band(), &world.checkout);

        assert!(
            matches!(refused, Err(uze_core::UzeError::MarketplaceConflict { .. })),
            "{refused:?}"
        );
        assert!(
            extensions
                .reports(None)
                .iter()
                .all(|report| report.id != "gsd-band")
        );
    }

    #[test]
    fn an_enabled_extension_is_not_offered() {
        let world = World::new("report-offer-enabled");
        recommend_the_band(&world);
        world.enabled();
        assert!(offered(&world).is_empty());
    }

    #[test]
    fn the_rows_a_manifests_bands_take_are_summed_and_none_without_a_band() {
        let surface = |slot, band| uze_contract::SurfaceDecl {
            id: "s".to_owned(),
            slot,
            view: "s.uze".to_owned(),
            source: "s".to_owned(),
            title: None,
            band,
            bar: None,
            drawer: None,
            applies_when: None,
        };
        let band = |rows| {
            Some(uze_contract::BandDecl {
                rows,
                place: uze_contract::BandPlace::Top,
            })
        };
        let mut manifest = uze_contract::Manifest {
            protocol: 1,
            id: "gsd-band".to_owned(),
            name: "GSD".to_owned(),
            description: String::new(),
            surfaces: vec![surface(uze_contract::Slot::View, None)],
            needs: Vec::new(),
            wants: Vec::new(),
            sources: Vec::new(),
            actions: Vec::new(),
            exec: Vec::new(),
            preferences: Vec::new(),
            sprites: Vec::new(),
            icons: Vec::new(),
            mcp: Vec::new(),
        };
        assert_eq!(band_rows(&manifest), None);
        manifest
            .surfaces
            .push(surface(uze_contract::Slot::Band, band(2)));
        manifest
            .surfaces
            .push(surface(uze_contract::Slot::Band, band(4)));
        assert_eq!(band_rows(&manifest), Some(6));
    }

    fn minutes(value: i64) -> PreferenceRow {
        PreferenceRow {
            name: "minutes".to_owned(),
            label: "Minutes in a session".to_owned(),
            kind: "number",
            value: serde_json::json!(value),
            values: Vec::new(),
            default: serde_json::json!(25),
            min: Some(1),
            max: Some(90),
        }
    }

    #[test]
    fn a_number_steps_by_one_and_stops_at_its_bounds() {
        assert_eq!(minutes(25).stepped(true), Some(serde_json::json!(26)));
        assert_eq!(minutes(25).stepped(false), Some(serde_json::json!(24)));
        assert_eq!(minutes(90).stepped(true), None, "at its max");
        assert_eq!(minutes(1).stepped(false), None, "at its min");
    }

    #[test]
    fn a_typed_number_is_held_within_its_bounds() {
        assert_eq!(minutes(25).typed("120"), Some(serde_json::json!(90)));
        assert_eq!(minutes(25).typed("0"), Some(serde_json::json!(1)));
        assert_eq!(minutes(25).typed("2.5"), Some(serde_json::json!(2.5)));
        assert_eq!(minutes(25).typed("many"), None);
    }

    #[test]
    fn a_choice_steps_both_ways_round_its_values() {
        let row = PreferenceRow {
            name: "theme".to_owned(),
            label: "Theme".to_owned(),
            kind: "choice",
            value: serde_json::json!("light"),
            values: vec!["light".to_owned(), "dark".to_owned(), "auto".to_owned()],
            default: serde_json::json!("dark"),
            min: None,
            max: None,
        };
        assert_eq!(row.stepped(true), Some(serde_json::json!("dark")));
        assert_eq!(row.stepped(false), Some(serde_json::json!("auto")));
    }

    /// The civil calendar's century and era turns: a year divisible by 100
    /// is no leap year unless 400 divides it too.
    #[test]
    fn an_update_is_dated_across_century_turns() {
        assert_eq!(utc_day(951_782_400), "2000-02-29");
        assert_eq!(utc_day(951_868_800), "2000-03-01");
        assert_eq!(utc_day(4_107_456_000), "2100-02-28");
        assert_eq!(utc_day(4_107_542_400), "2100-03-01");
        assert_eq!(utc_day(13_574_563_200), "2400-02-29");
    }

    fn row(kind: &'static str, value: serde_json::Value, values: &[&str]) -> PreferenceRow {
        PreferenceRow {
            name: "pref".to_owned(),
            label: "Pref".to_owned(),
            kind,
            value,
            values: values.iter().map(|value| (*value).to_owned()).collect(),
            default: serde_json::Value::Null,
            min: None,
            max: None,
        }
    }

    #[test]
    fn a_press_flips_a_toggle_and_moves_a_choice_round_its_values() {
        let toggle = |value| row("toggle", value, &[]);
        assert_eq!(toggle(true.into()).pressed(), Some(false.into()));
        assert_eq!(toggle(false.into()).pressed(), Some(true.into()));
        assert_eq!(toggle(serde_json::Value::Null).pressed(), Some(true.into()));
        assert_eq!(toggle(true.into()).stepped(true), Some(false.into()));

        let choice = |value: &str| row("choice", value.into(), &["light", "dark", "auto"]);
        assert_eq!(choice("light").pressed(), Some("dark".into()));
        assert_eq!(choice("dark").pressed(), Some("auto".into()));
        assert_eq!(choice("auto").pressed(), Some("light".into()), "round");
        assert_eq!(choice("unknown").pressed(), Some("light".into()));

        assert_eq!(row("text", "a".into(), &[]).pressed(), None, "typed");
        assert_eq!(row("number", 3.into(), &[]).pressed(), None, "typed");
    }

    #[test]
    fn a_secret_says_only_whether_it_is_set() {
        let secret = |set: bool| row("secret", set.into(), &[]);
        assert!(secret(true).is_secret());
        assert!(!row("text", "a".into(), &[]).is_secret());
        assert_eq!(secret(true).said(), "set");
        assert_eq!(secret(false).said(), "not set");
        assert_eq!(row("toggle", true.into(), &[]).said(), "on");
        assert_eq!(row("text", "week".into(), &[]).said(), "week");
    }

    #[test]
    fn text_and_a_secret_are_typed_as_they_are() {
        assert_eq!(row("text", "".into(), &[]).typed("a b"), Some("a b".into()));
        assert_eq!(
            row("secret", false.into(), &[]).typed("ghp_x"),
            Some("ghp_x".into())
        );
        assert_eq!(row("toggle", true.into(), &[]).typed("on"), None);
    }

    /// A number too large for a whole one stays a number.
    #[test]
    fn a_number_past_the_whole_numbers_stays_a_number() {
        let past = 2f64.powi(63);
        assert_eq!(as_number(past), serde_json::Value::from(past));
        assert_eq!(as_number(3.0), serde_json::json!(3));
    }

    #[test]
    fn every_condition_and_every_grant_reads_as_its_own() {
        use ExtensionCondition as Condition;
        let conditions = [
            Condition::FixturesOnly,
            Condition::NeedsConsent,
            Condition::NeedsEnabling,
            Condition::Enabled,
            Condition::Consented,
            Condition::Held,
            Condition::Broken,
        ];
        let said: BTreeSet<&str> = conditions
            .iter()
            .map(|condition| condition.said())
            .collect();
        assert_eq!(said.len(), conditions.len(), "{said:?}");
        assert!(said.iter().all(|text| !text.trim().is_empty()));

        let unknown = grant_meaning("not-a-grant");
        for grant in [
            "read:checkout",
            "exec:sh",
            "store",
            "agent:observe",
            "open-url:gitlab.com",
        ] {
            let meaning = grant_meaning(grant);
            assert!(!meaning.trim().is_empty(), "{grant}");
            assert_ne!(meaning, unknown, "{grant}");
        }
        let plain = grant_meaning("open-url:gitlab.com");
        let other_script = grant_meaning("open-url:xn--80ak6aa92e.com");
        assert!(
            plain.contains("the address may carry what it reads"),
            "{plain}"
        );
        assert!(!plain.contains("another script"), "{plain}");
        assert_eq!(other_script, format!("a name in another script; {plain}"));
        assert_ne!(plain, grant_meaning("net:gitlab.com"));
    }

    #[test]
    fn a_report_says_the_day_it_was_updated() {
        let world = World::new("report-day");
        let mut report = report_of(&world, None);
        assert_eq!(report.updated_on(), None);
        report.updated_at = Some(1_792_972_800);
        assert_eq!(report.updated_on().as_deref(), Some("2026-10-26"));
    }

    #[test]
    fn the_place_here_is_the_project_a_path_sits_in_or_the_path_itself() {
        let world = World::new("report-place-here");
        let extensions = world.app.extensions();
        let here = |path: &Path| {
            extensions.place_here_over(path, |path| {
                crate::application::extensions::checkout::extension_checkout(path, &world.around)
            })
        };
        let inside = here(&world.checkout.join(".planning")).unwrap();
        assert_eq!(inside.root, world.checkout);
        assert_eq!(inside.checkout_for(|_| false).unwrap().root, world.checkout);
        let folder = world.scratch.join("folder");
        fs::create_dir_all(&folder).unwrap();
        let outside = here(&folder).unwrap();
        assert_eq!(outside.root, folder);
        assert_eq!(
            outside.checkout_for(|_| true),
            Err(crate::NotACheckout::OutsideGit(folder.clone()))
        );
        assert_eq!(here(&folder.join("absent")), None);
    }

    /// Asked as the workspace asks, an extension still awaiting consent is
    /// offered where it is recommended.
    #[test]
    fn the_workspace_offers_what_awaits_consent_where_it_is_recommended() {
        let world = World::new("report-offers-machine");
        recommend_the_band(&world);
        let offered: Vec<String> = world
            .app
            .extensions()
            .offers(&world.app.extensions().place_here(&world.checkout).unwrap())
            .iter()
            .map(|report| report.identity().to_string())
            .collect();
        assert_eq!(offered, ["gsd-band@studio"]);
    }

    /// Has the band want `exec:sh`, declared to read `/etc/gsd`.
    fn wants_sh(world: &World) {
        let manifest = world.band.join("extension.kdl");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            format!(
                "{}\nexec \"sh\" {{\n    reads \"/etc/gsd\"\n}}\n",
                text.replace(
                    "wants \"read:checkout\"",
                    "wants \"read:checkout\" \"exec:sh\""
                )
            ),
        )
        .unwrap();
    }

    /// Once consented to, a program is reported where its consent pinned
    /// it, and as running unconfined when it was accepted unconfined.
    #[test]
    fn a_consented_program_is_reported_as_it_was_accepted() {
        let world = World::new("report-pinned-program");
        wants_sh(&world);
        let extensions = world.app.extensions();
        let pinned = world.checkout.with_file_name("pinned").join("sh");
        consent::accept(
            &world.app.home,
            &world.band().to_string(),
            &consent::Wants {
                grants: ["exec:sh".to_owned(), "read:checkout".to_owned()].into(),
                reads: [("sh".to_owned(), ["/etc/gsd".to_owned()].into())].into(),
                packaged: BTreeSet::new(),
            },
            &extensions.digest(&world.band()).unwrap(),
            1,
            Some(consent::Pinned {
                paths: [("sh".to_owned(), pinned.clone())].into(),
                enforced: false,
            }),
        )
        .unwrap();

        let report = report_of(&world, Some(&world.checkout));
        assert_eq!(report.condition, ExtensionCondition::NeedsEnabling);
        let paths: Vec<_> = report.programs.iter().map(|pin| pin.path.clone()).collect();
        assert_eq!(paths, [Some(pinned)]);
        assert_eq!(report.confined, Some(false), "accepted unconfined");
    }

    /// An update that brings a program nobody accepted reports it as it
    /// would be pinned now, and as this machine would run it.
    #[test]
    fn a_program_an_update_brings_is_reported_as_it_would_run_now() {
        let world = World::new("report-held-program");
        world.enabled();
        wants_sh(&world);
        let extensions = world.app.extensions();

        let report = report_of(&world, Some(&world.checkout));
        assert_eq!(report.condition, ExtensionCondition::Held);
        let would = extensions.programs_to_pin(&world.band()).unwrap();
        assert_eq!(report.programs, would);
        assert_eq!(report.confined, Some(crate::confinement().is_available()));
    }
}
