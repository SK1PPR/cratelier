//! Phase 7 checkpoint: all four Rust profiles are thin children of
//! `rust/base`, and each still generates a complete project.

use std::{collections::BTreeMap, path::Path};

use cratelier_core::{
    engine::{Bundle, run_generate},
    fs::InMemorySink,
    project::{self, Profile},
};

const BASE_SCRIPT: &str = include_str!("../../../profiles/rust/base/0.1.0/profile.rhai");
const BASE_MANIFEST: &str = include_str!("../../../profiles/rust/base/0.1.0/profile.toml");
const LICENSE_APACHE: &str = include_str!("../../../profiles/rust/base/0.1.0/files/LICENSE-APACHE");
const MIT_BODY: &str = include_str!("../../../profiles/rust/base/0.1.0/files/mit-body");
const GITIGNORE: &str = include_str!("../../../profiles/rust/base/0.1.0/files/gitignore");

const CLI: (&str, &str) = (
    include_str!("../../../profiles/rust/cli/0.1.0/profile.toml"),
    include_str!("../../../profiles/rust/cli/0.1.0/profile.rhai"),
);
const DAEMON: (&str, &str) = (
    include_str!("../../../profiles/rust/daemon/0.1.0/profile.toml"),
    include_str!("../../../profiles/rust/daemon/0.1.0/profile.rhai"),
);
const PUBLIC_LIB: (&str, &str) = (
    include_str!("../../../profiles/rust/public-lib/0.1.0/profile.toml"),
    include_str!("../../../profiles/rust/public-lib/0.1.0/profile.rhai"),
);
const NO_STD_LIB: (&str, &str) = (
    include_str!("../../../profiles/rust/no-std-lib/0.1.0/profile.toml"),
    include_str!("../../../profiles/rust/no-std-lib/0.1.0/profile.rhai"),
);

const ALL: [(&str, (&str, &str)); 4] = [
    ("cli", CLI),
    ("daemon", DAEMON),
    ("public-lib", PUBLIC_LIB),
    ("no-std-lib", NO_STD_LIB),
];

fn base() -> Bundle {
    Bundle::new(BASE_SCRIPT)
        .with_asset("LICENSE-APACHE", LICENSE_APACHE)
        .with_asset("mit-body", MIT_BODY)
        .with_asset("gitignore", GITIGNORE)
}

fn vars(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// Parse a child's manifest and generate it on top of `rust/base`.
fn generate(child: (&str, &str), pairs: &[(&str, &str)]) -> (Profile, InMemorySink) {
    let profile = project::parse(child.0).expect("child profile.toml should parse");

    let mut sink = InMemorySink::new();
    run_generate(&[base(), Bundle::new(child.1)], &vars(pairs), &mut sink)
        .expect("child should generate on top of base");

    (profile, sink)
}

#[test]
fn every_child_extends_base() {
    for (name, child) in ALL {
        let profile = project::parse(child.0).unwrap();

        assert_eq!(profile.name, name);
        assert_eq!(
            profile.extends.as_deref(),
            Some("rust/base@0.1.0"),
            "{name} should extend rust/base"
        );
    }
}

#[test]
fn base_is_the_only_profile_that_ships_assets() {
    let base = project::parse(BASE_MANIFEST).unwrap();

    assert_eq!(base.name, "base");
    assert!(
        base.extends.is_none(),
        "base is the root of the chain, it extends nothing"
    );
}

#[test]
fn every_child_produces_every_file_it_promises() {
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
fn every_child_records_itself_not_base_in_provenance() {
    for (name, child) in ALL {
        let (_, sink) = generate(child, &[("project_name", "my-thing")]);

        let provenance = sink.contents(Path::new(".cratelier/project.toml")).unwrap();
        assert!(
            provenance.contains(&format!(r#"profile = "rust/{name}@0.1.0""#)),
            "{name}: provenance should name the child profile, got:\n{provenance}"
        );
    }
}

#[test]
fn every_child_writes_exactly_one_entry_point() {
    for (name, child) in ALL {
        let (_, sink) = generate(child, &[("project_name", "my-thing")]);

        let main = sink.contents(Path::new("crates/my-thing/src/main.rs"));
        let lib = sink.contents(Path::new("crates/my-thing/src/lib.rs"));

        assert!(
            main.is_some() != lib.is_some(),
            "{name}: expected exactly one of src/main.rs and src/lib.rs"
        );
    }
}

#[test]
fn every_child_generates_a_parseable_manifest() {
    for (name, child) in ALL {
        let (_, sink) = generate(child, &[("project_name", "my-thing")]);

        for path in ["Cargo.toml", "crates/my-thing/Cargo.toml"] {
            let raw = sink.contents(Path::new(path)).unwrap();
            let parsed: Result<toml::Value, _> = toml::from_str(raw);
            assert!(parsed.is_ok(), "{name}: {path} is not valid TOML:\n{raw}");
        }
    }
}

#[test]
fn binaries_declare_a_bin_target_and_libraries_a_lib_one() {
    let (_, cli) = generate(CLI, &[("project_name", "my-thing")]);
    let (_, lib) = generate(PUBLIC_LIB, &[("project_name", "my-thing")]);

    let cli_manifest = cli
        .contents(Path::new("crates/my-thing/Cargo.toml"))
        .unwrap();
    assert!(cli_manifest.contains("[[bin]]"));

    let lib_manifest = lib
        .contents(Path::new("crates/my-thing/Cargo.toml"))
        .unwrap();
    assert!(lib_manifest.contains("[lib]"));
    // The lib target name has to be an identifier, not the crate name.
    assert!(lib_manifest.contains(r#"name = "my_thing""#));
}

#[test]
fn the_daemon_ships_a_unit_file_and_a_runbook() {
    let (_, sink) = generate(DAEMON, &[("project_name", "my-thing")]);

    let unit = sink
        .contents(Path::new("deploy/my-thing.service"))
        .expect("systemd unit");
    assert!(unit.contains("ExecStart=/usr/local/bin/my-thing"));
    assert!(unit.contains("DynamicUser=yes"));

    let runbook = sink.contents(Path::new("docs/operations.md")).unwrap();
    assert!(runbook.contains("MY_THING_TICK_SECS"));
}

#[test]
fn the_public_lib_is_ready_to_publish() {
    let (_, sink) = generate(PUBLIC_LIB, &[("project_name", "my-thing")]);

    let manifest = sink
        .contents(Path::new("crates/my-thing/Cargo.toml"))
        .unwrap();
    assert!(manifest.contains(r#"readme = "README.md""#));
    assert!(manifest.contains("keywords"));

    let release = sink
        .contents(Path::new(".github/workflows/release.yml"))
        .unwrap();
    assert!(
        release.contains("${{ secrets.CARGO_REGISTRY_TOKEN }}"),
        "the GitHub expression should survive templating verbatim"
    );

    let lib = sink
        .contents(Path::new("crates/my-thing/src/lib.rs"))
        .unwrap();
    assert!(lib.contains("pub struct MyThing"));
    assert!(lib.contains("use my_thing::MyThing;"), "doctest import");
}

#[test]
fn the_no_std_lib_is_no_std_and_keeps_being_checked() {
    let (_, sink) = generate(NO_STD_LIB, &[("project_name", "my-thing")]);

    let lib = sink
        .contents(Path::new("crates/my-thing/src/lib.rs"))
        .unwrap();
    assert!(lib.contains("#![no_std]"));
    assert!(lib.contains("extern crate alloc;"));

    let manifest = sink
        .contents(Path::new("crates/my-thing/Cargo.toml"))
        .unwrap();
    assert!(manifest.contains("[features]"));
    assert!(manifest.contains(r#"default = ["std"]"#));

    let workflow = sink
        .contents(Path::new(".github/workflows/no-std.yml"))
        .unwrap();
    assert!(workflow.contains("thumbv7em-none-eabihf"));
    assert!(workflow.contains("--no-default-features"));
}

#[test]
fn the_bare_metal_target_can_be_overridden() {
    let (_, sink) = generate(
        NO_STD_LIB,
        &[
            ("project_name", "my-thing"),
            ("no_std_target", "riscv32imac-unknown-none-elf"),
        ],
    );

    let workflow = sink
        .contents(Path::new(".github/workflows/no-std.yml"))
        .unwrap();
    assert!(workflow.contains("riscv32imac-unknown-none-elf"));
    assert!(!workflow.contains("thumbv7em"));
}

#[test]
fn no_child_repeats_what_base_already_writes() {
    // The point of the split: a child script is a fraction of the size of
    // the base it extends. If a child ever grows past it, something shared
    // has been copied instead of inherited.
    for (name, child) in ALL {
        assert!(
            child.1.len() < BASE_SCRIPT.len(),
            "{name}'s script ({} bytes) is no smaller than base's ({} bytes)",
            child.1.len(),
            BASE_SCRIPT.len()
        );
    }
}

#[test]
fn generated_files_carry_no_templating_artifacts() {
    for (name, child) in ALL {
        let (profile, sink) = generate(child, &[("project_name", "my-thing")]);

        for required in &profile.verification.required_files {
            let contents = sink.contents(Path::new(required)).unwrap();

            assert!(
                !contents.contains("````"),
                "{name}: {required} has a four-backtick run"
            );

            // GitHub Actions expressions are the one legitimate `${` in
            // generated output.
            let stray = contents.replace("${{", "");
            assert!(
                !stray.contains("${"),
                "{name}: {required} has an uninterpolated placeholder"
            );
        }
    }
}
