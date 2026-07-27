//! `cratelier` binary — argument parsing, filesystem access, and terminal
//! output. Generation and verification logic live in `cratelier-core`;
//! finding profiles is `cratelier-source`'s job.

mod commands;
mod error;
mod profile_dir;
mod project_dir;
mod prompt;
mod registry_client;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Generate and verify opinionated, scriptable repository baselines.
#[derive(Debug, Parser)]
#[command(name = "cratelier", version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Generate a new project from a profile.
    New(commands::new::Args),

    /// Inspect the profiles this binary ships with.
    #[command(subcommand)]
    Profile(ProfileCommand),

    /// Check a generated project still has everything its profile requires.
    Verify(commands::verify::Args),

    /// Report on a generated project: its profile, chain, and files.
    Doctor(commands::doctor::Args),

    /// Show how a project has diverged from the template it came from.
    DiffTemplate(commands::diff_template::Args),

    /// Search the registry for published profiles.
    Search(commands::search::Args),

    /// Take template-owned files back from the profile that generated this
    /// project.
    Update(commands::update::Args),
}

#[derive(Debug, Subcommand)]
enum ProfileCommand {
    /// List the available profiles.
    List,

    /// Check that a profile generates what it promises.
    Validate(commands::profile_validate::Args),
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let outcome = match cli.command {
        Command::New(args) => commands::new::run(args),
        Command::Profile(ProfileCommand::List) => commands::profile_list::run(),
        Command::Profile(ProfileCommand::Validate(args)) => commands::profile_validate::run(args),
        Command::Verify(args) => commands::verify::run(args),
        Command::Doctor(args) => commands::doctor::run(args),
        Command::DiffTemplate(args) => commands::diff_template::run(args),
        Command::Search(args) => commands::search::run(args),
        Command::Update(args) => commands::update::run(args),
    };

    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cratelier: {error}");
            for hint in error.hints() {
                eprintln!("  hint: {hint}");
            }
            ExitCode::FAILURE
        }
    }
}
