use std::path::{Path, PathBuf};

pub fn resolve_absolute_path(file_path: &str) -> Result<PathBuf, std::io::Error> {
    let path = Path::new(file_path);
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        let cwd = std::env::current_dir()?;
        Ok(cwd.join(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_absolute_path_absolute() {
        let result = resolve_absolute_path("/tmp/test.json").unwrap();
        assert_eq!(result, PathBuf::from("/tmp/test.json"));
    }

    #[test]
    fn test_resolve_absolute_path_relative() {
        let result = resolve_absolute_path("test.json").unwrap();
        let cwd = std::env::current_dir().unwrap();
        assert_eq!(result, cwd.join("test.json"));
    }

    #[test]
    fn test_resolve_absolute_path_nested_relative() {
        let result = resolve_absolute_path("config/test.yaml").unwrap();
        let cwd = std::env::current_dir().unwrap();
        assert_eq!(result, cwd.join("config/test.yaml"));
    }
}
