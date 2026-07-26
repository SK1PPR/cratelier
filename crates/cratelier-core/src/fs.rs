use std::{
    collections::HashMap,
    fs,
    path::{Component, Path, PathBuf},
};

/// Destination for files a profile's `generate()` hook writes. Nothing in
/// `cratelier-core` is allowed to touch `std::fs` directly outside [`FsSink`]
/// — every other write goes through this trait so tests can substitute
/// [`InMemorySink`].
pub trait OutputSink {
    /// Write `contents` to `path`, replacing any existing content there.
    fn write(&mut self, path: &Path, contents: &str) -> Result<(), WriteError>;
}

/// Failure to write a file through an [`OutputSink`].
#[derive(Debug)]
pub enum WriteError {
    Io(std::io::Error),

    /// The path would have written outside the generated project.
    Unsafe(UnsafePath),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::Io(e) => write!(f, "failed to write file: {e}"),
            WriteError::Unsafe(e) => write!(f, "{e}"),
        }
    }
}

impl From<UnsafePath> for WriteError {
    fn from(e: UnsafePath) -> Self {
        WriteError::Unsafe(e)
    }
}

/// A path a profile asked to write that does not stay inside the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsafePath {
    /// The path as the profile wrote it.
    pub path: String,

    /// Why it was refused.
    pub reason: &'static str,
}

impl std::fmt::Display for UnsafePath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "refusing to write `{}`: {} — a profile may only write inside the project it is generating",
            self.path, self.reason
        )
    }
}

impl std::error::Error for UnsafePath {}

/// Check that a path stays inside the generated project.
///
/// A profile script chooses these paths, and from Step 6 onward a profile
/// may come from someone else's repository. Without this, `write_file` is
/// arbitrary file write: `Path::join` *discards* the root when given an
/// absolute path, and `..` walks out of it. Neither is a capability the
/// trust gate asks about, because writing files is the one thing every
/// profile does.
///
/// The rule matches [`crate::project::FieldType::Path`]: relative, no
/// parent-directory components.
pub fn check_relative(path: &Path) -> Result<(), UnsafePath> {
    let reject = |reason: &'static str| UnsafePath {
        path: path.display().to_string(),
        reason,
    };

    if path.as_os_str().is_empty() {
        return Err(reject("the path is empty"));
    }

    if path.is_absolute() || path.has_root() {
        return Err(reject("it is an absolute path"));
    }

    for component in path.components() {
        match component {
            Component::ParentDir => return Err(reject("it contains a `..` segment")),
            // A drive letter or UNC share on Windows; `is_absolute` does not
            // catch a bare `C:` prefix.
            Component::Prefix(_) => return Err(reject("it names a filesystem root")),
            Component::RootDir => return Err(reject("it is an absolute path")),
            Component::CurDir | Component::Normal(_) => {}
        }
    }

    Ok(())
}

impl std::error::Error for WriteError {}

impl From<std::io::Error> for WriteError {
    fn from(e: std::io::Error) -> Self {
        WriteError::Io(e)
    }
}

/// In-memory [`OutputSink`] for tests — never touches a real filesystem.
pub struct InMemorySink {
    mem: HashMap<PathBuf, String>,
}

impl InMemorySink {
    pub fn new() -> Self {
        Self {
            mem: HashMap::new(),
        }
    }

    /// Contents previously written to `path`, if any.
    pub fn contents(&self, path: &Path) -> Option<&str> {
        self.mem.get(path).map(String::as_str)
    }

    /// Every path written, with its contents, in path order.
    ///
    /// Sorted rather than in write order so callers that report on the set
    /// — verification, drift — produce stable output.
    pub fn iter(&self) -> impl Iterator<Item = (&Path, &str)> {
        let mut entries: Vec<(&Path, &str)> = self
            .mem
            .iter()
            .map(|(path, contents)| (path.as_path(), contents.as_str()))
            .collect();
        entries.sort_by(|a, b| a.0.cmp(b.0));
        entries.into_iter()
    }

    /// How many files were written.
    pub fn len(&self) -> usize {
        self.mem.len()
    }

    /// Whether nothing was written.
    pub fn is_empty(&self) -> bool {
        self.mem.is_empty()
    }
}

impl Default for InMemorySink {
    fn default() -> Self {
        Self::new()
    }
}

impl OutputSink for InMemorySink {
    fn write(&mut self, path: &Path, contents: &str) -> Result<(), WriteError> {
        self.mem.insert(PathBuf::from(path), String::from(contents));
        Ok(())
    }
}

/// Real-filesystem [`OutputSink`], used by the CLI.
///
/// Writes are rooted at [`FsSink::root`], and missing parent directories are
/// created on the way — a profile script emits `crates/foo/src/main.rs`
/// without having to declare the directories first.
pub struct FsSink {
    root: PathBuf,
}

impl FsSink {
    /// A sink that writes every path relative to `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The directory every write is resolved against.
    pub fn root(&self) -> &Path {
        &self.root
    }
}

impl OutputSink for FsSink {
    fn write(&mut self, path: &Path, contents: &str) -> Result<(), WriteError> {
        // The engine rejects these too. Checking again here means a caller
        // that bypasses the engine still cannot escape the root — defence
        // in depth, not redundancy.
        check_relative(path)?;

        let target = self.root.join(path);

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }

        fs::write(target, contents)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_sink_stores_written_files() {
        let mut sink = InMemorySink::new();

        sink.write(Path::new("a.txt"), "hello").unwrap();
        sink.write(Path::new("dir/b.txt"), "world").unwrap();

        assert_eq!(sink.contents(Path::new("a.txt")), Some("hello"));
        assert_eq!(sink.contents(Path::new("dir/b.txt")), Some("world"));
    }

    #[test]
    fn in_memory_sink_overwrites_existing_path() {
        let mut sink = InMemorySink::new();

        sink.write(Path::new("a.txt"), "first").unwrap();
        sink.write(Path::new("a.txt"), "second").unwrap();

        assert_eq!(sink.contents(Path::new("a.txt")), Some("second"));
    }

    #[test]
    fn in_memory_sink_missing_path_returns_none() {
        let sink = InMemorySink::new();

        assert_eq!(sink.contents(Path::new("missing.txt")), None);
    }

    /// A unique, empty directory under the system temp dir.
    pub(super) fn temp_root(tag: u32) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "cratelier-fs-sink-test-{}-{tag}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        root
    }

    #[test]
    fn fs_sink_writes_real_file() {
        let root = temp_root(line!());
        let mut sink = FsSink::new(&root);

        sink.write(Path::new("hello.txt"), "hello from disk")
            .unwrap();
        let read_back = fs::read_to_string(root.join("hello.txt")).unwrap();
        fs::remove_dir_all(&root).unwrap();

        assert_eq!(read_back, "hello from disk");
    }

    #[test]
    fn fs_sink_creates_missing_parent_directories() {
        let root = temp_root(line!());
        let mut sink = FsSink::new(&root);

        sink.write(Path::new("crates/demo/src/main.rs"), "fn main() {}")
            .unwrap();
        let read_back = fs::read_to_string(root.join("crates/demo/src/main.rs")).unwrap();
        fs::remove_dir_all(&root).unwrap();

        assert_eq!(read_back, "fn main() {}");
    }

    #[test]
    fn fs_sink_reports_error_for_unwritable_path() {
        let mut sink = FsSink::new("/no/such/directory");

        let err = sink.write(Path::new("file.txt"), "won't land").unwrap_err();

        assert!(matches!(err, WriteError::Io(_)));
    }
}

#[cfg(test)]
mod containment_tests {
    use super::{tests::temp_root, *};

    #[test]
    fn ordinary_project_paths_are_allowed() {
        for path in [
            "README.md",
            "crates/my-thing/src/main.rs",
            ".github/workflows/ci.yml",
            "./docs/architecture.md",
            "a..b/c",
            "..hidden",
        ] {
            check_relative(Path::new(path))
                .unwrap_or_else(|e| panic!("{path} should be allowed: {e}"));
        }
    }

    #[test]
    fn a_parent_directory_segment_is_refused_anywhere_in_the_path() {
        for path in ["../escape", "a/../../escape", "docs/../../../etc/passwd"] {
            let error = check_relative(Path::new(path)).unwrap_err();
            assert!(error.reason.contains(".."), "{path}: {}", error.reason);
        }
    }

    #[test]
    fn an_absolute_path_is_refused() {
        // The dangerous one: `Path::join` discards the root entirely when
        // given an absolute path, so this would not even be an escape from
        // the project — it would ignore it.
        for path in ["/etc/cron.d/x", "/tmp/x"] {
            let error = check_relative(Path::new(path)).unwrap_err();
            assert!(error.reason.contains("absolute"), "{path}");
        }
    }

    #[test]
    fn an_empty_path_is_refused() {
        assert!(check_relative(Path::new("")).is_err());
    }

    #[test]
    fn the_refusal_names_the_path_that_caused_it() {
        let error = check_relative(Path::new("../escape")).unwrap_err();
        let message = error.to_string();

        assert!(message.contains("../escape"), "{message}");
        assert!(message.contains("inside the project"), "{message}");
    }

    #[test]
    fn the_sink_refuses_an_escaping_path_even_without_the_engine() {
        // Defence in depth: a caller that bypasses the engine's guard still
        // cannot write outside the root.
        let root = temp_root(line!());
        let mut sink = FsSink::new(&root);

        let error = sink
            .write(Path::new("../escaped.txt"), "should not land")
            .unwrap_err();

        assert!(matches!(error, WriteError::Unsafe(_)));
        assert!(!root.parent().unwrap().join("escaped.txt").exists());
    }

    #[test]
    fn the_sink_refuses_an_absolute_path() {
        let root = temp_root(line!());
        let mut sink = FsSink::new(&root);
        let target = std::env::temp_dir().join(format!(
            "cratelier-escape-{}-{}.txt",
            std::process::id(),
            line!()
        ));

        let error = sink.write(&target, "should not land").unwrap_err();

        assert!(matches!(error, WriteError::Unsafe(_)));
        assert!(!target.exists(), "an absolute path escaped the sink root");
    }
}
