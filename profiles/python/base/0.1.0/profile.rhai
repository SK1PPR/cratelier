// python/base 0.1.0 — everything every Python project gets, and nothing
// specific to one kind of project.
//
// This profile writes no importable module: children extend `generate` and
// add their own. A child configures what base writes by setting these
// before it calls `call_parent(vars)`:
//
//   profile_ref     recorded in .cratelier/project.toml (default this one)
//   summary         one line, used in the README and the package metadata
//   project_extra   raw TOML added inside pyproject's [project] table
//   pyproject_extra raw TOML appended to pyproject.toml
//
// Note the two names for one project: the distribution is `my-thing`
// (hyphens, what you `pip install`) and the module is `my_thing`
// (underscores, what you `import`). They are not interchangeable — that is
// exactly what `snake_ident` exists for.

/// A markdown code fence. Cheaper than doubling backticks everywhere.
fn fence() { "```" }

/// The value, or `fallback` when the variable was not supplied.
fn default_to(value, fallback) {
    if type_of(value) == "()" { fallback } else { value }
}

/// A GitHub Actions expression, assembled rather than written literally —
/// its `${` opener would otherwise be read as string interpolation.
fn gha(expression) {
    "${" + "{ " + expression + " }}"
}

fn generate(vars) {
    let name = vars.project_name;
    let pkg = snake_ident(name);
    let python = default_to(vars.python_version, "3.11");
    let profile_ref = default_to(vars.profile_ref, "python/base@0.1.0");
    let summary = default_to(vars.summary, "A Python project.");
    let project_extra = default_to(vars.project_extra, "");
    let pyproject_extra = default_to(vars.pyproject_extra, "");

    write_pyproject(name, pkg, python, summary, project_extra, pyproject_extra);
    write_readme(name, pkg, summary, python);
    write_docs(name, pkg);
    write_governance(name);
    write_ci(python);

    write_dual_license(`The ${name} authors`);
    write_gitignore("python");
    write_editorconfig();

    write_provenance(name, python, profile_ref);
}

/// Packaging metadata and tool configuration, in one file because that is
/// where Python put them.
fn write_pyproject(name, pkg, python, summary, project_extra, pyproject_extra) {
    write_file("pyproject.toml", `[build-system]
requires = ["hatchling"]
build-backend = "hatchling.build"

[project]
name = "${name}"
version = "0.1.0"
description = "${summary}"
readme = "README.md"
requires-python = ">=${python}"
license = "MIT OR Apache-2.0"
license-files = ["LICENSE-MIT", "LICENSE-APACHE"]
authors = [{ name = "The ${name} authors" }]
dependencies = []
${project_extra}
[project.optional-dependencies]
dev = ["pytest>=8", "ruff>=0.6"]

[tool.hatch.build.targets.wheel]
packages = ["src/${pkg}"]

[tool.ruff]
line-length = 88
src = ["src", "tests"]

[tool.ruff.lint]
# pycodestyle, pyflakes, import sorting, pyupgrade, bugbear, simplify.
select = ["E", "F", "I", "UP", "B", "SIM"]

[tool.pytest.ini_options]
testpaths = ["tests"]
addopts = "-q"
${pyproject_extra}`);
}

/// The front door: what this is, how to install it, how to work on it.
fn write_readme(name, pkg, summary, python) {
    write_file("README.md", `# ${name}

${summary}

## Install

${fence()}sh
pip install ${name}
${fence()}

## Develop

${fence()}sh
python -m venv .venv
source .venv/bin/activate
pip install -e ".[dev]"
${fence()}

Then run what CI runs:

${fence()}sh
ruff check .
ruff format --check .
python -m pytest
${fence()}

Requires Python ${python} or newer.

## Layout

The distribution is ` + "`" + name + "`" + ` and the module is ` + "`" + pkg + "`" + `; ` + "`pip install`" + `
takes the first and ` + "`import`" + ` takes the second. See
[docs/architecture.md](docs/architecture.md) for the rest, and
[docs/adr/](docs/adr/) for the decisions behind it.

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
fn write_docs(name, pkg) {
    write_file("docs/architecture.md", `# Architecture

## Overview

${name} uses the ` + "`src/`" + ` layout: the package lives at ` + "`src/" + pkg + `/` + "`" + `
rather than at the repository root. That means tests import the *installed*
package rather than accidentally importing the source directory, so a
packaging mistake fails in CI instead of after release.

## Layout

${fence()}
pyproject.toml          packaging metadata and tool configuration
src/${pkg}/         the package
  __init__.py           the public API
tests/                  tests, importing the installed package
docs/                   architecture notes and decision records
.github/workflows/      continuous integration
${fence()}

## Conventions

- Everything is configured in ` + "`pyproject.toml`" + ` — packaging, ruff, and
  pytest. No ` + "`setup.py`" + `, no ` + "`.flake8`" + `, no ` + "`pytest.ini`" + `.
- Ruff does both linting and formatting; CI checks both, so run
  ` + "`ruff format`" + ` before pushing.
- Anything exported from ` + "`" + pkg + `.__init__` + "`" + ` is public API. Anything
  else is not, and may change without notice.
- Public functions carry type annotations. They are not enforced by a type
  checker yet; adding one is a decision worth an ADR.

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
python -m venv .venv
source .venv/bin/activate
pip install -e ".[dev]"
${fence()}

## Before you open a pull request

Run what CI runs, so you find out here rather than there:

${fence()}sh
ruff format .
ruff check --fix .
python -m pytest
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

Include what you need to reproduce it: affected version, Python version,
platform, and the smallest input that triggers the problem.

## What to expect

- An acknowledgement that the report was received.
- An assessment of whether it is exploitable, and how severely.
- A fix released before the details are published.

## Supported versions

Only the latest release receives security fixes.
`);
}

/// CI: lint, format check, and tests across the supported interpreters.
fn write_ci(python) {
    write_file(".github/workflows/ci.yml", `name: ci

on:
  push:
    branches: [main]
  pull_request:

jobs:
  test:
    name: lint and test
    runs-on: ubuntu-latest
    strategy:
      fail-fast: false
      matrix:
        # The oldest supported interpreter, and the newest.
        python-version: ["${python}", "3.13"]
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-python@v5
        with:
          python-version: ${gha("matrix.python-version")}
          cache: pip
      - run: pip install -e ".[dev]"
      - run: ruff check .
      - run: ruff format --check .
      - run: python -m pytest
`);
}

/// Record which profile produced this project, so it can be verified and
/// diffed against the template later.
fn write_provenance(name, python, profile_ref) {
    write_file(".cratelier/project.toml", `# Written by cratelier. Records the profile this project was generated
# from so ` + "`cratelier verify`" + ` and ` + "`cratelier diff-template`" + ` can check it
# against the template later. Safe to commit; edit only if you know why.
profile = "${profile_ref}"

[variables]
project_name = "${name}"
python_version = "${python}"
`);
}
