use std::path::{Path, PathBuf};

/// Represents one issue loaded from a markdown file.
pub struct Issue {
    pub title: String,
    pub path: PathBuf,
}

/// Reads `.md` files from `<base>/.projects/issues/`, extracting the first line as title.
/// Returns issues sorted alphabetically by filename. Returns empty vec if directory doesn't exist.
pub fn get_issues(base: &Path) -> Vec<Issue> {
    let issues_dir = base.join(".projects").join("issues");
    let Ok(entries) = std::fs::read_dir(&issues_dir) else {
        return vec![];
    };

    let mut issues: Vec<(String, Issue)> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let file_name = entry.file_name().to_string_lossy().to_string();
            if !file_name.ends_with(".md") {
                return None;
            }
            let content = std::fs::read_to_string(entry.path()).ok()?;
            let title = content.lines().next().unwrap_or("(untitled)").to_string();
            Some((file_name, Issue { title, path: entry.path() }))
        })
        .collect();

    issues.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    issues.into_iter().map(|(_, issue)| issue).collect()
}

/// Reads the full content of an issue file.
pub fn get_issue_content(path: &Path) -> color_eyre::Result<String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| color_eyre::eyre::eyre!("failed to read issue at {}: {e}", path.display()))?;
    Ok(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_issues_dir(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("failed to create temp dir");
        let issues_dir = dir.path().join(".projects").join("issues");
        std::fs::create_dir_all(&issues_dir).unwrap();
        for (name, content) in files {
            std::fs::write(issues_dir.join(name), content).unwrap();
        }
        dir
    }

    #[test]
    fn test_get_issues_reads_from_directory() {
        let dir = create_issues_dir(&[
            ("bug-login.md", "# Login fails on Safari\nDetails here."),
            ("feat-dark-mode.md", "# Add dark mode\nUsers want dark mode."),
        ]);
        let issues = get_issues(dir.path());
        assert_eq!(issues.len(), 2);
        let titles: Vec<&str> = issues.iter().map(|i| i.title.as_str()).collect();
        assert!(titles.contains(&"# Login fails on Safari"));
        assert!(titles.contains(&"# Add dark mode"));
    }

    #[test]
    fn test_get_issues_empty_directory() {
        let dir = create_issues_dir(&[]);
        let issues = get_issues(dir.path());
        assert!(issues.is_empty());
    }

    #[test]
    fn test_get_issues_no_directory() {
        let dir = tempfile::tempdir().expect("failed to create temp dir");
        let issues = get_issues(dir.path());
        assert!(issues.is_empty());
    }

    #[test]
    fn test_get_issues_sorted_by_filename() {
        let dir = create_issues_dir(&[
            ("c-third.md", "Third issue"),
            ("a-first.md", "First issue"),
            ("b-second.md", "Second issue"),
        ]);
        let issues = get_issues(dir.path());
        assert_eq!(issues.len(), 3);
        assert_eq!(issues[0].title, "First issue");
        assert_eq!(issues[1].title, "Second issue");
        assert_eq!(issues[2].title, "Third issue");
    }

    #[test]
    fn test_get_issues_ignores_non_md_files() {
        let dir = create_issues_dir(&[
            ("real-issue.md", "A real issue"),
            ("notes.txt", "Not an issue"),
            ("data.json", "{\"nope\": true}"),
        ]);
        let issues = get_issues(dir.path());
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].title, "A real issue");
    }

    #[test]
    fn test_get_issue_content() {
        let dir = create_issues_dir(&[
            ("my-issue.md", "# Title\n\nFull description of the issue.\nMore details."),
        ]);
        let issues = get_issues(dir.path());
        let content = get_issue_content(&issues[0].path).expect("should read content");
        assert_eq!(content, "# Title\n\nFull description of the issue.\nMore details.");
    }
}
