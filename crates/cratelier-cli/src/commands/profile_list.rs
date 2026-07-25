//! `cratelier profile list` — what this binary can generate.

use cratelier_source::embedded;

use crate::error::Result;

pub fn run() -> Result {
    let listings = embedded::list();

    let width = listings
        .iter()
        .map(|listing| listing.reference.len())
        .max()
        .unwrap_or(0);

    for listing in &listings {
        println!(
            "{:width$}  {}",
            listing.reference,
            listing.summary,
            width = width
        );
    }

    Ok(())
}
