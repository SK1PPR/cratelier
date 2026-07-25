//! Parsing `language/name@version` profile references.
//!
//! This is pure string work — deciding *what* was asked for. Finding it is
//! a source's job.

/// A parsed profile reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    /// The language namespace, e.g. `"rust"`.
    pub language: String,

    /// The profile name within that namespace, e.g. `"cli"`.
    pub name: String,

    /// The requested version, or `None` to take the newest available.
    pub version: Option<String>,
}

impl Reference {
    /// The canonical `language/name@version` string, once a version is
    /// known.
    pub fn qualified(&self, version: &str) -> String {
        format!("{}/{}@{}", self.language, self.name, version)
    }
}

impl std::fmt::Display for Reference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.language, self.name)?;
        if let Some(version) = &self.version {
            write!(f, "@{version}")?;
        }
        Ok(())
    }
}

/// Failure to parse a profile reference.
#[derive(Debug, PartialEq, Eq)]
pub struct ReferenceError {
    /// What was passed in.
    pub input: String,

    /// Why it was rejected.
    pub reason: String,
}

impl std::fmt::Display for ReferenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "invalid profile reference `{}`: {} (expected `language/name` or `language/name@version`)",
            self.input, self.reason
        )
    }
}

impl std::error::Error for ReferenceError {}

impl std::str::FromStr for Reference {
    type Err = ReferenceError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let reject = |reason: &str| ReferenceError {
            input: input.to_string(),
            reason: reason.to_string(),
        };

        let (path, version) = match input.split_once('@') {
            Some((_, version)) if version.is_empty() => {
                return Err(reject("the version after `@` is empty"));
            }
            Some((path, version)) => (path, Some(version.to_string())),
            None => (input, None),
        };

        let (language, name) = path
            .split_once('/')
            .ok_or_else(|| reject("no `/` between language and name"))?;

        if language.is_empty() {
            return Err(reject("the language is empty"));
        }
        if name.is_empty() {
            return Err(reject("the name is empty"));
        }
        if name.contains('/') {
            return Err(reject("more than one `/`"));
        }

        Ok(Reference {
            language: language.to_string(),
            name: name.to_string(),
            version,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(input: &str) -> Result<Reference, ReferenceError> {
        input.parse()
    }

    #[test]
    fn a_reference_without_a_version_takes_the_newest() {
        let reference = parse("rust/cli").unwrap();

        assert_eq!(reference.language, "rust");
        assert_eq!(reference.name, "cli");
        assert_eq!(reference.version, None);
    }

    #[test]
    fn a_pinned_reference_keeps_its_version() {
        let reference = parse("rust/no-std-lib@0.1.0").unwrap();

        assert_eq!(reference.name, "no-std-lib");
        assert_eq!(reference.version.as_deref(), Some("0.1.0"));
    }

    #[test]
    fn display_round_trips() {
        for input in ["rust/cli", "rust/cli@0.1.0"] {
            assert_eq!(parse(input).unwrap().to_string(), input);
        }
    }

    #[test]
    fn malformed_references_say_what_is_wrong() {
        for (input, expected) in [
            ("rust", "no `/`"),
            ("/cli", "language is empty"),
            ("rust/", "name is empty"),
            ("rust/cli@", "version after `@` is empty"),
            ("rust/extra/cli", "more than one `/`"),
        ] {
            let error = parse(input).unwrap_err();
            assert!(
                error.reason.contains(expected),
                "`{input}`: expected a reason mentioning {expected:?}, got {:?}",
                error.reason
            );
        }
    }

    #[test]
    fn the_error_repeats_the_input_and_the_expected_shape() {
        let message = parse("nonsense").unwrap_err().to_string();

        assert!(message.contains("nonsense"));
        assert!(message.contains("language/name"));
    }
}
