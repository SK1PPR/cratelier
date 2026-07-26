//! The registry: metadata about profiles published elsewhere.
//!
//! `cratelier.khushal.net` serves static JSON — no dynamic server, so it
//! can sit on a CDN and stay up without maintenance. The registry stores
//! *metadata only*: where a profile lives (a git repository and a pinned
//! revision) and what its content should digest to. It never serves the
//! profile itself, which keeps the trust boundary at one place: the digest
//! check that Step 6 performs before anything is parsed or run.
//!
//! This module is pure data — parsing the index, searching it, deciding
//! what a reference resolves to. Fetching it is the caller's job, so the
//! same code serves a real HTTP response, a cached file, and a fixture.
//!
//! See `docs/registry.md` for the wire format.

use serde::{Deserialize, Serialize};

use crate::Reference;

/// Where the index lives when nothing overrides it.
pub const DEFAULT_REGISTRY: &str = "https://cratelier.khushal.net";

/// The path of the index under the registry's base URL.
pub const INDEX_PATH: &str = "/v1/index.json";

/// The whole published catalogue.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Index {
    /// When the index was generated, as an ISO-8601 string. Informational:
    /// clients cache on their own schedule rather than trusting this.
    #[serde(default)]
    pub generated_at: String,

    /// Every published profile.
    #[serde(default)]
    pub profiles: Vec<Entry>,
}

/// One published profile, across all its versions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    /// The owner-qualified reference, e.g. `"@khushal/rust/cli"`.
    pub reference: String,

    /// The newest published version.
    pub latest: String,

    /// One line describing what it generates.
    #[serde(default)]
    pub summary: String,

    /// The ecosystems it generates for. A list rather than a single value
    /// because a profile can generate a polyglot project — a Rust backend
    /// with a TypeScript frontend has no one language.
    #[serde(default)]
    pub languages: Vec<String>,

    /// Free-form tags, for search.
    #[serde(default)]
    pub tags: Vec<String>,

    /// Every published version, newest first.
    #[serde(default)]
    pub versions: Vec<Version>,
}

impl Entry {
    /// The published version matching a reference, or the latest when the
    /// reference is unpinned.
    pub fn version(&self, wanted: Option<&str>) -> Option<&Version> {
        match wanted {
            Some(version) => self.versions.iter().find(|v| v.version == version),
            None => self
                .versions
                .iter()
                .find(|v| v.version == self.latest)
                .or_else(|| self.versions.first()),
        }
    }
}

/// One published version of a profile: where to get it, and what it must
/// hash to when you do.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Version {
    /// The version, as published.
    pub version: String,

    /// The git repository holding the profile.
    pub git: String,

    /// The exact commit. A full SHA, never a branch or tag — both can be
    /// moved under you after the digest was recorded.
    pub rev: String,

    /// The profile's directory within that repository.
    pub path: String,

    /// The expected content digest, as `sha256:<hex>`. Verified before the
    /// profile is parsed, let alone run.
    pub digest: String,

    /// What the profile's script asks to be allowed to do.
    #[serde(default)]
    pub capabilities: Capabilities,
}

/// The capabilities a published profile requests, mirrored from its
/// `[script]` table so a client can show them before fetching anything.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capabilities {
    /// Whether the profile wants network access during generation.
    #[serde(default)]
    pub network: bool,

    /// Whether it wants to run subprocesses.
    #[serde(default)]
    pub exec: bool,
}

impl Capabilities {
    /// Whether this profile asks for anything beyond pure generation.
    pub fn requests_anything(&self) -> bool {
        self.network || self.exec
    }

    /// The requested capabilities, named, for a consent prompt.
    pub fn requested(&self) -> Vec<&'static str> {
        let mut requested = Vec::new();
        if self.network {
            requested.push("network access");
        }
        if self.exec {
            requested.push("running subprocesses");
        }
        requested
    }
}

/// Failure to read or use the registry index.
#[derive(Debug)]
pub enum RegistryError {
    /// The index is not the JSON this client understands.
    Malformed(String),

    /// The index has no such profile.
    NotFound { reference: String },

    /// The profile exists but not at that version.
    NoSuchVersion { reference: String, version: String },
}

impl std::fmt::Display for RegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RegistryError::Malformed(e) => write!(f, "the registry index is malformed: {e}"),
            RegistryError::NotFound { reference } => {
                write!(f, "the registry has no profile `{reference}`")
            }
            RegistryError::NoSuchVersion { reference, version } => {
                write!(f, "`{reference}` has no published version `{version}`")
            }
        }
    }
}

impl std::error::Error for RegistryError {}

/// Parse a fetched index.
pub fn parse_index(raw: &str) -> Result<Index, RegistryError> {
    serde_json::from_str(raw).map_err(|e| RegistryError::Malformed(e.to_string()))
}

/// The URL an index lives at, for a registry base.
pub fn index_url(base: &str) -> String {
    format!("{}{INDEX_PATH}", base.trim_end_matches('/'))
}

/// Profiles matching a free-text query, best matches first.
///
/// Matching is deliberately loose — a search that returns nothing because
/// the user typed `rust` instead of `rust/cli` is worse than one that
/// returns too much. Ranking puts the exact name first so the loose part
/// costs nothing.
pub fn search<'a>(index: &'a Index, query: &str) -> Vec<&'a Entry> {
    let needle = query.trim().to_lowercase();

    if needle.is_empty() {
        let mut all: Vec<&Entry> = index.profiles.iter().collect();
        all.sort_by(|a, b| a.reference.cmp(&b.reference));
        return all;
    }

    let mut scored: Vec<(u8, &Entry)> = index
        .profiles
        .iter()
        .filter_map(|entry| score(entry, &needle).map(|score| (score, entry)))
        .collect();

    // Best score first, then alphabetically so output is stable.
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.reference.cmp(&b.1.reference))
    });
    scored.into_iter().map(|(_, entry)| entry).collect()
}

/// How well one entry matches, or `None` if it does not.
fn score(entry: &Entry, needle: &str) -> Option<u8> {
    let reference = entry.reference.to_lowercase();
    let name = reference
        .rsplit('/')
        .next()
        .unwrap_or(&reference)
        .to_string();

    if name == needle {
        return Some(4);
    }
    if entry.languages.iter().any(|l| l.to_lowercase() == needle) {
        return Some(3);
    }
    if reference.contains(needle) {
        return Some(2);
    }
    if entry.tags.iter().any(|t| t.to_lowercase().contains(needle)) {
        return Some(1);
    }
    if entry.summary.to_lowercase().contains(needle) {
        return Some(0);
    }

    None
}

/// The entry and version a reference names.
pub fn resolve<'a>(
    index: &'a Index,
    reference: &Reference,
) -> Result<(&'a Entry, &'a Version), RegistryError> {
    let wanted = reference.unversioned();

    let entry = index
        .profiles
        .iter()
        .find(|entry| entry.reference == wanted)
        .ok_or_else(|| RegistryError::NotFound {
            reference: wanted.clone(),
        })?;

    let version = entry.version(reference.version.as_deref()).ok_or_else(|| {
        RegistryError::NoSuchVersion {
            reference: wanted,
            version: reference.version.clone().unwrap_or_default(),
        }
    })?;

    Ok((entry, version))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"{
      "generated_at": "2026-07-27T00:00:00Z",
      "profiles": [
        {
          "reference": "@khushal/rust/axum-service",
          "latest": "0.2.0",
          "summary": "An HTTP service built on axum.",
          "languages": ["rust"],
          "tags": ["web", "server"],
          "versions": [
            {
              "version": "0.2.0",
              "git": "https://github.com/khushal/cratelier-profiles",
              "rev": "1111111111111111111111111111111111111111",
              "path": "profiles/rust/axum-service/0.2.0",
              "digest": "sha256:aa",
              "capabilities": { "network": true, "exec": false }
            },
            {
              "version": "0.1.0",
              "git": "https://github.com/khushal/cratelier-profiles",
              "rev": "2222222222222222222222222222222222222222",
              "path": "profiles/rust/axum-service/0.1.0",
              "digest": "sha256:bb"
            }
          ]
        },
        {
          "reference": "@someone/python/fastapi",
          "latest": "1.0.0",
          "summary": "A FastAPI application skeleton.",
          "languages": ["python"],
          "tags": ["web"],
          "versions": [
            {
              "version": "1.0.0",
              "git": "https://github.com/someone/profiles",
              "rev": "3333333333333333333333333333333333333333",
              "path": "fastapi",
              "digest": "sha256:cc"
            }
          ]
        }
      ]
    }"#;

    fn index() -> Index {
        parse_index(FIXTURE).unwrap()
    }

    fn reference(input: &str) -> Reference {
        input.parse().unwrap()
    }

    #[test]
    fn an_index_parses_into_entries_and_versions() {
        let index = index();

        assert_eq!(index.profiles.len(), 2);
        assert_eq!(index.profiles[0].reference, "@khushal/rust/axum-service");
        assert_eq!(index.profiles[0].versions.len(), 2);
    }

    #[test]
    fn absent_capabilities_default_to_requesting_nothing() {
        let index = index();
        let older = &index.profiles[0].versions[1];

        assert_eq!(older.capabilities, Capabilities::default());
        assert!(!older.capabilities.requests_anything());
    }

    #[test]
    fn requested_capabilities_are_named_for_a_prompt() {
        let index = index();
        let newest = &index.profiles[0].versions[0];

        assert!(newest.capabilities.requests_anything());
        assert_eq!(newest.capabilities.requested(), vec!["network access"]);
    }

    #[test]
    fn searching_by_language_finds_that_ecosystem() {
        let index = index();

        let hits = search(&index, "rust");

        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].reference, "@khushal/rust/axum-service");
    }

    #[test]
    fn searching_by_name_beats_a_tag_match() {
        let index = index();

        let hits = search(&index, "fastapi");

        assert_eq!(hits[0].reference, "@someone/python/fastapi");
    }

    #[test]
    fn searching_by_tag_finds_everything_tagged() {
        let index = index();

        let hits = search(&index, "web");

        assert_eq!(hits.len(), 2, "both are tagged web");
    }

    #[test]
    fn search_matches_the_summary_as_a_last_resort() {
        let index = index();

        let hits = search(&index, "skeleton");

        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].reference, "@someone/python/fastapi");
    }

    #[test]
    fn search_is_case_insensitive() {
        let index = index();
        assert_eq!(search(&index, "RUST").len(), 1);
    }

    #[test]
    fn an_empty_query_lists_everything_in_a_stable_order() {
        let index = index();
        let hits = search(&index, "  ");

        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].reference, "@khushal/rust/axum-service");
    }

    #[test]
    fn a_query_matching_nothing_returns_nothing() {
        let index = index();
        assert!(search(&index, "cobol").is_empty());
    }

    #[test]
    fn an_unpinned_reference_resolves_to_the_latest_published_version() {
        let index = index();

        let (entry, version) = resolve(&index, &reference("@khushal/rust/axum-service")).unwrap();

        assert_eq!(entry.latest, "0.2.0");
        assert_eq!(version.version, "0.2.0");
        assert_eq!(version.digest, "sha256:aa");
    }

    #[test]
    fn a_pinned_reference_resolves_to_exactly_that_version() {
        let index = index();

        let (_, version) = resolve(&index, &reference("@khushal/rust/axum-service@0.1.0")).unwrap();

        assert_eq!(version.version, "0.1.0");
        assert_eq!(version.digest, "sha256:bb");
    }

    #[test]
    fn every_published_version_pins_a_full_revision() {
        // A branch or tag can be moved after the digest was recorded; a
        // commit cannot.
        let index = index();
        for entry in &index.profiles {
            for version in &entry.versions {
                assert_eq!(
                    version.rev.len(),
                    40,
                    "{} @{} is not pinned to a full revision",
                    entry.reference,
                    version.version
                );
            }
        }
    }

    #[test]
    fn an_unknown_profile_says_so_rather_than_guessing() {
        let index = index();
        let error = resolve(&index, &reference("@nobody/rust/nope")).unwrap_err();

        assert!(matches!(error, RegistryError::NotFound { .. }));
        assert!(error.to_string().contains("@nobody/rust/nope"));
    }

    #[test]
    fn an_unpublished_version_is_reported_separately_from_a_missing_profile() {
        let index = index();
        let error = resolve(&index, &reference("@khushal/rust/axum-service@9.9.9")).unwrap_err();

        assert!(matches!(error, RegistryError::NoSuchVersion { .. }));
        assert!(error.to_string().contains("9.9.9"));
    }

    #[test]
    fn a_malformed_index_is_reported_rather_than_panicking() {
        let error = parse_index("{ not json").unwrap_err();

        assert!(matches!(error, RegistryError::Malformed(_)));
    }

    #[test]
    fn the_index_url_is_built_without_doubling_slashes() {
        assert_eq!(
            index_url("https://cratelier.khushal.net/"),
            "https://cratelier.khushal.net/v1/index.json"
        );
        assert_eq!(index_url(DEFAULT_REGISTRY), index_url(DEFAULT_REGISTRY));
    }
}
