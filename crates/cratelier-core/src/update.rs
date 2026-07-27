//! Bringing a generated project back in line with its template.
//!
//! `diff-template` says what differs; this says what to do about it, and
//! the answer depends on who owns each file — see
//! [`crate::project::FilesSpec`]. Managed files track the template; seeded
//! files are the project's.
//!
//! Nothing here touches a filesystem. It plans; the caller applies.

use std::path::{Path, PathBuf};

use crate::fs::InMemorySink;

/// One decision about one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// The template owns it and the project does not have it — write it.
    Add(PathBuf),

    /// The template owns it and the project's copy differs — overwrite.
    Update(PathBuf),

    /// The project's copy differs, but the file is the project's own.
    /// Reported, never touched.
    Kept(PathBuf),

    /// The project's own file is gone. Not restored: deleting a seeded
    /// file is a thing a project is allowed to do, and putting it back
    /// would undo a deliberate decision.
    Absent(PathBuf),
}

impl Change {
    /// The path this concerns.
    pub fn path(&self) -> &Path {
        match self {
            Change::Add(p) | Change::Update(p) | Change::Kept(p) | Change::Absent(p) => p,
        }
    }

    /// Whether applying this plan would write this file.
    pub fn writes(&self) -> bool {
        matches!(self, Change::Add(_) | Change::Update(_))
    }
}

impl std::fmt::Display for Change {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (label, path) = match self {
            Change::Add(p) => ("add", p),
            Change::Update(p) => ("update", p),
            Change::Kept(p) => ("kept (yours)", p),
            Change::Absent(p) => ("absent (yours)", p),
        };

        write!(f, "{label:<14} {}", path.display())
    }
}

/// What an update would do, in path order.
///
/// `expected` is a fresh generation from the project's recorded profile and
/// variables. `read` returns the project's current contents for a path, and
/// `owns` answers whether the template owns it.
///
/// Files that already match are not in the plan at all — an update that
/// lists every unchanged file buries the ones that matter.
pub fn plan(
    expected: &InMemorySink,
    mut read: impl FnMut(&Path) -> Option<String>,
    owns: impl Fn(&Path) -> bool,
) -> Vec<Change> {
    let mut changes: Vec<Change> = expected
        .iter()
        .filter_map(|(path, generated)| {
            let owned = owns(path);

            match read(path) {
                None if owned => Some(Change::Add(path.to_path_buf())),
                None => Some(Change::Absent(path.to_path_buf())),
                Some(actual) if actual == generated => None,
                Some(_) if owned => Some(Change::Update(path.to_path_buf())),
                Some(_) => Some(Change::Kept(path.to_path_buf())),
            }
        })
        .collect();

    changes.sort_by(|a, b| a.path().cmp(b.path()));
    changes
}

/// The files a plan would write, with the contents to write.
///
/// Pairs with [`plan`] so a caller applies exactly what it showed the user
/// — recomputing the decision at write time is how a dry run and a real
/// run drift apart.
pub fn writes<'a>(
    plan: &'a [Change],
    expected: &'a InMemorySink,
) -> impl Iterator<Item = (&'a Path, &'a str)> {
    plan.iter()
        .filter(|change| change.writes())
        .filter_map(|change| {
            expected
                .contents(change.path())
                .map(|contents| (change.path(), contents))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::OutputSink;

    /// A template that writes a managed workflow and a seeded readme.
    fn generated() -> InMemorySink {
        let mut sink = InMemorySink::new();
        sink.write(Path::new(".github/workflows/ci.yml"), "workflow v2")
            .unwrap();
        sink.write(Path::new("README.md"), "generated readme")
            .unwrap();
        sink.write(Path::new("LICENSE-MIT"), "licence").unwrap();
        sink
    }

    fn owns(path: &Path) -> bool {
        let path = path.to_string_lossy();
        path.starts_with(".github/") || path == "LICENSE-MIT"
    }

    #[test]
    fn a_project_that_matches_its_template_has_an_empty_plan() {
        let expected = generated();

        let plan = plan(
            &expected,
            |p| expected.contents(p).map(str::to_string),
            owns,
        );

        assert!(plan.is_empty());
    }

    #[test]
    fn a_managed_file_that_differs_is_updated() {
        let expected = generated();

        let plan = plan(
            &expected,
            |p| match p.to_str() {
                Some(".github/workflows/ci.yml") => Some("workflow v1".to_string()),
                other => expected.contents(Path::new(other?)).map(str::to_string),
            },
            owns,
        );

        assert_eq!(
            plan,
            vec![Change::Update(PathBuf::from(".github/workflows/ci.yml"))]
        );
    }

    #[test]
    fn a_seeded_file_that_differs_is_kept() {
        // The whole point: an edited README is not drift to be corrected.
        let expected = generated();

        let plan = plan(
            &expected,
            |p| match p.to_str() {
                Some("README.md") => Some("my own readme".to_string()),
                other => expected.contents(Path::new(other?)).map(str::to_string),
            },
            owns,
        );

        assert_eq!(plan, vec![Change::Kept(PathBuf::from("README.md"))]);
        assert!(!plan[0].writes());
    }

    #[test]
    fn a_managed_file_the_project_lacks_is_added() {
        // How a profile ships a new workflow to projects generated before
        // it existed.
        let expected = generated();

        let plan = plan(
            &expected,
            |p| match p.to_str() {
                Some(".github/workflows/ci.yml") => None,
                other => expected.contents(Path::new(other?)).map(str::to_string),
            },
            owns,
        );

        assert_eq!(
            plan,
            vec![Change::Add(PathBuf::from(".github/workflows/ci.yml"))]
        );
        assert!(plan[0].writes());
    }

    #[test]
    fn a_seeded_file_the_project_deleted_is_not_restored() {
        // Deleting a seeded file is a decision a project is allowed to
        // make; putting it back would undo it silently.
        let expected = generated();

        let plan = plan(
            &expected,
            |p| match p.to_str() {
                Some("README.md") => None,
                other => expected.contents(Path::new(other?)).map(str::to_string),
            },
            owns,
        );

        assert_eq!(plan, vec![Change::Absent(PathBuf::from("README.md"))]);
        assert!(!plan[0].writes());
    }

    #[test]
    fn a_profile_that_owns_nothing_plans_no_writes() {
        let expected = generated();

        let plan = plan(
            &expected,
            |_| Some("everything differs".to_string()),
            |_| false,
        );

        assert_eq!(plan.len(), 3);
        assert!(plan.iter().all(|change| !change.writes()));
    }

    #[test]
    fn the_plan_is_ordered_by_path_so_output_is_stable() {
        let expected = generated();

        let plan = plan(&expected, |_| None, owns);

        let paths: Vec<String> = plan
            .iter()
            .map(|c| c.path().display().to_string())
            .collect();
        let mut sorted = paths.clone();
        sorted.sort();

        assert_eq!(paths, sorted);
    }

    #[test]
    fn writes_yields_exactly_what_the_plan_promised() {
        let expected = generated();
        let plan = plan(&expected, |_| None, owns);

        let written: Vec<(String, &str)> = writes(&plan, &expected)
            .map(|(path, contents)| (path.display().to_string(), contents))
            .collect();

        // The two managed files, and not the seeded one.
        assert_eq!(
            written,
            vec![
                (".github/workflows/ci.yml".to_string(), "workflow v2"),
                ("LICENSE-MIT".to_string(), "licence"),
            ]
        );
    }
}
