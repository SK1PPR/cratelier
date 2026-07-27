// python/cli 0.1.0 — a command-line tool installed as a console script.
//
// Adds the entry point and its argument handling on top of python/base,
// plus the `[project.scripts]` table that makes `pip install` put the
// command on PATH.

fn generate(vars) {
    let name = vars.project_name;
    let pkg = snake_ident(name);

    vars.profile_ref = "python/cli@0.1.0";
    vars.summary = "A command-line tool.";
    vars.project_extra = `
[project.scripts]
${name} = "${pkg}.cli:main"
`;
    call_parent(vars);

    write_package(name);
    write_tests(name);
}

/// The package: a `main` that parses arguments and a `run` that does not,
/// so the behaviour is testable without spawning a process.
fn write_package(name) {
    let pkg = snake_ident(name);

    write_file(`src/${pkg}/__init__.py`, `"""${name}.

The command-line entry point lives in ``${pkg}.cli``.
"""

__all__ = ["__version__"]

__version__ = "0.1.0"
`);

    write_file(`src/${pkg}/cli.py`, `"""Command-line entry point.

``main`` owns the process — it reads ``sys.argv`` and returns an exit code.
``run`` owns the behaviour and takes its arguments explicitly, which is
what the tests call.
"""

from __future__ import annotations

import argparse
import sys
from collections.abc import Sequence

from ${pkg} import __version__


def build_parser() -> argparse.ArgumentParser:
    """The argument parser, as its own function so tests can inspect it."""
    parser = argparse.ArgumentParser(
        prog="${name}",
        description="A command-line tool.",
    )
    parser.add_argument(
        "--version",
        action="version",
        version=f"%(prog)s {__version__}",
    )
    parser.add_argument(
        "name",
        nargs="?",
        default="world",
        help="who to greet (default: world)",
    )
    return parser


def run(argv: Sequence[str] | None = None) -> str:
    """Handle one invocation's arguments and return what to print."""
    args = build_parser().parse_args(argv)
    return f"Hello, {args.name}!"


def main(argv: Sequence[str] | None = None) -> int:
    """Entry point. Returns the process exit code."""
    try:
        print(run(argv))
    except (OSError, ValueError) as error:
        print(f"${name}: {error}", file=sys.stderr)
        return 1

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
`);

    write_file(`src/${pkg}/py.typed`, "");
}

/// Tests for the argument handling, without spawning the command.
fn write_tests(name) {
    let pkg = snake_ident(name);

    write_file("tests/test_cli.py", `"""Tests for the command-line interface.

``run`` is called directly rather than through a subprocess: the point is
the argument handling, and a subprocess would only add startup cost and a
worse failure message.
"""

from __future__ import annotations

import pytest

from ${pkg} import __version__
from ${pkg}.cli import build_parser, main, run


def test_the_default_subject_is_world() -> None:
    assert run([]) == "Hello, world!"


def test_a_positional_argument_is_used_as_the_subject() -> None:
    assert run(["everyone"]) == "Hello, everyone!"


def test_an_unknown_flag_exits_rather_than_being_ignored() -> None:
    with pytest.raises(SystemExit) as exit_info:
        run(["--nope"])

    assert exit_info.value.code != 0


def test_the_version_flag_reports_the_package_version(
    capsys: pytest.CaptureFixture[str],
) -> None:
    with pytest.raises(SystemExit) as exit_info:
        build_parser().parse_args(["--version"])

    assert exit_info.value.code == 0
    assert __version__ in capsys.readouterr().out


def test_main_prints_and_reports_success(capsys: pytest.CaptureFixture[str]) -> None:
    assert main([]) == 0
    assert capsys.readouterr().out.strip() == "Hello, world!"
`);
}
