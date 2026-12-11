use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

pub struct Config {
    pub dir: PathBuf,
    pub entry_url: String,
    pub cold: bool,
    pub settle: Duration,
    pub trace: bool,
    pub imports: Vec<PathBuf>,
    pub config_path: PathBuf,
}

static CONFIG: OnceLock<Config> = OnceLock::new();

pub fn install(config: Config) {
    let _ = CONFIG.set(config);
}

pub fn get() -> &'static Config {
    CONFIG.get().expect("config is installed before the engine starts")
}

pub fn default_config_path() -> PathBuf {
    default_dir().join("config").join("configuration.lua")
}

pub fn default_dir() -> PathBuf {
    if let Some(base) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(base).join("ferrum");
    }
    match std::env::var_os("HOME") {
        Some(home) => PathBuf::from(home).join(".config").join("ferrum"),
        None => PathBuf::from("."),
    }
}

pub fn resolve_entry(dir: Option<PathBuf>, entry: &Path) -> Result<(PathBuf, PathBuf), String> {
    let dir = dir.unwrap_or_else(default_dir);
    let dir = dir
        .canonicalize()
        .map_err(|e| format!("cannot open {}: {e}", dir.display()))?;
    let entry = dir.join(entry);
    if !entry.is_file() {
        return Err(format!("entry file not found: {}", entry.display()));
    }
    Ok((dir, entry))
}

pub fn file_url(path: &Path) -> String {
    format!("file://{}", path.display())
}
