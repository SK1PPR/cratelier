/// Supported variable validation kinds — the `type` a variable declares in
/// `profile.toml`, e.g. `type = "kebab-case"`. This is a validation rule
/// applied to string input, not a Rust value-type discriminant; new
/// variants should be named after the validation they perform, not after
/// a Rust type.
///
/// Internally tagged on the `type` key (see [`crate::project::VariableSpec::kind`]'s
/// `#[serde(flatten)]`) rather than externally tagged, so that
/// data-carrying variants like [`FieldType::Choice`] can declare
/// additional sibling keys (e.g. `one_of`) in the same `[variables.*]`
/// table instead of needing a nested shape. Unit variants like
/// [`FieldType::KebabCase`] are unaffected and still written as a bare
/// `type = "kebab-case"` string.
#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum FieldType {
    /// Value must be a non-empty, lowercase, hyphen-separated string.
    /// Actual validation of a given value against this kind is not yet
    /// implemented — this enum only carries the declared requirement.
    KebabCase,

    /// Value must parse as a valid semantic version (e.g. `"1.2.3"`).
    /// Validation not yet implemented, same caveat as [`FieldType::KebabCase`].
    Semver,

    /// Value must be a safe relative path — no parent-directory traversal
    /// (`..`) and no absolute paths. Validation not yet implemented, same
    /// caveat as [`FieldType::KebabCase`].
    Path,

    /// Value must be exactly one of a closed set of allowed strings.
    /// Example:
    ///
    /// ```toml
    /// [variables.edition]
    /// type = "choice"
    /// one_of = ["2018", "2021", "2024"]
    /// ```
    Choice {
        /// The allowed values for this variable.
        one_of: Vec<String>,
    },
}