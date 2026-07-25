/// Target ecosystem a profile generates a project for.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Rust,
}
