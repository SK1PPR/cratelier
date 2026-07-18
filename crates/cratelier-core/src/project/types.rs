/// Supported variable validation kinds — the `type` a variable declares in
/// `profile.toml`, e.g. `type = "kebab-case"`. This is a validation rule
/// applied to string input, not a Rust value-type discriminant; new
/// variants should be named after the validation they perform, not after
/// a Rust type.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FieldType {
    /// Value must be a non-empty, lowercase, hyphen-separated string.
    /// Actual validation of a given value against this kind is not yet
    /// implemented — this enum only carries the declared requirement.
    KebabCase,
}