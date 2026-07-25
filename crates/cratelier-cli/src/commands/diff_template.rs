//! `cratelier diff-template` — how has this project diverged from the
//! template it was generated from?

use std::path::PathBuf;

use clap::Args as ClapArgs;
use cratelier_core::{
    engine::{Bundle, run_generate},
    fs::InMemorySink,
    verify::{Drift, drift},
};
use cratelier_source::embedded;

use crate::{
    error::{CliError, Result},
    project_dir::ProjectDir,
};

#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The project to compare. Defaults to the current directory.
    #[arg(long, default_value = ".")]
    pub path: PathBuf,

    /// Report differences without failing.
    #[arg(long)]
    pub allow_drift: bool,
}

pub fn run(args: Args) -> Result {
    let found = collect(&args.path)?;

    if found.is_empty() {
        println!("{}: matches its template", args.path.display());
        return Ok(());
    }

    if args.allow_drift {
        for line in &found {
            println!("{line}");
        }
        return Ok(());
    }

    Err(CliError::DriftFound { drift: found })
}

/// Regenerate the project from its recorded profile and variables, and
/// compare that against what is on disk.
fn collect(path: &PathBuf) -> Result<Vec<String>> {
    let project = ProjectDir::new(path);
    let record = project.record()?;
    let chain = embedded::resolve_chain(&record.profile)?;

    let bundles: Vec<Bundle> = chain.iter().map(|r| r.bundle.clone()).collect();
    let mut expected = InMemorySink::new();
    run_generate(&bundles, &record.variables, &mut expected)?;

    Ok(drift(&expected, |path| project.read(path))
        .into_iter()
        .map(|d: Drift| d.to_string())
        .collect())
}
