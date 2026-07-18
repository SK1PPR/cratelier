mod language;
mod script_spec;
mod types;
mod variable_spec;
mod verification_spec;

use std::collections::BTreeMap;

// Re-exported (not just `use`d): these types appear as fields on the
// public `Profile`/`VariableSpec` structs below, so they must be
// name-reachable from outside this crate — a private `use` compiles
// until an external caller actually tries to name the type, e.g. to
// match on a `FieldType` variant.
pub use language::Language;
pub use script_spec::ScriptSpec;
pub use types::{FieldType, validate};
pub use variable_spec::VariableSpec;
pub use verification_spec::VerificationSpec;

/// The parsed, in-memory representation of a `profile.toml` file.
///
/// This is the one canonical shape the rest of `cratelier-core` works
/// against — `engine`, `vars`, and generation logic never need to know
/// about on-disk formatting details, only this struct. New optional
/// fields (see [`Profile::extends`], [`Profile::script`]) are added here
/// directly rather than through a versioned parsing path; see
/// `docs/adr/0001-scripted-profiles.md` for why.
#[derive(Debug, serde::Deserialize)]
pub struct Profile {
    /// Schema/format discriminant for the `profile.toml` file itself, not
    /// the content's version. Kept as a plain integer deliberately — it
    /// must stay parseable independently of every other field, even across
    /// future breaking changes to the rest of the schema.
    pub format_version: u32,

    /// The target ecosystem this profile generates a project for.
    pub language: Language,

    /// The profile's own name within its language namespace, e.g. `"cli"`
    /// in `rust/cli`.
    pub name: String,

    /// Semantic version of this profile's content — distinct from
    /// [`Profile::format_version`]. Used for `@version` resolution, e.g.
    /// `--profile rust/cli@0.1.0`.
    pub template_version: semver::Version,

    /// `"language/name@version"` reference to a parent profile, resolved
    /// by `cratelier-source` — this crate only carries the reference as
    /// data, it does not fetch or interpret it.
    pub extends: Option<String>,

    /// Named, validated inputs a profile accepts (e.g. `project_name`).
    /// Absent in a `profile.toml` deserializes to an empty map rather than
    /// failing, so profiles with no variables don't need an empty
    /// `[variables]` table on disk.
    #[serde(default)]
    pub variables: BTreeMap<String, VariableSpec>,

    /// Files a generated project must contain to pass `verify`/`doctor`.
    pub verification: VerificationSpec,

    /// Optional scripted generation logic. `None` means this profile only
    /// ever produces its static file set with no computed/conditional
    /// output — the same behavior the pre-scripting implementation had.
    pub script: Option<ScriptSpec>,
}

/// Failure to parse a `profile.toml` file into a [`Profile`].
///
/// Wraps the underlying `toml` crate's error rather than exposing it
/// directly, so callers (`cratelier-source`, `cratelier-cli`, tests) don't
/// couple to which TOML parsing crate this module happens to use.
#[derive(Debug)]
pub enum ParseError {
    Toml(toml::de::Error),
    InvalidVariable(ValidationError),
}

#[derive(Debug)]
pub struct ValidationError {
    pub variable_name: String,
    pub error_message: String,
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "variable : {}, error: {}",
            self.variable_name, self.error_message
        )
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::Toml(e) => write!(f, "invalid profile.toml: {e}"),
            ParseError::InvalidVariable(e) => write!(f, "invalid variable: {e}"),
        }
    }
}

impl std::error::Error for ParseError {}

impl From<toml::de::Error> for ParseError {
    fn from(e: toml::de::Error) -> Self {
        ParseError::Toml(e)
    }
}

/// Parse raw `profile.toml` text into a [`Profile`].
///
/// Both the pre-scripting shape (no `extends`, no `[script]`) and the
/// current shape parse into the same `Profile` type — see
/// `tests/profile_parsing.rs` for both cases exercised directly, including
/// a deliberately malformed file to confirm missing required fields
/// actually fail rather than silently defaulting.
pub fn parse(raw: &str) -> Result<Profile, ParseError> {
    Ok(toml::from_str(raw)?)
}
