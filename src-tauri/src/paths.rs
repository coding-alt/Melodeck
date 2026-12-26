use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| std::env::temp_dir().join("melodeck-config"))
        .join("Melodeck")
}

pub fn cache_root() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| std::env::temp_dir().join("melodeck-cache"))
        .join("Melodeck")
}

pub fn default_out_dir() -> PathBuf {
    dirs::audio_dir()
        .or_else(dirs::download_dir)
        .or_else(dirs::home_dir)
        .unwrap_or_else(std::env::temp_dir)
        .join("Melodeck")
}

pub fn default_cache_dir() -> PathBuf {
    cache_root().join("streams")
}
