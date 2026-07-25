// rust/public-lib 0.1.0 — a library intended for crates.io.
//
// Adds the publish-facing pieces on top of rust/base: crates.io metadata,
// a documented public API with doctests, a release workflow, and the
// checklist that goes with it.

fn generate(vars) {
    let name = vars.project_name;

    vars.profile_ref = "rust/public-lib@0.1.0";
    vars.summary = "A Rust library.";
    vars.crate_kind = "lib";

    // crates.io rejects a publish without these, so they ship filled in
    // enough to be valid and obvious enough to be edited.
    vars.package_extra = `readme = "README.md"
keywords = []
categories = []
`;
    vars.manifest_extra = `
[dev-dependencies]

[package.metadata.docs.rs]
all-features = true
`;

    call_parent(vars);

    write_lib(name);
    write_release_workflow();
    write_release_checklist(name);
}

/// A markdown code fence.
fn fence() { "```" }

/// A GitHub Actions expression, assembled rather than written literally —
/// its `${` opener would otherwise be read as string interpolation.
fn gha(expression) {
    "${" + "{ " + expression + " }}"
}

/// The public API: documented, tested, and with its docs checked by CI.
fn write_lib(name) {
    let ident = crate_ident(name);
    let type_name = pascal_ident(name);

    write_file(`crates/${name}/src/lib.rs`, `//! ${name}
//!
//! Replace this with what the crate is for. The first line becomes the
//! summary on docs.rs, so make it a sentence rather than a title.

#![doc(html_root_url = "https://docs.rs/${name}")]
#![warn(missing_docs)]
#![warn(missing_debug_implementations)]
#![warn(rustdoc::broken_intra_doc_links)]

use std::fmt;

/// The crate's entry-point type.
///
/// # Examples
///
/// ${fence()}
/// use ${ident}::${type_name};
///
/// let value = ${type_name}::new("hello");
/// assert_eq!(value.as_str(), "hello");
/// ${fence()}
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ${type_name} {
    inner: String,
}

impl ${type_name} {
    /// Wrap an owned or borrowed string.
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            inner: value.into(),
        }
    }

    /// The wrapped value.
    pub fn as_str(&self) -> &str {
        &self.inner
    }
}

impl fmt::Display for ${type_name} {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.inner)
    }
}

impl From<&str> for ${type_name} {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_keeps_the_value_it_was_given() {
        assert_eq!(${type_name}::new("hello").as_str(), "hello");
    }

    #[test]
    fn display_and_as_str_agree() {
        let value = ${type_name}::from("hello");

        assert_eq!(value.to_string(), value.as_str());
    }
}
`);
}

/// Publish on a pushed tag, but only after the tests that gate it pass.
fn write_release_workflow() {
    write_file(".github/workflows/release.yml", `name: release

on:
  push:
    tags: ["v*"]

env:
  CARGO_TERM_COLOR: always

jobs:
  publish:
    name: publish to crates.io
    runs-on: ubuntu-latest
    permissions:
      contents: read
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo test --workspace --all-features
      - run: cargo package --workspace
      - run: cargo publish --workspace
        env:
          CARGO_REGISTRY_TOKEN: ${gha("secrets.CARGO_REGISTRY_TOKEN")}
`);
}

/// The checklist, because the parts a workflow cannot check are the parts
/// people forget.
fn write_release_checklist(name) {
    write_file("docs/releasing.md", `# Releasing ${name}

Publishing is automated on a pushed tag. Everything below is what has to be
true before the tag exists.

## Before tagging

1. ``cargo test --workspace --all-features`` passes.
2. ``cargo publish --dry-run`` passes — it catches missing metadata and
   files excluded from the package that the build still needs.
3. The version in ``crates/${name}/Cargo.toml`` is bumped, and the bump
   matches what changed:
   - breaking API change → major (or minor while below 1.0)
   - new API, nothing removed → minor
   - fixes only → patch
4. The changelog entry names the version and the date.
5. ``keywords`` and ``categories`` in the manifest are filled in. crates.io
   accepts empty ones, but nobody will find the crate.

## Tagging

${fence()}sh
git tag -a v0.1.0 -m "v0.1.0"
git push origin v0.1.0
${fence()}

The release workflow runs the tests again, packages, and publishes with
``CARGO_REGISTRY_TOKEN``. Set that secret on the repository before the
first release.

## After

- Check the crate renders correctly on docs.rs; a doc build failure there
  does not fail CI.
- A published version cannot be replaced. If a release is wrong, yank it
  and publish a fixed version:

${fence()}sh
cargo yank --version 0.1.0
${fence()}
`);
}
