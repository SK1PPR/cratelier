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
        Self { mem: HashMap::new() }
    }

    /// Contents previously written to `path`, if any.
    pub fn contents(&self, path: &Path) -> Option<&str> {
        self.mem.get(path).map(String::as_str)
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
pub struct FsSink;

impl OutputSink for FsSink {
    fn write(&mut self, path: &Path, contents: &str) -> Result<(), WriteError> {
        fs::write(path, contents)?;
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

    #[test]
    fn fs_sink_writes_real_file() {
        let path = std::env::temp_dir().join(format!(
            "cratelier-fs-sink-test-{}-{}.txt",
            std::process::id(),
            line!()
        ));
        let mut sink = FsSink;

        sink.write(&path, "hello from disk").unwrap();
        let read_back = fs::read_to_string(&path).unwrap();
        fs::remove_file(&path).unwrap();

        assert_eq!(read_back, "hello from disk");
    }

    #[test]
    fn fs_sink_reports_error_for_unwritable_path() {
        let path = Path::new("/no/such/directory/file.txt");
        let mut sink = FsSink;

        let err = sink.write(path, "won't land").unwrap_err();

        assert!(matches!(err, WriteError::Io(_)));
    }
}
