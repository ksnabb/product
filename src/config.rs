use std::path::Path;

use serde::Deserialize;

/// One configurable metadata field for issues.
#[derive(Debug, Clone, Deserialize)]
pub struct FieldDef {
    pub name: String,
    pub values: Vec<String>,
    pub default: String,
}

/// Project-level configuration loaded from `.projects/config.toml`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProjectConfig {
    #[serde(default)]
    pub issue_fields: Vec<FieldDef>,
}

/// Loads project config from `<base>/.projects/config.toml`.
/// Returns default config if the file doesn't exist.
pub fn load_config(base: &Path) -> ProjectConfig {
    let config_path = base.join(".projects").join("config.toml");
    let Ok(content) = std::fs::read_to_string(&config_path) else {
        return ProjectConfig::default();
    };
    toml::from_str(&content).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_config_with_fields() {
        let dir = tempfile::tempdir().unwrap();
        let projects_dir = dir.path().join(".projects");
        std::fs::create_dir_all(&projects_dir).unwrap();
        std::fs::write(
            projects_dir.join("config.toml"),
            r#"
[[issue_fields]]
name = "status"
values = ["triage", "planned", "in-progress", "done"]
default = "triage"

[[issue_fields]]
name = "priority"
values = ["low", "medium", "high"]
default = "medium"
"#,
        )
        .unwrap();

        let config = load_config(dir.path());
        assert_eq!(config.issue_fields.len(), 2);
        assert_eq!(config.issue_fields[0].name, "status");
        assert_eq!(config.issue_fields[0].values, vec!["triage", "planned", "in-progress", "done"]);
        assert_eq!(config.issue_fields[0].default, "triage");
        assert_eq!(config.issue_fields[1].name, "priority");
        assert_eq!(config.issue_fields[1].default, "medium");
    }

    #[test]
    fn test_load_config_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        let config = load_config(dir.path());
        assert!(config.issue_fields.is_empty());
    }

    #[test]
    fn test_load_config_invalid_toml() {
        let dir = tempfile::tempdir().unwrap();
        let projects_dir = dir.path().join(".projects");
        std::fs::create_dir_all(&projects_dir).unwrap();
        std::fs::write(projects_dir.join("config.toml"), "not valid {{{{ toml").unwrap();

        let config = load_config(dir.path());
        assert!(config.issue_fields.is_empty());
    }
}
