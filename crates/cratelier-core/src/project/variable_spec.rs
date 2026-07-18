use crate::project::FieldType;

/// Declaration of one named input a profile accepts, e.g. the
/// `[variables.project_name]` table in `profile.toml`.
#[derive(Debug, serde::Deserialize)]
pub struct VariableSpec {
    /// Validation rule applied to the value supplied for this variable.
    /// Flattened rather than renamed: [`FieldType`] is internally tagged
    /// on its own `type` key, so any additional keys a variant needs
    /// (e.g. [`FieldType::Choice`]'s `one_of`) are read as siblings of
    /// `type` in the same `[variables.*]` table, not nested under it.
    #[serde(flatten)]
    pub kind: FieldType,

    /// Whether a value must be supplied for this variable at all.
    #[serde(default)]
    pub required: bool,
}