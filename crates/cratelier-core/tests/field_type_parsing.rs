use cratelier_core::project;

#[test]
fn kebab_case_variable_parses() {
    let raw = r#"
        format_version = 1
        language = "rust"
        name = "test"
        template_version = "0.1.0"

        [variables.project_name]
        type = "kebab-case"
        required = true

        [verification]
    "#;

    let profile = project::parse(raw).expect("kebab-case variable should parse");
    let var = &profile.variables["project_name"];
    assert!(matches!(var.kind, project::FieldType::KebabCase));
    assert!(var.required);
}

#[test]
fn semver_variable_parses() {
    let raw = r#"
        format_version = 1
        language = "rust"
        name = "test"
        template_version = "0.1.0"

        [variables.msrv]
        type = "semver"

        [verification]
    "#;

    let profile = project::parse(raw).expect("semver variable should parse");
    let var = &profile.variables["msrv"];
    assert!(matches!(var.kind, project::FieldType::Semver));
    assert!(
        !var.required,
        "required should default to false when omitted"
    );
}

#[test]
fn path_variable_parses() {
    let raw = r#"
        format_version = 1
        language = "rust"
        name = "test"
        template_version = "0.1.0"

        [variables.output_dir]
        type = "path"
        required = true

        [verification]
    "#;

    let profile = project::parse(raw).expect("path variable should parse");
    let var = &profile.variables["output_dir"];
    assert!(matches!(var.kind, project::FieldType::Path));
}

#[test]
fn choice_variable_parses_with_one_of() {
    let raw = r#"
        format_version = 1
        language = "rust"
        name = "test"
        template_version = "0.1.0"

        [variables.edition]
        type = "choice"
        one_of = ["2018", "2021", "2024"]
        required = true

        [verification]
    "#;

    let profile = project::parse(raw).expect("choice variable should parse");
    let var = &profile.variables["edition"];
    match &var.kind {
        project::FieldType::Choice { one_of } => {
            assert_eq!(
                one_of,
                &["2018".to_string(), "2021".to_string(), "2024".to_string()]
            );
        }
        other => panic!("expected Choice variant, got {other:?}"),
    }
}

#[test]
fn choice_variable_missing_one_of_fails_to_parse() {
    let raw = r#"
        format_version = 1
        language = "rust"
        name = "test"
        template_version = "0.1.0"

        [variables.edition]
        type = "choice"

        [verification]
    "#;

    let result = project::parse(raw);
    assert!(
        result.is_err(),
        "choice without one_of should fail to parse"
    );
}

#[test]
fn unknown_type_fails_to_parse() {
    let raw = r#"
        format_version = 1
        language = "rust"
        name = "test"
        template_version = "0.1.0"

        [variables.mystery]
        type = "not-a-real-kind"

        [verification]
    "#;

    let result = project::parse(raw);
    assert!(
        result.is_err(),
        "unrecognized type should fail to parse, not silently succeed"
    );
}
