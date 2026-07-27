//! A submission: one file in `registry/profiles/`, describing where a
//! published profile lives.
//!
//! Submissions are the input a human writes and a reviewer reads. The
//! index served to clients is generated from them, never edited directly —
//! so every published fact is one someone proposed in a pull request and
//! CI reproduced.

use std::collections::BTreeSet;

use cratelier_source::registry::{Capabilities, Entry, Version};
use serde::Deserialize;

/// One submitted profile, across all its published versions.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submission {
    /// The owner-qualified reference, without a version, e.g.
    /// `"@khushal/rust/axum-service"`.
    pub reference: String,

    /// One line describing what it generates.
    pub summary: String,

    /// The ecosystems it generates for.
    #[serde(default)]
    pub languages: Vec<String>,

    /// Free-form tags, for search.
    #[serde(default)]
    pub tags: Vec<String>,

    /// Every published version.
    pub versions: Vec<SubmittedVersion>,
}

/// One published version: where to get it, and what it must hash to.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmittedVersion {
    pub version: String,

    /// The repository holding the profile.
    pub git: String,

    /// The exact commit — a full SHA, never a branch or tag.
    pub rev: String,

    /// The profile's directory within that repository.
    pub path: String,

    /// The expected content digest, as `sha256:<hex>`.
    pub digest: String,

    /// What the profile's `[script]` table requests.
    #[serde(default)]
    pub network: bool,

    #[serde(default)]
    pub exec: bool,
}

/// Something wrong with a submission, found before it is published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection {
    /// Which submission.
    pub reference: String,

    /// What is wrong with it.
    pub reason: String,
}

impl std::fmt::Display for Rejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.reference, self.reason)
    }
}

impl Submission {
    /// Check everything that can be checked without leaving this machine.
    ///
    /// Fetching the profile and reproducing its digest is CI's job; this is
    /// the part that catches a malformed submission before anything is
    /// cloned.
    pub fn check(&self) -> Vec<Rejection> {
        let mut rejections = Vec::new();
        let reject = |reason: String| Rejection {
            reference: self.reference.clone(),
            reason,
        };

        // A published reference must be owner-qualified. Without the `@`
        // it would collide with the profiles built into the binary, and a
        // published profile must never be able to shadow one of those.
        if !self.reference.starts_with('@') {
            rejections.push(reject(
                "a published reference must start with `@owner/`".to_string(),
            ));
        }
        match self.reference.parse::<cratelier_source::Reference>() {
            Ok(parsed) if parsed.version.is_some() => rejections.push(reject(
                "the reference must not pin a version; list versions instead".to_string(),
            )),
            Ok(_) => {}
            Err(e) => rejections.push(reject(e.reason)),
        }

        if self.summary.trim().is_empty() {
            rejections.push(reject("summary must not be empty".to_string()));
        }
        if self.summary.len() > 120 {
            rejections.push(reject("summary must be at most 120 characters".to_string()));
        }
        if self.languages.is_empty() {
            rejections.push(reject(
                "declare at least one language, or nobody will find it".to_string(),
            ));
        }
        if self.versions.is_empty() {
            rejections.push(reject("no versions listed".to_string()));
        }

        let mut seen = BTreeSet::new();
        for version in &self.versions {
            if !seen.insert(&version.version) {
                rejections.push(reject(format!("version {} listed twice", version.version)));
            }
            rejections.extend(version.check().into_iter().map(&reject));
        }

        rejections
    }

    /// The newest version, by semantic version order.
    pub fn latest(&self) -> Option<&SubmittedVersion> {
        self.versions
            .iter()
            .filter_map(|v| semver::Version::parse(&v.version).ok().map(|s| (s, v)))
            .max_by(|a, b| a.0.cmp(&b.0))
            .map(|(_, v)| v)
    }

    /// The index entry this submission produces, versions newest first.
    pub fn to_entry(&self) -> Entry {
        let mut versions: Vec<&SubmittedVersion> = self.versions.iter().collect();
        versions.sort_by(|a, b| {
            let parse = |v: &str| semver::Version::parse(v).ok();
            match (parse(&a.version), parse(&b.version)) {
                (Some(a), Some(b)) => b.cmp(&a),
                _ => b.version.cmp(&a.version),
            }
        });

        Entry {
            reference: self.reference.clone(),
            latest: self.latest().map(|v| v.version.clone()).unwrap_or_default(),
            summary: self.summary.clone(),
            languages: self.languages.clone(),
            tags: self.tags.clone(),
            versions: versions
                .into_iter()
                .map(SubmittedVersion::to_version)
                .collect(),
        }
    }
}

impl SubmittedVersion {
    /// Everything checkable about one version.
    fn check(&self) -> Vec<String> {
        let mut problems = Vec::new();

        if semver::Version::parse(&self.version).is_err() {
            problems.push(format!("`{}` is not a semantic version", self.version));
        }

        // A branch or tag can be moved after the digest was recorded, which
        // would turn the digest check into a formality.
        if self.rev.len() != 40 || !self.rev.chars().all(|c| c.is_ascii_hexdigit()) {
            problems.push(format!(
                "rev `{}` is not a full 40-character commit SHA",
                self.rev
            ));
        }

        // http:// would let anyone on the path serve a different
        // repository; the digest would catch it, but there is no reason to
        // rely on that.
        if !self.git.starts_with("https://") {
            problems.push(format!("git URL `{}` must be https", self.git));
        }

        match self.digest.strip_prefix("sha256:") {
            Some(hex) if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) => {}
            _ => problems.push(format!(
                "digest `{}` is not `sha256:` followed by 64 hex characters",
                self.digest
            )),
        }

        if self.path.starts_with('/') || self.path.split('/').any(|p| p == "..") {
            problems.push(format!(
                "path `{}` must be relative to the repository root, with no `..`",
                self.path
            ));
        }

        problems
    }

    /// The index form of this version.
    fn to_version(&self) -> Version {
        Version {
            version: self.version.clone(),
            git: self.git.clone(),
            rev: self.rev.clone(),
            path: self.path.clone(),
            digest: self.digest.clone(),
            capabilities: Capabilities {
                network: self.network,
                exec: self.exec,
            },
        }
    }
}

/// Parse one submission file.
pub fn parse(raw: &str) -> Result<Submission, toml::de::Error> {
    toml::from_str(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"
        reference = "@khushal/rust/axum-service"
        summary = "An HTTP service built on axum."
        languages = ["rust"]
        tags = ["web"]

        [[versions]]
        version = "0.1.0"
        git = "https://github.com/khushal/cratelier-profiles"
        rev = "1111111111111111111111111111111111111111"
        path = "profiles/rust/axum-service/0.1.0"
        digest = "sha256:0000000000000000000000000000000000000000000000000000000000000000"

        [[versions]]
        version = "0.2.0"
        git = "https://github.com/khushal/cratelier-profiles"
        rev = "2222222222222222222222222222222222222222"
        path = "profiles/rust/axum-service/0.2.0"
        digest = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
        network = true
    "#;

    fn good() -> Submission {
        parse(GOOD).unwrap()
    }

    #[test]
    fn a_well_formed_submission_is_accepted() {
        assert!(good().check().is_empty());
    }

    #[test]
    fn an_unknown_field_is_a_typo_not_an_extension() {
        let raw = GOOD.replace("tags =", "tagz =");

        assert!(parse(&raw).is_err());
    }

    #[test]
    fn latest_is_by_version_order_not_file_order() {
        assert_eq!(good().latest().unwrap().version, "0.2.0");
        assert_eq!(good().to_entry().latest, "0.2.0");
    }

    #[test]
    fn the_entry_lists_versions_newest_first() {
        let entry = good().to_entry();

        let versions: Vec<&str> = entry.versions.iter().map(|v| v.version.as_str()).collect();
        assert_eq!(versions, ["0.2.0", "0.1.0"]);
    }

    #[test]
    fn capabilities_carry_through_to_the_index() {
        let entry = good().to_entry();

        assert!(entry.versions[0].capabilities.network);
        assert!(!entry.versions[1].capabilities.network);
    }

    #[test]
    fn a_reference_without_an_owner_is_refused() {
        // Otherwise a published profile could shadow a built-in one.
        let raw = GOOD.replace("@khushal/rust/axum-service", "rust/cli");

        let rejections = parse(&raw).unwrap().check();
        assert!(
            rejections.iter().any(|r| r.reason.contains("@owner/")),
            "{rejections:?}"
        );
    }

    #[test]
    fn a_reference_that_pins_a_version_is_refused() {
        let raw = GOOD.replace(
            "@khushal/rust/axum-service\"",
            "@khushal/rust/axum-service@0.1.0\"",
        );

        let rejections = parse(&raw).unwrap().check();
        assert!(rejections.iter().any(|r| r.reason.contains("must not pin")));
    }

    #[test]
    fn a_moveable_revision_is_refused() {
        for rev in ["main", "v1.0.0", "1111111"] {
            let raw = GOOD.replace("1111111111111111111111111111111111111111", rev);

            let rejections = parse(&raw).unwrap().check();
            assert!(
                rejections.iter().any(|r| r.reason.contains("40-character")),
                "{rev} should be refused"
            );
        }
    }

    #[test]
    fn a_non_https_repository_is_refused() {
        let raw = GOOD.replace("https://github.com/khushal", "http://github.com/khushal");

        let rejections = parse(&raw).unwrap().check();
        assert!(rejections.iter().any(|r| r.reason.contains("https")));
    }

    #[test]
    fn a_malformed_digest_is_refused() {
        for digest in ["sha256:short", "deadbeef", ""] {
            let raw = GOOD.replace(
                "sha256:0000000000000000000000000000000000000000000000000000000000000000",
                digest,
            );

            let rejections = parse(&raw).unwrap().check();
            assert!(
                rejections.iter().any(|r| r.reason.contains("digest")),
                "{digest:?} should be refused"
            );
        }
    }

    #[test]
    fn a_path_that_escapes_the_repository_is_refused() {
        for path in ["/etc", "../elsewhere", "profiles/../../x"] {
            let raw = GOOD.replace("profiles/rust/axum-service/0.1.0", path);

            let rejections = parse(&raw).unwrap().check();
            assert!(
                rejections.iter().any(|r| r.reason.contains("relative")),
                "{path} should be refused"
            );
        }
    }

    #[test]
    fn a_duplicate_version_is_refused() {
        let raw = GOOD.replace(r#"version = "0.2.0""#, r#"version = "0.1.0""#);

        let rejections = parse(&raw).unwrap().check();
        assert!(rejections.iter().any(|r| r.reason.contains("twice")));
    }

    #[test]
    fn a_submission_with_no_language_is_refused() {
        let raw = GOOD.replace(r#"languages = ["rust"]"#, "languages = []");

        let rejections = parse(&raw).unwrap().check();
        assert!(rejections.iter().any(|r| r.reason.contains("language")));
    }

    #[test]
    fn an_empty_summary_is_refused() {
        let raw = GOOD.replace("An HTTP service built on axum.", "  ");

        let rejections = parse(&raw).unwrap().check();
        assert!(rejections.iter().any(|r| r.reason.contains("summary")));
    }

    #[test]
    fn every_problem_is_reported_not_just_the_first() {
        let raw = GOOD
            .replace("https://github.com/khushal", "http://github.com/khushal")
            .replace("languages = [\"rust\"]", "languages = []");

        assert!(parse(&raw).unwrap().check().len() >= 2);
    }
}
