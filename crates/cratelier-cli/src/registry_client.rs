//! Getting the registry index onto this machine, and keeping it there.
//!
//! `cratelier-source::registry` decides what an index *means*; this decides
//! how to obtain one. Three sources, in order of preference: a local path
//! or `file://` URL (used by tests and private registries), the cache, and
//! — once Step 6 lands — the network.
//!
//! Every command that reads the index must keep working offline. A search
//! that fails because a CDN is slow is worse than one that reports slightly
//! stale results and says so.

use std::path::PathBuf;

use cratelier_source::registry::{self, Index};

use crate::error::{CliError, Result};

/// The environment variable that overrides where the registry lives.
///
/// Accepts an HTTPS base URL, a `file://` URL, or a plain path — a private
/// registry and a test fixture should not need different code paths.
pub const REGISTRY_ENV: &str = "CRATELIER_REGISTRY";

/// Where the index came from, so commands can say so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// Read from a local path or `file://` URL.
    Local(PathBuf),

    /// Read from the on-disk cache.
    Cache(PathBuf),
}

impl std::fmt::Display for Origin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Origin::Local(path) => write!(f, "{}", path.display()),
            Origin::Cache(path) => write!(f, "cache ({})", path.display()),
        }
    }
}

/// The registry base this invocation should use.
pub fn base() -> String {
    std::env::var(REGISTRY_ENV).unwrap_or_else(|_| registry::DEFAULT_REGISTRY.to_string())
}

/// Where the cached index is kept.
pub fn cache_path() -> PathBuf {
    let root = std::env::var("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .unwrap_or_else(|_| std::env::temp_dir());

    root.join("cratelier").join("index.json")
}

/// Load the registry index.
///
/// Network fetching is not implemented yet (Step 6), so a remote registry
/// resolves from the cache alone. That is deliberate: everything built on
/// top of the index can be finished and tested before any code reaches the
/// network.
pub fn load() -> Result<(Index, Origin)> {
    let base = base();

    if let Some(path) = local_path(&base) {
        let path = if path.is_dir() {
            path.join("v1").join("index.json")
        } else {
            path
        };

        let raw = match std::fs::read_to_string(&path) {
            Ok(raw) => raw,
            // A local base with no index is the same situation as an
            // unreachable remote one, and wants the same advice.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(CliError::RegistryUnavailable { base, cache: path });
            }
            Err(error) => return Err(CliError::Io { path, error }),
        };

        let index = registry::parse_index(&raw).map_err(CliError::Registry)?;
        return Ok((index, Origin::Local(path)));
    }

    let cached = cache_path();
    match std::fs::read_to_string(&cached) {
        Ok(raw) => {
            let index = registry::parse_index(&raw).map_err(CliError::Registry)?;
            Ok((index, Origin::Cache(cached)))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Err(CliError::RegistryUnavailable {
                base,
                cache: cached,
            })
        }
        Err(error) => Err(CliError::Io {
            path: cached,
            error,
        }),
    }
}

/// The filesystem path a registry base names, if it names one at all.
fn local_path(base: &str) -> Option<PathBuf> {
    if let Some(rest) = base.strip_prefix("file://") {
        return Some(PathBuf::from(rest));
    }

    if base.starts_with("http://") || base.starts_with("https://") {
        return None;
    }

    Some(PathBuf::from(base))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_url_names_a_local_path() {
        assert_eq!(
            local_path("file:///tmp/registry"),
            Some(PathBuf::from("/tmp/registry"))
        );
    }

    #[test]
    fn a_bare_path_is_treated_as_local() {
        assert_eq!(
            local_path("./fixtures/registry"),
            Some(PathBuf::from("./fixtures/registry"))
        );
    }

    #[test]
    fn an_http_base_is_not_local() {
        assert_eq!(local_path("https://cratelier.khushal.net"), None);
        assert_eq!(local_path("http://localhost:8080"), None);
    }

    #[test]
    fn the_cache_path_lives_under_a_cratelier_directory() {
        assert!(cache_path().ends_with("cratelier/index.json"));
    }
}
