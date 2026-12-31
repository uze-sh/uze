//! Where a surface or a source applies: `applies-when`, for the checkouts
//! holding the path it names (`applies-when=".planning"`), and what the
//! host answered [`uze_contract::Answer::NotHere`], for want of a checkout.
//! What does not apply draws nothing and is nobody's to answer; only a view
//! already open says why, where its data would be.
//!
//! Whether a directory holds the path, and whether there is a checkout
//! there, is one bit the engine asks the host for ([`crate::Host::checkout_has`],
//! [`crate::Host::has_checkout`]), off the drawing thread, and keeps per
//! directory and question, asking again once [`RECHECK`] has passed so what
//! an agent makes is seen without a restart. Until a path's bit is known
//! the surface or source does not apply: a band that showed and then
//! vanished would resize the agent's pane twice for nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::DeclaredExtension;
use crate::contract::{Job, Opaque};

/// How long a checkout's answer about a path stands before it is asked
/// again.
pub const RECHECK: Duration = Duration::from_secs(10);

/// What is asked of a directory.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Marker {
    /// Whether it holds this path.
    Path(String),
    /// Whether the extension has a checkout there: what a source that found
    /// none waits for.
    Checkout,
}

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

/// What the engine knows of each directory it asked about.
#[derive(Default)]
pub(super) struct Markers {
    known: BTreeMap<(PathBuf, Marker), Known>,
    /// Asked and not yet answered.
    out: BTreeSet<(PathBuf, Marker)>,
}

struct Known {
    present: bool,
    /// When it was answered, on the host's clock; `None` before a host
    /// counts time, which never asks again.
    at: Option<Instant>,
}

/// A host's answer about one directory.
pub(super) struct MarkerAnswer {
    directory: PathBuf,
    marker: Marker,
    present: bool,
}

/// Why a source that does not apply has no data, said on its surfaces.
fn reason(marker: &str) -> String {
    format!("Not for this checkout: it has no {marker}")
}

impl Markers {
    fn present(&self, directory: &Path, marker: &Marker) -> Option<bool> {
        self.known
            .get(&(directory.to_path_buf(), marker.clone()))
            .map(|known| known.present)
    }

    /// Whether `directory` is known to hold `path`.
    fn holds(&self, directory: &Path, path: &str) -> Option<bool> {
        self.present(directory, &Marker::Path(path.to_owned()))
    }
}

impl DeclaredExtension {
    /// Whether `surface` applies where it stands now: when it holds the
    /// path it names, if it names one, and its source is not known to be
    /// for elsewhere.
    pub(super) fn surface_applies(&self, surface: &str) -> bool {
        self.not_here_on(surface).is_none() && self.path_there(surface)
    }

    /// Whether `surface` stands where the path it names is, if it names one.
    pub(super) fn path_there(&self, surface: &str) -> bool {
        let Some(decl) = self.compiled.manifest.surface(surface) else {
            return false;
        };
        self.holds_on(surface, decl.applies_when.as_deref())
    }

    /// Whether `surface` stands where the path its source names is, if it
    /// names one.
    pub(super) fn path_of_its_source_there(&self, surface: &str) -> bool {
        self.holds_on(surface, self.marker_of_the_source(surface))
    }

    fn marker_of_the_source(&self, surface: &str) -> Option<&str> {
        let manifest = &self.compiled.manifest;
        let source = manifest.source(&manifest.surface(surface)?.source)?;
        source.applies_when.as_deref()
    }

    fn holds_on(&self, surface: &str, marker: Option<&str>) -> bool {
        let Some(marker) = marker.filter(|_| !self.every_path_there) else {
            return true;
        };
        self.directory_of(surface)
            .is_some_and(|directory| self.markers.holds(&directory, marker) == Some(true))
    }

    /// Why `surface`'s source does not apply where the surface stands, once
    /// that is known.
    pub(super) fn not_here_on(&self, surface: &str) -> Option<String> {
        let source = &self.compiled.manifest.surface(surface)?.source;
        let directory = self.directory_of(surface)?;
        let marker = self.compiled.manifest.source(source)?.applies_when.as_ref();
        if let Some(marker) = marker.filter(|_| !self.every_path_there)
            && self.markers.holds(&directory, marker) == Some(false)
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

    /// Whether `source` may be asked for `directory`: not before it is
    /// known to hold the path the source names.
    pub(super) fn source_applies(&mut self, source: &str, directory: &Path) -> bool {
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
        let present = self.markers.holds(directory, &marker);
        if present == Some(false) {
            self.asked.remove(source);
        }
        present == Some(true)
    }

    /// What the surfaces and the shown sources need to know now.
    fn markers_wanted(&self) -> BTreeSet<(PathBuf, Marker)> {
        let surfaces = self.compiled.manifest.surfaces.iter().filter_map(|decl| {
            let marker = decl.applies_when.clone()?;
            Some((self.directory_of(&decl.id)?, Marker::Path(marker)))
        });
        // A band's source names where the band is too, and may be shown by
        // another surface on another directory.
        let bands = self.compiled.manifest.surfaces.iter().filter_map(|decl| {
            (decl.slot == uze_contract::Slot::Band).then_some(())?;
            let marker = self.marker_of_the_source(&decl.id)?.to_owned();
            Some((self.directory_of(&decl.id)?, Marker::Path(marker)))
        });
        let sources = self
            .shown_sources()
            .into_iter()
            .filter_map(|(source, directory, _)| {
                let marker = self
                    .compiled
                    .manifest
                    .source(&source)?
                    .applies_when
                    .clone()?;
                Some((directory, Marker::Path(marker)))
            });
        let missed = self
            .shown_sources()
            .into_iter()
            .filter(|(source, directory, _)| self.not_here.reason(source, directory).is_some())
            .map(|(_, directory, _)| (directory, Marker::Checkout));
        surfaces.chain(bands).chain(sources).chain(missed).collect()
    }

    /// A question to the host for each thing wanted and not known, or known
    /// for longer than [`RECHECK`], and not already out.
    pub(super) fn marker_jobs(&mut self) -> Vec<Job> {
        let now = self.now;
        let due: Vec<(PathBuf, Marker)> = self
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
            .map(|(directory, marker)| {
                self.markers.out.insert((directory.clone(), marker.clone()));
                let identity = self.compiled.identity.clone();
                let (stopped_directory, stopped_marker) = (directory.clone(), marker.clone());
                Job {
                    run: Box::new(move |host| {
                        let present = match &marker {
                            Marker::Path(path) => {
                                host.checkout_has(&identity, &directory, Path::new(path))
                            }
                            Marker::Checkout => host.has_checkout(&identity, &directory),
                        };
                        Opaque::new(MarkerAnswer {
                            directory,
                            marker,
                            present,
                        })
                    }),
                    fallback: Box::new(move || {
                        Opaque::new(MarkerAnswer {
                            directory: stopped_directory,
                            marker: stopped_marker,
                            present: false,
                        })
                    }),
                }
            })
            .collect()
    }

    /// There is a checkout in `directory` now: what found none there is
    /// asked again.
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
        let key = (found.directory, found.marker);
        self.markers.out.remove(&key);
        let changed = self.markers.present(&key.0, &key.1) != Some(found.present);
        if changed && found.present && key.1 == Marker::Checkout {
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
