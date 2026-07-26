//! Parsing `language/name@version` profile references.
//!
//! This is pure string work — deciding *what* was asked for. Finding it is
//! a source's job.

/// A parsed profile reference.
///
/// Two namespaces share this syntax. `rust/cli` is a profile that ships in
/// the binary; `@owner/rust/cli` is one published to the registry by
/// `owner`. The `@` is what keeps a published profile from ever shadowing
/// a built-in one — see docs/registry.md.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    /// The registry owner, for published profiles. `None` for the
    /// profiles built into this binary.
    pub owner: Option<String>,

    /// The language namespace, e.g. `"rust"`.
    pub language: String,

    /// The profile name within that namespace, e.g. `"cli"`.
    pub name: String,

    /// The requested version, or `None` to take the newest available.
    pub version: Option<String>,
}

impl Reference {
    /// The canonical reference string, once a version is known.
    pub fn qualified(&self, version: &str) -> String {
        format!("{}@{}", self.unversioned(), version)
    }

    /// The reference without its version — what the registry indexes by.
    pub fn unversioned(&self) -> String {
        match &self.owner {
            Some(owner) => format!("@{owner}/{}/{}", self.language, self.name),
            None => format!("{}/{}", self.language, self.name),
        }
    }

    /// Whether this names a profile published to the registry rather than
    /// one built into the binary. Published profiles run behind the trust
    /// gate; built-in ones do not.
    pub fn is_published(&self) -> bool {
        self.owner.is_some()
    }
}

impl std::fmt::Display for Reference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.unversioned())?;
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

        // The version is after the *last* `@`, since a published reference
        // opens with one: `@owner/rust/cli@0.1.0`.
        let (path, version) = match input.rfind('@').filter(|&at| at > 0) {
            Some(at) if at + 1 == input.len() => {
                return Err(reject("the version after `@` is empty"));
            }
            Some(at) => (&input[..at], Some(input[at + 1..].to_string())),
            None => (input, None),
        };

        // `@owner/language/name` is a published profile; `language/name`
        // is a built-in one.
        let (owner, path) = match path.strip_prefix('@') {
            Some(rest) => {
                let (owner, rest) = rest
                    .split_once('/')
                    .ok_or_else(|| reject("no `/` after the owner"))?;
                if owner.is_empty() {
                    return Err(reject("the owner is empty"));
                }
                (Some(owner.to_string()), rest)
            }
            None => (None, path),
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
            owner,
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
        for input in [
            "rust/cli",
            "rust/cli@0.1.0",
            "@khushal/rust/cli",
            "@khushal/rust/cli@0.1.0",
        ] {
            assert_eq!(parse(input).unwrap().to_string(), input);
        }
    }

    #[test]
    fn a_published_reference_carries_its_owner() {
        let reference = parse("@khushal/rust/cli@0.2.0").unwrap();

        assert_eq!(reference.owner.as_deref(), Some("khushal"));
        assert_eq!(reference.language, "rust");
        assert_eq!(reference.name, "cli");
        assert_eq!(reference.version.as_deref(), Some("0.2.0"));
        assert!(reference.is_published());
    }

    #[test]
    fn a_built_in_reference_has_no_owner_and_is_not_published() {
        let reference = parse("rust/cli").unwrap();

        assert_eq!(reference.owner, None);
        assert!(!reference.is_published());
    }

    #[test]
    fn a_published_profile_cannot_shadow_a_built_in_one() {
        // The `@` is load-bearing: these are different profiles, and no
        // amount of naming makes the published one win.
        assert_ne!(
            parse("@someone/rust/cli").unwrap(),
            parse("rust/cli").unwrap()
        );
    }

    #[test]
    fn malformed_references_say_what_is_wrong() {
        for (input, expected) in [
            ("rust", "no `/`"),
            ("/cli", "language is empty"),
            ("rust/", "name is empty"),
            ("rust/cli@", "version after `@` is empty"),
            ("rust/extra/cli", "more than one `/`"),
            ("@/rust/cli", "owner is empty"),
            ("@khushal", "no `/` after the owner"),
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
