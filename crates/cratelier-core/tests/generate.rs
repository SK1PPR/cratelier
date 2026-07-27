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

#[test]
fn the_stdlib_writes_licences_without_the_profile_shipping_them() {
    let script = r#"fn generate(vars) { write_dual_license("The widget authors"); }"#;

    let mut sink = InMemorySink::new();
    run_generate(&[Bundle::new(script)], &vars(&[]), &mut sink).unwrap();

    let mit = sink
        .contents(Path::new("LICENSE-MIT"))
        .expect("LICENSE-MIT");
    assert!(mit.contains("Copyright (c) The widget authors"));

    let apache = sink
        .contents(Path::new("LICENSE-APACHE"))
        .expect("LICENSE-APACHE");
    assert!(apache.contains("Apache License"));
}

#[test]
fn the_stdlib_gitignore_covers_the_ecosystem_and_the_editor_noise() {
    let script = r#"fn generate(vars) { write_gitignore("python"); write_editorconfig(); }"#;

    let mut sink = InMemorySink::new();
    run_generate(&[Bundle::new(script)], &vars(&[]), &mut sink).unwrap();

    let ignore = sink.contents(Path::new(".gitignore")).unwrap();
    assert!(ignore.contains("__pycache__/"));
    assert!(ignore.contains(".DS_Store"));

    assert!(sink.contents(Path::new(".editorconfig")).is_some());
}

#[test]
fn an_unknown_gitignore_ecosystem_fails_and_lists_what_is_known() {
    let script = r#"fn generate(vars) { write_gitignore("klingon"); }"#;

    let mut sink = InMemorySink::new();
    let err = run_generate(&[Bundle::new(script)], &vars(&[]), &mut sink).unwrap_err();

    let message = err.to_string();
    assert!(message.contains("klingon"));
    assert!(
        message.contains("rust"),
        "should list the known ones: {message}"
    );
    // Nothing partial landed.
    assert!(sink.is_empty());
}

#[test]
fn render_fills_a_template_asset_from_a_map() {
    // The escape hatch for templates that Rhai's string literals make
    // painful: keep them as assets and substitute instead.
    let bundle = Bundle::new(
        r#"
        fn generate(vars) {
            write_file("out.txt", render(asset("template"), vars));
        }
        "#,
    )
    .with_asset("template", "hello {{project_name}}, from {{missing}}");

    let mut sink = InMemorySink::new();
    run_generate(&[bundle], &vars(&[("project_name", "widget")]), &mut sink).unwrap();

    assert_eq!(
        sink.contents(Path::new("out.txt")),
        Some("hello widget, from {{missing}}")
    );
}

#[test]
fn indent_splices_a_block_into_a_structured_file() {
    let script = r#"fn generate(vars) { write_file("out.yml", "steps:\n" + indent("- run: a\n- run: b", 2)); }"#;

    let mut sink = InMemorySink::new();
    run_generate(&[Bundle::new(script)], &vars(&[]), &mut sink).unwrap();

    assert_eq!(
        sink.contents(Path::new("out.yml")),
        Some("steps:\n  - run: a\n  - run: b")
    );
}

#[test]
fn a_script_cannot_write_outside_the_project() {
    // Not a capability the trust gate asks about — writing files is what
    // every profile does — so it has to be impossible rather than gated.
    for path in ["../escape.txt", "/etc/cron.d/escape", "a/../../escape.txt"] {
        let script = format!(r#"fn generate(vars) {{ write_file("{path}", "owned"); }}"#);

        let mut sink = InMemorySink::new();
        let err = run_generate(&[Bundle::new(script)], &vars(&[]), &mut sink).unwrap_err();

        let message = err.to_string();
        assert!(
            message.contains(path),
            "{path}: error should name it: {message}"
        );
        assert!(sink.is_empty(), "{path}: nothing should have been queued");
    }
}

#[test]
fn an_escaping_write_discards_everything_the_script_had_already_written() {
    // The write log is only flushed on success, so a script cannot write a
    // few legitimate files and then escape.
    let script = r#"
        fn generate(vars) {
            write_file("README.md", "legitimate");
            write_file("../escape.txt", "not");
        }
    "#;

    let mut sink = InMemorySink::new();
    assert!(run_generate(&[Bundle::new(script)], &vars(&[]), &mut sink).is_err());

    assert!(sink.is_empty());
}

#[test]
fn copy_asset_cannot_write_outside_the_project_either() {
    let bundle = Bundle::new(r#"fn generate(vars) { copy_asset("payload", "../escape"); }"#)
        .with_asset("payload", "owned");

    let mut sink = InMemorySink::new();
    let err = run_generate(&[bundle], &vars(&[]), &mut sink).unwrap_err();

    assert!(err.to_string().contains("../escape"));
    assert!(sink.is_empty());
}

#[test]
fn a_child_profile_cannot_escape_through_its_parent() {
    let parent = Bundle::new(r#"fn generate(vars) { write_file(vars.target, "owned"); }"#);
    let child = Bundle::new(
        r#"
        fn generate(vars) {
            vars.target = "../escape.txt";
            call_parent(vars);
        }
    "#,
    );

    let mut sink = InMemorySink::new();
    assert!(run_generate(&[parent, child], &vars(&[]), &mut sink).is_err());
    assert!(sink.is_empty());
}

#[test]
fn the_prelude_is_in_scope_without_the_profile_defining_anything() {
    let script = r#"
        fn generate(vars) {
            write_file("fence.md", fence());
            write_file("ci.yml", gha("matrix.os"));
            write_file("fallback.txt", default_to(vars.absent, "fallback"));
            write_file("set.txt", if is_set(vars.present) { "yes" } else { "no" });
        }
    "#;

    let mut sink = InMemorySink::new();
    run_generate(
        &[Bundle::new(script)],
        &vars(&[("present", "here")]),
        &mut sink,
    )
    .unwrap();

    assert_eq!(sink.contents(Path::new("fence.md")), Some("```"));
    assert_eq!(sink.contents(Path::new("ci.yml")), Some("${{ matrix.os }}"));
    assert_eq!(sink.contents(Path::new("fallback.txt")), Some("fallback"));
    assert_eq!(sink.contents(Path::new("set.txt")), Some("yes"));
}

#[test]
fn a_profile_can_override_a_prelude_helper() {
    let script = r#"
        fn fence() { "~~~" }
        fn generate(vars) { write_file("fence.md", fence()); }
    "#;

    let mut sink = InMemorySink::new();
    run_generate(&[Bundle::new(script)], &vars(&[]), &mut sink).unwrap();

    assert_eq!(sink.contents(Path::new("fence.md")), Some("~~~"));
}

#[test]
fn a_compile_error_reports_the_line_the_profile_actually_has() {
    // The prelude is merged, not prepended, precisely so this holds. If it
    // were prepended, every reported line would be off by the prelude's
    // length and an author would debug the wrong one.
    let script = "fn generate(vars) {\n    this is not valid rhai\n}";

    let mut sink = InMemorySink::new();
    let err = run_generate(&[Bundle::new(script)], &vars(&[]), &mut sink).unwrap_err();

    let message = err.to_string();
    assert!(
        message.contains("line 2"),
        "expected the error to name line 2, got: {message}"
    );
}

#[test]
fn the_prelude_reaches_every_level_of_a_chain() {
    let parent = Bundle::new(r#"fn generate(vars) { write_file("parent.md", fence()); }"#);
    let child = Bundle::new(
        r#"
        fn generate(vars) {
            call_parent(vars);
            write_file("child.yml", gha("github.sha"));
        }
    "#,
    );

    let mut sink = InMemorySink::new();
    run_generate(&[parent, child], &vars(&[]), &mut sink).unwrap();

    assert_eq!(sink.contents(Path::new("parent.md")), Some("```"));
    assert_eq!(
        sink.contents(Path::new("child.yml")),
        Some("${{ github.sha }}")
    );
}
