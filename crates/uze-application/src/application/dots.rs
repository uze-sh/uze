//! The solutions of this machine.

use uze_core::home::UzeHome;

/// The record of this machine's solutions and their projects.
pub(crate) fn clones_record(home: &UzeHome) -> uze_dots::ClonesRecord {
    uze_dots::ClonesRecord::new(home.clones_path(), home.clones_lock_path(), home.dots_dir())
}
