/// Which of the files a profile generates the template keeps owning.
///
/// Generation writes everything once. After that the two kinds diverge:
///
/// - **Managed** — the template owns it. A CI workflow, a licence, a
///   `.gitignore`: things that should track the profile as it improves,
///   and that a project has no reason to hand-edit. `cratelier update`
///   overwrites these.
/// - **Seeded** — everything else. A `README.md`, a `src/main.rs`: written
///   once to give the project a starting point, and the project's from
///   then on. `update` never touches these.
///
/// Without the distinction, `diff-template` reports every legitimate edit
/// as drift forever, and `update` could not exist at all — it would either
/// clobber the project's own code or change nothing.
///
/// A profile that declares nothing owns nothing: `update` becomes a no-op
/// rather than a surprise.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct FilesSpec {
    /// Paths the template owns.
    ///
    /// An entry ending in `/` matches everything beneath it, so
    /// `.github/` covers workflows a profile adds later without every
    /// project having to re-declare them.
    #[serde(default)]
    pub managed: Vec<String>,
}

impl FilesSpec {
    /// Whether the template owns this path.
    pub fn owns(&self, path: &std::path::Path) -> bool {
        let path = path.to_string_lossy().replace('\\', "/");

        self.managed
            .iter()
            .any(|pattern| match pattern.strip_suffix('/') {
                Some(prefix) => path.starts_with(&format!("{prefix}/")),
                None => path == *pattern,
            })
    }

    /// Whether this profile claims ownership of anything at all.
    pub fn is_empty(&self) -> bool {
        self.managed.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn spec(managed: &[&str]) -> FilesSpec {
        FilesSpec {
            managed: managed.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn an_exact_entry_matches_only_that_path() {
        let spec = spec(&["LICENSE-MIT"]);

        assert!(spec.owns(Path::new("LICENSE-MIT")));
        assert!(!spec.owns(Path::new("LICENSE-APACHE")));
        assert!(!spec.owns(Path::new("docs/LICENSE-MIT")));
    }

    #[test]
    fn a_trailing_slash_claims_everything_beneath_it() {
        let spec = spec(&[".github/"]);

        assert!(spec.owns(Path::new(".github/workflows/ci.yml")));
        assert!(spec.owns(Path::new(".github/dependabot.yml")));
    }

    #[test]
    fn a_directory_entry_does_not_match_a_file_that_merely_starts_the_same() {
        let spec = spec(&["docs/"]);

        assert!(spec.owns(Path::new("docs/architecture.md")));
        assert!(
            !spec.owns(Path::new("docsy/thing.md")),
            "a prefix match must respect the path boundary"
        );
        assert!(!spec.owns(Path::new("docs")));
    }

    #[test]
    fn a_profile_that_declares_nothing_owns_nothing() {
        let spec = FilesSpec::default();

        assert!(spec.is_empty());
        assert!(!spec.owns(Path::new("LICENSE-MIT")));
    }
}
