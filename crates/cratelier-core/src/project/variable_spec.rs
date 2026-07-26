use crate::project::FieldType;

/// Declaration of one named input a profile accepts, e.g.
/// `[variables.project_name]` in `profile.toml`.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct VariableSpec {
    #[serde(flatten)]
    pub kind: FieldType,

    #[serde(default)]
    pub required: bool,

    /// The value to use when the user supplies none.
    ///
    /// Declared here rather than chosen inside the script so `--help` and
    /// interactive prompting can show it, and so two profiles that share a
    /// parent cannot quietly disagree about what the default is.
    ///
    /// A default is validated against `kind` at parse time: a profile that
    /// ships a malformed default is broken for everyone who accepts it,
    /// and the failure should belong to its author rather than to whoever
    /// runs it.
    #[serde(default)]
    pub default: Option<String>,

    /// One line describing what this variable is for, shown when asking
    /// for it.
    #[serde(default)]
    pub description: Option<String>,
}

impl VariableSpec {
    /// Whether a value must be supplied — required, with no default to
    /// fall back on.
    pub fn must_be_supplied(&self) -> bool {
        self.required && self.default.is_none()
    }
}
