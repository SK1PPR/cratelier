use crate::project::FieldType;

/// Declaration of one named input a profile accepts, e.g.
/// `[variables.project_name]` in `profile.toml`.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct VariableSpec {
    #[serde(flatten)]
    pub kind: FieldType,

    #[serde(default)]
    pub required: bool,
}
