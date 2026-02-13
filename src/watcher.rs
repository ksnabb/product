use std::path::Path;

/// Signals which tab's data needs reloading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshSignal {
    Files,
    Issues,
    History,
}

/// Classify a changed path into the refresh signals it should trigger.
/// Returns an empty vec for paths that should be ignored.
fn classify_path(path: &Path, repo_path: &Path) -> Vec<RefreshSignal> {
    let Ok(relative) = path.strip_prefix(repo_path) else {
        return vec![];
    };

    let rel_str = relative.to_string_lossy();

    // .product/issues/ changes → Issues
    if rel_str.starts_with(".product/issues") {
        return vec![RefreshSignal::Issues];
    }

    // .git/refs/ or .git/HEAD → History + Files (branch switch, new commit)
    if rel_str.starts_with(".git/refs") || rel_str == ".git/HEAD" {
        return vec![RefreshSignal::History, RefreshSignal::Files];
    }

    // Other .git internals (objects, index.lock, etc.) → ignored
    if rel_str.starts_with(".git") {
        return vec![];
    }

    // Regular working tree files → Files
    vec![RefreshSignal::Files]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo() -> PathBuf {
        PathBuf::from("/repo")
    }

    #[test]
    fn test_issue_file_triggers_issues_signal() {
        let signals = classify_path(
            Path::new("/repo/.product/issues/bug.md"),
            &repo(),
        );
        assert_eq!(signals, vec![RefreshSignal::Issues]);
    }

    #[test]
    fn test_git_refs_triggers_history_and_files() {
        let signals = classify_path(
            Path::new("/repo/.git/refs/heads/main"),
            &repo(),
        );
        assert!(signals.contains(&RefreshSignal::History));
        assert!(signals.contains(&RefreshSignal::Files));
    }

    #[test]
    fn test_git_head_triggers_history_and_files() {
        let signals = classify_path(
            Path::new("/repo/.git/HEAD"),
            &repo(),
        );
        assert!(signals.contains(&RefreshSignal::History));
        assert!(signals.contains(&RefreshSignal::Files));
    }

    #[test]
    fn test_regular_file_triggers_files() {
        let signals = classify_path(
            Path::new("/repo/src/main.rs"),
            &repo(),
        );
        assert_eq!(signals, vec![RefreshSignal::Files]);
    }

    #[test]
    fn test_git_objects_ignored() {
        let signals = classify_path(
            Path::new("/repo/.git/objects/ab/cdef1234"),
            &repo(),
        );
        assert!(signals.is_empty());
    }

    #[test]
    fn test_git_index_lock_ignored() {
        let signals = classify_path(
            Path::new("/repo/.git/index.lock"),
            &repo(),
        );
        assert!(signals.is_empty());
    }
}
