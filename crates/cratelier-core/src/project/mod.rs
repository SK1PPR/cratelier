mod language;
mod script_spec;
mod types;
mod variable_spec;
mod verification_spec;

use std::collections::BTreeMap;

// Re-exported: these types appear on the public structs below, so they
// need to be name-reachable from outside this crate.
pub use language::Language;
pub use script_spec::ScriptSpec;
pub use types::{FieldType, validate};
pub use variable_spec::VariableSpec;
pub use verification_spec::VerificationSpec;

/// The parsed, in-memory representation of a `profile.toml` file.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Profile {
    /// Schema version of the file format itself, not the content.
    pub format_version: u32,

    /// The target ecosystem this profile generates a project for.
    pub language: Language,

    /// The profile's name within its language namespace, e.g. `"cli"`.
    pub name: String,

    /// Semantic version of this profile's content.
    pub template_version: semver::Version,

    /// `"language/name@version"` reference to a parent profile.
    pub extends: Option<String>,

    /// Named, validated inputs a profile accepts.
    #[serde(default)]
    pub variables: BTreeMap<String, VariableSpec>,

    /// Files a generated project must contain to pass verification.
    pub verification: VerificationSpec,

    /// Optional scripted generation logic.
    pub script: Option<ScriptSpec>,
}

/// Failure to parse a `profile.toml` file into a [`Profile`].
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
pub fn parse(raw: &str) -> Result<Profile, ParseError> {
    Ok(toml::from_str(raw)?)
}

/// What a generated project records about where it came from — the
/// `.cratelier/project.toml` a profile writes during generation.
///
/// Without it, `verify` and `diff-template` would have to guess which
/// profile and which variable values to compare against.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ProjectRecord {
    /// The fully qualified profile reference this project was generated
    /// from, e.g. `"rust/cli@0.1.0"`.
    pub profile: String,

    /// The variable values it was generated with.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
}

/// Parse a generated project's `.cratelier/project.toml`.
pub fn parse_record(raw: &str) -> Result<ProjectRecord, ParseError> {
    Ok(toml::from_str(raw)?)
}
