//! The profile standard library: the files nearly every project needs,
//! written once here rather than pasted into every profile.
//!
//! Without this, a profile that wants to be correctly dual-licensed has to
//! carry 11KB of Apache boilerplate as an asset, and a community profile
//! that gets it slightly wrong ships a subtly broken licence. These are
//! conveniences, not policy — a profile that wants something else still
//! calls `write_file` directly.
//!
//! Everything here is a pure string transformation. Like the rest of
//! `core`, this module does no I/O; the host functions in
//! [`crate::engine`] hand what it returns to an `OutputSink`.

mod gitignore;

pub use gitignore::{KNOWN_GITIGNORES, gitignore};

/// The Apache-2.0 licence, verbatim.
pub const APACHE_LICENSE: &str = include_str!("LICENSE-APACHE.txt");

/// The MIT licence's permission and warranty paragraphs, without the title
/// or copyright line — those depend on the holder.
const MIT_BODY: &str = include_str!("LICENSE-MIT-body.txt");

/// The MIT licence, with its copyright line filled in.
///
/// `holder` goes in verbatim, so a profile passes whatever the project
/// should claim: a person, an organisation, or `"The <project> authors"`.
pub fn mit_license(holder: &str) -> String {
    format!("MIT License\n\nCopyright (c) {holder}\n\n{MIT_BODY}")
}

/// The Apache-2.0 licence text.
pub fn apache_license() -> &'static str {
    APACHE_LICENSE
}

/// An `.editorconfig` covering the settings editors actually disagree
/// about.
pub fn editorconfig() -> &'static str {
    "\
root = true

[*]
charset = utf-8
end_of_line = lf
insert_final_newline = true
trim_trailing_whitespace = true
indent_style = space
indent_size = 4

[*.{json,jsonc,yml,yaml,toml,md}]
indent_size = 2

[*.md]
# Two trailing spaces are a hard line break in markdown.
trim_trailing_whitespace = false

[Makefile]
indent_style = tab
"
}

/// Indent every non-empty line of `text` by `spaces`.
///
/// For splicing a block into a structured file — a YAML step, a TOML
/// table — without the caller doing line surgery in a template.
pub fn indent(text: &str, spaces: usize) -> String {
    let padding = " ".repeat(spaces);

    text.lines()
        .map(|line| {
            if line.trim().is_empty() {
                line.to_string()
            } else {
                format!("{padding}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Substitute `{{name}}` placeholders in `template` from `values`.
///
/// For profiles that keep their templates as verbatim assets rather than as
/// Rhai string literals — which sidesteps Rhai's escaping rules entirely,
/// and is the better choice for anything with a lot of backticks or `${`.
///
/// A placeholder with no matching value is left alone rather than replaced
/// with an empty string: a visible `{{typo}}` in the output is a bug
/// someone will notice, and a silent blank is not.
pub fn render(template: &str, values: &std::collections::BTreeMap<String, String>) -> String {
    let mut rendered = String::with_capacity(template.len());
    let mut rest = template;

    while let Some(start) = rest.find("{{") {
        rendered.push_str(&rest[..start]);
        let after = &rest[start + 2..];

        let Some(end) = after.find("}}") else {
            // An unclosed `{{` is just text.
            rendered.push_str(&rest[start..]);
            return rendered;
        };

        let name = after[..end].trim();
        match values.get(name) {
            Some(value) => rendered.push_str(value),
            None => {
                rendered.push_str("{{");
                rendered.push_str(&after[..end]);
                rendered.push_str("}}");
            }
        }

        rest = &after[end + 2..];
    }

    rendered.push_str(rest);
    rendered
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn the_mit_licence_carries_the_holder_and_the_full_body() {
        let text = mit_license("The widget authors");

        assert!(text.starts_with("MIT License\n\nCopyright (c) The widget authors\n"));
        assert!(text.contains("Permission is hereby granted"));
        assert!(text.contains("WITHOUT WARRANTY OF ANY KIND"));
        assert!(text.ends_with('\n'));
    }

    #[test]
    fn the_apache_licence_is_the_real_thing() {
        let text = apache_license();

        assert!(text.contains("Apache License"));
        assert!(text.contains("Version 2.0, January 2004"));
        assert!(text.contains("END OF TERMS AND CONDITIONS"));
    }

    #[test]
    fn the_editorconfig_declares_a_root() {
        let text = editorconfig();

        assert!(text.starts_with("root = true"));
        assert!(text.contains("end_of_line = lf"));
    }

    #[test]
    fn indent_leaves_blank_lines_blank() {
        let text = indent("first\n\nsecond", 2);

        assert_eq!(text, "  first\n\n  second");
    }

    #[test]
    fn indent_of_zero_changes_nothing() {
        assert_eq!(indent("a\nb", 0), "a\nb");
    }

    fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn render_substitutes_every_occurrence() {
        let out = render("{{name}} is {{name}}", &values(&[("name", "widget")]));

        assert_eq!(out, "widget is widget");
    }

    #[test]
    fn render_tolerates_whitespace_inside_the_braces() {
        let out = render("{{ name }}", &values(&[("name", "widget")]));

        assert_eq!(out, "widget");
    }

    #[test]
    fn an_unknown_placeholder_stays_visible_rather_than_vanishing() {
        let out = render("{{name}}/{{typo}}", &values(&[("name", "widget")]));

        assert_eq!(out, "widget/{{typo}}");
    }

    #[test]
    fn an_unclosed_placeholder_is_left_as_text() {
        let out = render("start {{name", &values(&[("name", "widget")]));

        assert_eq!(out, "start {{name");
    }

    #[test]
    fn a_template_with_no_placeholders_is_returned_unchanged() {
        assert_eq!(render("nothing here", &values(&[])), "nothing here");
    }
}
