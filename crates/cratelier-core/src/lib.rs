//! Profile model and generation engine. No direct filesystem or network
//! I/O — see `docs/ROADMAP.md`'s "Crate boundaries" section.
//!
//! - [`project`]: `profile.toml` schema, parsing, and variable validation
//!   — implemented
//!
//! Planned (see `docs/adr/0001-scripted-profiles.md`):
//! - `engine`: Rhai `Engine`, host functions, hook dispatch, `extends`/`call_parent`
//! - `fs`: `OutputSink` trait for generation writes

pub mod project;
pub mod engine;
pub mod fs;