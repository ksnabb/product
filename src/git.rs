use std::collections::{HashMap, HashSet};
use std::path::Path;

use color_eyre::eyre::WrapErr;
use git2::Repository;

/// Represents one entry (file or directory) in the repository root,
/// along with the last commit that modified it.
pub struct RepoEntry {
    pub name: String,
    pub is_dir: bool,
    pub last_commit_message: String,
    pub last_commit_date: i64,
}

/// Reads the root tree of the HEAD commit and returns information about each
/// entry, including the last commit that modified it.
pub fn get_repo_entries(path: &Path) -> color_eyre::Result<Vec<RepoEntry>> {
    let repo = Repository::discover(path)
        .wrap_err_with(|| format!("failed to open git repository at {}", path.display()))?;

    let head = repo.head().wrap_err("failed to read HEAD")?;
    let head_commit = head.peel_to_commit().wrap_err("HEAD does not point to a commit")?;
    let tree = head_commit.tree()?;

    // Collect entry names and types from the root tree
    let mut entry_names: Vec<(String, bool)> = Vec::new();
    for entry in tree.iter() {
        let name = entry.name().unwrap_or("<invalid utf-8>").to_string();
        let is_dir = entry.kind() == Some(git2::ObjectType::Tree);
        entry_names.push((name, is_dir));
    }

    // Sort: directories first, then case-insensitive alphabetical
    entry_names.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });

    // Find the last commit that modified each entry
    let last_commits = find_last_commits(&repo, &entry_names)?;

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
/// that modified each root-level entry. Uses a single revwalk for efficiency.
fn find_last_commits(
    repo: &Repository,
    entry_names: &[(String, bool)],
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
            if let Some(path) = delta.new_file().path() {
                // Extract the top-level path component
                let top_level = path
                    .components()
                    .next()
                    .and_then(|c| c.as_os_str().to_str());

                if let Some(name) = top_level {
                    // Only record the first (most recent) commit for each entry
                    if names_to_find.contains(name) && !result.contains_key(name) {
                        let message = commit.summary().unwrap_or("").to_string();
                        let time = commit.time().seconds();
                        result.insert(name.to_string(), (message, time));
                    }
                }
            }
        }
    }

    Ok(result)
}

/// Formats a Unix timestamp as a human-readable relative time string.
pub fn format_relative_time(timestamp: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock is before Unix epoch")
        .as_secs() as i64;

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
