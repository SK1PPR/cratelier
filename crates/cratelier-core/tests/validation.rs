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
