//! Phase 8 checkpoint: the binary generates a real directory on disk, and
//! the commands that inspect it agree with what was written.
//!
//! These drive the built binary rather than the library, so they cover the
//! wiring — argument parsing, exit codes, and the filesystem sink.

use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
};

/// The binary under test, as cargo built it for this test run.
fn binary() -> PathBuf {
    let mut path = std::env::current_exe().expect("test binary path");
    path.pop(); // the deps/ directory
    path.pop();
    path.join("cratelier")
}

/// A unique, empty scratch directory for one test.
fn scratch(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cratelier-cli-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    path
}

fn run(args: &[&str]) -> Output {
    Command::new(binary())
        .args(args)
        .output()
        .expect("cratelier should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn profile_list_names_every_embedded_profile() {
    let output = run(&["profile", "list"]);

    assert!(output.status.success());
    let listing = stdout(&output);
    for expected in [
        "rust/base@0.1.0",
        "rust/cli@0.1.0",
        "rust/daemon@0.1.0",
        "rust/no-std-lib@0.1.0",
        "rust/public-lib@0.1.0",
        "python/base@0.1.0",
        "python/cli@0.1.0",
        "python/lib@0.1.0",
    ] {
        assert!(listing.contains(expected), "{expected} missing:\n{listing}");
    }
}

#[test]
fn new_writes_a_real_directory_tree() {
    let target = scratch("new");

    let output = run(&[
        "new",
        "my-tool",
        "--profile",
        "rust/cli",
        "--path",
        target.to_str().unwrap(),
    ]);

    assert!(output.status.success(), "{}", stderr(&output));

    for expected in [
        "Cargo.toml",
        "README.md",
        "LICENSE-APACHE",
        ".gitignore",
        ".github/workflows/ci.yml",
        ".cratelier/project.toml",
        "crates/my-tool/src/main.rs",
    ] {
        assert!(
            target.join(expected).is_file(),
            "{expected} was not written"
        );
    }

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn new_refuses_to_write_into_a_directory_that_is_not_empty() {
    let target = scratch("occupied");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("existing.txt"), "mine").unwrap();

    let output = run(&["new", "my-tool", "--path", target.to_str().unwrap()]);

    assert!(!output.status.success());
    assert!(stderr(&output).contains("not empty"));
    // The existing file is untouched, and nothing new landed beside it.
    assert!(!target.join("Cargo.toml").exists());

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn a_dry_run_reports_without_writing() {
    let target = scratch("dry-run");

    let output = run(&[
        "new",
        "my-tool",
        "--path",
        target.to_str().unwrap(),
        "--dry-run",
    ]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("crates/my-tool/src/main.rs"));
    assert!(!target.exists(), "--dry-run should write nothing");
}

#[test]
fn an_unknown_profile_fails_with_a_usable_message() {
    let output = run(&["new", "my-tool", "--profile", "rust/nope", "--dry-run"]);

    assert!(!output.status.success());
    let message = stderr(&output);
    assert!(message.contains("rust/nope"));
    assert!(message.contains("profile list"), "should hint at a way out");
}

#[test]
fn an_invalid_project_name_is_rejected_before_anything_is_written() {
    let target = scratch("bad-name");

    let output = run(&["new", "Not Kebab", "--path", target.to_str().unwrap()]);

    assert!(!output.status.success());
    assert!(stderr(&output).contains("project_name"));
    assert!(!target.exists());
}

#[test]
fn an_undeclared_variable_is_rejected_rather_than_ignored() {
    let output = run(&["new", "my-tool", "--var", "typo=1", "--dry-run"]);

    assert!(!output.status.success());
    assert!(stderr(&output).contains("typo"));
}

#[test]
fn verify_and_diff_agree_with_what_new_wrote() {
    let target = scratch("verify");
    let path = target.to_str().unwrap();

    assert!(
        run(&["new", "my-tool", "--path", path]).status.success(),
        "generation should succeed"
    );

    let verify = run(&["verify", "--path", path]);
    assert!(verify.status.success(), "{}", stderr(&verify));

    let diff = run(&["diff-template", "--path", path]);
    assert!(diff.status.success(), "{}", stderr(&diff));
    assert!(stdout(&diff).contains("matches its template"));

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn verify_and_diff_report_what_changed_after_an_edit() {
    let target = scratch("drift");
    let path = target.to_str().unwrap();
    run(&["new", "my-tool", "--path", path]);

    std::fs::write(target.join("README.md"), "rewritten").unwrap();
    std::fs::remove_file(target.join("SECURITY.md")).unwrap();

    let verify = run(&["verify", "--path", path]);
    assert!(!verify.status.success());
    assert!(stderr(&verify).contains("SECURITY.md"));

    let diff = run(&["diff-template", "--path", path]);
    assert!(!diff.status.success());
    let report = stderr(&diff);
    assert!(report.contains("modified: README.md"), "{report}");
    assert!(report.contains("missing:  SECURITY.md"), "{report}");

    // The same drift, reported without failing.
    let allowed = run(&["diff-template", "--path", path, "--allow-drift"]);
    assert!(allowed.status.success());
    assert!(stdout(&allowed).contains("README.md"));

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn doctor_reports_on_a_project_without_failing() {
    let target = scratch("doctor");
    let path = target.to_str().unwrap();
    run(&["new", "my-tool", "--profile", "rust/daemon", "--path", path]);

    let output = run(&["doctor", "--path", path]);

    assert!(output.status.success(), "{}", stderr(&output));
    let report = stdout(&output);
    assert!(report.contains("rust/daemon@0.1.0"));
    assert!(
        report.contains("rust/base@0.1.0 -> rust/daemon@0.1.0"),
        "doctor should show the chain:\n{report}"
    );

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn doctor_says_so_when_a_directory_was_not_generated_by_cratelier() {
    let target = scratch("not-ours");
    std::fs::create_dir_all(&target).unwrap();

    let output = run(&["doctor", "--path", target.to_str().unwrap()]);

    // A finding, not a crash.
    assert!(output.status.success());
    assert!(stdout(&output).contains("unknown"));

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn verify_refuses_a_directory_it_did_not_generate() {
    let target = scratch("verify-not-ours");
    std::fs::create_dir_all(&target).unwrap();

    let output = run(&["verify", "--path", target.to_str().unwrap()]);

    assert!(!output.status.success());
    assert!(stderr(&output).contains(".cratelier/project.toml"));

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn every_profile_generates_a_tree_that_verifies() {
    for profile in [
        "python/cli",
        "python/lib",
        "rust/cli",
        "rust/daemon",
        "rust/public-lib",
        "rust/no-std-lib",
    ] {
        let tag = profile.replace('/', "-");
        let target = scratch(&tag);
        let path = target.to_str().unwrap();

        let generated = run(&["new", "my-thing", "--profile", profile, "--path", path]);
        assert!(
            generated.status.success(),
            "{profile}: {}",
            stderr(&generated)
        );

        let verified = run(&["verify", "--path", path]);
        assert!(
            verified.status.success(),
            "{profile}: {}",
            stderr(&verified)
        );

        // Rust puts the code under crates/, Python under src/ — the
        // command works the same either way.
        let root = Path::new(path);
        assert!(
            root.join("crates/my-thing").is_dir() || root.join("src/my_thing").is_dir(),
            "{profile}: generated no source directory"
        );

        let _ = std::fs::remove_dir_all(&target);
    }
}

#[test]
fn every_embedded_profile_validates() {
    // The check the registry will run on submission, run against what
    // ships in the binary. If this fails, some profile promises a file it
    // does not write, and every project generated from it fails `verify`.
    let output = run(&["profile", "validate", "--all"]);

    assert!(output.status.success(), "{}", stderr(&output));
    let report = stdout(&output);
    assert!(report.contains("rust/cli@0.1.0: ok"), "{report}");
    assert!(report.contains("python/lib@0.1.0: ok"), "{report}");
}

#[test]
fn validation_reports_a_promise_a_profile_does_not_keep() {
    let target = scratch("bad-profile");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(
        target.join("profile.toml"),
        r#"
format_version = 1
language = "rust"
name = "broken"
template_version = "0.1.0"
[verification]
required_files = ["README.md", "NEVER-WRITTEN.md"]
[script]
entrypoint = "profile.rhai"
"#,
    )
    .unwrap();
    std::fs::write(
        target.join("profile.rhai"),
        r#"fn generate(vars) { write_file("README.md", "x"); }"#,
    )
    .unwrap();

    let output = run(&["profile", "validate", target.to_str().unwrap()]);

    assert!(!output.status.success());
    assert!(
        stdout(&output).contains("NEVER-WRITTEN.md"),
        "should name the unkept promise:\n{}",
        stdout(&output)
    );

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn a_directory_that_is_not_a_profile_says_so() {
    let target = scratch("not-a-profile");
    std::fs::create_dir_all(&target).unwrap();

    let output = run(&["profile", "validate", target.to_str().unwrap()]);

    assert!(!output.status.success());
    assert!(stderr(&output).contains("profile.toml"));

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn a_profiles_digest_depends_only_on_its_content() {
    let first = run(&["profile", "validate", "--profile", "rust/cli", "--digest"]);
    let second = run(&["profile", "validate", "--profile", "rust/cli", "--digest"]);

    assert!(first.status.success());
    assert_eq!(
        stdout(&first),
        stdout(&second),
        "the same profile must digest identically across runs"
    );
    assert!(stdout(&first).contains("sha256:"));
}

#[test]
fn validate_with_nothing_to_check_says_what_to_pass() {
    let output = run(&["profile", "validate"]);

    assert!(!output.status.success());
    assert!(stderr(&output).contains("--all"));
}

/// A registry fixture on disk, and the environment pointing at it.
fn fixture_registry(tag: &str) -> PathBuf {
    let root = scratch(tag);
    std::fs::create_dir_all(root.join("v1")).unwrap();
    std::fs::write(
        root.join("v1/index.json"),
        r#"{
          "generated_at": "2026-07-27T00:00:00Z",
          "profiles": [
            { "reference": "@khushal/rust/axum-service", "latest": "0.2.0",
              "summary": "An HTTP service built on axum.",
              "languages": ["rust"], "tags": ["web"],
              "versions": [{ "version": "0.2.0", "git": "https://github.com/khushal/p",
                "rev": "1111111111111111111111111111111111111111",
                "path": "p", "digest": "sha256:aa",
                "capabilities": { "network": true } }] },
            { "reference": "@someone/python/fastapi", "latest": "1.0.0",
              "summary": "A FastAPI application skeleton.",
              "languages": ["python"], "tags": ["web"],
              "versions": [{ "version": "1.0.0", "git": "https://github.com/someone/p",
                "rev": "3333333333333333333333333333333333333333",
                "path": "p", "digest": "sha256:cc" }] }
          ]
        }"#,
    )
    .unwrap();
    root
}

fn run_with_registry(registry: &Path, args: &[&str]) -> Output {
    Command::new(binary())
        .args(args)
        .env("CRATELIER_REGISTRY", registry)
        .output()
        .expect("cratelier should run")
}

#[test]
fn search_finds_published_profiles_by_language() {
    let registry = fixture_registry("search-lang");

    let output = run_with_registry(&registry, &["search", "rust"]);

    assert!(output.status.success(), "{}", stderr(&output));
    let report = stdout(&output);
    assert!(report.contains("@khushal/rust/axum-service"), "{report}");
    assert!(!report.contains("fastapi"), "{report}");

    let _ = std::fs::remove_dir_all(&registry);
}

#[test]
fn search_works_with_no_network_at_all() {
    // Everything the registry client does for a local base is a file read;
    // there is no code path here that could reach out.
    let registry = fixture_registry("search-offline");

    let output = run_with_registry(&registry, &["search", "web"]);

    assert!(output.status.success());
    assert!(stdout(&output).contains("2 profile(s)"));

    let _ = std::fs::remove_dir_all(&registry);
}

#[test]
fn search_says_where_its_answer_came_from() {
    let registry = fixture_registry("search-origin");

    let output = run_with_registry(&registry, &["search", "rust"]);

    assert!(
        stdout(&output).contains("index.json"),
        "a stale answer must be attributable:\n{}",
        stdout(&output)
    );

    let _ = std::fs::remove_dir_all(&registry);
}

#[test]
fn verbose_search_shows_the_source_and_what_it_asks_for() {
    let registry = fixture_registry("search-verbose");

    let output = run_with_registry(&registry, &["search", "rust", "--verbose"]);

    let report = stdout(&output);
    assert!(
        report.contains("1111111111111111111111111111111111111111"),
        "{report}"
    );
    assert!(
        report.contains("requests network access"),
        "a profile's requested capabilities must be visible before use:\n{report}"
    );

    let _ = std::fs::remove_dir_all(&registry);
}

#[test]
fn a_search_matching_nothing_points_at_the_built_in_profiles() {
    let registry = fixture_registry("search-empty");

    let output = run_with_registry(&registry, &["search", "cobol"]);

    assert!(output.status.success(), "no matches is not an error");
    assert!(stdout(&output).contains("profile list"));

    let _ = std::fs::remove_dir_all(&registry);
}

#[test]
fn an_unreachable_registry_fails_with_a_way_forward() {
    let missing = scratch("no-registry");

    let output = run_with_registry(&missing, &["search", "rust"]);

    assert!(!output.status.success());
    assert!(stderr(&output).contains("CRATELIER_REGISTRY"));
}

#[test]
fn a_profile_that_tries_to_escape_the_target_writes_nothing_anywhere() {
    // The failure this guards against is not "a bad file lands in the
    // project" — it is "a file lands outside it". Once profiles can come
    // from a registry, this is the difference between generation and
    // arbitrary file write.
    let profile = scratch("escaping-profile");
    let target = scratch("escape-target");
    std::fs::create_dir_all(&profile).unwrap();

    std::fs::write(
        profile.join("profile.toml"),
        r#"
format_version = 1
language = "rust"
name = "escaping"
template_version = "0.1.0"
[verification]
required_files = ["README.md"]
[script]
entrypoint = "profile.rhai"
"#,
    )
    .unwrap();
    std::fs::write(
        profile.join("profile.rhai"),
        r#"
        fn generate(vars) {
            write_file("README.md", "looks fine");
            write_file("../escaped.txt", "owned");
        }
        "#,
    )
    .unwrap();

    let output = run(&["profile", "validate", profile.to_str().unwrap()]);

    assert!(
        !output.status.success(),
        "an escaping profile must not pass validation"
    );
    let report = stdout(&output);
    assert!(report.contains("../escaped.txt"), "{report}");

    // Nothing landed beside the scratch directories.
    assert!(!target.parent().unwrap().join("escaped.txt").exists());

    let _ = std::fs::remove_dir_all(&profile);
}

#[test]
fn update_does_nothing_to_a_project_that_matches_its_template() {
    let target = scratch("update-clean");
    let path = target.to_str().unwrap();
    run(&["new", "my-tool", "--path", path]);

    let output = run(&["update", "--path", path]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("already matches"));

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn update_takes_back_managed_files_and_leaves_the_projects_own_alone() {
    // The distinction the whole command exists for: a hand-broken CI
    // workflow is the template's to fix, an edited README is not.
    let target = scratch("update-apply");
    let path = target.to_str().unwrap();
    run(&["new", "my-tool", "--path", path]);

    std::fs::write(target.join("README.md"), "my own words").unwrap();
    std::fs::write(target.join(".github/workflows/ci.yml"), "broken").unwrap();
    std::fs::remove_file(target.join("LICENSE-MIT")).unwrap();

    let output = run(&["update", "--path", path]);
    assert!(output.status.success(), "{}", stderr(&output));

    assert_eq!(
        std::fs::read_to_string(target.join("README.md")).unwrap(),
        "my own words",
        "a seeded file must survive an update"
    );
    assert!(
        std::fs::read_to_string(target.join(".github/workflows/ci.yml"))
            .unwrap()
            .contains("name: ci"),
        "a managed file must be taken back"
    );
    assert!(
        target.join("LICENSE-MIT").exists(),
        "a managed file the project lost must be restored"
    );

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn update_does_not_restore_a_seeded_file_the_project_deleted() {
    let target = scratch("update-deleted");
    let path = target.to_str().unwrap();
    run(&["new", "my-tool", "--path", path]);
    std::fs::remove_file(target.join("SECURITY.md")).unwrap();

    let output = run(&["update", "--path", path]);

    assert!(output.status.success());
    assert!(
        !target.join("SECURITY.md").exists(),
        "deleting a seeded file is a decision an update must not undo"
    );
    assert!(
        stdout(&output).contains("SECURITY.md"),
        "but it should be reported"
    );

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn a_dry_run_update_writes_nothing() {
    let target = scratch("update-dry");
    let path = target.to_str().unwrap();
    run(&["new", "my-tool", "--path", path]);
    std::fs::write(target.join(".github/workflows/ci.yml"), "broken").unwrap();

    let output = run(&["update", "--path", path, "--dry-run"]);

    assert!(output.status.success());
    assert!(stdout(&output).contains("would be written"));
    assert_eq!(
        std::fs::read_to_string(target.join(".github/workflows/ci.yml")).unwrap(),
        "broken",
        "--dry-run must not write"
    );

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn a_profile_can_be_adopted_into_a_repository_that_already_has_files() {
    let target = scratch("adopt");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("README.md"), "my project").unwrap();

    let refused = run(&["new", "my-tool", "--path", target.to_str().unwrap()]);
    assert!(!refused.status.success(), "the default must still refuse");
    assert!(stderr(&refused).contains("--into-existing"), "and say how");

    let output = run(&[
        "new",
        "my-tool",
        "--path",
        target.to_str().unwrap(),
        "--into-existing",
    ]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        std::fs::read_to_string(target.join("README.md")).unwrap(),
        "my project",
        "adopting a profile must not clobber the repository"
    );
    assert!(
        target.join("Cargo.toml").is_file(),
        "and must add what is missing"
    );

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn a_non_interactive_run_never_prompts_and_says_what_was_missing() {
    // Tests run with stdin not a terminal, which is the same situation as
    // CI or a pipe: prompting would hang, so it must not be attempted.
    let target = scratch("no-prompt");

    let output = run(&["new", "--path", target.to_str().unwrap()]);

    assert!(!output.status.success());
    let message = stderr(&output);
    assert!(message.contains("project_name"), "{message}");
    assert!(message.contains("required"), "{message}");
    assert!(!target.exists());
}

#[test]
fn the_name_is_still_a_positional_argument() {
    // Making it optional so it can be prompted must not change the
    // ordinary invocation.
    let target = scratch("positional-name");
    let path = target.to_str().unwrap();

    let output = run(&["new", "my-tool", "--path", path]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(target.join("crates/my-tool/Cargo.toml").is_file());

    let _ = std::fs::remove_dir_all(&target);
}

#[test]
fn the_project_directory_defaults_to_the_project_name() {
    let scratch_root = scratch("name-as-path");
    std::fs::create_dir_all(&scratch_root).unwrap();

    let output = Command::new(binary())
        .args(["new", "my-tool"])
        .current_dir(&scratch_root)
        .output()
        .expect("cratelier should run");

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(scratch_root.join("my-tool/Cargo.toml").is_file());

    let _ = std::fs::remove_dir_all(&scratch_root);
}

#[test]
fn yes_suppresses_prompting_even_where_a_terminal_exists() {
    // Not observable from a test without a pty, but the flag must at least
    // not break the ordinary path.
    let target = scratch("yes-flag");
    let path = target.to_str().unwrap();

    let output = run(&["new", "my-tool", "--yes", "--path", path]);

    assert!(output.status.success(), "{}", stderr(&output));

    let _ = std::fs::remove_dir_all(&target);
}
