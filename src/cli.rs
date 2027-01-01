//! The command line: its grammar, its help, and one module per command
//! family. `main` parses and dispatches; everything a command says or
//! does on the way lives here.

mod agent;
mod config;
mod confine;
mod dots;
mod extension_check;
mod extensions;
mod grammar;
mod help;
mod install;
mod lsp;
mod market;
mod output;
mod repair;
mod report;
mod setup;
mod status;
mod uninstall;
mod usage;
mod workspace;

pub(crate) use agent::*;
pub(crate) use config::*;
pub(crate) use confine::*;
pub(crate) use dots::*;
pub(crate) use extensions::*;
pub(crate) use grammar::*;
pub(crate) use help::*;
pub(crate) use install::*;
pub(crate) use market::*;
pub(crate) use output::*;
pub(crate) use repair::*;
pub(crate) use report::*;
pub(crate) use setup::*;
pub(crate) use status::*;
pub(crate) use uninstall::*;
pub(crate) use usage::*;
pub(crate) use workspace::*;
