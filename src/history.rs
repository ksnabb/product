use std::collections::HashMap;
use std::fmt::Write;
use std::path::Path;

use color_eyre::eyre::WrapErr;
use git2::Repository;

/// One commit for display in the history tab.
#[derive(Debug, Clone)]
pub struct CommitEntry {
    pub oid: String,       // full hex OID
    pub short_id: String,  // first 7 chars
    pub summary: String,   // first line of commit message
    pub author: String,
    pub timestamp: i64,
    pub refs: Vec<String>,        // branch/tag names pointing at this commit
    pub parent_oids: Vec<String>,
    pub graph_line: String,
}

/// Maximum number of commits to load (keeps large repos fast).
const MAX_COMMITS: usize = 500;

/// Load commit history from all refs, sorted topologically then by time.
/// Returns up to MAX_COMMITS entries.
pub fn get_commits(path: &Path) -> color_eyre::Result<Vec<CommitEntry>> {
    let repo = Repository::discover(path)
        .wrap_err_with(|| format!("failed to open git repository at {}", path.display()))?;

    // If there's no HEAD (empty repo), return empty
    if repo.head().is_err() {
        return Ok(vec![]);
    }

    // Map OID -> list of ref names for decoration
    let ref_map = build_ref_map(&repo)?;

    let mut revwalk = repo.revwalk()?;
    revwalk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::TIME)?;
    // Push all refs so we get all branches and tags
    revwalk.push_glob("refs/*")?;

    let mut commits = Vec::new();
    for oid in revwalk {
        if commits.len() >= MAX_COMMITS {
            break;
        }
        let oid = oid?;
        let commit = repo.find_commit(oid)?;
        let hex = oid.to_string();
        let short = hex[..7].to_string();
        let summary = commit.summary().unwrap_or("").to_string();
        let author = commit.author().name().unwrap_or("").to_string();
        let timestamp = commit.time().seconds();
        let refs = ref_map.get(&hex).cloned().unwrap_or_default();
        let parent_oids = (0..commit.parent_count())
            .filter_map(|i| commit.parent_id(i).ok().map(|oid| oid.to_string()))
            .collect();

        commits.push(CommitEntry {
            oid: hex,
            short_id: short,
            summary,
            author,
            timestamp,
            refs,
            parent_oids,
            graph_line: String::new(),
        });
    }

    Ok(commits)
}

/// Build a mapping from commit OID hex string to branch/tag names.
fn build_ref_map(repo: &Repository) -> color_eyre::Result<HashMap<String, Vec<String>>> {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();

    for reference in repo.references()? {
        let reference = reference?;
        let name = match reference.shorthand() {
            Some(n) => n.to_string(),
            None => continue,
        };
        // Skip HEAD — we only want branch/tag names
        if name == "HEAD" {
            continue;
        }
        if let Some(oid) = reference.target() {
            map.entry(oid.to_string()).or_default().push(name);
        } else if let Ok(resolved) = reference.resolve()
            && let Some(oid) = resolved.target()
        {
            map.entry(oid.to_string()).or_default().push(name);
        }
    }

    Ok(map)
}

/// Computes the text-based graph column for each commit.
/// Mutates each commit's `graph_line` field in place.
///
/// Tracks "active columns" — each column holds the OID of the commit it's
/// waiting to see next (i.e., the parent). When a commit appears, it occupies
/// its column and replaces the tracked OID with its own parent(s).
pub fn compute_graph(commits: &mut [CommitEntry]) {
    // Each active column tracks the OID it's expecting next
    let mut columns: Vec<String> = Vec::new();

    for commit in commits.iter_mut() {
        // Find which column(s) this commit occupies
        let positions: Vec<usize> = columns
            .iter()
            .enumerate()
            .filter(|(_, oid)| *oid == &commit.oid)
            .map(|(i, _)| i)
            .collect();

        let col = if positions.is_empty() {
            // New branch: add a new column
            columns.push(commit.oid.clone());
            columns.len() - 1
        } else {
            positions[0]
        };

        // Build the graph line
        let mut line = String::new();
        for i in 0..columns.len() {
            if i == col {
                line.push('*');
            } else {
                line.push('|');
            }
            line.push(' ');
        }

        // Handle merge: if this commit appears in multiple columns, collapse extras
        if positions.len() > 1 {
            for &pos in positions.iter().skip(1).rev() {
                columns.remove(pos);
            }
        }

        // Replace current column with first parent, add extra columns for additional parents
        if commit.parent_oids.is_empty() {
            // Root commit — remove the column
            columns.remove(col);
        } else {
            columns[col] = commit.parent_oids[0].clone();
            // Additional parents get new columns
            for parent_oid in commit.parent_oids.iter().skip(1) {
                // Only add if not already tracked
                if !columns.contains(parent_oid) {
                    columns.insert(col + 1, parent_oid.clone());
                }
            }
        }

        commit.graph_line = line;
    }
}

/// Returns a formatted string with the full commit details and diff stat.
pub fn get_commit_detail(path: &Path, oid_hex: &str) -> color_eyre::Result<String> {
    let repo = Repository::discover(path)?;
    let oid = git2::Oid::from_str(oid_hex)?;
    let commit = repo.find_commit(oid)?;

    let mut out = String::new();

    // Header
    let _ = writeln!(out, "commit {}", &oid_hex[..7]);
    let _ = writeln!(
        out,
        "Author: {} <{}>",
        commit.author().name().unwrap_or(""),
        commit.author().email().unwrap_or("")
    );
    let _ = writeln!(
        out,
        "Date:   {}",
        crate::git::format_relative_time(commit.time().seconds())
    );
    out.push('\n');

    // Full message
    let message = commit.message().unwrap_or("");
    for line in message.lines() {
        let _ = writeln!(out, "    {line}");
    }
    out.push('\n');

    // Diff stat
    let commit_tree = commit.tree()?;
    let parent_tree = if commit.parent_count() > 0 {
        Some(commit.parent(0)?.tree()?)
    } else {
        None
    };
    let diff = repo.diff_tree_to_tree(parent_tree.as_ref(), Some(&commit_tree), None)?;
    let stats = diff.stats()?;

    let _ = write!(
        out,
        " {} file{} changed",
        stats.files_changed(),
        if stats.files_changed() == 1 { "" } else { "s" }
    );
    if stats.insertions() > 0 {
        let _ = write!(
            out,
            ", {} insertion{}",
            stats.insertions(),
            if stats.insertions() == 1 { "" } else { "s" }
        );
    }
    if stats.deletions() > 0 {
        let _ = write!(
            out,
            ", {} deletion{}",
            stats.deletions(),
            if stats.deletions() == 1 { "" } else { "s" }
        );
    }
    out.push('\n');
    out.push('\n');

    // Per-file changes
    for delta in diff.deltas() {
        let path_str = delta
            .new_file()
            .path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "(unknown)".to_string());
        let status = match delta.status() {
            git2::Delta::Added => "A",
            git2::Delta::Deleted => "D",
            git2::Delta::Modified => "M",
            git2::Delta::Renamed => "R",
            _ => "?",
        };
        let _ = writeln!(out, "  {status}  {path_str}");
    }

    // Full diff
    out.push('\n');
    diff.print(git2::DiffFormat::Patch, |_delta, _hunk, line| {
        let prefix = match line.origin() {
            '+' => "+",
            '-' => "-",
            ' ' => " ",
            _ => "",
        };
        let content = std::str::from_utf8(line.content()).unwrap_or("");
        out.push_str(prefix);
        out.push_str(content);
        if !content.ends_with('\n') {
            out.push('\n');
        }
        true
    })?;

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use git2::Repository as GitRepo;

    fn create_test_repo(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("failed to create temp dir");
        let repo = GitRepo::init(dir.path()).expect("failed to init repo");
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

    fn add_commit(repo_path: &std::path::Path, files: &[(&str, &str)], message: &str) {
        let repo = GitRepo::open(repo_path).unwrap();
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
    fn test_get_commits_single_commit() {
        let dir = create_test_repo(&[("file.txt", "hello")]);
        let commits = get_commits(dir.path()).unwrap();
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].summary, "Initial commit");
        assert_eq!(commits[0].short_id.len(), 7);
        assert_eq!(commits[0].author, "Test User");
        assert!(commits[0].parent_oids.is_empty());
    }

    #[test]
    fn test_get_commits_multiple_commits() {
        let dir = create_test_repo(&[("file.txt", "v1")]);
        add_commit(dir.path(), &[("file.txt", "v2")], "Second commit");
        add_commit(dir.path(), &[("file.txt", "v3")], "Third commit");
        let commits = get_commits(dir.path()).unwrap();
        assert_eq!(commits.len(), 3);
        // Most recent first (topological + time)
        assert_eq!(commits[0].summary, "Third commit");
        assert_eq!(commits[1].summary, "Second commit");
        assert_eq!(commits[2].summary, "Initial commit");
        // Each has one parent except the first commit (which is last in the list)
        assert_eq!(commits[0].parent_oids.len(), 1);
        assert_eq!(commits[2].parent_oids.len(), 0);
    }

    #[test]
    fn test_get_commits_empty_repo() {
        let dir = tempfile::tempdir().unwrap();
        let _repo = GitRepo::init(dir.path()).unwrap();
        let commits = get_commits(dir.path()).unwrap();
        assert!(commits.is_empty());
    }

    #[test]
    fn test_get_commits_includes_branch_refs() {
        let dir = create_test_repo(&[("file.txt", "v1")]);
        // HEAD is on "main" (or "master") — the tip commit should have a ref
        let commits = get_commits(dir.path()).unwrap();
        assert!(!commits[0].refs.is_empty());
    }

    #[test]
    fn test_compute_graph_linear() {
        let dir = create_test_repo(&[("file.txt", "v1")]);
        add_commit(dir.path(), &[("file.txt", "v2")], "Second");
        let mut commits = get_commits(dir.path()).unwrap();
        compute_graph(&mut commits);
        // Linear history: each commit is just "* "
        assert_eq!(commits[0].graph_line, "* ");
        assert_eq!(commits[1].graph_line, "* ");
    }

    #[test]
    fn test_compute_graph_merge() {
        let dir = create_test_repo(&[("file.txt", "v1")]);
        let repo = GitRepo::open(dir.path()).unwrap();
        let sig = git2::Signature::now("Test User", "test@example.com").unwrap();

        // Create a branch from initial commit
        let head_commit = repo.head().unwrap().peel_to_commit().unwrap();
        repo.branch("feature", &head_commit, false).unwrap();

        // Add commit on main
        add_commit(dir.path(), &[("main.txt", "main work")], "Main work");

        // Add commit on feature
        {
            let repo = GitRepo::open(dir.path()).unwrap();
            let feature_commit = repo.find_branch("feature", git2::BranchType::Local)
                .unwrap().get().peel_to_commit().unwrap();
            repo.set_head_detached(feature_commit.id()).unwrap();

            let mut index = repo.index().unwrap();
            std::fs::write(dir.path().join("feature.txt"), "feature work").unwrap();
            index.add_path(std::path::Path::new("feature.txt")).unwrap();
            index.write().unwrap();
            let tree_oid = index.write_tree().unwrap();
            let tree = repo.find_tree(tree_oid).unwrap();
            repo.commit(Some("HEAD"), &sig, &sig, "Feature work", &tree, &[&feature_commit]).unwrap();
        }

        // Merge feature into main
        {
            let repo = GitRepo::open(dir.path()).unwrap();
            let main_branch = repo.find_branch("main", git2::BranchType::Local)
                .unwrap_or_else(|_| repo.find_branch("master", git2::BranchType::Local).unwrap());
            let main_commit = main_branch.get().peel_to_commit().unwrap();
            let feature_tip = repo.head().unwrap().peel_to_commit().unwrap();

            repo.checkout_tree(main_commit.tree().unwrap().as_object(), None).unwrap();
            repo.set_head(&format!("refs/heads/{}", main_branch.name().unwrap().unwrap())).unwrap();

            let mut index = repo.merge_commits(&main_commit, &feature_tip, None).unwrap();
            let tree_oid = index.write_tree_to(&repo).unwrap();
            let tree = repo.find_tree(tree_oid).unwrap();
            repo.commit(
                Some("HEAD"), &sig, &sig, "Merge feature",
                &tree, &[&main_commit, &feature_tip],
            ).unwrap();
        }

        let mut commits = get_commits(dir.path()).unwrap();
        compute_graph(&mut commits);
        // Merge commit should have 2 parents
        assert_eq!(commits[0].parent_oids.len(), 2);
        // Graph lines should be non-empty strings
        for c in &commits {
            assert!(!c.graph_line.is_empty());
        }
    }

    #[test]
    fn test_get_commit_detail() {
        let dir = create_test_repo(&[("file.txt", "hello")]);
        let commits = get_commits(dir.path()).unwrap();
        let detail = get_commit_detail(dir.path(), &commits[0].oid).unwrap();
        assert!(detail.contains("Initial commit"));
        assert!(detail.contains("Test User"));
        assert!(detail.contains("file.txt"));
        // Verify the full diff is included
        assert!(detail.contains("+hello"));
    }
}
