//! Reading a profile directory off disk.
//!
//! The counterpart to `project_dir`: that one reads generated projects,
//! this one reads the profiles that generate them. Both exist so the
//! commands stay about arguments and output, and so every filesystem
//! access the CLI makes is in a file whose name says so.

use std::path::Path;

use cratelier_core::{engine::Bundle, package::ProfileFiles, project::Profile};

use crate::error::{CliError, Result};

/// Files that are part of a profile regardless of what it is called.
const MANIFEST: &str = "profile.toml";

/// Read a profile directory: its manifest, its script, and everything under
/// `files/`.
///
/// Paths in the result are relative to the profile directory and use `/`
/// on every platform, since they feed the content digest — a profile must
/// not hash differently because it was packaged on Windows.
pub fn read(root: &Path) -> Result<ProfileFiles> {
    let mut files = ProfileFiles::new();

    collect(root, root, &mut files)?;

    if !files.contains_key(MANIFEST) {
        return Err(CliError::NotAProfileDirectory(root.to_path_buf()));
    }

    Ok(files)
}

/// Recursively read `directory`, keying entries by their path relative to
/// `root`.
fn collect(root: &Path, directory: &Path, files: &mut ProfileFiles) -> Result {
    let entries = std::fs::read_dir(directory).map_err(|error| CliError::Io {
        path: directory.to_path_buf(),
        error,
    })?;

    for entry in entries {
        let entry = entry.map_err(|error| CliError::Io {
            path: directory.to_path_buf(),
            error,
        })?;
        let path = entry.path();

        if path.is_dir() {
            collect(root, &path, files)?;
            continue;
        }

        // A profile is text: scripts, TOML, licences, templates. Anything
        // that is not valid UTF-8 is not something the engine could use, so
        // skipping it keeps the digest over exactly what runs.
        let Ok(contents) = std::fs::read_to_string(&path) else {
            continue;
        };

        let relative = path.strip_prefix(root).unwrap_or(&path);
        let key = relative
            .components()
            .filter_map(|c| c.as_os_str().to_str())
            .collect::<Vec<_>>()
            .join("/");

        files.insert(key, contents);
    }

    Ok(())
}

/// Assemble the engine bundle for a profile read off disk.
pub fn bundle(profile: &Profile, files: &ProfileFiles, root: &Path) -> Result<Bundle> {
    let script =
        match &profile.script {
            Some(spec) => files.get(&spec.entrypoint).cloned().ok_or_else(|| {
                CliError::MissingProfileScript {
                    path: root.to_path_buf(),
                    entrypoint: spec.entrypoint.clone(),
                }
            })?,
            None => String::new(),
        };

    let mut bundle = Bundle::new(script);
    for (path, contents) in files {
        if let Some(name) = path.strip_prefix("files/") {
            bundle = bundle.with_asset(name, contents.clone());
        }
    }

    Ok(bundle)
}
