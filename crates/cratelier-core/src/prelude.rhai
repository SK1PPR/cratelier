// The cratelier prelude — in scope for every profile script.
//
// These are the helpers every profile was writing for itself, kept here so
// there is one correct version. Anything a profile defines under the same
// name wins: Rhai takes the last definition, and the prelude is prepended.

/// A markdown code fence.
///
/// Backtick strings do not process escapes and treat a backtick as their
/// own terminator, so a fence written inline has to be doubled. This reads
/// better and gets it right.
fn fence() { "```" }

/// A GitHub Actions expression: `gha("matrix.os")` produces the `${{ ... }}`
/// form.
///
/// Assembled rather than written literally, because `${` opens a Rhai
/// interpolation. A profile that writes the expression directly gets a
/// workflow that silently references nothing — the single easiest mistake
/// to make in a CI template, which is why it lives here.
fn gha(expression) {
    "${" + "{ " + expression + " }}"
}

/// The value, or `fallback` when it was not supplied.
///
/// Declared variables have defaults in `profile.toml`; this is for the
/// values a child profile passes up to its parent through `call_parent`,
/// which are configuration rather than user input.
fn default_to(value, fallback) {
    if type_of(value) == "()" { fallback } else { value }
}

/// Whether a value was supplied at all.
fn is_set(value) {
    type_of(value) != "()"
}
