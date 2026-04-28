use std::fs;
use std::path::PathBuf;

use crate::config::AppConfig;
use crate::error::AppError;

pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn new(app_dir: PathBuf) -> Self {
        Self {
            path: app_dir.join("config.json"),
        }
    }

    pub fn load(&self) -> Result<AppConfig, AppError> {
        if !self.path.exists() {
            let config = AppConfig::default();
            self.save(&config)?;
            return Ok(config);
        }
        let data = fs::read_to_string(&self.path)?;
        let config: AppConfig = serde_json::from_str(&data)?;
        Ok(config)
    }

    pub fn save(&self, config: &AppConfig) -> Result<(), AppError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_string_pretty(config)?;
        fs::write(&self.path, data)?;
        Ok(())
    }
}
