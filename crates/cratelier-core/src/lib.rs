//! Profile model and generation engine.
//!
//! Planned modules (see docs/adr):
//! - `profile`: profile.toml schema (format_version, variables, extends, [script], verification)
//! - `engine`: Rhai Engine setup, host function registration, hook dispatch, extends/call_parent
//! - `fs`: OutputSink trait — generation writes go through this, not the real filesystem directly
//! - `vars`: project name validation and computed variables
