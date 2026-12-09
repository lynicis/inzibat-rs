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
