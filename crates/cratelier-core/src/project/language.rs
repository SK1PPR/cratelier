/// Target ecosystem a profile generates a project for. Matched against
/// `profile.toml`'s `language` field as a lowercase string, e.g.
/// `language = "rust"`.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Rust,
}