//! Phase 5 vertical slice: profile.toml parsing, Rhai hook dispatch, the
//! `write_file` host function, and `OutputSink` working together.

use std::{collections::BTreeMap, path::Path};

use cratelier_core::{
    engine::{Bundle, EngineError, run_generate, run_hook},
    fs::InMemorySink,
    project,
};

fn vars(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn throwaway_profile_generates_its_declared_file() {
    let manifest = include_str!("fixtures/hello_world.toml");
    let script = include_str!("fixtures/hello_world.rhai");

    let profile = project::parse(manifest).expect("fixture should parse");
    let entrypoint = profile
        .script
        .as_ref()
        .expect("fixture declares a [script] table");
    assert_eq!(entrypoint.entrypoint, "hello_world.rhai");

    let mut sink = InMemorySink::new();
    run_generate(
        &[Bundle::new(script)],
        &vars(&[("project_name", "my-crate")]),
        &mut sink,
    )
    .expect("generate() should succeed");

    let readme = sink
        .contents(Path::new("README.md"))
        .expect("generate() should have written README.md");
    assert_eq!(readme, "# my-crate\n\nHello from a profile script.\n");

    // Everything the profile promised to produce actually landed.
    for required in &profile.verification.required_files {
        assert!(
            sink.contents(Path::new(required)).is_some(),
            "required file {required} missing from generated output"
        );
    }
}

#[test]
fn variables_reach_the_script() {
    let script = r#"fn generate(vars) { write_file("name.txt", vars.project_name); }"#;

    let mut sink = InMemorySink::new();
    run_generate(
        &[Bundle::new(script)],
        &vars(&[("project_name", "widget")]),
        &mut sink,
    )
    .unwrap();

    assert_eq!(sink.contents(Path::new("name.txt")), Some("widget"));
}

#[test]
fn a_script_can_write_more_than_one_file() {
    let script = r#"
        fn generate(vars) {
            write_file("a.txt", "first");
            write_file("nested/b.txt", "second");
        }
    "#;

    let mut sink = InMemorySink::new();
    run_generate(&[Bundle::new(script)], &vars(&[]), &mut sink).unwrap();

    assert_eq!(sink.contents(Path::new("a.txt")), Some("first"));
    assert_eq!(sink.contents(Path::new("nested/b.txt")), Some("second"));
}

#[test]
fn a_script_without_the_hook_is_reported_not_run() {
    let script = "fn something_else(vars) { }";

    let mut sink = InMemorySink::new();
    let err = run_generate(&[Bundle::new(script)], &vars(&[]), &mut sink).unwrap_err();

    assert!(matches!(err, EngineError::MissingHook(hook) if hook == "generate"));
}

#[test]
fn a_failing_hook_writes_nothing_at_all() {
    // The first write succeeds, then the script raises — the sink must not
    // see a half-generated project.
    let script = r#"
        fn generate(vars) {
            write_file("a.txt", "landed?");
            throw "nope";
        }
    "#;

    let mut sink = InMemorySink::new();
    let err = run_generate(&[Bundle::new(script)], &vars(&[]), &mut sink).unwrap_err();

    assert!(matches!(err, EngineError::Script { .. }));
    assert_eq!(sink.contents(Path::new("a.txt")), None);
}

#[test]
fn scripts_have_no_ambient_filesystem_access() {
    // Rhai has no stdlib file API and cratelier registers none, so a script
    // reaching for one fails to compile or run rather than touching disk.
    let script = r#"fn generate(vars) { open_file("/etc/passwd"); }"#;

    let mut sink = InMemorySink::new();
    assert!(run_generate(&[Bundle::new(script)], &vars(&[]), &mut sink).is_err());
}

#[test]
fn copy_asset_emits_a_verbatim_file() {
    let bundle = Bundle::new(r#"fn generate(vars) { copy_asset("LICENSE-MIT", "LICENSE-MIT"); }"#)
        .with_asset(
            "LICENSE-MIT",
            "MIT License\n\nPermission is hereby granted...\n",
        );

    let mut sink = InMemorySink::new();
    run_generate(&[bundle], &vars(&[]), &mut sink).unwrap();

    assert_eq!(
        sink.contents(Path::new("LICENSE-MIT")),
        Some("MIT License\n\nPermission is hereby granted...\n")
    );
}

#[test]
fn asset_contents_can_be_spliced_into_a_computed_file() {
    let bundle =
        Bundle::new(r#"fn generate(vars) { write_file("out.txt", "> " + asset("snippet")); }"#)
            .with_asset("snippet", "borrowed text");

    let mut sink = InMemorySink::new();
    run_generate(&[bundle], &vars(&[]), &mut sink).unwrap();

    assert_eq!(sink.contents(Path::new("out.txt")), Some("> borrowed text"));
}

#[test]
fn asking_for_an_asset_the_profile_does_not_ship_fails_by_name() {
    let bundle = Bundle::new(r#"fn generate(vars) { copy_asset("nope", "nope"); }"#);

    let mut sink = InMemorySink::new();
    let err = run_generate(&[bundle], &vars(&[]), &mut sink).unwrap_err();

    let message = err.to_string();
    assert!(
        message.contains("nope"),
        "error should name the missing asset, got: {message}"
    );
}

#[test]
fn derived_variable_transforms_are_available_to_scripts() {
    let script = r#"
        fn generate(vars) {
            write_file("ident.txt", crate_ident(vars.project_name));
            write_file("type.txt", pascal_ident(vars.project_name));
        }
    "#;

    let mut sink = InMemorySink::new();
    run_generate(
        &[Bundle::new(script)],
        &vars(&[("project_name", "my-crate")]),
        &mut sink,
    )
    .unwrap();

    assert_eq!(sink.contents(Path::new("ident.txt")), Some("my_crate"));
    assert_eq!(sink.contents(Path::new("type.txt")), Some("MyCrate"));
}

#[test]
fn hooks_other_than_generate_can_be_dispatched() {
    let script = r#"fn verify(vars) { write_file("checked.txt", "ok"); }"#;

    let mut sink = InMemorySink::new();
    run_hook(&[Bundle::new(script)], "verify", &vars(&[]), &mut sink).unwrap();

    assert_eq!(sink.contents(Path::new("checked.txt")), Some("ok"));
}
