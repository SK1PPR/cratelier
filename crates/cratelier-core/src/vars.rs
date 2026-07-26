//! Derived variables — values a profile computes from a value the user
//! supplied rather than asking for separately.
//!
//! `project::validate` answers "is this value conformant?"; this module
//! answers "what is this value in some other shape?". Both are exposed to
//! profile scripts, validation via the CLI before a run and these
//! transforms as host functions on the engine.
//!
//! Nothing here is ecosystem-specific. A project name is kebab-case by
//! convention; what an ecosystem calls the identifier form of it — a module,
//! a package, a crate — is the profile's business, not this module's.

/// The snake_case identifier form of a name: `"my-thing"` → `"my_thing"`.
///
/// A leading digit is prefixed with `_`, since `1password` is a legal
/// package name in most ecosystems but not a legal identifier in any of
/// them.
pub fn snake_ident(name: &str) -> String {
    let snake: String = name
        .chars()
        .map(|c| if c == '-' { '_' } else { c })
        .collect();

    if snake.starts_with(|c: char| c.is_ascii_digit()) {
        format!("_{snake}")
    } else {
        snake
    }
}

/// The kebab-case form of a name: `"my_thing"` → `"my-thing"`.
///
/// The inverse of [`snake_ident`], for ecosystems where the distribution
/// name is hyphenated even though the module name is not.
pub fn kebab_ident(name: &str) -> String {
    name.chars()
        .map(|c| if c == '_' { '-' } else { c })
        .collect()
}

/// The `PascalCase` form of a kebab- or snake-case name: `"my-thing"` →
/// `"MyThing"`. Used for generated type names.
pub fn pascal_ident(name: &str) -> String {
    name.split(['-', '_'])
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
    fn snake_ident_replaces_hyphens_with_underscores() {
        assert_eq!(snake_ident("my-thing"), "my_thing");
        assert_eq!(snake_ident("a-b-c"), "a_b_c");
    }

    #[test]
    fn snake_ident_leaves_an_already_valid_identifier_alone() {
        assert_eq!(snake_ident("thing"), "thing");
        assert_eq!(snake_ident("my_thing"), "my_thing");
    }

    #[test]
    fn snake_ident_escapes_a_leading_digit() {
        assert_eq!(snake_ident("1password"), "_1password");
        assert_eq!(snake_ident("2fa-tool"), "_2fa_tool");
    }

    #[test]
    fn kebab_ident_replaces_underscores_with_hyphens() {
        assert_eq!(kebab_ident("my_thing"), "my-thing");
        assert_eq!(kebab_ident("my-thing"), "my-thing");
    }

    #[test]
    fn snake_and_kebab_round_trip_for_simple_names() {
        assert_eq!(kebab_ident(&snake_ident("my-thing")), "my-thing");
    }

    #[test]
    fn pascal_ident_capitalizes_each_word() {
        assert_eq!(pascal_ident("my-thing"), "MyThing");
        assert_eq!(pascal_ident("my_thing"), "MyThing");
        assert_eq!(pascal_ident("widget"), "Widget");
    }

    #[test]
    fn pascal_ident_ignores_empty_segments() {
        assert_eq!(pascal_ident("a--b"), "AB");
    }
}
