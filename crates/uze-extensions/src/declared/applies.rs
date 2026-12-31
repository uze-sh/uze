//! Where a surface or a source applies: `applies-when`, for the checkouts
//! holding the path it names (`applies-when=".planning"`), and what the
//! host answered [`uze_contract::Answer::NotHere`], for want of a checkout.
//! What does not apply draws nothing and is nobody's to answer; only a view
//! already open says why, where its data would be.
//!
//! Whether a checkout holds the path is one bit the engine asks the host
//! for ([`crate::Host::checkout_has`]), off the drawing thread, and keeps
//! per checkout and path, asking again once [`RECHECK`] has passed so a
//! marker an agent creates is seen without a restart. Until the bit is
//! known the surface or source does not apply: a band that showed and then
//! vanished would resize the agent's pane twice for nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use uze_contract::Slot;

use super::DeclaredExtension;
use crate::contract::{Job, Opaque};

/// How long a checkout's answer about a path stands before it is asked
/// again.
pub const RECHECK: Duration = Duration::from_secs(10);

/// What a directory holds once it became a repository: the same bit, asked
/// for a source that found none there.
const REPOSITORY: &str = ".git";

/// The sources that needed a checkout where there was none.
#[derive(Default)]
pub(super) struct Absent(BTreeMap<(String, PathBuf), Missed>);

struct Missed {
    reason: String,
    /// What it was asked with, and when, on the host's clock.
    input: serde_json::Value,
    at: Option<Instant>,
}

impl Absent {
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    pub(super) fn remove(&mut self, source: &str, directory: &Path) {
        self.0.remove(&(source.to_owned(), directory.to_path_buf()));
    }

    fn reason(&self, source: &str, directory: &Path) -> Option<&str> {
        self.0
            .get(&(source.to_owned(), directory.to_path_buf()))
            .map(|missed| missed.reason.as_str())
    }

    /// Whether what `source` answered in `directory` still stands for the
    /// same question, so coming back there asks nothing again at once.
    pub(super) fn stands(
        &self,
        source: &str,
        directory: &Path,
        input: &serde_json::Value,
        now: Option<Instant>,
    ) -> bool {
        self.0
            .get(&(source.to_owned(), directory.to_path_buf()))
            .is_some_and(|missed| {
                missed.input == *input
                    && missed
                        .at
                        .zip(now)
                        .is_none_or(|(at, now)| now.saturating_duration_since(at) < RECHECK)
            })
    }
}

/// What the engine knows of each (checkout, path).
#[derive(Default)]
pub(super) struct Markers {
    known: BTreeMap<(PathBuf, String), Known>,
    /// Asked and not yet answered.
    out: BTreeSet<(PathBuf, String)>,
}

struct Known {
    present: bool,
    /// When it was answered, on the host's clock; `None` before a host
    /// counts time, which never asks again.
    at: Option<Instant>,
}

/// A host's answer about one (checkout, path).
pub(super) struct MarkerAnswer {
    checkout: PathBuf,
    marker: String,
    present: bool,
}

/// Why a source that does not apply has no data, said on its surfaces.
fn reason(marker: &str) -> String {
    format!("Not for this checkout: it has no {marker}")
}

impl Markers {
    fn present(&self, checkout: &Path, marker: &str) -> Option<bool> {
        self.known
            .get(&(checkout.to_path_buf(), marker.to_owned()))
            .map(|known| known.present)
    }
}

impl DeclaredExtension {
    /// Whether `surface` applies where it stands now: when it holds the
    /// path it names, if it names one, and its source is not known to be
    /// for elsewhere.
    pub(super) fn surface_applies(&self, surface: &str) -> bool {
        let Some(decl) = self.compiled.manifest.surface(surface) else {
            return false;
        };
        if self.not_here_on(surface).is_some() {
            return false;
        }
        let Some(marker) = &decl.applies_when else {
            return true;
        };
        if self.every_path_there {
            return true;
        }
        self.checkout_of_surface(surface)
            .is_some_and(|checkout| self.markers.present(&checkout, marker) == Some(true))
    }

    /// Why `surface`'s source does not apply where the surface stands, once
    /// that is known.
    pub(super) fn not_here_on(&self, surface: &str) -> Option<String> {
        let source = &self.compiled.manifest.surface(surface)?.source;
        let directory = self.checkout_of_surface(surface)?;
        let marker = self.compiled.manifest.source(source)?.applies_when.as_ref();
        if let Some(marker) = marker.filter(|_| !self.every_path_there)
            && self.markers.present(&directory, marker) == Some(false)
        {
            return Some(reason(marker));
        }
        self.not_here.reason(source, &directory).map(str::to_owned)
    }

    /// Why `source` does not apply on a surface showing it now.
    pub fn not_here(&self, source: &str) -> Option<String> {
        self.compiled
            .manifest
            .surfaces
            .iter()
            .filter(|decl| decl.source == source)
            .find_map(|decl| self.not_here_on(&decl.id))
    }

    /// `source` needed a checkout in `directory`, where `reason` says there
    /// is none. What it answered elsewhere is kept for when that is in
    /// front again.
    pub(super) fn absent_here(
        &mut self,
        source: String,
        directory: PathBuf,
        input: serde_json::Value,
        reason: String,
    ) {
        if self.withheld.remove(&source).is_some() {
            self.digests.remove(&source);
        }
        let at = self.now;
        self.not_here
            .0
            .insert((source, directory), Missed { reason, input, at });
    }

    /// Whether `source` may be asked about `checkout`: not before it is
    /// known to hold the path the source names.
    pub(super) fn source_applies(&mut self, source: &str, checkout: &Path) -> bool {
        let Some(marker) = self
            .compiled
            .manifest
            .source(source)
            .and_then(|declared| declared.applies_when.clone())
        else {
            return true;
        };
        if self.every_path_there {
            return true;
        }
        let present = self.markers.present(checkout, &marker);
        if present == Some(false) {
            self.asked.remove(source);
        }
        present == Some(true)
    }

    fn checkout_of_surface(&self, surface: &str) -> Option<PathBuf> {
        let decl = self.compiled.manifest.surface(surface)?;
        match decl.slot {
            Slot::View => self.opened.get(surface).or(self.in_front.as_ref()).cloned(),
            _ => self.in_front.clone(),
        }
    }

    /// Every (checkout, path) the surfaces and the shown sources need now.
    fn markers_wanted(&self) -> BTreeSet<(PathBuf, String)> {
        let surfaces = self.compiled.manifest.surfaces.iter().filter_map(|decl| {
            let marker = decl.applies_when.clone()?;
            Some((self.checkout_of_surface(&decl.id)?, marker))
        });
        let sources = self
            .shown_sources()
            .into_iter()
            .filter_map(|(source, checkout, _)| {
                let marker = self
                    .compiled
                    .manifest
                    .source(&source)?
                    .applies_when
                    .clone()?;
                Some((checkout, marker))
            });
        let missed = self
            .shown_sources()
            .into_iter()
            .filter(|(source, directory, _)| self.not_here.reason(source, directory).is_some())
            .map(|(_, directory, _)| (directory, REPOSITORY.to_owned()));
        surfaces.chain(sources).chain(missed).collect()
    }

    /// A question to the host for each wanted (checkout, path) not known,
    /// or known for longer than [`RECHECK`], and not already out.
    pub(super) fn marker_jobs(&mut self) -> Vec<Job> {
        let now = self.now;
        let due: Vec<(PathBuf, String)> = self
            .markers_wanted()
            .into_iter()
            .filter(|wanted| !self.markers.out.contains(wanted))
            .filter(|wanted| match self.markers.known.get(wanted) {
                None => true,
                Some(known) => matches!(
                    (known.at, now),
                    (Some(at), Some(now)) if now.saturating_duration_since(at) >= RECHECK
                ),
            })
            .collect();
        due.into_iter()
            .map(|(checkout, marker)| {
                self.markers.out.insert((checkout.clone(), marker.clone()));
                let (stopped_checkout, stopped_marker) = (checkout.clone(), marker.clone());
                Job {
                    run: Box::new(move |host| {
                        let present = host.checkout_has(&checkout, std::path::Path::new(&marker));
                        Opaque::new(MarkerAnswer {
                            checkout,
                            marker,
                            present,
                        })
                    }),
                    fallback: Box::new(move || {
                        Opaque::new(MarkerAnswer {
                            checkout: stopped_checkout,
                            marker: stopped_marker,
                            present: false,
                        })
                    }),
                }
            })
            .collect()
    }

    /// `directory` is a repository now: what found none there is asked
    /// again.
    fn ask_again_in(&mut self, directory: &Path) {
        let missed: Vec<String> = self
            .not_here
            .0
            .keys()
            .filter(|(_, at)| at == directory)
            .map(|(source, _)| source.clone())
            .collect();
        for source in missed {
            self.not_here.remove(&source, directory);
            self.asked.remove(&source);
            self.close_resident(&source);
        }
    }

    pub(super) fn absorb_marker(&mut self, found: MarkerAnswer) {
        let key = (found.checkout, found.marker);
        self.markers.out.remove(&key);
        let changed = self.markers.present(&key.0, &key.1) != Some(found.present);
        if changed && found.present && key.1 == REPOSITORY {
            self.ask_again_in(&key.0);
        }
        self.markers.known.insert(
            key,
            Known {
                present: found.present,
                at: self.now,
            },
        );
        if changed {
            // What a surface draws depends on it now.
            self.generation += 1;
        }
    }
}
