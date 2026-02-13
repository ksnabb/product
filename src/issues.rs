use std::collections::HashMap;
use std::path::{Path, PathBuf};

use color_eyre::eyre::WrapErr;

/// Represents one issue loaded from a markdown file.
pub struct Issue {
    pub title: String,
    pub path: PathBuf,
    pub metadata: HashMap<String, String>,
}

/// Parses YAML-like front matter from issue content.
/// Returns (metadata, remaining_content_after_front_matter).
/// Front matter is delimited by `---` on the first line and a closing `---`.
fn parse_front_matter(content: &str) -> (HashMap<String, String>, &str) {
    let mut metadata = HashMap::new();

    // Front matter must start with `---` on the first line
    let Some(rest) = content.strip_prefix("---") else {
        return (metadata, content);
    };
    let rest = rest.strip_prefix('\n').unwrap_or(rest);

    // Find the closing `---`
    let Some(end_pos) = rest.find("\n---") else {
        // No closing delimiter — treat entire content as normal (no front matter)
        return (HashMap::new(), content);
    };

    let front_matter_block = &rest[..end_pos];
    let after = &rest[end_pos + 4..]; // skip "\n---"
    let after = after.strip_prefix('\n').unwrap_or(after);

    // Parse simple `key: value` lines
    for line in front_matter_block.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            metadata.insert(key.trim().to_string(), value.trim().to_string());
        }
    }

    (metadata, after)
}

/// Reads `.md` files from `<base>/.projects/issues/`, extracting front matter
/// and the first `#` heading as title.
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
            let (metadata, body) = parse_front_matter(&content);
            let title = body.lines().next().unwrap_or("(untitled)").to_string();
            let title = if title.is_empty() { "(untitled)".to_string() } else { title };
            Some((file_name, Issue { title, path: entry.path(), metadata }))
        })
        .collect();

    issues.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    issues.into_iter().map(|(_, issue)| issue).collect()
}

/// Reads the full content of an issue file.
pub fn get_issue_content(path: &Path) -> color_eyre::Result<String> {
    std::fs::read_to_string(path)
        .wrap_err_with(|| format!("failed to read issue at {}", path.display()))
}

/// Sorts issues in place by a metadata field's position in the given values list.
/// Issues missing the field sort first (they likely need triage).
/// Issues with the same field value retain their relative filename order.
pub fn sort_issues_by_field(issues: &mut [Issue], field: &str, values: &[impl AsRef<str>]) {
    issues.sort_by(|a, b| {
        let a_val = a.metadata.get(field);
        let b_val = b.metadata.get(field);
        let a_pos = a_val.and_then(|v| values.iter().position(|x| x.as_ref() == v));
        let b_pos = b_val.and_then(|v| values.iter().position(|x| x.as_ref() == v));
        // None (missing/unknown) sorts before Some (known values)
        match (a_pos, b_pos) {
            (None, None) => std::cmp::Ordering::Equal,
            (None, Some(_)) => std::cmp::Ordering::Less,
            (Some(_), None) => std::cmp::Ordering::Greater,
            (Some(a), Some(b)) => a.cmp(&b),
        }
    });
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

    #[test]
    fn test_parse_front_matter_extracts_metadata() {
        let dir = create_issues_dir(&[(
            "issue.md",
            "---\nstatus: planned\npriority: high\n---\n# My Issue\n\nDescription here.",
        )]);
        let issues = get_issues(dir.path());
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].title, "# My Issue");
        assert_eq!(issues[0].metadata.get("status").unwrap(), "planned");
        assert_eq!(issues[0].metadata.get("priority").unwrap(), "high");
    }

    #[test]
    fn test_no_front_matter_gives_empty_metadata() {
        let dir = create_issues_dir(&[(
            "issue.md",
            "# Plain Issue\n\nNo front matter here.",
        )]);
        let issues = get_issues(dir.path());
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].title, "# Plain Issue");
        assert!(issues[0].metadata.is_empty());
    }

    #[test]
    fn test_front_matter_with_empty_values() {
        let dir = create_issues_dir(&[(
            "issue.md",
            "---\nstatus:\n---\n# Issue Title",
        )]);
        let issues = get_issues(dir.path());
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].metadata.get("status").unwrap(), "");
    }

    #[test]
    fn test_front_matter_only_no_title() {
        let dir = create_issues_dir(&[(
            "issue.md",
            "---\nstatus: done\n---\n",
        )]);
        let issues = get_issues(dir.path());
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].title, "(untitled)");
        assert_eq!(issues[0].metadata.get("status").unwrap(), "done");
    }

    #[test]
    fn test_sort_issues_by_field() {
        let dir = create_issues_dir(&[
            ("a-done.md", "---\nstatus: done\n---\n# Done Issue"),
            ("b-triage.md", "---\nstatus: triage\n---\n# Triage Issue"),
            ("c-planned.md", "---\nstatus: planned\n---\n# Planned Issue"),
        ]);
        let mut issues = get_issues(dir.path());
        let status_order = vec!["triage", "planned", "in-progress", "done"];
        sort_issues_by_field(&mut issues, "status", &status_order);
        assert_eq!(issues[0].title, "# Triage Issue");
        assert_eq!(issues[1].title, "# Planned Issue");
        assert_eq!(issues[2].title, "# Done Issue");
    }

    #[test]
    fn test_sort_issues_by_priority() {
        let dir = create_issues_dir(&[
            ("a-low.md", "---\npriority: low\n---\n# Low Priority"),
            ("b-high.md", "---\npriority: high\n---\n# High Priority"),
            ("c-medium.md", "---\npriority: medium\n---\n# Medium Priority"),
        ]);
        let mut issues = get_issues(dir.path());
        let priority_order = vec!["high", "medium", "low"];
        sort_issues_by_field(&mut issues, "priority", &priority_order);
        assert_eq!(issues[0].title, "# High Priority");
        assert_eq!(issues[1].title, "# Medium Priority");
        assert_eq!(issues[2].title, "# Low Priority");
    }

    #[test]
    fn test_sort_issues_missing_status_comes_first() {
        let dir = create_issues_dir(&[
            ("a-done.md", "---\nstatus: done\n---\n# Done Issue"),
            ("b-no-status.md", "# No Status Issue"),
        ]);
        let mut issues = get_issues(dir.path());
        let status_order = vec!["triage", "planned", "in-progress", "done"];
        sort_issues_by_field(&mut issues, "status", &status_order);
        assert_eq!(issues[0].title, "# No Status Issue");
        assert_eq!(issues[1].title, "# Done Issue");
    }
}
