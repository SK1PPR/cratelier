//! Derived variables — values a profile computes from a value the user
//! supplied rather than asking for separately.
//!
//! `project::validate` answers "is this value conformant?"; this module
//! answers "what is this value in some other shape?". Both are exposed to
//! profile scripts, validation via the CLI before a run and these
//! transforms as host functions on the engine.

/// The Rust identifier form of a kebab-case project name: `"my-crate"` →
/// `"my_crate"`.
///
/// A leading digit is prefixed with `_`, since `1password` is a legal crate
/// name on crates.io but not a legal Rust identifier for `use` paths or
/// module names.
pub fn crate_ident(project_name: &str) -> String {
    let snake: String = project_name
        .chars()
        .map(|c| if c == '-' { '_' } else { c })
        .collect();

    if snake.starts_with(|c: char| c.is_ascii_digit()) {
        format!("_{snake}")
    } else {
        snake
    }
}

/// The `PascalCase` form of a kebab- or snake-case name: `"my-crate"` →
/// `"MyCrate"`. Used for generated type names.
pub fn pascal_ident(project_name: &str) -> String {
    project_name
        .split(['-', '_'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_ident_replaces_hyphens_with_underscores() {
        assert_eq!(crate_ident("my-crate"), "my_crate");
        assert_eq!(crate_ident("a-b-c"), "a_b_c");
    }

    #[test]
    fn crate_ident_leaves_an_already_valid_identifier_alone() {
        assert_eq!(crate_ident("crate"), "crate");
        assert_eq!(crate_ident("my_crate"), "my_crate");
    }

    #[test]
    fn crate_ident_escapes_a_leading_digit() {
        assert_eq!(crate_ident("1password"), "_1password");
        assert_eq!(crate_ident("2fa-tool"), "_2fa_tool");
    }

    #[test]
    fn pascal_ident_capitalizes_each_word() {
        assert_eq!(pascal_ident("my-crate"), "MyCrate");
        assert_eq!(pascal_ident("my_crate"), "MyCrate");
        assert_eq!(pascal_ident("widget"), "Widget");
    }

    #[test]
    fn pascal_ident_ignores_empty_segments() {
        assert_eq!(pascal_ident("a--b"), "AB");
    }
}
