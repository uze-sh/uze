//! Vendor-specific peer integrations. This crate depends on `uze-core`; the
//! Core never depends on a named harness.

#![forbid(unsafe_code)]

pub mod antigravity;
pub mod claude;
pub mod codex;
pub mod earlier;
pub mod opencode;
pub mod registry;

pub(crate) mod hooks;
pub(crate) mod rules;
mod shared;

pub use shared::mcp::{ExtensionServer, extension_server};
pub use shared::process::forget_vendor_answers;
