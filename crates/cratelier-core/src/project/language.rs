use serde::{Deserialize, Deserializer};

/// The ecosystem namespace a profile generates for — `"rust"`, `"python"`,
/// `"typescript"`.
///
/// Deliberately open rather than an enum: nothing in the engine is specific
/// to any ecosystem, so supporting a new one is a matter of adding profiles
/// under `profiles/<language>/`, not of changing this crate.
///
/// The spelling is constrained because it becomes a directory name and part
/// of a profile reference: lowercase ASCII letters, digits, and interior
/// hyphens.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Language(String);

impl Language {
    /// Validate and wrap a language name.
    pub fn new(value: impl Into<String>) -> Result<Self, LanguageError> {
        let value = value.into();

        let valid = !value.is_empty()
            && !value.starts_with('-')
            && !value.ends_with('-')
            && value
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');

        if valid {
            Ok(Self(value))
        } else {
            Err(LanguageError { value })
        }
    }

    /// The name as written in `profile.toml`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Language {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::str::FromStr for Language {
    type Err = LanguageError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl<'de> Deserialize<'de> for Language {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Language::new(raw).map_err(serde::de::Error::custom)
    }
}

/// A language name that cannot be part of a profile reference.
#[derive(Debug, PartialEq, Eq)]
pub struct LanguageError {
    /// What was rejected.
    pub value: String,
}

impl std::fmt::Display for LanguageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "invalid language `{}`: must use lowercase letters, digits, and interior hyphens",
            self.value
        )
    }
}

impl std::error::Error for LanguageError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_ecosystems_are_accepted_without_the_crate_knowing_them() {
        for name in ["rust", "python", "typescript", "go", "c3", "objective-c"] {
            assert_eq!(Language::new(name).unwrap().as_str(), name);
        }
    }

    #[test]
    fn a_language_that_would_not_survive_being_a_directory_name_is_rejected() {
        for name in [
            "",
            "Rust",
            "rust lang",
            "rust/lang",
            "-rust",
            "rust-",
            "rust_lang",
        ] {
            assert!(Language::new(name).is_err(), "{name} should be rejected");
        }
    }

    #[test]
    fn the_error_names_the_value_and_the_rule() {
        let message = Language::new("Rust").unwrap_err().to_string();

        assert!(message.contains("Rust"));
        assert!(message.contains("lowercase"));
    }

    #[test]
    fn deserialization_rejects_the_same_values_parsing_does() {
        #[derive(serde::Deserialize)]
        struct Holder {
            language: Language,
        }

        let ok: Holder = toml::from_str(r#"language = "python""#).unwrap();
        assert_eq!(ok.language.as_str(), "python");

        assert!(toml::from_str::<Holder>(r#"language = "Not Valid""#).is_err());
    }
}
