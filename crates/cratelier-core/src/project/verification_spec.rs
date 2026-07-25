/// Declares which files a project generated from this profile must
/// contain to pass `cratelier verify`/`cratelier doctor`.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct VerificationSpec {
    /// Paths, relative to the generated project's root, that must exist.
    #[serde(default)]
    pub required_files: Vec<String>,
}
