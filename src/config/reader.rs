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
        let abs_path =
            super::path::resolve_absolute_path(filename).map_err(ConfigError::FileOpen)?;
        let data = fs::read(&abs_path).map_err(ConfigError::FileOpen)?;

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_file_format_reader_new_json() {
        assert!(FileFormatReader::new(".json").is_ok());
    }

    #[test]
    fn test_file_format_reader_new_yaml() {
        assert!(FileFormatReader::new(".yaml").is_ok());
    }

    #[test]
    fn test_file_format_reader_new_yml() {
        assert!(FileFormatReader::new(".yml").is_ok());
    }

    #[test]
    fn test_file_format_reader_new_toml() {
        assert!(FileFormatReader::new(".toml").is_ok());
    }

    #[test]
    fn test_file_format_reader_new_unknown() {
        assert!(FileFormatReader::new(".xml").is_err());
        assert!(FileFormatReader::new(".csv").is_err());
        assert!(FileFormatReader::new("").is_err());
    }

    #[test]
    fn test_read_json_file() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(f, r#"{{"serverPort": 3000, "routes": []}}"#).unwrap();

        let reader = FileFormatReader::new(".json").unwrap();
        let cfg = reader.read(f.path().to_str().unwrap()).unwrap();
        assert_eq!(cfg.server_port, 3000);
        assert!(cfg.routes.is_empty());
    }

    #[test]
    fn test_read_yaml_file() {
        let mut f = tempfile::NamedTempFile::with_suffix(".yaml").unwrap();
        write!(f, "serverPort: 4000\nroutes: []\n").unwrap();

        let reader = FileFormatReader::new(".yaml").unwrap();
        let cfg = reader.read(f.path().to_str().unwrap()).unwrap();
        assert_eq!(cfg.server_port, 4000);
    }

    #[test]
    fn test_read_toml_file() {
        let mut f = tempfile::NamedTempFile::with_suffix(".toml").unwrap();
        write!(f, "serverPort = 5000\nroutes = []\n").unwrap();

        let reader = FileFormatReader::new(".toml").unwrap();
        let cfg = reader.read(f.path().to_str().unwrap()).unwrap();
        assert_eq!(cfg.server_port, 5000);
    }

    #[test]
    fn test_read_invalid_json() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(f, "not valid json").unwrap();

        let reader = FileFormatReader::new(".json").unwrap();
        let result = reader.read(f.path().to_str().unwrap());
        assert!(result.is_err());
    }

    #[test]
    fn test_read_nonexistent_file() {
        let reader = FileFormatReader::new(".json").unwrap();
        let result = reader.read("/tmp/inzibat_test_nonexistent_12345.json");
        assert!(result.is_err());
    }

    #[test]
    fn test_read_json_with_routes() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(
            f,
            r#"{{
                "serverPort": 8080,
                "routes": [
                    {{
                        "method": "GET",
                        "path": "/test",
                        "fakeResponse": {{"statusCode": 200, "headers": {{}}, "body": {{"key": "value"}}}}
                    }}
                ]
            }}"#
        )
        .unwrap();

        let reader = FileFormatReader::new(".json").unwrap();
        let cfg = reader.read(f.path().to_str().unwrap()).unwrap();
        assert_eq!(cfg.routes.len(), 1);
        assert_eq!(cfg.routes[0].method, "GET");
        assert_eq!(cfg.routes[0].path, "/test");
    }
}
