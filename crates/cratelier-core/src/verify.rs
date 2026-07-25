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
            None if spec.required => errors.push(ValidationError {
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
        VariableSpec { kind, required }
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
