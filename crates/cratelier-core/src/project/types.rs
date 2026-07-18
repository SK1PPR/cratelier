use crate::project::ValidationError;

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
    /// Value must be a non-empty, lowercase, hyphen-separated string with
    /// no leading/trailing hyphen (e.g. `"my-crate"`).
    KebabCase,

    /// Value must be a non-empty, lowercase, underscore-separated string
    /// with no leading/trailing underscore (e.g. `"my_module"`).
    SnakeCase,

    /// Value must be a non-empty, uppercase, underscore-separated string
    /// with no leading/trailing underscore (e.g. `"MY_CONST"`).
    ScreamingSnakeCase,

    /// Value must be non-empty, start with an uppercase ASCII letter, and
    /// contain only ASCII alphanumeric characters — no hyphens,
    /// underscores, or spaces (e.g. `"MyType"`). Does not verify that each
    /// internal word boundary is itself capitalized; that can't be checked
    /// from the string alone.
    PascalCase,

    /// Value must parse as a valid semantic version (e.g. `"1.2.3"`).
    Semver,

    /// Value must be a safe relative path — no parent-directory traversal
    /// (`..`) and no absolute paths.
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

/// Validate `value` against `kind`, attributing any failure to
/// `variable_name` — the low-level `validate_*` helpers below only know
/// about the value, not which named variable it came from, so the name is
/// attached here at the one place that has it.
pub fn validate(variable_name: &str, kind: &FieldType, value: &str) -> Result<(), ValidationError> {
    let result = match kind {
        FieldType::KebabCase => validate_kebab_case(value),
        FieldType::SnakeCase => validate_snake_case(value),
        FieldType::ScreamingSnakeCase => validate_screaming_snake_case(value),
        FieldType::PascalCase => validate_pascal_case(value),
        FieldType::Semver => validate_semver(value),
        FieldType::Path => validate_path(value),
        FieldType::Choice { one_of } => validate_choice(value, one_of),
    };

    result.map_err(|error_message| ValidationError {
        variable_name: variable_name.to_string(),
        error_message,
    })
}

fn validate_kebab_case(value: &str) -> Result<(), String> {
    let valid = !value.is_empty()
        && !value.starts_with('-')
        && !value.ends_with('-')
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');

    if valid {
        Ok(())
    } else {
        Err("must use lowercase letters, digits, and interior hyphens".to_string())
    }
}

fn validate_snake_case(value: &str) -> Result<(), String> {
    let valid = !value.is_empty()
        && !value.starts_with('_')
        && !value.ends_with('_')
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');

    if valid {
        Ok(())
    } else {
        Err("must use lowercase letters, digits, and interior underscores".to_string())
    }
}

fn validate_screaming_snake_case(value: &str) -> Result<(), String> {
    let valid = !value.is_empty()
        && !value.starts_with('_')
        && !value.ends_with('_')
        && value
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_');

    if valid {
        Ok(())
    } else {
        Err("must use uppercase letters, digits, and interior underscores".to_string())
    }
}

fn validate_pascal_case(value: &str) -> Result<(), String> {
    let starts_upper = value.chars().next().is_some_and(|c| c.is_ascii_uppercase());
    let valid = starts_upper && value.bytes().all(|byte| byte.is_ascii_alphanumeric());

    if valid {
        Ok(())
    } else {
        Err("must start with an uppercase letter and contain only letters and digits".to_string())
    }
}

fn validate_semver(value: &str) -> Result<(), String> {
    semver::Version::parse(value)
        .map(|_| ())
        .map_err(|e| format!("must be a valid semantic version: {e}"))
}

fn validate_path(value: &str) -> Result<(), String> {
    let path = std::path::Path::new(value);

    if path.is_absolute() {
        return Err("must be a relative path, not absolute".to_string());
    }

    if path.components().any(|c| c == std::path::Component::ParentDir) {
        return Err("must not contain '..' path segments".to_string());
    }

    Ok(())
}

fn validate_choice(value: &str, one_of: &[String]) -> Result<(), String> {
    if one_of.iter().any(|allowed| allowed == value) {
        Ok(())
    } else {
        Err(format!("must be one of: {}", one_of.join(", ")))
    }
}