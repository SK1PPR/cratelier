//! `cratelier profile validate` — does this profile actually work?
//!
//! What a profile author runs before publishing, and what the registry
//! runs on submission. A profile that fails here would generate broken
//! projects for everyone who used it.

use std::path::{Path, PathBuf};

use clap::Args as ClapArgs;
use cratelier_core::{engine::Bundle, package, project};
use cratelier_source::embedded;

use crate::{
    error::{CliError, Result},
    profile_dir,
};

#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The profile directory to check — the one holding `profile.toml`.
    /// Omit to check an embedded profile by reference instead.
    pub path: Option<PathBuf>,

    /// Check an embedded profile rather than a directory, by reference.
    #[arg(long, conflicts_with = "path")]
    pub profile: Option<String>,

    /// Check every embedded profile.
    #[arg(long, conflicts_with_all = ["path", "profile"])]
    pub all: bool,

    /// Print the profile's content digest as well.
    #[arg(long)]
    pub digest: bool,
}

pub fn run(args: Args) -> Result {
    let subjects = if args.all {
        embedded::list()
            .into_iter()
            .map(|listing| listing.reference)
            .collect()
    } else if let Some(reference) = args.profile {
        vec![reference]
    } else if let Some(path) = args.path {
        return validate_directory(&path, args.digest);
    } else {
        return Err(CliError::NothingToValidate);
    };

    let mut failed = Vec::new();
    for reference in subjects {
        if !validate_embedded(&reference, args.digest)? {
            failed.push(reference);
        }
    }

    if failed.is_empty() {
        Ok(())
    } else {
        Err(CliError::ProfileInvalid { profiles: failed })
    }
}

/// Validate an embedded profile, resolving its chain the same way `new`
/// would.
fn validate_embedded(reference: &str, show_digest: bool) -> Result<bool> {
    let chain = embedded::resolve_chain(reference)?;
    let leaf = chain.last().expect("a resolved chain is never empty");

    let bundles: Vec<Bundle> = chain.iter().map(|r| r.bundle.clone()).collect();
    let report = package::validate_profile(&bundles, &leaf.profile);

    print_report(&leaf.reference, &report);

    if show_digest {
        // Embedded profiles are already in memory as a bundle rather than
        // as a directory, so the digest covers what the engine will run.
        let mut files = package::ProfileFiles::new();
        files.insert("profile.rhai".to_string(), leaf.bundle.script().to_string());
        for (name, contents) in leaf.bundle.assets() {
            files.insert(format!("files/{name}"), contents.clone());
        }
        println!("  digest:    {}", package::digest(&files));
    }

    Ok(report.is_ok())
}

/// Validate a profile directory on disk — the path a profile author takes.
fn validate_directory(path: &Path, show_digest: bool) -> Result {
    let files = profile_dir::read(path)?;
    let manifest = files
        .get("profile.toml")
        .ok_or_else(|| CliError::NotAProfileDirectory(path.to_path_buf()))?;

    let profile = project::parse(manifest).map_err(|error| CliError::MalformedRecord {
        path: path.join("profile.toml"),
        error,
    })?;

    // A profile that extends another needs its parent to run at all. Only
    // embedded parents can be resolved without the network, which is all
    // is supported today: fetching a published parent is not implemented.
    let mut bundles = Vec::new();
    if let Some(parent) = &profile.extends {
        for resolved in embedded::resolve_chain(parent)? {
            bundles.push(resolved.bundle);
        }
    }
    bundles.push(profile_dir::bundle(&profile, &files, path)?);

    let report = package::validate_profile(&bundles, &profile);
    let label = format!("{}/{}", profile.language, profile.name);
    print_report(&label, &report);

    if show_digest {
        println!("  digest:    {}", package::digest(&files));
    }

    if report.is_ok() {
        Ok(())
    } else {
        Err(CliError::ProfileInvalid {
            profiles: vec![label],
        })
    }
}

fn print_report(label: &str, report: &package::Validation) {
    if report.is_ok() {
        println!("{label}: ok ({} files generated)", report.generated.len());
        return;
    }

    println!("{label}: {} problem(s)", report.findings.len());
    for finding in &report.findings {
        println!("  {finding}");
    }
    println!("  checked with:");
    for (name, value) in &report.vars {
        println!("    {name} = {value}");
    }
}
