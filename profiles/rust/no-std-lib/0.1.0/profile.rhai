// rust/no-std-lib 0.1.0 — a library that builds without the standard
// library.
//
// Adds the feature layering (`default` → `std`, plus `alloc`), a `no_std`
// entry point, and a CI job that builds against a bare-metal target —
// because a crate only stays no_std if something keeps checking.

fn generate(vars) {
    let name = vars.project_name;
    let target = default_to(vars.no_std_target, "thumbv7em-none-eabihf");

    vars.profile_ref = "rust/no-std-lib@0.1.0";
    vars.summary = "A no_std Rust library.";
    vars.crate_kind = "lib";
    vars.manifest_extra = `
[features]
default = ["std"]
std = ["alloc"]
alloc = []
`;

    call_parent(vars);

    write_lib(name);
    write_no_std_workflow(target);
}

/// The value, or `fallback` when the variable was not supplied.
fn default_to(value, fallback) {
    if type_of(value) == "()" { fallback } else { value }
}

/// A markdown code fence.
fn fence() { "```" }

/// The crate root: `no_std` by default, with std and alloc layered on top
/// as features rather than assumed.
fn write_lib(name) {
    let ident = snake_ident(name);
    let type_name = pascal_ident(name);

    write_file(`crates/${name}/src/lib.rs`, `//! ${name}
//!
//! Builds without the standard library. ``std`` and ``alloc`` are opt-in
//! features layered on top, so this crate stays usable on bare metal.

#![no_std]
#![warn(missing_docs)]
#![warn(missing_debug_implementations)]

#[cfg(feature = "alloc")]
extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

use core::fmt;

/// A borrowed value, usable with no allocator at all.
///
/// # Examples
///
/// ${fence()}
/// use ${ident}::${type_name};
///
/// let value = ${type_name}::new("hello");
/// assert_eq!(value.as_str(), "hello");
/// ${fence()}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ${type_name}<'a> {
    inner: &'a str,
}

impl<'a> ${type_name}<'a> {
    /// Borrow a string slice.
    pub const fn new(value: &'a str) -> Self {
        Self { inner: value }
    }

    /// The borrowed value.
    pub const fn as_str(&self) -> &'a str {
        self.inner
    }

    /// Its length in bytes.
    pub const fn len(&self) -> usize {
        self.inner.len()
    }

    /// Whether it is empty.
    pub const fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

impl fmt::Display for ${type_name}<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.inner)
    }
}

impl<'a> From<&'a str> for ${type_name}<'a> {
    fn from(value: &'a str) -> Self {
        Self::new(value)
    }
}

/// An owned counterpart, available once an allocator is.
#[cfg(feature = "alloc")]
pub fn to_owned(value: ${type_name}<'_>) -> alloc::string::String {
    alloc::string::String::from(value.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_keeps_the_value_it_borrowed() {
        assert_eq!(${type_name}::new("hello").as_str(), "hello");
    }

    #[test]
    fn length_and_emptiness_agree() {
        assert!(${type_name}::new("").is_empty());
        assert_eq!(${type_name}::from("hello").len(), 5);
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn to_owned_copies_the_value() {
        assert_eq!(to_owned(${type_name}::new("hello")), "hello");
    }
}
`);
}

/// A separate workflow rather than an override of base's CI: the bare-metal
/// build needs its own target and a build-only step, and keeping it apart
/// means base's CI can change without this being rewritten.
fn write_no_std_workflow(target) {
    write_file(".github/workflows/no-std.yml", `name: no-std

on:
  push:
    branches: [main]
  pull_request:

env:
  CARGO_TERM_COLOR: always
  RUSTFLAGS: -D warnings

jobs:
  bare-metal:
    name: build for ${target}
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${target}
      - uses: Swatinem/rust-cache@v2
      # --no-default-features is the point: the default feature set pulls
      # in std, which does not exist on this target.
      - run: cargo build --workspace --target ${target} --no-default-features
      - run: cargo build --workspace --target ${target} --no-default-features --features alloc
`);
}
