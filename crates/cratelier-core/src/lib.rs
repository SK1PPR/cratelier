//! Profile model and generation engine. No direct filesystem or network
//! I/O — see `docs/ROADMAP.md`'s "Crate boundaries" section.
//!
//! - [`project`]: `profile.toml` schema, parsing, and variable validation
//! - [`engine`]: Rhai `Engine`, host functions, hook dispatch
//! - [`fs`]: `OutputSink` trait and its in-memory/real-filesystem impls
//! - [`package`]: validating a profile, and the digest that identifies it
//! - [`stdlib`]: licences, `.gitignore`, and the other files every project
//!   needs, so profiles do not each carry their own copy
//! - [`update`]: bringing a generated project back in line with its
//!   template
//! - [`vars`]: derived variables (`snake_ident` and friends)
//!
//! Planned (see `docs/adr/0001-scripted-profiles.md`):
//! - `extends`/`call_parent` profile inheritance in [`engine`]

pub mod engine;
pub mod fs;
pub mod package;
pub mod project;
pub mod stdlib;
pub mod update;
pub mod vars;
pub mod verify;
