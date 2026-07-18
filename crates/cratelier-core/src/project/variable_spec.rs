use crate::project::FieldType;

/// Declaration of one named input a profile accepts, e.g. the
/// `[variables.project_name]` table in `profile.toml`.
#[derive(Debug, serde::Deserialize)]
pub struct VariableSpec {
    /// Validation rule applied to the value supplied for this variable.
    /// Read from the `type` key in TOML (renamed here since `type` is a
    /// reserved word in Rust).
    #[serde(rename = "type")]
    pub kind: FieldType,

    /// Whether a value must be supplied for this variable at all.
    #[serde(default)]
    pub required: bool,
}