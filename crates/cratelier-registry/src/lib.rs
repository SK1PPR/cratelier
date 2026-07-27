//! Building the registry index that `cratelier.khushal.net` serves.
//!
//! The registry stores **metadata only**: for each published profile, which
//! repository holds it, which commit, which directory, and what its
//! contents must hash to. Clients fetch the profile from that repository —
//! normally GitHub — and verify the digest before running anything. The
//! registry is never in the position of serving code, so compromising it
//! can misdirect someone to a different repository but cannot silently
//! change a profile they already trust.
//!
//! Submissions are TOML files reviewed in a pull request; the JSON served
//! to clients is generated from them and never edited by hand.

pub mod submission;

use std::collections::BTreeMap;

use cratelier_source::registry::Index;

pub use submission::{Rejection, Submission, SubmittedVersion};

/// Build the index from every accepted submission.
///
/// `generated_at` is passed in rather than read from the clock so the same
/// submissions always produce the same bytes — a generator that emits a
/// different file on every run makes it impossible to see, in a diff,
/// whether anything actually changed.
pub fn build_index(submissions: &BTreeMap<String, Submission>, generated_at: &str) -> Index {
    let mut profiles: Vec<_> = submissions.values().map(Submission::to_entry).collect();

    // Sorted so the served file is stable regardless of how the
    // submissions were read off disk.
    profiles.sort_by(|a, b| a.reference.cmp(&b.reference));

    Index {
        generated_at: generated_at.to_string(),
        profiles,
    }
}

/// Check every submission, and refuse the set if two claim the same
/// reference.
pub fn check_all(submissions: &BTreeMap<String, Submission>) -> Vec<Rejection> {
    let mut rejections: Vec<Rejection> = submissions
        .values()
        .flat_map(|submission| submission.check())
        .collect();

    // Two files claiming one reference is not a per-file problem, so no
    // amount of checking a submission alone would catch it.
    let mut seen: BTreeMap<&str, &str> = BTreeMap::new();
    for (path, submission) in submissions {
        if let Some(first) = seen.insert(&submission.reference, path) {
            rejections.push(Rejection {
                reference: submission.reference.clone(),
                reason: format!("claimed by both {first} and {path}"),
            });
        }
    }

    rejections
}

/// Render the index as the JSON a client will fetch.
pub fn render(index: &Index) -> Result<String, serde_json::Error> {
    // Pretty-printed: the index is read by people reviewing what a
    // submission changed, not only by machines.
    let mut json = serde_json::to_string_pretty(index)?;
    json.push('\n');
    Ok(json)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn submission(reference: &str, version: &str) -> Submission {
        submission::parse(&format!(
            r#"
            reference = "{reference}"
            summary = "A profile."
            languages = ["rust"]

            [[versions]]
            version = "{version}"
            git = "https://github.com/owner/repo"
            rev = "1111111111111111111111111111111111111111"
            path = "p"
            digest = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
            "#
        ))
        .unwrap()
    }

    fn set(pairs: &[(&str, Submission)]) -> BTreeMap<String, Submission> {
        pairs
            .iter()
            .map(|(path, s)| (path.to_string(), s.clone()))
            .collect()
    }

    #[test]
    fn the_index_lists_every_submission_in_a_stable_order() {
        let submissions = set(&[
            ("z.toml", submission("@z/rust/thing", "1.0.0")),
            ("a.toml", submission("@a/rust/thing", "1.0.0")),
        ]);

        let index = build_index(&submissions, "2026-07-27T00:00:00Z");

        let references: Vec<&str> = index
            .profiles
            .iter()
            .map(|p| p.reference.as_str())
            .collect();
        assert_eq!(references, ["@a/rust/thing", "@z/rust/thing"]);
    }

    #[test]
    fn the_same_submissions_always_produce_the_same_bytes() {
        // Otherwise every regeneration shows as a change and a real one
        // becomes impossible to spot in review.
        let submissions = set(&[("a.toml", submission("@a/rust/thing", "1.0.0"))]);

        let first = render(&build_index(&submissions, "2026-07-27T00:00:00Z")).unwrap();
        let second = render(&build_index(&submissions, "2026-07-27T00:00:00Z")).unwrap();

        assert_eq!(first, second);
    }

    #[test]
    fn the_rendered_index_is_what_a_client_parses() {
        let submissions = set(&[("a.toml", submission("@a/rust/thing", "1.0.0"))]);

        let json = render(&build_index(&submissions, "2026-07-27T00:00:00Z")).unwrap();
        let parsed = cratelier_source::registry::parse_index(&json).unwrap();

        assert_eq!(parsed.profiles.len(), 1);
        assert_eq!(parsed.profiles[0].reference, "@a/rust/thing");
    }

    #[test]
    fn a_search_over_the_generated_index_finds_what_was_submitted() {
        // End to end: submission in, index out, client query answered.
        let submissions = set(&[("a.toml", submission("@a/rust/thing", "1.0.0"))]);
        let json = render(&build_index(&submissions, "2026-07-27T00:00:00Z")).unwrap();
        let index = cratelier_source::registry::parse_index(&json).unwrap();

        let hits = cratelier_source::registry::search(&index, "rust");

        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn two_submissions_claiming_one_reference_are_refused() {
        let submissions = set(&[
            ("a.toml", submission("@owner/rust/thing", "1.0.0")),
            ("b.toml", submission("@owner/rust/thing", "2.0.0")),
        ]);

        let rejections = check_all(&submissions);

        assert!(
            rejections
                .iter()
                .any(|r| r.reason.contains("claimed by both")),
            "{rejections:?}"
        );
    }

    #[test]
    fn a_clean_set_of_submissions_passes() {
        let submissions = set(&[
            ("a.toml", submission("@a/rust/thing", "1.0.0")),
            ("b.toml", submission("@b/rust/thing", "1.0.0")),
        ]);

        assert!(check_all(&submissions).is_empty());
    }

    #[test]
    fn an_empty_registry_still_produces_a_valid_index() {
        // The state this launches in.
        let json = render(&build_index(&BTreeMap::new(), "2026-07-27T00:00:00Z")).unwrap();

        let parsed = cratelier_source::registry::parse_index(&json).unwrap();
        assert!(parsed.profiles.is_empty());
    }
}
