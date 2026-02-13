use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use notify::{Watcher, RecursiveMode};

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

/// Spawn a background thread that watches `repo_path` for filesystem changes.
/// Returns a receiver that yields `RefreshSignal` values when data needs reloading.
/// The watcher thread runs until the receiver is dropped.
pub fn spawn_watcher(repo_path: &Path) -> mpsc::Receiver<RefreshSignal> {
    let (tx, rx) = mpsc::channel();
    let path = repo_path.to_path_buf();

    thread::spawn(move || {
        let (notify_tx, notify_rx) = mpsc::channel();

        let Ok(mut watcher) =
            notify::recommended_watcher(move |event: Result<notify::Event, notify::Error>| {
                if let Ok(event) = event {
                    let _ = notify_tx.send(event);
                }
            })
        else {
            return; // If watcher creation fails, thread exits silently
        };

        if watcher.watch(&path, RecursiveMode::Recursive).is_err() {
            return; // If watch setup fails, thread exits silently
        }

        loop {
            // Block until first event arrives
            let Ok(event) = notify_rx.recv() else {
                break; // Channel closed
            };

            let mut needs_files = false;
            let mut needs_issues = false;
            let mut needs_history = false;

            // Classify initial event
            for p in &event.paths {
                for signal in classify_path(p, &path) {
                    match signal {
                        RefreshSignal::Files => needs_files = true,
                        RefreshSignal::Issues => needs_issues = true,
                        RefreshSignal::History => needs_history = true,
                    }
                }
            }

            // Debounce: drain events for 500ms
            while let Ok(event) = notify_rx.recv_timeout(Duration::from_millis(500)) {
                for p in &event.paths {
                    for signal in classify_path(p, &path) {
                        match signal {
                            RefreshSignal::Files => needs_files = true,
                            RefreshSignal::Issues => needs_issues = true,
                            RefreshSignal::History => needs_history = true,
                        }
                    }
                }
            }

            // Send accumulated signals — if send fails, receiver was dropped, so exit
            if needs_files && tx.send(RefreshSignal::Files).is_err() {
                break;
            }
            if needs_issues && tx.send(RefreshSignal::Issues).is_err() {
                break;
            }
            if needs_history && tx.send(RefreshSignal::History).is_err() {
                break;
            }
        }
    });

    rx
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

    #[test]
    fn test_spawn_watcher_returns_receiver() {
        let dir = tempfile::tempdir().unwrap();
        let rx = spawn_watcher(dir.path());
        // Watcher is running — receiver should be valid
        // No events yet, so try_recv should be empty
        assert!(rx.try_recv().is_err());
    }
}
