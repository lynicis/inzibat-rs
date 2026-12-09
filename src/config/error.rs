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
