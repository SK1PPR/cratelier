// rust/base 0.1.0 — everything every Rust project gets, and nothing
// specific to one kind of project.
//
// This profile writes no `src/`: children extend `generate` and add their
// own entry point. A child configures what base writes by setting these
// before it calls `call_parent(vars)`:
//
//   profile_ref     recorded in .cratelier/project.toml (default this one)
//   summary         one line, used in the README and Cargo description
//   crate_kind      "bin" or "lib" (default "lib")
//   package_extra   raw TOML added inside the member's [package] table
//   manifest_extra  raw TOML appended to the member's Cargo.toml
//
// Rhai note: backtick strings interpolate `${...}` but do not process
// escapes, so newlines are literal and a literal backtick is written twice.

/// A markdown code fence. Cheaper than doubling backticks everywhere.
fn fence() { "```" }

/// The value, or `fallback` when the variable was not supplied.
fn default_to(value, fallback) {
    if type_of(value) == "()" { fallback } else { value }
}

fn generate(vars) {
    let name = vars.project_name;
    let edition = default_to(vars.edition, "2024");
    let msrv = default_to(vars.msrv, "1.85.0");
    let profile_ref = default_to(vars.profile_ref, "rust/base@0.1.0");
    let summary = default_to(vars.summary, "A Rust project.");
    let crate_kind = default_to(vars.crate_kind, "lib");
    let package_extra = default_to(vars.package_extra, "");
    let manifest_extra = default_to(vars.manifest_extra, "");

    // Cargo's resolver v3 is edition-2024 only.
    let resolver = if edition == "2024" { "3" } else { "2" };

    write_workspace_manifest(name, edition, msrv, resolver);
    write_crate(name, summary, crate_kind, package_extra, manifest_extra);
    write_readme(name, summary, crate_kind, msrv);
    write_docs(name, crate_kind);
    write_governance(name);
    write_licenses(name);
    write_ci(msrv);

    copy_asset("gitignore", ".gitignore");
    write_provenance(name, edition, msrv, profile_ref);
}

/// The workspace root `Cargo.toml`: shared package metadata and lints, one
/// member crate.
fn write_workspace_manifest(name, edition, msrv, resolver) {
    write_file("Cargo.toml", `[workspace]
resolver = "${resolver}"
members = ["crates/${name}"]

[workspace.package]
edition = "${edition}"
rust-version = "${msrv}"
license = "MIT OR Apache-2.0"

[workspace.dependencies]

[workspace.lints.rust]
unsafe_code = "forbid"
unreachable_pub = "warn"

[workspace.lints.clippy]
all = { level = "warn", priority = -1 }
`);
}

/// The member crate's manifest. Its `src/` is the child profile's job.
fn write_crate(name, summary, crate_kind, package_extra, manifest_extra) {
    let target = if crate_kind == "bin" {
        `[[bin]]
name = "${name}"
path = "src/main.rs"
`
    } else {
        `[lib]
name = "${crate_ident(name)}"
path = "src/lib.rs"
`
    };

    write_file(`crates/${name}/Cargo.toml`, `[package]
name = "${name}"
version = "0.1.0"
edition.workspace = true
rust-version.workspace = true
license.workspace = true
description = "${summary}"
${package_extra}
[lints]
workspace = true

${target}
[dependencies]
${manifest_extra}`);
}

/// The front door: what this is, how to build it, how to use it.
fn write_readme(name, summary, crate_kind, msrv) {
    let use_it = if crate_kind == "bin" {
        `## Install

${fence()}sh
cargo install --path crates/${name}
${fence()}

## Usage

${fence()}sh
${name} --help
${name} --version
${fence()}
`
    } else {
        `## Use

Add it to a workspace member's dependencies:

${fence()}toml
[dependencies]
${name} = { path = "crates/${name}" }
${fence()}
`
    };

    write_file("README.md", `# ${name}

${summary}

${use_it}
## Development

${fence()}sh
cargo test --workspace
cargo clippy --all-targets --all-features -- -D warnings
${fence()}

Requires Rust ${msrv} or newer.

## Layout

See [docs/architecture.md](docs/architecture.md) for the workspace layout
and the conventions this repository follows, and [docs/adr/](docs/adr/) for
the decisions behind them.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security reports go through
[SECURITY.md](SECURITY.md), not the issue tracker.

## License

Dual-licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. Unless you state otherwise, any contribution you
intentionally submit for inclusion in this work shall be dual licensed as
above, without any additional terms or conditions.
`);
}

/// Long-form docs: the architecture overview and the ADR log.
fn write_docs(name, crate_kind) {
    let entry = if crate_kind == "bin" {
        "  src/main.rs           entry point"
    } else {
        "  src/lib.rs            the public API"
    };

    write_file("docs/architecture.md", `# Architecture

## Overview

${name} is a Cargo workspace with a single member crate, ` + "`crates/" + name + "`" + `.
Keeping the code in a workspace member rather than at the root means a
second crate can be added later without moving files or breaking paths.

## Layout

${fence()}
Cargo.toml              workspace root: shared metadata and lints
crates/${name}/         the ${crate_kind} crate
${entry}
docs/                   architecture notes and decision records
.github/workflows/      continuous integration
${fence()}

## Conventions

- Shared package metadata lives in ` + "`[workspace.package]`" + ` and is inherited by
  members with ` + "`edition.workspace = true`" + ` and friends. Change it in one
  place.
- Lints are configured once in ` + "`[workspace.lints]`" + `; members opt in with
  ` + "`[lints] workspace = true`" + `. CI runs clippy with warnings denied, so a
  new lint failing locally is a build failure in CI too.
- Anything with I/O at the edges and logic in the middle keeps the logic in
  plain functions that take their inputs as arguments, so tests never have
  to spawn a process or touch the filesystem to exercise it.

## Decisions

Anything with a trade-off worth remembering goes in ` + "`docs/adr/`" + `. See the
README there for the format.
`);

    write_file("docs/adr/README.md", `# Architecture decision records

An ADR captures one decision: what was chosen, what it was chosen over, and
what that costs. Write one when a choice is expensive to reverse or when
the reasoning would otherwise be lost.

## Format

One file per decision, named ` + "`NNNN-short-title.md`" + `, numbered in the order
they were accepted. Start from this skeleton:

${fence()}markdown
# NNNN — Title

Status: proposed | accepted | superseded by NNNN

## Context

What was true when this came up, and what forced a decision.

## Decision

What was chosen, stated plainly.

## Consequences

What this makes easy, what it makes hard, and what has to change if it is
ever reversed.
${fence()}

## Rules

- Never rewrite an accepted record. Supersede it with a new one and update
  the old record's status to point at it.
- Record the decision, not the discussion.
`);
}

/// Contributor-facing files: how to build, and how to report a
/// vulnerability.
fn write_governance(name) {
    write_file("CONTRIBUTING.md", `# Contributing to ${name}

Thanks for taking the time to contribute.

## Getting set up

${fence()}sh
cargo build --workspace
cargo test --workspace
${fence()}

## Before you open a pull request

Run what CI runs, so you find out here rather than there:

${fence()}sh
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
${fence()}

## Commits

Write the message for someone reading it in a year with no memory of the
change: what changed, and why it needed to. If the "why" is obvious from
the diff, a subject line is enough.

## Changes worth an ADR

If your change locks in a decision that would be expensive to reverse — a
dependency that spreads through the codebase, a data format, a public API
shape — add a record under ` + "`docs/adr/`" + ` alongside the code.
`);

    write_file("SECURITY.md", `# Security policy

## Reporting a vulnerability

Please do not open a public issue for a security problem.

Report it privately through GitHub's "Report a vulnerability" flow on the
Security tab of this repository. If that is unavailable, contact a
maintainer directly and wait for a reply before disclosing anything
publicly.

Include what you need to reproduce it: affected version, platform, and the
smallest input that triggers the problem.

## What to expect

- An acknowledgement that the report was received.
- An assessment of whether it is exploitable, and how severely.
- A fix released before the details are published.

## Supported versions

Only the latest release receives security fixes.
`);
}

/// Dual MIT/Apache-2.0 licensing, the Rust ecosystem default.
fn write_licenses(name) {
    write_file("LICENSE-MIT", `MIT License

Copyright (c) The ${name} authors

` + asset("mit-body"));

    copy_asset("LICENSE-APACHE", "LICENSE-APACHE");
}

/// CI: format, lint, and test on stable, plus a build against the declared
/// MSRV so the claim in Cargo.toml stays honest.
fn write_ci(msrv) {
    write_file(".github/workflows/ci.yml", `name: ci

on:
  push:
    branches: [main]
  pull_request:

env:
  CARGO_TERM_COLOR: always
  RUSTFLAGS: -D warnings

jobs:
  test:
    name: format, lint, test
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - uses: Swatinem/rust-cache@v2
      - run: cargo fmt --all -- --check
      - run: cargo clippy --all-targets --all-features -- -D warnings
      - run: cargo test --workspace --all-features

  msrv:
    name: minimum supported rust version
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@${msrv}
      - uses: Swatinem/rust-cache@v2
      - run: cargo check --workspace --all-features
`);
}

/// Record which profile produced this project, so it can be verified and
/// diffed against the template later.
fn write_provenance(name, edition, msrv, profile_ref) {
    write_file(".cratelier/project.toml", `# Written by cratelier. Records the profile this project was generated
# from so ` + "`cratelier verify`" + ` and ` + "`cratelier diff-template`" + ` can check it
# against the template later. Safe to commit; edit only if you know why.
profile = "${profile_ref}"

[variables]
project_name = "${name}"
edition = "${edition}"
msrv = "${msrv}"
`);
}
