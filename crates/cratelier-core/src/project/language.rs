/// Target ecosystem a profile generates a project for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Rust,
}

impl Language {
    /// The name used in `profile.toml` and in profile references.
    pub fn as_str(&self) -> &'static str {
        match self {
            Language::Rust => "rust",
        }
    }
}

impl std::fmt::Display for Language {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}
