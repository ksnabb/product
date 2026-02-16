use std::path::Path;

use serde::Deserialize;

/// One configurable metadata field for issues.
#[derive(Debug, Clone, Deserialize)]
pub struct FieldDef {
    pub name: String,
    pub values: Vec<String>,
    pub default: String,
}

/// Project-level configuration loaded from `.product/config.toml`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProjectConfig {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub issue_fields: Vec<FieldDef>,
}

/// Loads project config from `<base>/.product/config.toml`.
/// Returns default config if the file doesn't exist.
pub fn load_config(base: &Path) -> ProjectConfig {
    let config_path = base.join(".product").join("config.toml");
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
        let product_dir = dir.path().join(".product");
        std::fs::create_dir_all(&product_dir).unwrap();
        std::fs::write(
            product_dir.join("config.toml"),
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
    fn test_load_config_with_name() {
        let dir = tempfile::tempdir().unwrap();
        let product_dir = dir.path().join(".product");
        std::fs::create_dir_all(&product_dir).unwrap();
        std::fs::write(
            product_dir.join("config.toml"),
            "name = \"my-project\"\n",
        )
        .unwrap();

        let config = load_config(dir.path());
        assert_eq!(config.name, Some("my-project".to_string()));
    }

    #[test]
    fn test_load_config_without_name_defaults_to_none() {
        let dir = tempfile::tempdir().unwrap();
        let product_dir = dir.path().join(".product");
        std::fs::create_dir_all(&product_dir).unwrap();
        std::fs::write(
            product_dir.join("config.toml"),
            "[[issue_fields]]\nname = \"status\"\nvalues = [\"open\"]\ndefault = \"open\"\n",
        )
        .unwrap();

        let config = load_config(dir.path());
        assert_eq!(config.name, None);
    }

    #[test]
    fn test_load_config_invalid_toml() {
        let dir = tempfile::tempdir().unwrap();
        let product_dir = dir.path().join(".product");
        std::fs::create_dir_all(&product_dir).unwrap();
        std::fs::write(product_dir.join("config.toml"), "not valid {{{{ toml").unwrap();

        let config = load_config(dir.path());
        assert!(config.issue_fields.is_empty());
    }
}
