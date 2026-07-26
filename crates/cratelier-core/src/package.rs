//! Checking a profile, and describing one well enough to publish it.
//!
//! Publishing turns "a directory in someone's repository" into "something
//! another machine will execute". Two things have to be true before that is
//! safe to offer: the profile must actually work, and what was published
//! must be identifiable later by content rather than by where it came from.
//!
//! Like the rest of `core`, nothing here does I/O. The caller supplies the
//! files; this module decides what they mean.

use std::collections::BTreeMap;

use crate::{
    engine::{Bundle, Vars, run_generate},
    fs::InMemorySink,
    project::{FieldType, Profile, VariableSpec},
};

/// The files that make up one profile, keyed by path relative to the
/// profile's directory — `profile.toml`, its script, and anything under
/// `files/`.
pub type ProfileFiles = BTreeMap<String, String>;

/// Something wrong with a profile, found before it was published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// A declared `required_files` entry that generation did not produce.
    /// The most consequential one: it means `cratelier verify` fails on
    /// every project the profile generates.
    PromisedButNotGenerated(String),

    /// The script's `generate` hook failed outright.
    GenerationFailed(String),

    /// A variable whose declared type makes no synthesisable value, so the
    /// profile cannot be checked automatically.
    UncheckableVariable { name: String, reason: String },

    /// The profile declares a script but no file matches its entrypoint.
    MissingScript(String),

    /// The profile generated nothing at all.
    GeneratedNothing,
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Finding::PromisedButNotGenerated(path) => write!(
                f,
                "declares `{path}` in [verification].required_files but never writes it"
            ),
            Finding::GenerationFailed(message) => write!(f, "generate() failed: {message}"),
            Finding::UncheckableVariable { name, reason } => {
                write!(
                    f,
                    "variable `{name}` cannot be checked automatically: {reason}"
                )
            }
            Finding::MissingScript(entrypoint) => {
                write!(
                    f,
                    "declares script `{entrypoint}`, which is not in the profile"
                )
            }
            Finding::GeneratedNothing => {
                write!(f, "generate() wrote no files")
            }
        }
    }
}

/// What a validation run learned about a profile.
#[derive(Debug, Clone)]
pub struct Validation {
    /// Problems found. Empty means the profile is publishable.
    pub findings: Vec<Finding>,

    /// The variable values validation ran with, so a failure can be
    /// reproduced by hand.
    pub vars: Vars,

    /// Every path generation produced, in path order.
    pub generated: Vec<String>,
}

impl Validation {
    /// Whether the profile is fit to publish.
    pub fn is_ok(&self) -> bool {
        self.findings.is_empty()
    }
}

/// Run a profile against synthesised inputs and report what is wrong with
/// it.
///
/// `chain` is the profile and its ancestors, root-first — the same order
/// the engine takes. `leaf` is the profile being validated; its
/// `required_files` are what gets checked, since those are the promise it
/// makes to anyone who generates from it.
pub fn validate_profile(chain: &[Bundle], leaf: &Profile) -> Validation {
    let (vars, mut findings) = synthesize_vars(&leaf.variables);

    if let Some(script) = &leaf.script
        && chain.last().is_some_and(|b| b.script().is_empty())
    {
        findings.push(Finding::MissingScript(script.entrypoint.clone()));
    }

    let mut sink = InMemorySink::new();
    match run_generate(chain, &vars, &mut sink) {
        Ok(()) => {}
        Err(error) => {
            findings.push(Finding::GenerationFailed(error.to_string()));
            return Validation {
                findings,
                vars,
                generated: Vec::new(),
            };
        }
    }

    if sink.is_empty() {
        findings.push(Finding::GeneratedNothing);
    }

    for required in &leaf.verification.required_files {
        if sink.contents(std::path::Path::new(required)).is_none() {
            findings.push(Finding::PromisedButNotGenerated(required.clone()));
        }
    }

    let generated = sink
        .iter()
        .map(|(path, _)| path.display().to_string())
        .collect();

    Validation {
        findings,
        vars,
        generated,
    }
}

/// The content digest of a profile, as `sha256:<hex>`.
///
/// This is the identity a registry publishes and a client verifies before
/// running anything, so it has to depend on the profile's content and
/// nothing else — not on file order, not on when or where it was built.
/// Paths are included as well as contents: moving a file is a change.
pub fn digest(files: &ProfileFiles) -> String {
    use sha2::{Digest, Sha256};

    let mut hasher = Sha256::new();

    // `ProfileFiles` is a BTreeMap, so iteration is already in path order;
    // lengths are hashed alongside the bytes so that no two different sets
    // of files can produce the same stream.
    for (path, contents) in files {
        hasher.update((path.len() as u64).to_le_bytes());
        hasher.update(path.as_bytes());
        hasher.update((contents.len() as u64).to_le_bytes());
        hasher.update(contents.as_bytes());
    }

    format!("sha256:{:x}", hasher.finalize())
}

/// Invent a conformant value for every variable a profile declares.
///
/// Validation has to supply *something*, and it has to be something the
/// profile's own validation would accept — otherwise the run fails for the
/// wrong reason.
fn synthesize_vars(specs: &BTreeMap<String, VariableSpec>) -> (Vars, Vec<Finding>) {
    let mut vars = Vars::new();
    let mut findings = Vec::new();

    for (name, spec) in specs {
        // A declared default is more representative than an invented
        // value: it is what most users will actually generate with.
        if let Some(default) = &spec.default {
            vars.insert(name.clone(), default.clone());
            continue;
        }

        match synthesize(&spec.kind) {
            Some(value) => {
                vars.insert(name.clone(), value);
            }
            None => findings.push(Finding::UncheckableVariable {
                name: name.clone(),
                reason: "its declared type admits no value".to_string(),
            }),
        }
    }

    (vars, findings)
}

/// A value conforming to one field type.
fn synthesize(kind: &FieldType) -> Option<String> {
    Some(match kind {
        FieldType::KebabCase => "validation-subject".to_string(),
        FieldType::SnakeCase => "validation_subject".to_string(),
        FieldType::ScreamingSnakeCase => "VALIDATION_SUBJECT".to_string(),
        FieldType::PascalCase => "ValidationSubject".to_string(),
        FieldType::Semver => "1.0.0".to_string(),
        FieldType::Path => "validation/subject".to_string(),
        FieldType::Text { max_length } => {
            let value = "validation subject";
            match max_length {
                Some(max) => value.chars().take(*max).collect(),
                None => value.to_string(),
            }
        }
        // The first choice rather than an invented one: a profile usually
        // branches on these, and the first is conventionally the default.
        FieldType::Choice { one_of } => one_of.first()?.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project;

    const MANIFEST: &str = r#"
        format_version = 1
        language = "rust"
        name = "subject"
        template_version = "0.1.0"

        [variables.project_name]
        type = "kebab-case"
        required = true

        [variables.edition]
        type = "choice"
        one_of = ["2021", "2024"]

        [verification]
        required_files = ["README.md"]

        [script]
        entrypoint = "profile.rhai"
    "#;

    fn profile() -> Profile {
        project::parse(MANIFEST).unwrap()
    }

    #[test]
    fn a_profile_that_keeps_its_promises_validates() {
        let script = r#"fn generate(vars) { write_file("README.md", vars.project_name); }"#;

        let report = validate_profile(&[Bundle::new(script)], &profile());

        assert!(report.is_ok(), "{:?}", report.findings);
        assert_eq!(report.generated, vec!["README.md".to_string()]);
    }

    #[test]
    fn a_promised_file_that_is_never_written_is_the_finding() {
        let script = r#"fn generate(vars) { write_file("OTHER.md", "x"); }"#;

        let report = validate_profile(&[Bundle::new(script)], &profile());

        assert_eq!(
            report.findings,
            vec![Finding::PromisedButNotGenerated("README.md".to_string())]
        );
        assert!(report.to_string_lossy().contains("README.md"));
    }

    #[test]
    fn a_script_that_throws_is_reported_rather_than_swallowed() {
        let script = r#"fn generate(vars) { throw "no"; }"#;

        let report = validate_profile(&[Bundle::new(script)], &profile());

        assert!(matches!(
            report.findings.as_slice(),
            [Finding::GenerationFailed(_)]
        ));
    }

    #[test]
    fn a_profile_that_writes_nothing_is_reported() {
        let script = r#"fn generate(vars) { }"#;

        let report = validate_profile(&[Bundle::new(script)], &profile());

        assert!(report.findings.contains(&Finding::GeneratedNothing));
    }

    #[test]
    fn a_declared_script_that_is_absent_is_reported() {
        let report = validate_profile(&[Bundle::new("")], &profile());

        assert!(
            report
                .findings
                .iter()
                .any(|f| matches!(f, Finding::MissingScript(e) if e == "profile.rhai"))
        );
    }

    #[test]
    fn synthesised_values_satisfy_the_types_they_were_made_for() {
        for kind in [
            FieldType::KebabCase,
            FieldType::SnakeCase,
            FieldType::ScreamingSnakeCase,
            FieldType::PascalCase,
            FieldType::Semver,
            FieldType::Path,
            FieldType::Choice {
                one_of: vec!["2021".to_string(), "2024".to_string()],
            },
        ] {
            let value = synthesize(&kind).expect("every type should synthesise");

            project::validate("subject", &kind, &value)
                .unwrap_or_else(|e| panic!("{kind:?} synthesised {value:?}, which fails: {e}"));
        }
    }

    #[test]
    fn a_choice_with_no_options_cannot_be_checked() {
        let specs = BTreeMap::from([(
            "empty".to_string(),
            VariableSpec {
                kind: FieldType::Choice { one_of: Vec::new() },
                required: true,
                default: None,
                description: None,
            },
        )]);

        let (_, findings) = synthesize_vars(&specs);

        assert!(matches!(
            findings.as_slice(),
            [Finding::UncheckableVariable { name, .. }] if name == "empty"
        ));
    }

    #[test]
    fn validation_reports_the_values_it_used_so_a_failure_is_reproducible() {
        let script = r#"fn generate(vars) { write_file("README.md", "x"); }"#;

        let report = validate_profile(&[Bundle::new(script)], &profile());

        assert_eq!(report.vars["project_name"], "validation-subject");
        // The first option, not an invented one.
        assert_eq!(report.vars["edition"], "2021");
    }

    impl Validation {
        /// Test helper: every finding rendered, for substring assertions.
        fn to_string_lossy(&self) -> String {
            self.findings
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        }
    }
}

#[cfg(test)]
mod digest_tests {
    use super::*;

    fn files(pairs: &[(&str, &str)]) -> ProfileFiles {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn the_same_content_digests_the_same_way_every_time() {
        let a = files(&[("profile.toml", "x"), ("profile.rhai", "y")]);
        let b = files(&[("profile.rhai", "y"), ("profile.toml", "x")]);

        assert_eq!(digest(&a), digest(&b), "insertion order must not matter");
        assert_eq!(digest(&a), digest(&a));
    }

    #[test]
    fn the_digest_is_labelled_with_its_algorithm() {
        let value = digest(&files(&[("a", "b")]));

        assert!(value.starts_with("sha256:"));
        assert_eq!(value.len(), "sha256:".len() + 64);
    }

    #[test]
    fn changing_content_changes_the_digest() {
        let before = digest(&files(&[("profile.rhai", "one")]));
        let after = digest(&files(&[("profile.rhai", "two")]));

        assert_ne!(before, after);
    }

    #[test]
    fn moving_a_file_changes_the_digest() {
        let before = digest(&files(&[("files/a", "x")]));
        let after = digest(&files(&[("files/b", "x")]));

        assert_ne!(before, after);
    }

    #[test]
    fn a_path_boundary_cannot_be_forged_by_shifting_content() {
        // Without hashing lengths, {"ab": "c"} and {"a": "bc"} would feed
        // the hasher the same bytes.
        assert_ne!(
            digest(&files(&[("ab", "c")])),
            digest(&files(&[("a", "bc")]))
        );
    }

    #[test]
    fn an_empty_profile_still_has_a_digest() {
        assert!(digest(&ProfileFiles::new()).starts_with("sha256:"));
    }
}
