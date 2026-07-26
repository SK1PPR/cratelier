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
