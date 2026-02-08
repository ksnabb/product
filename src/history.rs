use std::collections::HashMap;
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
}
