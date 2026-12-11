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
    let abs_path =
        super::path::resolve_absolute_path(file_path).map_err(|e| ConfigError::FileOpen(e))?;
    fs::read(&abs_path).map_err(|e| ConfigError::FileRead(e))
}
