//! `cratelier verify` — does this project still have what its profile
//! requires?

use std::path::PathBuf;

use clap::Args as ClapArgs;
use cratelier_core::verify::missing_files;
use cratelier_source::embedded;

use crate::{
    error::{CliError, Result},
    project_dir::ProjectDir,
};

#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The project to check. Defaults to the current directory.
    #[arg(long, default_value = ".")]
    pub path: PathBuf,
}

pub fn run(args: Args) -> Result {
    let project = ProjectDir::new(&args.path);
    let record = project.record()?;
    let chain = embedded::resolve_chain(&record.profile)?;

    let leaf = chain.last().expect("a resolved chain is never empty");
    let required = &leaf.profile.verification.required_files;

    let missing = missing_files(required, |path| project.exists(path));

    if missing.is_empty() {
        println!(
            "{}: {} required file(s) present ({})",
            args.path.display(),
            required.len(),
            record.profile
        );
        return Ok(());
    }

    Err(CliError::VerificationFailed {
        missing: missing
            .into_iter()
            .map(|file| file.0.display().to_string())
            .collect(),
    })
}
