/// A profile's scripted generation logic and requested capabilities.
/// `network`/`exec` default to `false` — see `docs/adr/0001-scripted-profiles.md`.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ScriptSpec {
    /// Path to the script file, relative to the profile's directory.
    pub entrypoint: String,

    #[serde(default)]
    pub network: bool,

    #[serde(default)]
    pub exec: bool,
}
