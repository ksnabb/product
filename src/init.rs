use std::path::Path;

use color_eyre::eyre::WrapErr;

/// Initializes a git repository for use with the product TUI.
/// Creates `.product/issues/` and `.product/config.toml` if they don't exist.
pub fn init(base: &Path) -> color_eyre::Result<()> {
    let repo = git2::Repository::discover(base)
        .wrap_err_with(|| format!("no git repository found at {}", base.display()))?;

    let workdir = repo
        .workdir()
        .ok_or_else(|| color_eyre::eyre::eyre!("bare repositories are not supported"))?;

    let product_dir = workdir.join(".product");
    let issues_dir = product_dir.join("issues");
    let config_path = product_dir.join("config.toml");

    let mut created_anything = false;

    if !issues_dir.exists() {
        std::fs::create_dir_all(&issues_dir)
            .wrap_err("failed to create .product/issues/ directory")?;
        println!("Created .product/issues/");
        created_anything = true;
    }

    if !config_path.exists() {
        let project_name = workdir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("project");
        let config_content = format!(
            r#"name = "{project_name}"

[[issue_fields]]
name = "status"
values = ["triage", "planned", "in-progress", "done"]
default = "triage"

[[issue_fields]]
name = "priority"
values = ["high", "medium", "low"]
default = "medium"
"#
        );
        std::fs::write(&config_path, config_content)
            .wrap_err("failed to create .product/config.toml")?;
        println!("Created .product/config.toml");
        created_anything = true;
    }

    if created_anything {
        println!("Initialized product in {}", workdir.display());
    } else {
        println!("Already initialized in {}", workdir.display());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper: create a temp dir with a git repo inside it.
    fn create_git_repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        git2::Repository::init(dir.path()).unwrap();
        dir
    }

    #[test]
    fn test_init_creates_structure() {
        let dir = create_git_repo();
        init(dir.path()).unwrap();

        let product_dir = dir.path().join(".product");
        assert!(product_dir.join("issues").is_dir());
        assert!(product_dir.join("config.toml").is_file());

        let config_content = std::fs::read_to_string(product_dir.join("config.toml")).unwrap();
        assert!(config_content.contains("status"));
        assert!(config_content.contains("priority"));
    }

    #[test]
    fn test_init_is_idempotent() {
        let dir = create_git_repo();
        init(dir.path()).unwrap();
        // Running init a second time should succeed without error
        init(dir.path()).unwrap();

        let product_dir = dir.path().join(".product");
        assert!(product_dir.join("issues").is_dir());
        assert!(product_dir.join("config.toml").is_file());
    }

    #[test]
    fn test_init_preserves_existing_config() {
        let dir = create_git_repo();
        let product_dir = dir.path().join(".product");
        std::fs::create_dir_all(&product_dir).unwrap();
        let custom_config = "# my custom config\n";
        std::fs::write(product_dir.join("config.toml"), custom_config).unwrap();

        init(dir.path()).unwrap();

        let content = std::fs::read_to_string(product_dir.join("config.toml")).unwrap();
        assert_eq!(content, custom_config);
    }

    #[test]
    fn test_init_writes_project_name_from_folder() {
        let dir = create_git_repo();
        init(dir.path()).unwrap();

        let config_content =
            std::fs::read_to_string(dir.path().join(".product/config.toml")).unwrap();

        let folder_name = dir.path().file_name().unwrap().to_str().unwrap();
        assert!(
            config_content.contains(&format!("name = \"{}\"", folder_name)),
            "config should contain name = \"{}\", got:\n{}",
            folder_name,
            config_content
        );
    }

    #[test]
    fn test_init_fails_outside_git_repo() {
        let dir = tempfile::tempdir().unwrap();
        let result = init(dir.path());
        assert!(result.is_err());
    }
}
