//! Profile model and generation engine.
//!
//! No direct filesystem or network I/O belongs in this crate — see
//! `docs/ROADMAP.md`'s "Crate boundaries" section for the split against
//! `cratelier-source` (template fetching) and `cratelier-cli` (terminal
//! I/O).
//!
//! Modules:
//! - [`project`]: `profile.toml` schema and parsing — implemented
//!   (format_version, variables, extends, script, verification)
//!
//! Planned, not yet started (see `docs/adr/0001-scripted-profiles.md`):
//! - `engine`: Rhai `Engine` setup, host function registration, hook
//!   dispatch, `extends`/`call_parent` resolution
//! - `fs`: `OutputSink` trait — generation writes go through this, not the
//!   real filesystem directly
//! - `vars`: project name validation and computed variables

pub mod project;