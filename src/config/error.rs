use thiserror::Error;

#[allow(dead_code)]
#[derive(Error, Debug)]
pub enum ConfigError {
    #[error("error occurred while reading config file")]
    ReadFile,
    #[error("error occurred while unmarshalling config file")]
    Unmarshalling,
    #[error("send body with GET http method")]
    GetSendBody,
    #[error("ambiguous file extension")]
    AmbiguousExtension,
    #[error("failed to open file: {0}")]
    FileOpen(#[source] std::io::Error),
    #[error("failed to read file: {0}")]
    FileRead(#[source] std::io::Error),
    #[error("failed to resolve config path: {0}")]
    PathResolve(String),
    #[error("failed to get home directory")]
    HomeDir,
    #[error("validation error: {0}")]
    Validation(String),
    #[error("failed to write config: {0}")]
    Write(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_display_read_file() {
        assert_eq!(
            ConfigError::ReadFile.to_string(),
            "error occurred while reading config file"
        );
    }

    #[test]
    fn test_display_unmarshalling() {
        assert_eq!(
            ConfigError::Unmarshalling.to_string(),
            "error occurred while unmarshalling config file"
        );
    }

    #[test]
    fn test_display_get_send_body() {
        assert_eq!(
            ConfigError::GetSendBody.to_string(),
            "send body with GET http method"
        );
    }

    #[test]
    fn test_display_ambiguous_extension() {
        assert_eq!(
            ConfigError::AmbiguousExtension.to_string(),
            "ambiguous file extension"
        );
    }

    #[test]
    fn test_display_file_open() {
        let err =
            ConfigError::FileOpen(std::io::Error::new(std::io::ErrorKind::NotFound, "no file"));
        assert!(err.to_string().contains("failed to open file"));
    }

    #[test]
    fn test_display_file_read() {
        let err = ConfigError::FileRead(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "denied",
        ));
        assert!(err.to_string().contains("failed to read file"));
    }

    #[test]
    fn test_display_path_resolve() {
        let err = ConfigError::PathResolve("bad path".into());
        assert_eq!(err.to_string(), "failed to resolve config path: bad path");
    }

    #[test]
    fn test_display_home_dir() {
        assert_eq!(
            ConfigError::HomeDir.to_string(),
            "failed to get home directory"
        );
    }

    #[test]
    fn test_display_validation() {
        let err = ConfigError::Validation("invalid port".into());
        assert_eq!(err.to_string(), "validation error: invalid port");
    }

    #[test]
    fn test_display_write() {
        let err = ConfigError::Write("disk full".into());
        assert_eq!(err.to_string(), "failed to write config: disk full");
    }
}
