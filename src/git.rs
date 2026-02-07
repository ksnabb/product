use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;

use color_eyre::eyre::WrapErr;
use git2::Repository;

/// Represents one entry (file or directory) in the repository root,
/// along with the last commit that modified it.
#[derive(Debug)]
pub struct RepoEntry {
    pub name: String,
    pub is_dir: bool,
    pub last_commit_message: String,
    pub last_commit_date: i64,
}

/// Lists entries at the repository root. Thin wrapper around `get_repo_entries_at`.
pub fn get_repo_entries(path: &Path) -> color_eyre::Result<Vec<RepoEntry>> {
    get_repo_entries_at(path, Path::new(""))
}

/// Lists entries at a subdirectory within the repository.
/// `subdir` is relative to the repo root — use an empty path for the root.
pub fn get_repo_entries_at(path: &Path, subdir: &Path) -> color_eyre::Result<Vec<RepoEntry>> {
    let repo = Repository::discover(path)
        .wrap_err_with(|| format!("failed to open git repository at {}", path.display()))?;

    let head = repo.head().wrap_err("failed to read HEAD")?;
    let head_commit = head.peel_to_commit().wrap_err("HEAD does not point to a commit")?;
    let root_tree = head_commit.tree()?;

    let tree = if subdir.as_os_str().is_empty() {
        root_tree
    } else {
        let entry = root_tree.get_path(subdir)?;
        entry.to_object(&repo)?.peel_to_tree()?
    };

    // Collect entry names and types from the tree
    let mut entry_names: Vec<(String, bool)> = tree
        .iter()
        .map(|entry| {
            let name = entry.name().unwrap_or("<invalid utf-8>").to_string();
            let is_dir = entry.kind() == Some(git2::ObjectType::Tree);
            (name, is_dir)
        })
        .collect();

    // Sort: directories first, then case-insensitive alphabetical
    entry_names.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });

    // Find the last commit that modified each entry
    let last_commits = find_last_commits(&repo, &entry_names, subdir)?;

    // Build the final list
    let entries = entry_names
        .into_iter()
        .map(|(name, is_dir)| {
            let (message, date) = last_commits
                .get(&name)
                .cloned()
                .unwrap_or_else(|| ("(unknown)".to_string(), 0));

            RepoEntry {
                name,
                is_dir,
                last_commit_message: message,
                last_commit_date: date,
            }
        })
        .collect();

    Ok(entries)
}

/// Walks the commit history from HEAD and finds the most recent commit
/// that modified each entry under `subdir`. Uses a single revwalk for efficiency.
fn find_last_commits(
    repo: &Repository,
    entry_names: &[(String, bool)],
    subdir: &Path,
) -> color_eyre::Result<HashMap<String, (String, i64)>> {
    let mut result: HashMap<String, (String, i64)> = HashMap::new();
    let names_to_find: HashSet<&str> = entry_names.iter().map(|(name, _)| name.as_str()).collect();

    let mut revwalk = repo.revwalk()?;
    revwalk.push_head()?;
    revwalk.set_sorting(git2::Sort::TIME)?;

    for oid in revwalk {
        // Stop early if we found all entries
        if result.len() == names_to_find.len() {
            break;
        }

        let oid = oid?;
        let commit = repo.find_commit(oid)?;
        let commit_tree = commit.tree()?;

        // For the root commit (no parents), diff against an empty tree
        let parent_tree = if commit.parent_count() > 0 {
            Some(commit.parent(0)?.tree()?)
        } else {
            None
        };

        let diff = repo.diff_tree_to_tree(parent_tree.as_ref(), Some(&commit_tree), None)?;

        for delta in diff.deltas() {
            let Some(path) = delta.new_file().path() else { continue };

            let relative = if subdir.as_os_str().is_empty() {
                path
            } else {
                let Ok(rel) = path.strip_prefix(subdir) else { continue };
                rel
            };

            let Some(name) = relative.components().next().and_then(|c| c.as_os_str().to_str())
            else {
                continue;
            };

            if names_to_find.contains(name) && !result.contains_key(name) {
                let message = commit.summary().unwrap_or("").to_string();
                let time = commit.time().seconds();
                result.insert(name.to_string(), (message, time));
            }
        }
    }

    Ok(result)
}

/// Formats a Unix timestamp as a human-readable relative time string,
/// given the current time as a Unix timestamp.
pub fn format_relative_time_from(timestamp: i64, now: i64) -> String {
    let diff = now - timestamp;

    if diff < 60 {
        "just now".to_string()
    } else if diff < 3600 {
        let mins = diff / 60;
        format!("{mins} minute{} ago", if mins == 1 { "" } else { "s" })
    } else if diff < 86400 {
        let hours = diff / 3600;
        format!("{hours} hour{} ago", if hours == 1 { "" } else { "s" })
    } else if diff < 2_592_000 {
        let days = diff / 86400;
        format!("{days} day{} ago", if days == 1 { "" } else { "s" })
    } else if diff < 31_536_000 {
        let months = diff / 2_592_000;
        format!("{months} month{} ago", if months == 1 { "" } else { "s" })
    } else {
        let years = diff / 31_536_000;
        format!("{years} year{} ago", if years == 1 { "" } else { "s" })
    }
}

/// Reads a file and returns its content if it appears to be a text file.
/// Returns `Ok(None)` if the file contains null bytes in the first 8KB (binary).
/// Returns `Ok(Some(content))` for text files.
pub fn read_file_content(path: &Path) -> color_eyre::Result<Option<String>> {
    let mut file = std::fs::File::open(path)
        .wrap_err_with(|| format!("failed to open file {}", path.display()))?;

    // Read the first 8KB to check for null bytes
    let mut header = vec![0u8; 8192];
    let bytes_read = file.read(&mut header)?;
    header.truncate(bytes_read);

    if header.contains(&0) {
        return Ok(None);
    }

    // It's text — read the rest
    let mut content = String::from_utf8_lossy(&header).into_owned();
    let mut rest = String::new();
    file.read_to_string(&mut rest)?;
    content.push_str(&rest);

    Ok(Some(content))
}

/// Convenience wrapper: formats a Unix timestamp relative to the current system time.
pub fn format_relative_time(timestamp: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock is before Unix epoch")
        .as_secs() as i64;

    format_relative_time_from(timestamp, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── Task 2: format_relative_time tests ──────────────────────────────

    #[test]
    fn test_format_relative_time_just_now() {
        let now = 1_000_000;
        assert_eq!(format_relative_time_from(now - 30, now), "just now");
    }

    #[test]
    fn test_format_relative_time_minutes() {
        let now = 1_000_000;
        assert_eq!(format_relative_time_from(now - 60, now), "1 minute ago");
        assert_eq!(format_relative_time_from(now - 300, now), "5 minutes ago");
    }

    #[test]
    fn test_format_relative_time_hours() {
        let now = 1_000_000;
        assert_eq!(format_relative_time_from(now - 3600, now), "1 hour ago");
        assert_eq!(format_relative_time_from(now - 7200, now), "2 hours ago");
    }

    #[test]
    fn test_format_relative_time_days() {
        let now = 1_000_000;
        assert_eq!(format_relative_time_from(now - 86400, now), "1 day ago");
        assert_eq!(format_relative_time_from(now - 259200, now), "3 days ago");
    }

    #[test]
    fn test_format_relative_time_months() {
        let now = 100_000_000;
        assert_eq!(format_relative_time_from(now - 2_592_000, now), "1 month ago");
        assert_eq!(format_relative_time_from(now - 7_776_000, now), "3 months ago");
    }

    #[test]
    fn test_format_relative_time_years() {
        let now = 100_000_000;
        assert_eq!(format_relative_time_from(now - 31_536_000, now), "1 year ago");
        assert_eq!(format_relative_time_from(now - 63_072_000, now), "2 years ago");
    }

    // ── Task 3: get_repo_entries tests ──────────────────────────────────

    fn create_test_repo(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("failed to create temp dir");
        let repo = Repository::init(dir.path()).expect("failed to init repo");

        let mut config = repo.config().expect("failed to get config");
        config.set_str("user.name", "Test User").unwrap();
        config.set_str("user.email", "test@example.com").unwrap();

        let sig = git2::Signature::now("Test User", "test@example.com").unwrap();
        let mut index = repo.index().unwrap();

        for (path, content) in files {
            let full_path = dir.path().join(path);
            if let Some(parent) = full_path.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&full_path, content).unwrap();
            index.add_path(std::path::Path::new(path)).unwrap();
        }

        index.write().unwrap();
        let tree_oid = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();

        repo.commit(Some("HEAD"), &sig, &sig, "Initial commit", &tree, &[]).unwrap();

        dir
    }

    #[test]
    fn test_get_repo_entries_lists_files() {
        let dir = create_test_repo(&[("hello.txt", "hello"), ("world.txt", "world")]);
        let entries = get_repo_entries(dir.path()).expect("should read entries");

        assert_eq!(entries.len(), 2);
        assert!(entries.iter().all(|e| !e.is_dir));

        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"hello.txt"));
        assert!(names.contains(&"world.txt"));
    }

    #[test]
    fn test_get_repo_entries_directories_sorted_first() {
        let dir = create_test_repo(&[
            ("file.txt", "content"),
            ("subdir/nested.txt", "nested content"),
        ]);
        let entries = get_repo_entries(dir.path()).expect("should read entries");

        assert_eq!(entries.len(), 2);
        // Directory should come first
        assert!(entries[0].is_dir);
        assert_eq!(entries[0].name, "subdir");
        // File should come second
        assert!(!entries[1].is_dir);
        assert_eq!(entries[1].name, "file.txt");
    }

    #[test]
    fn test_get_repo_entries_commit_message() {
        let dir = create_test_repo(&[("readme.md", "# Hello")]);
        let entries = get_repo_entries(dir.path()).expect("should read entries");

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].last_commit_message, "Initial commit");
    }

    #[test]
    fn test_get_repo_entries_not_a_repo() {
        let dir = tempfile::tempdir().expect("failed to create temp dir");
        let result = get_repo_entries(dir.path());
        assert!(result.is_err());
    }

    // ── Task 4: multi-commit last-commit tracking ───────────────────────

    fn add_commit(repo_path: &std::path::Path, files: &[(&str, &str)], message: &str) {
        let repo = Repository::open(repo_path).unwrap();
        let sig = git2::Signature::now("Test User", "test@example.com").unwrap();
        let mut index = repo.index().unwrap();

        for (path, content) in files {
            let full_path = repo_path.join(path);
            if let Some(parent) = full_path.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&full_path, content).unwrap();
            index.add_path(std::path::Path::new(path)).unwrap();
        }

        index.write().unwrap();
        let tree_oid = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();
        let head = repo.head().unwrap().peel_to_commit().unwrap();

        repo.commit(Some("HEAD"), &sig, &sig, message, &tree, &[&head]).unwrap();
    }

    #[test]
    fn test_get_repo_entries_tracks_last_commit_per_file() {
        let dir = create_test_repo(&[
            ("alpha.txt", "first version"),
            ("beta.txt", "first version"),
        ]);

        // Second commit only modifies beta.txt
        add_commit(dir.path(), &[("beta.txt", "second version")], "Update beta");

        let entries = get_repo_entries(dir.path()).expect("should read entries");
        assert_eq!(entries.len(), 2);

        let alpha = entries.iter().find(|e| e.name == "alpha.txt").unwrap();
        let beta = entries.iter().find(|e| e.name == "beta.txt").unwrap();

        assert_eq!(alpha.last_commit_message, "Initial commit");
        assert_eq!(beta.last_commit_message, "Update beta");
    }

    #[test]
    fn test_get_repo_entries_at_subdirectory() {
        let dir = create_test_repo(&[
            ("subdir/a.txt", "aaa"),
            ("subdir/b.txt", "bbb"),
            ("root.txt", "rrr"),
        ]);
        let entries = get_repo_entries_at(dir.path(), Path::new("subdir"))
            .expect("should read subdirectory entries");

        assert_eq!(entries.len(), 2);
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"a.txt"));
        assert!(names.contains(&"b.txt"));
    }

    // ── read_file_content tests ──────────────────────────────────────────

    #[test]
    fn test_read_file_content_text_file() {
        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("hello.txt");
        std::fs::write(&file_path, "Hello, world!").unwrap();

        let result = read_file_content(&file_path).unwrap();
        assert_eq!(result, Some("Hello, world!".to_string()));
    }

    #[test]
    fn test_read_file_content_binary_file() {
        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("image.bin");
        std::fs::write(&file_path, b"\x89PNG\r\n\x1a\n\x00\x00").unwrap();

        let result = read_file_content(&file_path).unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn test_read_file_content_nonexistent_file() {
        let result = read_file_content(Path::new("/nonexistent/file.txt"));
        assert!(result.is_err());
    }
}
