use cratelier_core::project;

#[test]
fn minimal_profile_parses_with_no_variables_extends_or_script() {
    let raw = include_str!("fixtures/minimal.toml");
    let profile = project::parse(raw).expect("minimal profile.toml should parse");

    assert_eq!(profile.format_version, 1);
    assert_eq!(profile.name, "minimal");
    assert_eq!(profile.template_version, semver::Version::new(0, 1, 0));
    assert!(profile.extends.is_none());
    assert!(profile.script.is_none());
    assert!(profile.variables.is_empty());
    assert!(profile.verification.required_files.is_empty());
}

#[test]
fn all_variable_kinds_profile_parses_every_field_type() {
    let raw = include_str!("fixtures/all_variable_kinds.toml");
    let profile = project::parse(raw).expect("all-variable-kinds profile.toml should parse");

    assert!(matches!(
        profile.variables["project_name"].kind,
        project::FieldType::KebabCase
    ));
    assert!(profile.variables["project_name"].required);

    assert!(matches!(
        profile.variables["msrv"].kind,
        project::FieldType::Semver
    ));

    assert!(matches!(
        profile.variables["output_dir"].kind,
        project::FieldType::Path
    ));
    assert!(
        !profile.variables["output_dir"].required,
        "required should default to false"
    );

    match &profile.variables["edition"].kind {
        project::FieldType::Choice { one_of } => {
            assert_eq!(
                one_of,
                &["2018".to_string(), "2021".to_string(), "2024".to_string()]
            );
        }
        other => panic!("expected Choice variant for edition, got {other:?}"),
    }
}

#[test]
fn new_shape_profile_parses_extends_and_script() {
    let raw = include_str!("fixtures/new_shape.toml");
    let profile = project::parse(raw).expect("new-shape profile.toml should parse");

    assert_eq!(profile.extends.as_deref(), Some("rust/base@0.1.0"));

    let script = profile.script.expect("script table should be present");
    assert_eq!(script.entrypoint, "profile.rhai");
    assert!(!script.network);
    assert!(!script.exec);
}

#[test]
fn missing_required_field_fails_to_parse() {
    let raw = r#"
        format_version = 1
        language = "rust"
        name = "broken"
        template_version = "0.1.0"
    "#; // missing [verification], which is not Option<T>

    let result = project::parse(raw);
    assert!(
        result.is_err(),
        "profile.toml missing [verification] should fail to parse"
    );
}

#[test]
fn a_language_the_crate_has_never_heard_of_parses() {
    // The engine is not ecosystem-specific, so neither is the schema:
    // adding Python is adding profiles, not changing this crate.
    for language in ["python", "typescript", "go", "objective-c"] {
        let raw = format!(
            r#"
                format_version = 1
                language = "{language}"
                name = "lib"
                template_version = "0.1.0"
                [verification]
            "#
        );

        let profile = project::parse(&raw)
            .unwrap_or_else(|e| panic!("language `{language}` should parse: {e}"));
        assert_eq!(profile.language.as_str(), language);
    }
}

#[test]
fn a_language_that_could_not_be_a_directory_name_is_rejected() {
    let raw = r#"
        format_version = 1
        language = "Not A Language"
        name = "lib"
        template_version = "0.1.0"
        [verification]
    "#;

    let error = project::parse(raw).unwrap_err().to_string();
    assert!(error.contains("Not A Language"), "{error}");
}

#[test]
fn a_profile_written_for_a_newer_schema_is_refused() {
    // Parsing it as v1 would not fail — it would generate something subtly
    // wrong, and the person to notice would be whoever ran it.
    let raw = r#"
        format_version = 2
        language = "rust"
        name = "future"
        template_version = "0.1.0"
        [verification]
    "#;

    let error = project::parse(raw).unwrap_err().to_string();
    assert!(error.contains("format_version 2"), "{error}");
    assert!(error.contains("upgrade cratelier"), "{error}");
}

#[test]
fn a_text_variable_parses_with_and_without_a_length_bound() {
    let raw = r#"
        format_version = 1
        language = "rust"
        name = "texty"
        template_version = "0.1.0"

        [variables.summary]
        type = "text"

        [variables.target]
        type = "text"
        max_length = 60

        [verification]
    "#;

    let profile = project::parse(raw).unwrap();
    assert_eq!(profile.variables.len(), 2);
}

#[test]
fn a_variable_can_declare_a_default_and_a_description() {
    let raw = r#"
        format_version = 1
        language = "rust"
        name = "defaulted"
        template_version = "0.1.0"

        [variables.edition]
        type = "choice"
        one_of = ["2021", "2024"]
        default = "2024"
        description = "The Rust edition."

        [verification]
    "#;

    let profile = project::parse(raw).unwrap();
    let edition = &profile.variables["edition"];

    assert_eq!(edition.default.as_deref(), Some("2024"));
    assert_eq!(edition.description.as_deref(), Some("The Rust edition."));
}

#[test]
fn a_default_that_violates_its_own_type_is_the_authors_problem_not_the_users() {
    let raw = r#"
        format_version = 1
        language = "rust"
        name = "broken"
        template_version = "0.1.0"

        [variables.project_name]
        type = "kebab-case"
        default = "Not Kebab"

        [verification]
    "#;

    let error = project::parse(raw).unwrap_err().to_string();
    assert!(error.contains("project_name"), "{error}");
}

#[test]
fn a_default_outside_a_choice_is_refused() {
    let raw = r#"
        format_version = 1
        language = "rust"
        name = "broken"
        template_version = "0.1.0"

        [variables.edition]
        type = "choice"
        one_of = ["2021", "2024"]
        default = "1999"

        [verification]
    "#;

    assert!(project::parse(raw).is_err());
}
