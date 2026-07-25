use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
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
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::Io(e) => write!(f, "failed to write file: {e}"),
        }
    }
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
    fn temp_root(tag: u32) -> PathBuf {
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
