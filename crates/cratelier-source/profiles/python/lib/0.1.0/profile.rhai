// python/lib 0.1.0 — an importable package.
//
// Everything shared with the other Python profiles comes from python/base;
// this script adds the package itself and its tests.

fn generate(vars) {
    let name = vars.project_name;

    vars.profile_ref = "python/lib@0.1.0";
    vars.summary = "A Python library.";
    call_parent(vars);

    write_package(name);
    write_tests(name);
}

/// The package: a documented, annotated public API under `src/`.
fn write_package(name) {
    let pkg = snake_ident(name);
    let type_name = pascal_ident(name);

    write_file(`src/${pkg}/__init__.py`, `"""${name}.

Replace this docstring with what the package is for. Everything listed in
``__all__`` is public API; everything else may change without notice.
"""

from ${pkg}.core import ${type_name}, greet

__all__ = ["${type_name}", "greet"]

__version__ = "0.1.0"
`);

    write_file(`src/${pkg}/core.py`, `"""The package's implementation.

Kept separate from ``__init__`` so the public surface is a short, readable
list of re-exports rather than the code itself.
"""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True, slots=True)
class ${type_name}:
    """A value this package knows how to handle.

    Frozen because a value object that can be mutated after construction
    tends to be mutated somewhere far away from where it was created.
    """

    value: str

    def __post_init__(self) -> None:
        if not self.value:
            raise ValueError("value must not be empty")

    def __str__(self) -> str:
        return self.value


def greet(subject: ${type_name} | str) -> str:
    """Return a greeting for ``subject``.

    Accepts either the wrapper type or a plain string, so callers are not
    forced to construct one for the simple case.

    >>> greet("world")
    'Hello, world!'
    """
    if isinstance(subject, str):
        subject = ${type_name}(subject)

    return f"Hello, {subject}!"
`);

    // Marks the package as typed, so type checkers use the annotations
    // rather than ignoring an installed dependency.
    write_file(`src/${pkg}/py.typed`, "");
}

/// Tests that import the installed package, not the source directory.
fn write_tests(name) {
    let pkg = snake_ident(name);
    let type_name = pascal_ident(name);

    write_file("tests/test_core.py", `"""Tests for the public API.

These import ``${pkg}`` the way a user would. With the src layout that
only works against the installed package, so a packaging mistake fails
here rather than after release.
"""

from __future__ import annotations

import pytest

from ${pkg} import ${type_name}, greet


def test_greet_accepts_a_plain_string() -> None:
    assert greet("world") == "Hello, world!"


def test_greet_accepts_the_wrapper_type() -> None:
    assert greet(${type_name}("world")) == "Hello, world!"


def test_an_empty_value_is_rejected_at_construction() -> None:
    with pytest.raises(ValueError, match="must not be empty"):
        ${type_name}("")


def test_values_compare_by_content() -> None:
    assert ${type_name}("a") == ${type_name}("a")
    assert ${type_name}("a") != ${type_name}("b")
`);
}
