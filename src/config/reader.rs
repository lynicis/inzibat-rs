use std::fs;

use super::error::ConfigError;
use super::model::Cfg;

pub trait ReaderStrategy {
    fn read(&self, filename: &str) -> Result<Cfg, ConfigError>;
}

pub struct FileFormatReader {
    extension: String,
}

impl FileFormatReader {
    pub fn new(extension: &str) -> Result<Self, ConfigError> {
        match extension {
            ".json" | ".yaml" | ".yml" | ".toml" => Ok(Self {
                extension: extension.to_string(),
            }),
            _ => Err(ConfigError::AmbiguousExtension),
        }
    }
}

impl ReaderStrategy for FileFormatReader {
    fn read(&self, filename: &str) -> Result<Cfg, ConfigError> {
        let abs_path = super::path::resolve_absolute_path(filename)
            .map_err(|e| ConfigError::FileOpen(e))?;
        let data = fs::read(&abs_path).map_err(|e| ConfigError::FileOpen(e))?;

        match self.extension.as_str() {
            ".json" => serde_json::from_slice(&data).map_err(|_| ConfigError::Unmarshalling),
            ".yaml" | ".yml" => {
                serde_yaml::from_slice(&data).map_err(|_| ConfigError::Unmarshalling)
            }
            ".toml" => {
                let s = String::from_utf8(data).map_err(|_| ConfigError::Unmarshalling)?;
                toml::from_str(&s).map_err(|_| ConfigError::Unmarshalling)
            }
            _ => Err(ConfigError::AmbiguousExtension),
        }
    }
}
