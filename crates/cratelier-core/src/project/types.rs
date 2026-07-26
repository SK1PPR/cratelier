use crate::project::ValidationError;

/// A variable's validation rule — the `type` key in `profile.toml`, e.g.
/// `type = "kebab-case"`. Internally tagged so data-carrying variants like
/// [`FieldType::Choice`] can add sibling keys (e.g. `one_of`) in the same
/// table.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum FieldType {
    /// Lowercase, hyphen-separated, e.g. `"my-crate"`.
    KebabCase,

    /// Lowercase, underscore-separated, e.g. `"my_module"`.
    SnakeCase,

    /// Uppercase, underscore-separated, e.g. `"MY_CONST"`.
    ScreamingSnakeCase,

    /// Starts uppercase, alphanumeric only, e.g. `"MyType"`.
    PascalCase,

    /// A valid semantic version, e.g. `"1.2.3"`.
    Semver,

    /// A relative path with no `..` traversal.
    Path,

    /// Free-form text, e.g. a description or a build target triple.
    ///
    /// Use this when a value has no structure worth enforcing. Declaring
    /// such a value as some other type to get *any* validation — a build
    /// target as a `path`, say — checks the wrong property and rejects
    /// legitimate values.
    ///
    /// ```toml
    /// [variables.summary]
    /// type = "text"
    /// max_length = 100
    /// ```
    Text { max_length: Option<usize> },

    /// One of a closed set of allowed strings:
    ///
    /// ```toml
    /// [variables.edition]
    /// type = "choice"
    /// one_of = ["2018", "2021", "2024"]
    /// ```
    Choice { one_of: Vec<String> },
}

/// Validate `value` against `kind`, attributing failure to `variable_name`.
pub fn validate(variable_name: &str, kind: &FieldType, value: &str) -> Result<(), ValidationError> {
    let result = match kind {
        FieldType::KebabCase => validate_kebab_case(value),
        FieldType::SnakeCase => validate_snake_case(value),
        FieldType::ScreamingSnakeCase => validate_screaming_snake_case(value),
        FieldType::PascalCase => validate_pascal_case(value),
        FieldType::Semver => validate_semver(value),
        FieldType::Path => validate_path(value),
        FieldType::Text { max_length } => validate_text(value, *max_length),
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

    if path
        .components()
        .any(|c| c == std::path::Component::ParentDir)
    {
        return Err("must not contain '..' path segments".to_string());
    }

    Ok(())
}

fn validate_text(value: &str, max_length: Option<usize>) -> Result<(), String> {
    // Control characters would corrupt whatever file the value is spliced
    // into, and a newline in a TOML description or a Cargo `description`
    // is a syntax error rather than a formatting choice.
    if value.chars().any(|c| c.is_control()) {
        return Err("must not contain control characters or newlines".to_string());
    }

    match max_length {
        Some(max) if value.chars().count() > max => {
            Err(format!("must be at most {max} characters"))
        }
        _ => Ok(()),
    }
}

fn validate_choice(value: &str, one_of: &[String]) -> Result<(), String> {
    if one_of.iter().any(|allowed| allowed == value) {
        Ok(())
    } else {
        Err(format!("must be one of: {}", one_of.join(", ")))
    }
}
