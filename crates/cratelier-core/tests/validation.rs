use cratelier_core::project::{FieldType, validate};

#[test]
fn kebab_case_accepts_valid_and_rejects_invalid() {
    assert!(validate("name", &FieldType::KebabCase, "my-crate").is_ok());
    assert!(validate("name", &FieldType::KebabCase, "a").is_ok());

    assert!(
        validate("name", &FieldType::KebabCase, "").is_err(),
        "empty"
    );
    assert!(
        validate("name", &FieldType::KebabCase, "-leading").is_err(),
        "leading hyphen"
    );
    assert!(
        validate("name", &FieldType::KebabCase, "trailing-").is_err(),
        "trailing hyphen"
    );
    assert!(
        validate("name", &FieldType::KebabCase, "Has-Upper").is_err(),
        "uppercase"
    );
    assert!(
        validate("name", &FieldType::KebabCase, "../escape").is_err(),
        "path traversal"
    );
    assert!(
        validate("name", &FieldType::KebabCase, "nested/project").is_err(),
        "path separator"
    );
}

#[test]
fn snake_case_accepts_valid_and_rejects_invalid() {
    assert!(validate("name", &FieldType::SnakeCase, "my_module").is_ok());

    assert!(
        validate("name", &FieldType::SnakeCase, "").is_err(),
        "empty"
    );
    assert!(
        validate("name", &FieldType::SnakeCase, "_leading").is_err(),
        "leading underscore"
    );
    assert!(
        validate("name", &FieldType::SnakeCase, "trailing_").is_err(),
        "trailing underscore"
    );
    assert!(
        validate("name", &FieldType::SnakeCase, "Has-Hyphen").is_err(),
        "hyphen not allowed"
    );
}

#[test]
fn screaming_snake_case_accepts_valid_and_rejects_invalid() {
    assert!(validate("name", &FieldType::ScreamingSnakeCase, "MY_CONST").is_ok());

    assert!(
        validate("name", &FieldType::ScreamingSnakeCase, "").is_err(),
        "empty"
    );
    assert!(
        validate("name", &FieldType::ScreamingSnakeCase, "_LEADING").is_err(),
        "leading underscore"
    );
    assert!(
        validate("name", &FieldType::ScreamingSnakeCase, "TRAILING_").is_err(),
        "trailing underscore"
    );
    assert!(
        validate("name", &FieldType::ScreamingSnakeCase, "lower_case").is_err(),
        "lowercase not allowed"
    );
}

#[test]
fn pascal_case_accepts_valid_and_rejects_invalid() {
    assert!(validate("name", &FieldType::PascalCase, "MyType").is_ok());
    assert!(validate("name", &FieldType::PascalCase, "A").is_ok());

    assert!(
        validate("name", &FieldType::PascalCase, "").is_err(),
        "empty"
    );
    assert!(
        validate("name", &FieldType::PascalCase, "myType").is_err(),
        "lowercase start"
    );
    assert!(
        validate("name", &FieldType::PascalCase, "My-Type").is_err(),
        "hyphen not allowed"
    );
    assert!(
        validate("name", &FieldType::PascalCase, "My_Type").is_err(),
        "underscore not allowed"
    );
}

#[test]
fn semver_accepts_valid_and_rejects_invalid() {
    assert!(validate("v", &FieldType::Semver, "1.2.3").is_ok());
    assert!(validate("v", &FieldType::Semver, "0.1.0-beta.1").is_ok());

    assert!(validate("v", &FieldType::Semver, "not-a-version").is_err());
    assert!(
        validate("v", &FieldType::Semver, "1.2").is_err(),
        "missing patch"
    );
}

#[test]
fn path_accepts_valid_and_rejects_invalid() {
    assert!(validate("p", &FieldType::Path, "docs/architecture.md").is_ok());
    assert!(validate("p", &FieldType::Path, "a/b/c").is_ok());

    assert!(
        validate("p", &FieldType::Path, "/etc/passwd").is_err(),
        "absolute path"
    );
    assert!(
        validate("p", &FieldType::Path, "../escape").is_err(),
        "parent traversal"
    );
    assert!(
        validate("p", &FieldType::Path, "a/../../escape").is_err(),
        "embedded traversal"
    );
}

#[test]
fn choice_accepts_member_and_rejects_non_member() {
    let one_of = vec!["2018".to_string(), "2021".to_string(), "2024".to_string()];
    let kind = FieldType::Choice { one_of };

    assert!(validate("edition", &kind, "2021").is_ok());
    assert!(validate("edition", &kind, "1999").is_err());
}

#[test]
fn validation_error_carries_the_variable_name() {
    let err =
        validate("project_name", &FieldType::KebabCase, "Invalid Name").expect_err("should fail");
    assert_eq!(err.variable_name, "project_name");
}

#[test]
fn text_accepts_anything_without_control_characters() {
    let kind = FieldType::Text { max_length: None };

    for value in [
        "thumbv7em-none-eabihf",
        "A one-line summary, with punctuation!",
        "",
    ] {
        assert!(validate("summary", &kind, value).is_ok(), "{value:?}");
    }
}

#[test]
fn text_rejects_newlines_and_control_characters() {
    let kind = FieldType::Text { max_length: None };

    // A newline spliced into a TOML description is a syntax error, not a
    // formatting choice.
    for value in ["two\nlines", "tab\there", "bell\u{7}"] {
        let error = validate("summary", &kind, value).unwrap_err();
        assert!(error.error_message.contains("control"), "{value:?}");
    }
}

#[test]
fn text_enforces_a_declared_length_bound() {
    let kind = FieldType::Text {
        max_length: Some(5),
    };

    assert!(validate("summary", &kind, "12345").is_ok());

    let error = validate("summary", &kind, "123456").unwrap_err();
    assert!(error.error_message.contains("at most 5"));
}

#[test]
fn a_length_bound_counts_characters_not_bytes() {
    let kind = FieldType::Text {
        max_length: Some(3),
    };

    // Three characters, more than three bytes.
    assert!(validate("summary", &kind, "héé").is_ok());
}
