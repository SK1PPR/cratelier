//! `.gitignore` contents per ecosystem.
//!
//! Every entry here is something a build tool or an editor creates without
//! being asked. Anything a project chooses to create belongs in that
//! project's own `.gitignore`, not in a template.

/// Entries no ecosystem escapes: editors, operating systems, and the
/// environment files people leak credentials through.
const COMMON: &str = "\
# Editor and OS noise
.DS_Store
Thumbs.db
*.swp
*~
.idea/
.vscode/

# Local environment — never commit these
.env
.env.local
";

/// The ecosystems [`gitignore`] knows, for error messages and for tests
/// that assert every one of them produces something.
pub const KNOWN_GITIGNORES: &[&str] = &["rust", "python", "node", "go", "generic"];

/// The `.gitignore` for an ecosystem, including the common entries.
///
/// Unknown ecosystems are an error rather than a silent fallback: a project
/// that quietly ships without ignoring its build directory is a mistake
/// nobody notices until it is committed.
pub fn gitignore(language: &str) -> Result<String, UnknownEcosystem> {
    let specific = match language {
        "rust" => {
            "\
# Build artifacts
/target
**/*.rs.bk

# Coverage and profiling output
*.profraw
/lcov.info
"
        }
        "python" => {
            "\
# Byte-compiled and cached
__pycache__/
*.py[cod]
*$py.class

# Distribution and build artifacts
build/
dist/
*.egg-info/
.eggs/

# Virtual environments
.venv/
venv/

# Tooling caches
.pytest_cache/
.ruff_cache/
.mypy_cache/
.coverage
htmlcov/
"
        }
        "node" => {
            "\
# Dependencies and build output
node_modules/
dist/
build/
*.tsbuildinfo

# Logs
npm-debug.log*
yarn-error.log*
pnpm-debug.log*

# Tooling caches
.cache/
coverage/
"
        }
        "go" => {
            "\
# Binaries and build output
/bin
/dist
*.exe
*.test

# Coverage output
*.out
"
        }
        "generic" => "",
        _ => {
            return Err(UnknownEcosystem {
                language: language.to_string(),
            });
        }
    };

    if specific.is_empty() {
        Ok(COMMON.to_string())
    } else {
        Ok(format!("{specific}\n{COMMON}"))
    }
}

/// A `.gitignore` was asked for in terms of an ecosystem that has none.
#[derive(Debug, PartialEq, Eq)]
pub struct UnknownEcosystem {
    /// What was asked for.
    pub language: String,
}

impl std::fmt::Display for UnknownEcosystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "no built-in .gitignore for `{}` (known: {}) — write one with write_file instead",
            self.language,
            KNOWN_GITIGNORES.join(", ")
        )
    }
}

impl std::error::Error for UnknownEcosystem {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_ecosystem_produces_the_common_entries() {
        for language in KNOWN_GITIGNORES {
            let text = gitignore(language).unwrap_or_else(|e| panic!("{language}: {e}"));

            assert!(text.contains(".DS_Store"), "{language} lacks OS entries");
            assert!(text.contains(".env"), "{language} lacks env entries");
            assert!(text.ends_with('\n'));
        }
    }

    #[test]
    fn each_ecosystem_ignores_its_own_build_output() {
        for (language, expected) in [
            ("rust", "/target"),
            ("python", "__pycache__/"),
            ("node", "node_modules/"),
            ("go", "*.test"),
        ] {
            assert!(
                gitignore(language).unwrap().contains(expected),
                "{language} should ignore {expected}"
            );
        }
    }

    #[test]
    fn generic_is_the_common_entries_and_nothing_else() {
        let text = gitignore("generic").unwrap();

        assert!(!text.contains("/target"));
        assert!(text.contains(".DS_Store"));
    }

    #[test]
    fn an_unknown_ecosystem_fails_and_says_what_is_known() {
        let error = gitignore("klingon").unwrap_err().to_string();

        assert!(error.contains("klingon"));
        assert!(error.contains("rust"), "should list what is known: {error}");
        assert!(
            error.contains("write_file"),
            "should say what to do instead"
        );
    }
}
