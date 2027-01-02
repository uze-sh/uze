//! Workspace tests: the project↔machine boundary — what a project
//! declares and what installing it brings, marketplace resolution (incl. malformed inputs) and
//! project-root resolution.

pub(crate) mod consumer;
pub(crate) mod handed_rules;
pub(crate) mod marketplace;
pub(crate) mod plugin_rules;

/// Shared helpers for the workspace test binary.
pub(crate) mod util {
    pub(crate) fn uze_bin() -> &'static std::path::Path {
        std::path::Path::new(env!("CARGO_BIN_EXE_uze"))
    }
}
