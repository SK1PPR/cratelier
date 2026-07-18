use cratelier_core::project;

#[test]
fn old_shape_profile_parses_with_no_extends_or_script() {
    let raw = include_str!("fixtures/old_shape.toml");
    let profile = project::parse(raw).expect("old-shape profile.toml should parse");

    assert_eq!(profile.format_version, 1);
    assert_eq!(profile.name, "public-lib");
    assert_eq!(profile.template_version, semver::Version::new(0, 1, 0));
    assert!(profile.extends.is_none());
    assert!(profile.script.is_none());
    assert_eq!(profile.verification.required_files.len(), 10);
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
    assert!(result.is_err(), "profile.toml missing [verification] should fail to parse");
}
