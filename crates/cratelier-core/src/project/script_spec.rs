/// Declares that a profile has scripted generation logic, and which
/// capabilities that script is allowed to use. Both capability flags
/// default to `false` — a script gets no filesystem-outside-the-sink,
/// network, or process access unless explicitly opted into here, and even
/// then only if the host actually registers the corresponding function
/// when it sees the flag set (see `docs/adr/0001-scripted-profiles.md`).
#[derive(Debug, serde::Deserialize)]
pub struct ScriptSpec {
    /// Path to the script file, relative to the profile's own directory.
    pub entrypoint: String,

    /// Whether this profile's script may be granted network access.
    #[serde(default)]
    pub network: bool,

    /// Whether this profile's script may be granted process-execution
    /// access.
    #[serde(default)]
    pub exec: bool,
}