mod files_spec;
mod language;
mod script_spec;
mod types;
mod variable_spec;
mod verification_spec;

use std::collections::BTreeMap;

// Re-exported: these types appear on the public structs below, so they
// need to be name-reachable from outside this crate.
pub use files_spec::FilesSpec;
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

    /// Which generated files the template keeps owning, for
    /// `cratelier update`.
    #[serde(default)]
    pub files: FilesSpec,
}

/// The `format_version` this build of cratelier understands.
///
/// Bump this only for a change that older binaries would misread rather
/// than merely miss — a field whose meaning changed, not one that was
/// added. Additive fields are why the schema has `#[serde(default)]`
/// everywhere.
pub const FORMAT_VERSION: u32 = 1;

/// Failure to parse a `profile.toml` file into a [`Profile`].
#[derive(Debug)]
pub enum ParseError {
    Toml(toml::de::Error),
    InvalidVariable(ValidationError),

    /// The profile was written for a different schema.
    UnsupportedFormatVersion(u32),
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
            ParseError::UnsupportedFormatVersion(found) => write!(
                f,
                "profile.toml declares format_version {found}, but this cratelier understands {FORMAT_VERSION} — upgrade cratelier"
            ),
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
    let profile: Profile = toml::from_str(raw)?;

    // Checked rather than ignored: a future schema parsing as this one
    // would not fail, it would generate something subtly wrong, and the
    // person to notice would be whoever ran it rather than whoever wrote
    // it.
    if profile.format_version != FORMAT_VERSION {
        return Err(ParseError::UnsupportedFormatVersion(profile.format_version));
    }

    // A default the profile itself declares has to satisfy the type the
    // profile itself declared. Catching it here makes it the author's
    // problem, at `profile validate` time.
    for (name, spec) in &profile.variables {
        if let Some(default) = &spec.default {
            validate(name, &spec.kind, default).map_err(ParseError::InvalidVariable)?;
        }
    }

    Ok(profile)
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
