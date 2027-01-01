//! Lifecycle tests (L1): install/update/remove/receipts/drift at the
//! application layer, independent of any specific harness.

mod declared_extension;
mod declared_ref;
mod extension_consent;
// Its probe is a POSIX `sh` script, which a Windows machine does not have;
// Windows proves the same reaches with its own `cmd.exe`.
#[cfg(unix)]
mod extension_programs;
// Windows' counterpart, its probe the system's cmd.exe.
#[cfg(windows)]
mod extension_programs_windows;
mod install;
mod leftover_lock;
mod manifest;
mod nothing_to_deliver;
mod subdirectory_marketplace;
