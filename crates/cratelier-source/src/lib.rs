//! Template source resolution: finding a profile and safely obtaining its
//! contents before `cratelier-core` ever parses or runs them.
//!
//! - [`embedded`]: built-in profiles compiled into the binary
//! - [`registry`]: metadata about profiles published elsewhere
//!
//! Planned (see `docs/PLAN.md`, Step 6):
//! - `git`: pinned-revision fetch for published profiles
//! - `cache`: local cache directory, digest verification before use

pub mod embedded;
pub mod registry;

mod reference;

pub use reference::{Reference, ReferenceError};

use cratelier_core::{engine::Bundle, project::Profile};

/// One profile, ready to run: its parsed manifest and its executable
/// bundle.
#[derive(Debug, Clone)]
pub struct Resolved {
    /// The reference this was resolved from, always fully qualified.
    pub reference: String,

    /// The parsed `profile.toml`.
    pub profile: Profile,

    /// The script and verbatim files the engine will run.
    pub bundle: Bundle,
}

/// Failure to resolve a profile reference to something runnable.
#[derive(Debug)]
pub enum ResolveError {
    /// The reference is not `language/name[@version]`.
    Reference(ReferenceError),

    /// Nothing is published under that reference.
    NotFound { reference: String },

    /// The profile exists but its `profile.toml` does not parse.
    Manifest {
        reference: String,
        error: cratelier_core::project::ParseError,
    },

    /// The profile declares a script that is not in its directory.
    MissingScript {
        reference: String,
        entrypoint: String,
    },

    /// A profile's `extends` chain loops back on itself.
    CyclicExtends { reference: String },
}

impl std::fmt::Display for ResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResolveError::Reference(e) => write!(f, "{e}"),
            ResolveError::NotFound { reference } => {
                write!(f, "no profile named `{reference}`")
            }
            ResolveError::Manifest { reference, error } => {
                write!(f, "`{reference}`: {error}")
            }
            ResolveError::MissingScript {
                reference,
                entrypoint,
            } => write!(
                f,
                "`{reference}` declares script `{entrypoint}`, which is missing"
            ),
            ResolveError::CyclicExtends { reference } => {
                write!(f, "`{reference}` extends itself, directly or indirectly")
            }
        }
    }
}

impl std::error::Error for ResolveError {}

impl From<ReferenceError> for ResolveError {
    fn from(e: ReferenceError) -> Self {
        ResolveError::Reference(e)
    }
}
