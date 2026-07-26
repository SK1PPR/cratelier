//! Checking a generated project against the profile that produced it.
//!
//! Nothing here reads a file. The caller supplies what exists and what it
//! contains; this module decides what that means.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use crate::{
    engine::Vars,
    fs::InMemorySink,
    project::{ValidationError, VariableSpec, validate},
};

/// A file a profile promised that the project does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingFile(pub PathBuf);

/// A way a project has diverged from the template it was generated from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drift {
    /// The template writes this file; the project does not have it.
    Missing(PathBuf),

    /// The project has this file, but its contents differ.
    Modified(PathBuf),
}

impl Drift {
    /// The path this concerns.
    pub fn path(&self) -> &Path {
        match self {
            Drift::Missing(path) | Drift::Modified(path) => path,
        }
    }
}

impl std::fmt::Display for Drift {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Drift::Missing(path) => write!(f, "missing:  {}", path.display()),
            Drift::Modified(path) => write!(f, "modified: {}", path.display()),
        }
    }
}

/// Which of a profile's `required_files` are absent, in declared order.
///
/// `exists` answers whether one path is present in the project.
pub fn missing_files(
    required: &[String],
    mut exists: impl FnMut(&Path) -> bool,
) -> Vec<MissingFile> {
    required
        .iter()
        .map(PathBuf::from)
        .filter(|path| !exists(path))
        .map(MissingFile)
        .collect()
}

/// How a project differs from a freshly generated copy of its template.
///
/// `read` returns the project's current contents for a path, or `None` if
/// it has none. Files the project has but the template does not write are
/// not drift — a project is expected to grow past its template.
pub fn drift(expected: &InMemorySink, mut read: impl FnMut(&Path) -> Option<String>) -> Vec<Drift> {
    let mut drifted: Vec<Drift> = expected
        .iter()
        .filter_map(|(path, generated)| match read(path) {
            None => Some(Drift::Missing(path.to_path_buf())),
            Some(actual) if actual != generated => Some(Drift::Modified(path.to_path_buf())),
            Some(_) => None,
        })
        .collect();

    drifted.sort_by(|a, b| a.path().cmp(b.path()));
    drifted
}

/// Fill in the defaults a profile declares for variables the user did not
/// supply.
///
/// Runs before validation, so a variable that is `required` but has a
/// default is satisfied by it. Apply this once, before generation — a
/// second run with different values would make `diff-template` report
/// drift that is not there.
pub fn apply_defaults<'a>(
    specs: impl IntoIterator<Item = (&'a String, &'a VariableSpec)>,
    values: &mut Vars,
) {
    for (name, spec) in specs {
        if let Some(default) = &spec.default
            && !values.contains_key(name.as_str())
        {
            values.insert(name.clone(), default.clone());
        }
    }
}

/// Check supplied values against the variables a profile chain declares.
///
/// Reports every problem rather than the first: a user fixing three typos
/// should learn about all three in one run.
pub fn validate_values<'a>(
    specs: impl IntoIterator<Item = (&'a String, &'a VariableSpec)>,
    values: &Vars,
) -> Vec<ValidationError> {
    let specs: BTreeMap<&String, &VariableSpec> = specs.into_iter().collect();
    let mut errors = Vec::new();

    for (name, spec) in &specs {
        match values.get(name.as_str()) {
            Some(value) => {
                if let Err(error) = validate(name, &spec.kind, value) {
                    errors.push(error);
                }
            }
            // `must_be_supplied` rather than `required`: a required
            // variable with a default is satisfied by that default, which
            // `apply_defaults` will have put in place already.
            None if spec.must_be_supplied() => errors.push(ValidationError {
                variable_name: (*name).clone(),
                error_message: "is required but was not supplied".to_string(),
            }),
            None => {}
        }
    }

    for name in values.keys() {
        if !specs.contains_key(name) {
            errors.push(ValidationError {
                variable_name: name.clone(),
                error_message: "is not declared by this profile".to_string(),
            });
        }
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fs::OutputSink, project::FieldType};

    fn spec(kind: FieldType, required: bool) -> VariableSpec {
        VariableSpec {
            kind,
            required,
            default: None,
            description: None,
        }
    }

    fn with_default(kind: FieldType, required: bool, default: &str) -> VariableSpec {
        VariableSpec {
            default: Some(default.to_string()),
            ..spec(kind, required)
        }
    }

    fn values(pairs: &[(&str, &str)]) -> Vars {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn nothing_is_missing_when_everything_exists() {
        let required = vec!["Cargo.toml".to_string(), "README.md".to_string()];

        assert!(missing_files(&required, |_| true).is_empty());
    }

    #[test]
    fn missing_files_are_reported_in_declared_order() {
        let required = vec![
            "Cargo.toml".to_string(),
            "README.md".to_string(),
            "SECURITY.md".to_string(),
        ];

        let missing = missing_files(&required, |path| path == Path::new("README.md"));

        assert_eq!(
            missing,
            vec![
                MissingFile(PathBuf::from("Cargo.toml")),
                MissingFile(PathBuf::from("SECURITY.md")),
            ]
        );
    }

    fn generated() -> InMemorySink {
        let mut sink = InMemorySink::new();
        sink.write(Path::new("README.md"), "hello").unwrap();
        sink.write(Path::new("Cargo.toml"), "[package]").unwrap();
        sink
    }

    #[test]
    fn an_untouched_project_has_no_drift() {
        let expected = generated();

        let found = drift(&expected, |path| {
            expected.contents(path).map(str::to_string)
        });

        assert!(found.is_empty());
    }

    #[test]
    fn an_edited_file_is_modified_and_a_deleted_one_is_missing() {
        let expected = generated();

        let found = drift(&expected, |path| match path.to_str() {
            Some("README.md") => Some("edited".to_string()),
            _ => None,
        });

        assert_eq!(
            found,
            vec![
                Drift::Missing(PathBuf::from("Cargo.toml")),
                Drift::Modified(PathBuf::from("README.md")),
            ]
        );
    }

    #[test]
    fn files_the_template_never_wrote_are_not_drift() {
        let expected = generated();

        let found = drift(&expected, |path| {
            expected
                .contents(path)
                .map(str::to_string)
                .or_else(|| Some("extra".to_string()))
        });

        assert!(found.is_empty());
    }

    #[test]
    fn a_conformant_set_of_values_passes() {
        let specs = BTreeMap::from([
            ("project_name".to_string(), spec(FieldType::KebabCase, true)),
            ("msrv".to_string(), spec(FieldType::Semver, false)),
        ]);

        let errors = validate_values(
            specs.iter(),
            &values(&[("project_name", "my-tool"), ("msrv", "1.85.0")]),
        );

        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn a_missing_required_variable_is_reported_by_name() {
        let specs =
            BTreeMap::from([("project_name".to_string(), spec(FieldType::KebabCase, true))]);

        let errors = validate_values(specs.iter(), &values(&[]));

        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].variable_name, "project_name");
        assert!(errors[0].error_message.contains("required"));
    }

    #[test]
    fn an_optional_variable_may_be_omitted() {
        let specs = BTreeMap::from([("msrv".to_string(), spec(FieldType::Semver, false))]);

        assert!(validate_values(specs.iter(), &values(&[])).is_empty());
    }

    #[test]
    fn every_problem_is_reported_not_just_the_first() {
        let specs = BTreeMap::from([
            ("project_name".to_string(), spec(FieldType::KebabCase, true)),
            ("msrv".to_string(), spec(FieldType::Semver, true)),
        ]);

        let errors = validate_values(
            specs.iter(),
            &values(&[("project_name", "Not Kebab"), ("msrv", "banana")]),
        );

        assert_eq!(errors.len(), 2);
    }

    #[test]
    fn a_variable_the_profile_does_not_declare_is_a_mistake_worth_naming() {
        let specs =
            BTreeMap::from([("project_name".to_string(), spec(FieldType::KebabCase, true))]);

        let errors = validate_values(
            specs.iter(),
            &values(&[("project_name", "my-tool"), ("typo", "value")]),
        );

        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].variable_name, "typo");
    }
}

#[cfg(test)]
mod default_tests {
    use super::*;
    use crate::project::FieldType;

    fn specs(pairs: Vec<(&str, VariableSpec)>) -> BTreeMap<String, VariableSpec> {
        pairs
            .into_iter()
            .map(|(name, spec)| (name.to_string(), spec))
            .collect()
    }

    fn spec(kind: FieldType, required: bool, default: Option<&str>) -> VariableSpec {
        VariableSpec {
            kind,
            required,
            default: default.map(String::from),
            description: None,
        }
    }

    fn values(pairs: &[(&str, &str)]) -> Vars {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn a_declared_default_fills_in_a_variable_the_user_omitted() {
        let specs = specs(vec![(
            "edition",
            spec(FieldType::Text { max_length: None }, false, Some("2024")),
        )]);
        let mut vars = values(&[]);

        apply_defaults(specs.iter(), &mut vars);

        assert_eq!(vars["edition"], "2024");
    }

    #[test]
    fn a_supplied_value_wins_over_the_default() {
        let specs = specs(vec![(
            "edition",
            spec(FieldType::Text { max_length: None }, false, Some("2024")),
        )]);
        let mut vars = values(&[("edition", "2021")]);

        apply_defaults(specs.iter(), &mut vars);

        assert_eq!(vars["edition"], "2021");
    }

    #[test]
    fn applying_defaults_twice_changes_nothing() {
        // `diff-template` regenerates from recorded values; if defaults
        // were applied differently on the second run it would report drift
        // that does not exist.
        let specs = specs(vec![(
            "edition",
            spec(FieldType::Text { max_length: None }, false, Some("2024")),
        )]);
        let mut vars = values(&[]);

        apply_defaults(specs.iter(), &mut vars);
        let once = vars.clone();
        apply_defaults(specs.iter(), &mut vars);

        assert_eq!(once, vars);
    }

    #[test]
    fn a_required_variable_with_a_default_need_not_be_supplied() {
        let specs = specs(vec![(
            "edition",
            spec(FieldType::Text { max_length: None }, true, Some("2024")),
        )]);
        let mut vars = values(&[]);

        apply_defaults(specs.iter(), &mut vars);

        assert!(validate_values(specs.iter(), &vars).is_empty());
    }

    #[test]
    fn a_required_variable_without_a_default_still_must_be_supplied() {
        let specs = specs(vec![(
            "project_name",
            spec(FieldType::KebabCase, true, None),
        )]);
        let mut vars = values(&[]);

        apply_defaults(specs.iter(), &mut vars);

        let errors = validate_values(specs.iter(), &vars);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].variable_name, "project_name");
    }
}
