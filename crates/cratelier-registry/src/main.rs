//! `cratelier-registry` — check submissions, and build the index the
//! registry serves.
//!
//! Two commands, both run by CI:
//!
//! - `check` runs on every pull request against `registry/`. It refuses a
//!   malformed submission before a reviewer has to think about it.
//! - `build` runs on merge, and writes the static site that
//!   `cratelier.khushal.net` serves.
//!
//! Neither fetches anything. Reproducing a submitted digest means cloning
//! the profile's repository, which the publish workflow does with the
//! `cratelier` binary itself — the same check a user's machine performs.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::ExitCode,
};

use cratelier_registry::{Submission, build_index, check_all, render, submission};

const HELP: &str = "\
cratelier-registry — build the published profile index

USAGE:
    cratelier-registry check <submissions-dir>
    cratelier-registry build <submissions-dir> <output-dir> [--generated-at <iso8601>]

The output directory is written as a static site: <output>/v1/index.json.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();

    match run(&args) {
        Ok(report) => {
            print!("{report}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("cratelier-registry: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[&str]) -> Result<String, String> {
    match args {
        [] | ["-h"] | ["--help"] => Ok(HELP.to_string()),
        ["check", dir] => check(Path::new(dir)),
        ["build", dir, out] => build(Path::new(dir), Path::new(out), default_stamp()),
        ["build", dir, out, "--generated-at", stamp] => {
            build(Path::new(dir), Path::new(out), stamp.to_string())
        }
        _ => Err(format!("unrecognized arguments (try --help)\n\n{HELP}")),
    }
}

/// The timestamp to stamp an index with when none was supplied.
///
/// Deliberately not the current time: a generator that emits a different
/// file on every run makes it impossible to see in a diff whether anything
/// changed. CI passes the commit's own timestamp.
fn default_stamp() -> String {
    "unspecified".to_string()
}

fn check(dir: &Path) -> Result<String, String> {
    let submissions = read_all(dir)?;
    let rejections = check_all(&submissions);

    if rejections.is_empty() {
        return Ok(format!("{} submission(s) ok\n", submissions.len()));
    }

    Err(format!(
        "{} problem(s):\n{}",
        rejections.len(),
        rejections
            .iter()
            .map(|r| format!("  {r}\n"))
            .collect::<String>()
    ))
}

fn build(dir: &Path, out: &Path, generated_at: String) -> Result<String, String> {
    let submissions = read_all(dir)?;

    // Never publish something that would not pass review.
    let rejections = check_all(&submissions);
    if !rejections.is_empty() {
        return Err(format!(
            "refusing to build an index from {} invalid submission(s):\n{}",
            rejections.len(),
            rejections
                .iter()
                .map(|r| format!("  {r}\n"))
                .collect::<String>()
        ));
    }

    let index = build_index(&submissions, &generated_at);
    let json = render(&index).map_err(|e| format!("failed to render the index: {e}"))?;

    let versioned = out.join("v1");
    std::fs::create_dir_all(&versioned).map_err(|e| format!("{}: {e}", versioned.display()))?;

    let path = versioned.join("index.json");
    std::fs::write(&path, &json).map_err(|e| format!("{}: {e}", path.display()))?;

    Ok(format!(
        "{} profile(s) -> {}\n",
        index.profiles.len(),
        path.display()
    ))
}

/// Read every `.toml` under the submissions directory.
fn read_all(dir: &Path) -> Result<BTreeMap<String, Submission>, String> {
    let mut submissions = BTreeMap::new();
    collect(dir, dir, &mut submissions)?;
    Ok(submissions)
}

fn collect(
    root: &Path,
    dir: &Path,
    submissions: &mut BTreeMap<String, Submission>,
) -> Result<(), String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        // An empty registry is a legitimate state, not an error — it is
        // what this launches with.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", dir.display())),
    };

    for entry in entries {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();

        if path.is_dir() {
            collect(root, &path, submissions)?;
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("toml") {
            continue;
        }

        let raw = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let submission = submission::parse(&raw)
            .map_err(|e| format!("{}: {e}", relative(root, &path).display()))?;

        submissions.insert(relative(root, &path).display().to_string(), submission);
    }

    Ok(())
}

fn relative(root: &Path, path: &Path) -> PathBuf {
    path.strip_prefix(root).unwrap_or(path).to_path_buf()
}
