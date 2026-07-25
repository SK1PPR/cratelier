//! Profile model and generation engine. No direct filesystem or network
//! I/O — see `docs/ROADMAP.md`'s "Crate boundaries" section.
//!
//! - [`project`]: `profile.toml` schema, parsing, and variable validation
//! - [`engine`]: Rhai `Engine`, host functions, hook dispatch
//! - [`fs`]: `OutputSink` trait and its in-memory/real-filesystem impls
//! - [`vars`]: derived variables (`crate_ident` and friends)
//!
//! Planned (see `docs/adr/0001-scripted-profiles.md`):
//! - `extends`/`call_parent` profile inheritance in [`engine`]

pub mod engine;
pub mod fs;
pub mod project;
pub mod vars;
pub mod verify;
