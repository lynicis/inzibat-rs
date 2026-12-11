use std::collections::HashMap;
use std::fs;

#[allow(dead_code)]
use super::error::ConfigError;
use super::model::HttpBody;

#[allow(dead_code)]
pub fn load_headers_from_file(
    file_path: &str,
) -> Result<HashMap<String, Vec<String>>, ConfigError> {
    let data = read_file(file_path)?;
    let map: HashMap<String, String> =
        serde_json::from_slice(&data).map_err(|_| ConfigError::Unmarshalling)?;

    let mut headers = HashMap::new();
    for (key, value) in map {
        headers.insert(key, vec![value]);
    }
    Ok(headers)
}

#[allow(dead_code)]
pub fn load_body_from_file(file_path: &str) -> Result<HttpBody, ConfigError> {
    let data = read_file(file_path)?;
    serde_json::from_slice(&data).map_err(|_| ConfigError::Unmarshalling)
}

#[allow(dead_code)]
pub fn load_body_string_from_file(file_path: &str) -> Result<String, ConfigError> {
    let data = read_file(file_path)?;
    String::from_utf8(data).map_err(|_| ConfigError::Unmarshalling)
}

#[allow(dead_code)]
fn read_file(file_path: &str) -> Result<Vec<u8>, ConfigError> {
    let abs_path = super::path::resolve_absolute_path(file_path).map_err(ConfigError::FileOpen)?;
    fs::read(&abs_path).map_err(ConfigError::FileRead)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_load_headers_from_file() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(
            f,
            r#"{{"X-Custom": "value1", "Authorization": "Bearer token"}}"#
        )
        .unwrap();

        let headers = load_headers_from_file(f.path().to_str().unwrap()).unwrap();
        assert_eq!(
            headers.get("X-Custom").unwrap(),
            &vec!["value1".to_string()]
        );
        assert_eq!(
            headers.get("Authorization").unwrap(),
            &vec!["Bearer token".to_string()]
        );
    }

    #[test]
    fn test_load_body_from_file() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(f, r#"{{"key": "value", "num": 42}}"#).unwrap();

        let body = load_body_from_file(f.path().to_str().unwrap()).unwrap();
        assert_eq!(body.get("key").unwrap(), &serde_json::json!("value"));
        assert_eq!(body.get("num").unwrap(), &serde_json::json!(42));
    }

    #[test]
    fn test_load_body_string_from_file() {
        let mut f = tempfile::NamedTempFile::with_suffix(".txt").unwrap();
        write!(f, "Hello, World!").unwrap();

        let body = load_body_string_from_file(f.path().to_str().unwrap()).unwrap();
        assert_eq!(body, "Hello, World!");
    }

    #[test]
    fn test_load_headers_invalid_json() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(f, "not json").unwrap();

        let result = load_headers_from_file(f.path().to_str().unwrap());
        assert!(result.is_err());
    }

    #[test]
    fn test_load_body_invalid_json() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(f, "not json").unwrap();

        let result = load_body_from_file(f.path().to_str().unwrap());
        assert!(result.is_err());
    }

    #[test]
    fn test_load_nonexistent_file() {
        let result = load_headers_from_file("/tmp/inzibat_test_nonexistent_99999.json");
        assert!(result.is_err());
    }
}
