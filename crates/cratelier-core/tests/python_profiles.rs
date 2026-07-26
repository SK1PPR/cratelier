//! Step 3 of `docs/PLAN.md`: a second ecosystem, generated through the
//! same engine, schema, and standard library as the Rust one.
//!
//! What these assert is mostly "Python's conventions survived contact with
//! a system designed while looking at Cargo" — distribution vs. module
//! naming above all.

use std::{collections::BTreeMap, path::Path};

use cratelier_core::{
    engine::{Bundle, run_generate},
    fs::InMemorySink,
    project::{self, Profile},
    verify::apply_defaults,
};

const BASE_SCRIPT: &str = include_str!("../../../profiles/python/base/0.1.0/profile.rhai");
const BASE_MANIFEST: &str = include_str!("../../../profiles/python/base/0.1.0/profile.toml");

const LIB: (&str, &str) = (
    include_str!("../../../profiles/python/lib/0.1.0/profile.toml"),
    include_str!("../../../profiles/python/lib/0.1.0/profile.rhai"),
);
const CLI: (&str, &str) = (
    include_str!("../../../profiles/python/cli/0.1.0/profile.toml"),
    include_str!("../../../profiles/python/cli/0.1.0/profile.rhai"),
);

const ALL: [(&str, (&str, &str)); 2] = [("lib", LIB), ("cli", CLI)];

fn vars(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn generate(child: (&str, &str), pairs: &[(&str, &str)]) -> (Profile, InMemorySink) {
    let profile = project::parse(child.0).expect("child profile.toml should parse");

    // The CLI fills in declared defaults before running a hook; do the same
    // here, or every optional variable arrives empty.
    let mut values = vars(pairs);
    apply_defaults(profile.variables.iter(), &mut values);

    let mut sink = InMemorySink::new();
    run_generate(
        &[Bundle::new(BASE_SCRIPT), Bundle::new(child.1)],
        &values,
        &mut sink,
    )
    .expect("child should generate on top of python/base");

    (profile, sink)
}

#[test]
fn the_python_profiles_declare_python() {
    for (name, child) in ALL {
        let profile = project::parse(child.0).unwrap();

        assert_eq!(profile.language.as_str(), "python");
        assert_eq!(profile.name, name);
        assert_eq!(profile.extends.as_deref(), Some("python/base@0.1.0"));
    }

    let base = project::parse(BASE_MANIFEST).unwrap();
    assert_eq!(base.language.as_str(), "python");
    assert!(base.extends.is_none());
}

#[test]
fn every_python_profile_produces_every_file_it_promises() {
    for (name, child) in ALL {
        let (profile, sink) = generate(child, &[("project_name", "my-thing")]);

        for required in &profile.verification.required_files {
            assert!(
                sink.contents(Path::new(required)).is_some(),
                "{name}: required file {required} missing"
            );
        }
    }
}

#[test]
fn the_distribution_is_hyphenated_and_the_module_is_not() {
    // The assumption most likely to be inherited from Cargo, where the two
    // are the same string.
    let (_, sink) = generate(LIB, &[("project_name", "my-thing")]);

    let pyproject = sink.contents(Path::new("pyproject.toml")).unwrap();
    assert!(pyproject.contains(r#"name = "my-thing""#), "distribution");
    assert!(
        pyproject.contains(r#"packages = ["src/my_thing"]"#),
        "module"
    );

    assert!(
        sink.contents(Path::new("src/my_thing/__init__.py"))
            .is_some()
    );
    assert!(
        sink.contents(Path::new("src/my-thing/__init__.py"))
            .is_none()
    );
}

#[test]
fn the_package_is_marked_as_typed() {
    for (name, child) in ALL {
        let (_, sink) = generate(child, &[("project_name", "my-thing")]);

        assert!(
            sink.contents(Path::new("src/my_thing/py.typed")).is_some(),
            "{name} should ship py.typed"
        );
    }
}

#[test]
fn generated_pyproject_files_are_valid_toml() {
    for (name, child) in ALL {
        let (_, sink) = generate(child, &[("project_name", "my-thing")]);

        let raw = sink.contents(Path::new("pyproject.toml")).unwrap();
        let parsed: Result<toml::Value, _> = toml::from_str(raw);
        assert!(parsed.is_ok(), "{name}: pyproject.toml invalid:\n{raw}");
    }
}

#[test]
fn the_cli_installs_a_console_script_pointing_at_its_entry_point() {
    let (_, sink) = generate(CLI, &[("project_name", "my-thing")]);

    let pyproject = sink.contents(Path::new("pyproject.toml")).unwrap();
    let parsed: toml::Value = toml::from_str(pyproject).unwrap();

    assert_eq!(
        parsed["project"]["scripts"]["my-thing"].as_str(),
        Some("my_thing.cli:main"),
        "the script name is the distribution, the target is the module"
    );

    assert!(sink.contents(Path::new("src/my_thing/cli.py")).is_some());
    assert!(sink.contents(Path::new("tests/test_cli.py")).is_some());
}

#[test]
fn the_library_exports_a_type_named_for_the_project() {
    let (_, sink) = generate(LIB, &[("project_name", "my-thing")]);

    let init = sink
        .contents(Path::new("src/my_thing/__init__.py"))
        .unwrap();
    assert!(init.contains("from my_thing.core import MyThing, greet"));
    assert!(init.contains(r#"__all__ = ["MyThing", "greet"]"#));

    let core = sink.contents(Path::new("src/my_thing/core.py")).unwrap();
    assert!(core.contains("class MyThing:"));
}

#[test]
fn the_declared_interpreter_reaches_both_the_metadata_and_ci() {
    let (_, sink) = generate(
        LIB,
        &[("project_name", "my-thing"), ("python_version", "3.12")],
    );

    let pyproject = sink.contents(Path::new("pyproject.toml")).unwrap();
    assert!(pyproject.contains(r#"requires-python = ">=3.12""#));

    let ci = sink
        .contents(Path::new(".github/workflows/ci.yml"))
        .unwrap();
    assert!(ci.contains(r#"python-version: ["3.12", "3.13"]"#));
    assert!(
        ci.contains("${{ matrix.python-version }}"),
        "the GitHub expression should survive templating verbatim"
    );
}

#[test]
fn the_python_gitignore_comes_from_the_standard_library() {
    let (_, sink) = generate(LIB, &[("project_name", "my-thing")]);

    let ignore = sink.contents(Path::new(".gitignore")).unwrap();
    assert!(ignore.contains("__pycache__/"));
    assert!(ignore.contains(".venv/"));
    assert!(
        !ignore.contains("/target"),
        "a Python project should not be ignoring Cargo's build directory"
    );
}

#[test]
fn licences_come_from_the_standard_library_here_too() {
    let (_, sink) = generate(LIB, &[("project_name", "my-thing")]);

    assert_eq!(
        sink.contents(Path::new("LICENSE-MIT")),
        Some(cratelier_core::stdlib::mit_license("The my-thing authors").as_str())
    );
    assert_eq!(
        sink.contents(Path::new("LICENSE-APACHE")),
        Some(cratelier_core::stdlib::apache_license())
    );
}

#[test]
fn nothing_python_generates_mentions_cargo() {
    for (name, child) in ALL {
        let (profile, sink) = generate(child, &[("project_name", "my-thing")]);

        for required in &profile.verification.required_files {
            let contents = sink.contents(Path::new(required)).unwrap();
            assert!(
                !contents.contains("cargo "),
                "{name}: {required} leaked a Cargo instruction"
            );
        }
    }
}
