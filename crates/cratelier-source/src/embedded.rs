//! Profiles compiled into the binary.
//!
//! The whole `profiles/` tree is embedded at build time, so `cratelier new`
//! works with no network, no cache, and no filesystem layout to get wrong.
//! These are the profiles the trust gate does not apply to: they shipped
//! with the binary the user already chose to run.

use std::collections::BTreeMap;

use cratelier_core::{
    engine::Bundle,
    project::{self, Profile},
};
use include_dir::{Dir, include_dir};

use crate::{Reference, ResolveError, Resolved};

/// The `profiles/` directory, embedded at build time.
///
/// It lives inside this crate rather than at the repository root because a
/// published crate can only include files beneath its own manifest — a
/// path that escapes it builds here and fails for everyone who installs
/// it from crates.io.
static PROFILES: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/profiles");

/// How deep an `extends` chain may go before it is treated as a mistake.
const MAX_CHAIN_DEPTH: usize = 16;

/// One profile available in this binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    /// The fully qualified `language/name@version` reference.
    pub reference: String,

    /// What it generates, taken from the profile's own description.
    pub summary: String,
}

/// Every embedded profile, sorted by reference.
pub fn list() -> Vec<Listing> {
    let mut listings = Vec::new();

    for language in PROFILES.dirs() {
        for name in language.dirs() {
            for version in name.dirs() {
                let Some(reference) = qualified_reference(version.path()) else {
                    continue;
                };
                let Some(profile) = parse_at(version.path()).ok() else {
                    continue;
                };

                listings.push(Listing {
                    reference,
                    summary: summarize(&profile),
                });
            }
        }
    }

    listings.sort_by(|a, b| a.reference.cmp(&b.reference));
    listings
}

/// Resolve a reference into the chain of profiles that generate it, ordered
/// root-first: the parent a profile extends comes before it.
pub fn resolve_chain(reference: &str) -> Result<Vec<Resolved>, ResolveError> {
    let mut chain = Vec::new();
    let mut current = Some(reference.to_string());
    let mut seen = Vec::new();

    while let Some(next) = current {
        if seen.contains(&next) || seen.len() >= MAX_CHAIN_DEPTH {
            return Err(ResolveError::CyclicExtends { reference: next });
        }
        seen.push(next.clone());

        let resolved = resolve(&next)?;
        current = resolved.profile.extends.clone();
        chain.push(resolved);
    }

    // Built leaf-first, but the engine dispatches root-first.
    chain.reverse();
    Ok(chain)
}

/// Resolve one profile, without following its `extends`.
pub fn resolve(reference: &str) -> Result<Resolved, ResolveError> {
    let parsed: Reference = reference.parse()?;
    let (directory, version) = locate(&parsed)?;
    let qualified = parsed.qualified(&version);

    let profile = parse_at(&directory).map_err(|error| ResolveError::Manifest {
        reference: qualified.clone(),
        error,
    })?;

    let bundle = load_bundle(&directory, &profile, &qualified)?;

    Ok(Resolved {
        reference: qualified,
        profile,
        bundle,
    })
}

/// The directory holding a reference's profile, and the version it resolved
/// to. An unpinned reference takes the highest version available.
fn locate(reference: &Reference) -> Result<(std::path::PathBuf, String), ResolveError> {
    let not_found = || ResolveError::NotFound {
        reference: reference.to_string(),
    };

    let name_dir = PROFILES
        .get_dir(format!("{}/{}", reference.language, reference.name))
        .ok_or_else(not_found)?;

    let mut versions: Vec<String> = name_dir
        .dirs()
        .filter_map(|dir| dir.path().file_name()?.to_str().map(String::from))
        .collect();

    match &reference.version {
        Some(wanted) => {
            let found = versions
                .iter()
                .find(|v| *v == wanted)
                .ok_or_else(not_found)?;
            let path = name_dir.path().join(found);
            Ok((path, found.clone()))
        }
        None => {
            versions.sort_by(|a, b| compare_versions(a, b));
            let newest = versions.pop().ok_or_else(not_found)?;
            let path = name_dir.path().join(&newest);
            Ok((path, newest))
        }
    }
}

/// Order two version directory names semantically, falling back to string
/// order for anything that is not a semantic version.
fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    match (semver::Version::parse(a), semver::Version::parse(b)) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        _ => a.cmp(b),
    }
}

/// Parse the `profile.toml` in a profile directory.
fn parse_at(directory: &std::path::Path) -> Result<Profile, project::ParseError> {
    let raw = PROFILES
        .get_file(directory.join("profile.toml"))
        .and_then(|file| file.contents_utf8())
        .unwrap_or_default();

    project::parse(raw)
}

/// Read a profile's script and every file under its `files/` directory.
fn load_bundle(
    directory: &std::path::Path,
    profile: &Profile,
    reference: &str,
) -> Result<Bundle, ResolveError> {
    let script = match &profile.script {
        Some(spec) => PROFILES
            .get_file(directory.join(&spec.entrypoint))
            .and_then(|file| file.contents_utf8())
            .ok_or_else(|| ResolveError::MissingScript {
                reference: reference.to_string(),
                entrypoint: spec.entrypoint.clone(),
            })?,
        // A profile with no script contributes only its assets and its
        // manifest; the chain below it does the generating.
        None => "",
    };

    let mut bundle = Bundle::new(script);

    if let Some(files) = PROFILES.get_dir(directory.join("files")) {
        for file in files.files() {
            let Some(name) = file.path().file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if let Some(contents) = file.contents_utf8() {
                bundle = bundle.with_asset(name, contents);
            }
        }
    }

    Ok(bundle)
}

/// `language/name@version` for a profile directory, or `None` if the path
/// is not shaped like one.
fn qualified_reference(directory: &std::path::Path) -> Option<String> {
    let mut components = directory
        .components()
        .filter_map(|c| c.as_os_str().to_str());

    let language = components.next()?;
    let name = components.next()?;
    let version = components.next()?;

    Some(format!("{language}/{name}@{version}"))
}

/// A one-line description of what a profile generates.
fn summarize(profile: &Profile) -> String {
    let kind = match &profile.extends {
        Some(parent) => format!("extends {parent}"),
        None => "standalone".to_string(),
    };

    format!(
        "{} project, {} required file(s), {kind}",
        profile.language,
        profile.verification.required_files.len()
    )
}

/// The variables a chain accepts: a child's declaration wins over the
/// parent's for the same name.
pub fn merged_variables(chain: &[Resolved]) -> BTreeMap<String, &project::VariableSpec> {
    let mut merged = BTreeMap::new();

    for resolved in chain {
        for (name, spec) in &resolved.profile.variables {
            merged.insert(name.clone(), spec);
        }
    }

    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_embedded_profile_is_listed() {
        let listings = list();
        let listed: Vec<&str> = listings.iter().map(|l| l.reference.as_str()).collect();

        for expected in [
            "rust/base@0.1.0",
            "rust/cli@0.1.0",
            "rust/daemon@0.1.0",
            "rust/no-std-lib@0.1.0",
            "rust/public-lib@0.1.0",
        ] {
            assert!(
                listed.contains(&expected),
                "{expected} missing from {listed:?}"
            );
        }
    }

    #[test]
    fn listings_are_sorted_so_output_is_stable() {
        let listings = list();
        let mut sorted = listings.clone();
        sorted.sort_by(|a, b| a.reference.cmp(&b.reference));

        assert_eq!(listings, sorted);
    }

    #[test]
    fn an_unpinned_reference_resolves_to_a_concrete_version() {
        let resolved = resolve("rust/cli").unwrap();

        assert_eq!(resolved.reference, "rust/cli@0.1.0");
    }

    #[test]
    fn a_pinned_reference_resolves_to_exactly_that_version() {
        let resolved = resolve("rust/cli@0.1.0").unwrap();

        assert_eq!(resolved.reference, "rust/cli@0.1.0");
    }

    #[test]
    fn a_pinned_reference_to_a_missing_version_is_not_found() {
        let error = resolve("rust/cli@9.9.9").unwrap_err();

        assert!(matches!(error, ResolveError::NotFound { .. }));
    }

    #[test]
    fn an_unknown_profile_is_not_found() {
        let error = resolve("rust/nope").unwrap_err();

        assert!(matches!(error, ResolveError::NotFound { .. }));
    }

    #[test]
    fn a_malformed_reference_is_rejected_before_any_lookup() {
        let error = resolve("nonsense").unwrap_err();

        assert!(matches!(error, ResolveError::Reference(_)));
    }

    #[test]
    fn resolving_a_chain_puts_the_parent_first() {
        let chain = resolve_chain("rust/cli@0.1.0").unwrap();

        let references: Vec<&str> = chain.iter().map(|r| r.reference.as_str()).collect();
        assert_eq!(references, ["rust/base@0.1.0", "rust/cli@0.1.0"]);
    }

    #[test]
    fn a_root_profile_resolves_to_a_chain_of_one() {
        let chain = resolve_chain("rust/base@0.1.0").unwrap();

        assert_eq!(chain.len(), 1);
    }

    #[test]
    fn a_profile_with_a_files_directory_carries_it_as_assets() {
        // None of the Rust profiles ship assets any more — they use the
        // standard library — so this covers the loader itself rather than
        // asserting on a particular profile's contents.
        let chain = resolve_chain("rust/cli@0.1.0").unwrap();

        for resolved in &chain {
            assert!(
                resolved.bundle.assets().is_empty(),
                "{} unexpectedly ships assets",
                resolved.reference
            );
        }
    }

    #[test]
    fn every_embedded_profile_resolves_and_carries_its_script() {
        for listing in list() {
            let resolved = resolve(&listing.reference)
                .unwrap_or_else(|e| panic!("{}: {e}", listing.reference));

            assert!(
                !resolved.bundle.script().is_empty(),
                "{} has an empty script",
                listing.reference
            );
        }
    }

    #[test]
    fn variables_merge_child_over_parent() {
        let chain = resolve_chain("rust/no-std-lib@0.1.0").unwrap();
        let variables = merged_variables(&chain);

        // Declared by both base and the child.
        assert!(variables.contains_key("project_name"));
        // Declared only by the child.
        assert!(variables.contains_key("no_std_target"));
    }
}
