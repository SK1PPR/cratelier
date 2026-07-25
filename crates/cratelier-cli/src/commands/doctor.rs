//! `cratelier doctor` — one report answering "is this project in the shape
//! it should be, and can I build it?".

use std::path::PathBuf;

use clap::Args as ClapArgs;
use cratelier_core::verify::missing_files;
use cratelier_source::embedded;

use crate::{error::Result, project_dir::ProjectDir};

#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The project to report on. Defaults to the current directory.
    #[arg(long, default_value = ".")]
    pub path: PathBuf,
}

pub fn run(args: Args) -> Result {
    let project = ProjectDir::new(&args.path);

    println!("project:  {}", args.path.display());

    let record = match project.record() {
        Ok(record) => record,
        Err(error) => {
            // Not fatal: doctor's job is to report, and "not a cratelier
            // project" is a finding rather than a crash.
            println!("profile:  unknown ({error})");
            return Ok(());
        }
    };

    println!("profile:  {}", record.profile);
    for (name, value) in &record.variables {
        println!("  {name} = {value}");
    }

    match embedded::resolve_chain(&record.profile) {
        Ok(chain) => {
            let references: Vec<&str> = chain.iter().map(|r| r.reference.as_str()).collect();
            println!("chain:    {}", references.join(" -> "));

            let leaf = chain.last().expect("a resolved chain is never empty");
            let required = &leaf.profile.verification.required_files;
            let missing = missing_files(required, |path| project.exists(path));

            if missing.is_empty() {
                println!("files:    {}/{} present", required.len(), required.len());
            } else {
                println!(
                    "files:    {}/{} present",
                    required.len() - missing.len(),
                    required.len()
                );
                for file in &missing {
                    println!("  missing: {}", file.0.display());
                }
            }
        }
        Err(error) => println!("chain:    unresolvable ({error})"),
    }

    Ok(())
}
