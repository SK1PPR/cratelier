//! Phases 6 and 7: the `rust/cli` profile generated end to end, on top of
//! the shared `rust/base` it extends.
//!
//! The profiles live at the repository root under `profiles/`; embedding
//! them into the binary is `cratelier-source`'s job, so this test loads
//! them with `include_str!` and drives `cratelier-core` directly.

use std::{collections::BTreeMap, path::Path};

use cratelier_core::{
    engine::{Bundle, run_generate},
    fs::InMemorySink,
    project,
};

const BASE_SCRIPT: &str = include_str!("../../../profiles/rust/base/0.1.0/profile.rhai");
const MANIFEST: &str = include_str!("../../../profiles/rust/cli/0.1.0/profile.toml");
const SCRIPT: &str = include_str!("../../../profiles/rust/cli/0.1.0/profile.rhai");
const LICENSE_APACHE: &str = include_str!("../../../profiles/rust/base/0.1.0/files/LICENSE-APACHE");
const MIT_BODY: &str = include_str!("../../../profiles/rust/base/0.1.0/files/mit-body");
const GITIGNORE: &str = include_str!("../../../profiles/rust/base/0.1.0/files/gitignore");

fn chain() -> [Bundle; 2] {
    let base = Bundle::new(BASE_SCRIPT)
        .with_asset("LICENSE-APACHE", LICENSE_APACHE)
        .with_asset("mit-body", MIT_BODY)
        .with_asset("gitignore", GITIGNORE);

    [base, Bundle::new(SCRIPT)]
}

fn vars(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn generate(pairs: &[(&str, &str)]) -> InMemorySink {
    let mut sink = InMemorySink::new();
    run_generate(&chain(), &vars(pairs), &mut sink).expect("rust/cli should generate");
    sink
}

#[test]
fn the_profile_manifest_and_script_agree() {
    let profile = project::parse(MANIFEST).expect("profile.toml should parse");

    assert_eq!(profile.name, "cli");
    assert_eq!(profile.extends.as_deref(), Some("rust/base@0.1.0"));
    let script = profile.script.expect("rust/cli is a scripted profile");
    assert_eq!(script.entrypoint, "profile.rhai");
    assert!(!script.network, "generation needs no network access");
    assert!(!script.exec, "generation runs no subprocesses");
}

#[test]
fn generation_produces_every_file_the_profile_promises() {
    let profile = project::parse(MANIFEST).unwrap();
    let sink = generate(&[("project_name", "my-tool")]);

    for required in &profile.verification.required_files {
        assert!(
            sink.contents(Path::new(required)).is_some(),
            "required file {required} missing from generated output"
        );
    }
}

#[test]
fn the_binary_crate_lands_under_the_project_name() {
    let sink = generate(&[("project_name", "my-tool")]);

    let manifest = sink
        .contents(Path::new("crates/my-tool/Cargo.toml"))
        .expect("member manifest");
    assert!(manifest.contains(r#"name = "my-tool""#));
    assert!(manifest.contains("edition.workspace = true"));

    let main = sink
        .contents(Path::new("crates/my-tool/src/main.rs"))
        .expect("entry point");
    assert!(main.contains("fn main() -> ExitCode"));
    assert!(main.contains("mod tests"));
}

#[test]
fn the_workspace_manifest_lists_the_member_and_the_declared_toolchain() {
    let sink = generate(&[
        ("project_name", "my-tool"),
        ("edition", "2024"),
        ("msrv", "1.85.0"),
    ]);

    let manifest = sink.contents(Path::new("Cargo.toml")).unwrap();
    assert!(manifest.contains(r#"members = ["crates/my-tool"]"#));
    assert!(manifest.contains(r#"edition = "2024""#));
    assert!(manifest.contains(r#"rust-version = "1.85.0""#));
    assert!(manifest.contains(r#"resolver = "3""#));
}

#[test]
fn optional_variables_fall_back_to_the_profiles_defaults() {
    let sink = generate(&[("project_name", "my-tool")]);

    let manifest = sink.contents(Path::new("Cargo.toml")).unwrap();
    assert!(manifest.contains(r#"edition = "2024""#));
    assert!(manifest.contains(r#"rust-version = "1.85.0""#));
}

#[test]
fn an_older_edition_gets_the_resolver_that_supports_it() {
    let sink = generate(&[("project_name", "my-tool"), ("edition", "2021")]);

    let manifest = sink.contents(Path::new("Cargo.toml")).unwrap();
    assert!(manifest.contains(r#"edition = "2021""#));
    assert!(
        manifest.contains(r#"resolver = "2""#),
        "resolver v3 requires edition 2024"
    );
}

#[test]
fn licences_are_dual_and_the_apache_text_is_verbatim() {
    let sink = generate(&[("project_name", "my-tool")]);

    assert_eq!(
        sink.contents(Path::new("LICENSE-APACHE")),
        Some(LICENSE_APACHE)
    );

    let mit = sink.contents(Path::new("LICENSE-MIT")).unwrap();
    assert!(mit.starts_with("MIT License\n\nCopyright (c) The my-tool authors\n"));
    assert!(mit.ends_with(MIT_BODY));
}

#[test]
fn the_ci_workflow_checks_the_declared_msrv() {
    let sink = generate(&[("project_name", "my-tool"), ("msrv", "1.82.0")]);

    let workflow = sink
        .contents(Path::new(".github/workflows/ci.yml"))
        .unwrap();
    assert!(workflow.contains("dtolnay/rust-toolchain@1.82.0"));
    assert!(workflow.contains("cargo fmt --all -- --check"));
}

#[test]
fn provenance_records_the_profile_and_the_variables_used() {
    let sink = generate(&[("project_name", "my-tool"), ("edition", "2021")]);

    let provenance = sink.contents(Path::new(".cratelier/project.toml")).unwrap();
    assert!(provenance.contains(r#"profile = "rust/cli@0.1.0""#));
    assert!(provenance.contains(r#"project_name = "my-tool""#));
    assert!(provenance.contains(r#"edition = "2021""#));

    // It has to be readable back, not just written.
    let parsed: toml::Value = toml::from_str(provenance).expect("provenance should be valid TOML");
    assert_eq!(parsed["profile"].as_str(), Some("rust/cli@0.1.0"));
}

#[test]
fn generated_toml_and_markdown_are_not_accidental_rhai_artifacts() {
    let sink = generate(&[("project_name", "my-tool")]);

    // A backtick mishandled in a template shows up as a run of four
    // backticks or a stray `${`; both are silent corruption, so check for
    // them directly.
    for path in [
        "README.md",
        "CONTRIBUTING.md",
        "SECURITY.md",
        "docs/architecture.md",
        "docs/adr/README.md",
        "Cargo.toml",
        "crates/my-tool/src/main.rs",
    ] {
        let contents = sink.contents(Path::new(path)).unwrap();
        assert!(
            !contents.contains("````"),
            "{path} contains a four-backtick run — a template escaping bug"
        );
        assert!(
            !contents.contains("${"),
            "{path} contains an uninterpolated ${{...}} placeholder"
        );

        let fences = contents.lines().filter(|l| l.starts_with("```")).count();
        assert!(
            fences % 2 == 0,
            "{path} has an odd number of code fences ({fences})"
        );
    }
}
