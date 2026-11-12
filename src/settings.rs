//! The last-used `Config`, stored as JSON in the user's config directory.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::job::Config;

pub fn path() -> PathBuf {
    dirs::config_dir().expect("the OS reports a config directory").join("LTC Generator").join("settings.json")
}

/// Missing file: defaults. Unreadable or invalid file: an error naming the file.
pub fn load(path: &Path) -> Result<Config, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Config::default()),
        Err(e) => return Err(format!("Could not read settings {}: {e}", path.display())),
    };
    serde_json::from_str(&text).map_err(|e| format!("Ignored invalid settings {}: {e}", path.display()))
}

pub fn save(path: &Path, config: &Config) -> Result<(), String> {
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(path.parent().expect("settings path has a parent"))?;
        fs::write(path, serde_json::to_string_pretty(config).expect("Config serializes"))
    };
    write().map_err(|e| format!("Could not save settings {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ltc-generator-test-{}-{name}", std::process::id())).join("settings.json")
    }

    #[test]
    fn round_trip() {
        let path = temp_path("round-trip");
        let mut config = Config::default();
        config.project_name = "Show".into();
        config.track_number = Some(7);
        save(&path, &config).unwrap();
        assert_eq!(load(&path).unwrap(), config);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn missing_file_gives_defaults() {
        assert_eq!(load(&temp_path("missing")).unwrap(), Config::default());
    }

    #[test]
    fn missing_fields_take_defaults() {
        let path = temp_path("partial");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, r#"{"rate":"25","durationMinutes":12}"#).unwrap();
        let config = load(&path).unwrap();
        assert_eq!(config.duration_minutes, 12);
        assert_eq!(config.rate, crate::timecode::Rate::F25);
        assert_eq!(config.level_db, Config::default().level_db);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn invalid_file_is_an_error() {
        let path = temp_path("invalid");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{").unwrap();
        assert!(load(&path).unwrap_err().starts_with("Ignored invalid settings"));
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
