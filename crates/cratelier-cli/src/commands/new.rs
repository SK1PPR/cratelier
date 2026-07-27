//! `cratelier new` — generate a project from a profile.

use std::path::PathBuf;

use clap::Args as ClapArgs;
use cratelier_core::{
    engine::{Bundle, run_generate},
    fs::{FsSink, InMemorySink},
};
use cratelier_source::embedded;

use crate::{
    commands::{parse_vars, prepare_vars},
    error::{CliError, Result},
    project_dir,
};

#[derive(Debug, ClapArgs)]
pub struct Args {
    /// Name of the project to generate, in kebab-case.
    ///
    /// Optional so it can be prompted for; required in a non-interactive
    /// run, where there is nobody to ask.
    pub name: Option<String>,

    /// Profile to generate from, as `language/name` or `language/name@version`.
    #[arg(long, default_value = "rust/cli")]
    pub profile: String,

    /// Where to write the project. Defaults to a directory named after it.
    #[arg(long)]
    pub path: Option<PathBuf>,

    /// Additional profile variables, as `name=value`. Repeatable.
    #[arg(long = "var", value_name = "NAME=VALUE")]
    pub vars: Vec<String>,

    /// Generate and report, without writing anything.
    #[arg(long)]
    pub dry_run: bool,

    /// Never prompt; fail listing everything that was missing instead.
    ///
    /// Implied when stdin is not a terminal, so scripts and CI need not
    /// pass it.
    #[arg(long, short = 'y')]
    pub yes: bool,

    /// Generate into a directory that already has files in it, writing
    /// only the ones it does not already have.
    ///
    /// For adopting a profile in an existing repository. Nothing is ever
    /// overwritten; `cratelier update` is how a project takes
    /// template-owned files afterwards.
    #[arg(long)]
    pub into_existing: bool,
}

pub fn run(args: Args) -> Result {
    let chain = embedded::resolve_chain(&args.profile)?;

    let mut vars = parse_vars(&args.vars)?;
    // The positional name is the one variable every profile has, so it is
    // an argument rather than another `--var`. Left out, it is prompted for
    // like any other declared variable.
    if let Some(name) = &args.name {
        vars.insert("project_name".to_string(), name.clone());
    }
    prepare_vars(&chain, &mut vars, !args.yes)?;

    // Resolved after prompting, since the name may have come from it.
    let target = args.path.clone().unwrap_or_else(|| {
        PathBuf::from(vars.get("project_name").map(String::as_str).unwrap_or("."))
    });

    // Generate into memory first: a profile that fails halfway should not
    // leave a half-written directory behind, and it lets --dry-run take the
    // identical path.
    let bundles: Vec<Bundle> = chain.iter().map(|r| r.bundle.clone()).collect();
    let mut staged = InMemorySink::new();
    run_generate(&bundles, &vars, &mut staged)?;

    let leaf = chain.last().expect("a resolved chain is never empty");

    if args.dry_run {
        println!("{} would write {} files:", leaf.reference, staged.len());
        for (path, _) in staged.iter() {
            println!("  {}", path.display());
        }
        return Ok(());
    }

    if !args.into_existing && !project_dir::is_free(&target)? {
        return Err(CliError::TargetNotEmpty(target));
    }

    let mut sink = FsSink::new(&target);
    let mut written = 0;
    let mut skipped = 0;

    for (path, contents) in staged.iter() {
        // Adopting a profile must not clobber the repository it is being
        // adopted into.
        if args.into_existing && target.join(path).exists() {
            skipped += 1;
            continue;
        }
        written += 1;
        use cratelier_core::fs::OutputSink;
        sink.write(path, contents).map_err(|error| match error {
            cratelier_core::fs::WriteError::Io(error) => CliError::Io {
                path: target.join(path),
                error,
            },
            // The engine refuses these before they reach the sink, so
            // arriving here means something bypassed it.
            cratelier_core::fs::WriteError::Unsafe(e) => CliError::UnsafeWrite(e),
        })?;
    }

    if skipped > 0 {
        println!(
            "Generated {} from {} ({written} files written, {skipped} already present)",
            target.display(),
            leaf.reference
        );
    } else {
        println!(
            "Generated {} from {} ({written} files)",
            target.display(),
            leaf.reference
        );
    }
    println!("Next: cd {}", target.display());
    for line in next_steps(leaf.profile.language.as_str()) {
        println!("      {line}");
    }

    Ok(())
}

/// What to run next, in the terms of the ecosystem that was generated.
///
/// An unknown language gets the honest answer rather than a guess: the
/// generated README is written by the profile and knows what its own
/// project needs.
fn next_steps(language: &str) -> Vec<&'static str> {
    match language {
        "rust" => vec!["cargo test"],
        "python" => vec![
            "python -m venv .venv && source .venv/bin/activate",
            "pip install -e \".[dev]\" && python -m pytest",
        ],
        "node" => vec!["npm install && npm test"],
        "go" => vec!["go test ./..."],
        _ => vec!["see README.md"],
    }
}
