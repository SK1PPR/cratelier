//! `cratelier search` — find a published profile.

use clap::Args as ClapArgs;
use cratelier_source::registry;

use crate::{error::Result, registry_client};

#[derive(Debug, ClapArgs)]
pub struct Args {
    /// What to search for: a language, a name, a tag, or a word from a
    /// summary. Omit to list everything published.
    pub query: Option<String>,

    /// Also show where each profile is published from.
    #[arg(long)]
    pub verbose: bool,
}

pub fn run(args: Args) -> Result {
    let (index, origin) = registry_client::load()?;
    let query = args.query.unwrap_or_default();

    let hits = registry::search(&index, &query);

    if hits.is_empty() {
        println!("No published profile matches `{query}`.");
        println!("`cratelier profile list` shows the profiles built into this binary.");
        return Ok(());
    }

    let width = hits
        .iter()
        .map(|entry| entry.reference.len())
        .max()
        .unwrap_or(0);

    for entry in &hits {
        println!(
            "{:width$}  {:8}  {}",
            entry.reference,
            entry.latest,
            entry.summary,
            width = width
        );

        if args.verbose
            && let Some(version) = entry.version(None)
        {
            {
                println!("{:width$}  └ {} @ {}", "", version.git, version.rev);
                if version.capabilities.requests_anything() {
                    println!(
                        "{:width$}    requests {}",
                        "",
                        version.capabilities.requested().join(", ")
                    );
                }
            }
        }
    }

    // Where the answer came from matters: a cached index can be stale, and
    // the user should not have to guess whether it is.
    println!();
    println!("{} profile(s) from {origin}", hits.len());

    Ok(())
}
