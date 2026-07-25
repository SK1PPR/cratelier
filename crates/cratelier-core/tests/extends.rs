//! Phase 7: hook dispatch across an `extends` chain, and `call_parent`.
//!
//! Chains are passed root-first — the profile the user asked for is last.

use std::{collections::BTreeMap, path::Path};

use cratelier_core::{
    engine::{Bundle, EngineError, run_generate},
    fs::InMemorySink,
};

fn vars(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn a_child_without_the_hook_inherits_its_parents() {
    let parent = Bundle::new(r#"fn generate(vars) { write_file("from.txt", "parent"); }"#);
    let child = Bundle::new(r#"fn something_else(vars) { }"#);

    let mut sink = InMemorySink::new();
    run_generate(&[parent, child], &vars(&[]), &mut sink).unwrap();

    assert_eq!(sink.contents(Path::new("from.txt")), Some("parent"));
}

#[test]
fn a_child_that_defines_the_hook_replaces_its_parents() {
    let parent = Bundle::new(r#"fn generate(vars) { write_file("from.txt", "parent"); }"#);
    let child = Bundle::new(r#"fn generate(vars) { write_file("from.txt", "child"); }"#);

    let mut sink = InMemorySink::new();
    run_generate(&[parent, child], &vars(&[]), &mut sink).unwrap();

    assert_eq!(sink.contents(Path::new("from.txt")), Some("child"));
}

#[test]
fn call_parent_extends_rather_than_replaces() {
    let parent = Bundle::new(r#"fn generate(vars) { write_file("parent.txt", "shared"); }"#);
    let child = Bundle::new(
        r#"
        fn generate(vars) {
            call_parent(vars);
            write_file("child.txt", "specific");
        }
    "#,
    );

    let mut sink = InMemorySink::new();
    run_generate(&[parent, child], &vars(&[]), &mut sink).unwrap();

    assert_eq!(sink.contents(Path::new("parent.txt")), Some("shared"));
    assert_eq!(sink.contents(Path::new("child.txt")), Some("specific"));
}

#[test]
fn a_child_can_configure_its_parent_through_the_vars_it_passes_up() {
    let parent = Bundle::new(r#"fn generate(vars) { write_file("kind.txt", vars.kind); }"#);
    let child = Bundle::new(
        r#"
        fn generate(vars) {
            vars.kind = "bin";
            call_parent(vars);
        }
    "#,
    );

    let mut sink = InMemorySink::new();
    run_generate(&[parent, child], &vars(&[]), &mut sink).unwrap();

    assert_eq!(sink.contents(Path::new("kind.txt")), Some("bin"));
}

#[test]
fn a_child_can_override_a_file_its_parent_wrote() {
    let parent = Bundle::new(r#"fn generate(vars) { write_file("ci.yml", "generic"); }"#);
    let child = Bundle::new(
        r#"
        fn generate(vars) {
            call_parent(vars);
            write_file("ci.yml", "specialized");
        }
    "#,
    );

    let mut sink = InMemorySink::new();
    run_generate(&[parent, child], &vars(&[]), &mut sink).unwrap();

    assert_eq!(sink.contents(Path::new("ci.yml")), Some("specialized"));
}

#[test]
fn call_parent_skips_levels_that_do_not_define_the_hook() {
    let root = Bundle::new(r#"fn generate(vars) { write_file("root.txt", "root"); }"#);
    let middle = Bundle::new(r#"fn unrelated(vars) { }"#);
    let leaf = Bundle::new(
        r#"
        fn generate(vars) {
            call_parent(vars);
            write_file("leaf.txt", "leaf");
        }
    "#,
    );

    let mut sink = InMemorySink::new();
    run_generate(&[root, middle, leaf], &vars(&[]), &mut sink).unwrap();

    assert_eq!(sink.contents(Path::new("root.txt")), Some("root"));
    assert_eq!(sink.contents(Path::new("leaf.txt")), Some("leaf"));
}

#[test]
fn call_parent_with_no_parent_is_an_error_not_a_silent_no_op() {
    let only = Bundle::new(r#"fn generate(vars) { call_parent(vars); }"#);

    let mut sink = InMemorySink::new();
    let err = run_generate(&[only], &vars(&[]), &mut sink).unwrap_err();

    assert!(matches!(err, EngineError::Script { .. }));
    assert!(err.to_string().contains("no parent"));
}

#[test]
fn a_hook_no_level_defines_is_reported_once() {
    let parent = Bundle::new(r#"fn a(vars) { }"#);
    let child = Bundle::new(r#"fn b(vars) { }"#);

    let mut sink = InMemorySink::new();
    let err = run_generate(&[parent, child], &vars(&[]), &mut sink).unwrap_err();

    assert!(matches!(err, EngineError::MissingHook(hook) if hook == "generate"));
}

#[test]
fn a_child_asset_shadows_the_parents_of_the_same_name() {
    let parent = Bundle::new(r#"fn generate(vars) { copy_asset("logo", "logo.txt"); }"#)
        .with_asset("logo", "parent logo")
        .with_asset("shared", "parent only");
    let child = Bundle::new(r#"fn other(vars) { }"#).with_asset("logo", "child logo");

    let mut sink = InMemorySink::new();
    run_generate(&[parent, child], &vars(&[]), &mut sink).unwrap();

    assert_eq!(sink.contents(Path::new("logo.txt")), Some("child logo"));
}

#[test]
fn a_parent_can_reach_an_asset_only_the_child_ships() {
    let parent = Bundle::new(r#"fn generate(vars) { copy_asset("extra", "extra.txt"); }"#);
    let child = Bundle::new(r#"fn other(vars) { }"#).with_asset("extra", "from the child");

    let mut sink = InMemorySink::new();
    run_generate(&[parent, child], &vars(&[]), &mut sink).unwrap();

    assert_eq!(
        sink.contents(Path::new("extra.txt")),
        Some("from the child")
    );
}

#[test]
fn a_failure_anywhere_in_the_chain_writes_nothing() {
    let parent = Bundle::new(r#"fn generate(vars) { write_file("parent.txt", "shared"); }"#);
    let child = Bundle::new(
        r#"
        fn generate(vars) {
            call_parent(vars);
            throw "child failed";
        }
    "#,
    );

    let mut sink = InMemorySink::new();
    assert!(run_generate(&[parent, child], &vars(&[]), &mut sink).is_err());

    assert_eq!(sink.contents(Path::new("parent.txt")), None);
}

#[test]
fn an_empty_chain_is_an_error() {
    let mut sink = InMemorySink::new();
    let err = run_generate(&[], &vars(&[]), &mut sink).unwrap_err();

    assert!(matches!(err, EngineError::MissingHook(_)));
}
