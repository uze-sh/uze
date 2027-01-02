//! What a team shares, and where this machine has it (ADR-063).
//!
//! A *solution* is a Git repository in UZE's home. Its `dots.yaml` declares
//! marketplaces with their plugins, and projects by their Git remote. Where
//! each project is cloned is this machine's alone, kept in the clones record,
//! which is also what says a checkout belongs to a solution.
//!
//! What belongs here: reading and editing `dots.yaml`, the solution as a
//! value and how one is made, what of it is not shared yet, the clones
//! record, and the lock that lets one process at a time work on a solution.
//! What does not: cloning, installing and asking a person anything, which
//! `uze-application` orchestrates; and where the solutions, the record and
//! the locks are, which `UzeHome` names and the caller hands in.
//!
//! `dots.yaml` arrives from Git, so it is untrusted: its size is bounded, a
//! name in it is one directory, an address in it is one Git reaches over
//! HTTPS or SSH, and nothing of it reaches a message unescaped.
//!
//! It is built on `uze-core` and never on the workspace.

#![forbid(unsafe_code)]

mod carried;
mod clones;
mod declaration;
pub mod earlier;
mod error;
mod main_clone;
mod name;
mod operation;
mod placed;
mod remote;
mod scaffold;
mod shelf;
mod solution;
mod unshared;

pub use carried::Loaded;
pub use clones::{Belonging, Clones, ClonesRecord, Place};
pub use declaration::Declaration;
pub use error::{DotsError, Result};
pub use main_clone::MainClone;
pub use name::Name;
pub use operation::Operation;
pub use remote::Remote;
pub use solution::Solution;
pub use unshared::Unshared;

/// Text from a file somebody else wrote, as a message may repeat it: on one
/// line, inert, and short.
fn shown(text: &str) -> String {
    const LONGEST: usize = 80;
    let inert = uze_core::authored::inert_line(text);
    match inert.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", &inert[..end]),
        None => inert.into_owned(),
    }
}
