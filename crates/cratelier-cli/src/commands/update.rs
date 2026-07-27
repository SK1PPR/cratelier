//! `cratelier update` — take template-owned files back from the profile.
//!
//! Without this, a generated project drifts away from its baseline the
//! moment the profile improves, and the provenance record it carries is
//! decoration. With it, a fix to a CI workflow reaches every project
//! generated from that profile.
//!
//! What it will never do: touch a file the profile does not claim, or
//! delete anything.

use std::path::PathBuf;

use clap::Args as ClapArgs;
use cratelier_core::{
    engine::{Bundle, run_generate},
    fs::{FsSink, InMemorySink, OutputSink},
    update::{self, Change},
};
use cratelier_source::embedded;

use crate::{
    error::{CliError, Result},
    project_dir::ProjectDir,
};

#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The project to update. Defaults to the current directory.
    #[arg(long, default_value = ".")]
    pub path: PathBuf,

    /// Show what would change without writing anything.
    #[arg(long)]
    pub dry_run: bool,
}

pub fn run(args: Args) -> Result {
    let project = ProjectDir::new(&args.path);
    let record = project.record()?;
    let chain = embedded::resolve_chain(&record.profile)?;
    let leaf = chain.last().expect("a resolved chain is never empty");

    // Regenerate from what the project recorded, not from today's
    // defaults: an update should apply the profile's changes, not
    // retroactively change the answers the user gave.
    let bundles: Vec<Bundle> = chain.iter().map(|r| r.bundle.clone()).collect();
    let mut expected = InMemorySink::new();
    run_generate(&bundles, &record.variables, &mut expected)?;

    let owned = leaf.profile.files.clone();
    let plan = update::plan(
        &expected,
        |path| project.read(path),
        |path| owned.owns(path),
    );

    if plan.is_empty() {
        println!(
            "{}: already matches {}",
            args.path.display(),
            record.profile
        );
        return Ok(());
    }

    for change in &plan {
        println!("  {change}");
    }

    let writing = plan.iter().filter(|c| c.writes()).count();
    let kept = plan.len() - writing;

    if owned.is_empty() {
        println!();
        println!(
            "{} declares no managed files, so there is nothing to take back.",
            record.profile
        );
        println!("A profile opts in with a [files] table — see docs/writing-profiles.md.");
        return Ok(());
    }

    if args.dry_run {
        println!();
        println!("{writing} file(s) would be written, {kept} left alone (--dry-run)");
        return Ok(());
    }

    let mut sink = FsSink::new(&args.path);
    for (path, contents) in update::writes(&plan, &expected) {
        sink.write(path, contents).map_err(|error| match error {
            cratelier_core::fs::WriteError::Io(error) => CliError::Io {
                path: args.path.join(path),
                error,
            },
            cratelier_core::fs::WriteError::Unsafe(e) => CliError::UnsafeWrite(e),
        })?;
    }

    println!();
    println!("{writing} file(s) updated, {kept} left alone");
    if plan
        .iter()
        .any(|c| matches!(c, Change::Kept(_) | Change::Absent(_)))
    {
        println!(
            "The files marked yours were not touched. Diff them by hand if you want the template's version."
        );
    }

    Ok(())
}
