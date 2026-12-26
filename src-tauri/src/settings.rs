use crate::{models::is_active_source, paths};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub workers: u8,
    pub lyric: bool,
    pub limit: u32,
    pub sources: Vec<String>,
    pub sources_set: bool,
    pub volume: u8,
    pub loop_mode: u8,
    pub outdir: String,
    pub fmt: String,
    pub win_w: u32,
    pub win_h: u32,
    pub cachedir: String,
    pub name_order: String,
    pub font_scale: u8,
    pub lyric_mode: String,
    pub cover: bool,
    pub embed: bool,
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            workers: 4,
            lyric: true,
            limit: 20,
            sources: vec![
                "kuwo".into(),
                "netease".into(),
                "kugou".into(),
                "qq".into(),
                "yinyueku".into(),
            ],
            sources_set: false,
            volume: 80,
            loop_mode: 1,
            outdir: String::new(),
            fmt: String::new(),
            win_w: 1180,
            win_h: 760,
            cachedir: String::new(),
            name_order: "name_artist".into(),
            font_scale: 100,
            lyric_mode: "both".into(),
            cover: true,
            embed: false,
            theme: "system".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimePaths {
    pub config_dir: String,
    pub out_dir: String,
    pub cache_dir: String,
    pub default_out_dir: String,
    pub default_cache_dir: String,
}

impl Settings {
    pub fn clamped(mut self) -> Self {
        self.workers = self.workers.clamp(1, 16);
        self.limit = self.limit.clamp(5, 50);
        self.volume = self.volume.min(100);
        self.loop_mode = self.loop_mode.min(2);
        self.font_scale = self.font_scale.clamp(80, 120);
        self.win_w = if self.win_w == 0 {
            1180
        } else {
            self.win_w.clamp(800, 3840)
        };
        self.win_h = if self.win_h == 0 {
            760
        } else {
            self.win_h.clamp(560, 2160)
        };
        self.sources.retain(|s| is_active_source(s));
        self.sources.sort();
        self.sources.dedup();
        if !matches!(self.name_order.as_str(), "name_artist" | "artist_name") {
            self.name_order = "name_artist".into();
        }
        if !matches!(self.lyric_mode.as_str(), "both" | "orig" | "trans") {
            self.lyric_mode = "both".into();
        }
        if !matches!(self.theme.as_str(), "system" | "light" | "dark") {
            self.theme = "system".into();
        }
        self
    }

    pub fn resolved_out_dir(&self) -> String {
        if self.outdir.trim().is_empty() {
            paths::default_out_dir().to_string_lossy().into_owned()
        } else {
            self.outdir.trim().to_string()
        }
    }

    pub fn resolved_cache_dir(&self) -> String {
        if self.cachedir.trim().is_empty() {
            paths::default_cache_dir().to_string_lossy().into_owned()
        } else {
            self.cachedir.trim().to_string()
        }
    }
}

pub fn config_file() -> std::path::PathBuf {
    paths::config_dir().join("settings.json")
}

pub fn load() -> Settings {
    let raw = fs::read_to_string(config_file())
        .ok()
        .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
        .unwrap_or_default();
    raw.clamped()
}

pub fn save(settings: Settings) -> Result<Settings, String> {
    let settings = settings.clamped();
    let path = config_file();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建配置目录：{e}"))?;
    }
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    atomic_write(&path, json.as_bytes())?;
    Ok(settings)
}

pub fn runtime_paths(settings: &Settings) -> RuntimePaths {
    RuntimePaths {
        config_dir: paths::config_dir().to_string_lossy().into_owned(),
        out_dir: settings.resolved_out_dir(),
        cache_dir: settings.resolved_cache_dir(),
        default_out_dir: paths::default_out_dir().to_string_lossy().into_owned(),
        default_cache_dir: paths::default_cache_dir().to_string_lossy().into_owned(),
    }
}

pub fn atomic_write(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建目录：{e}"))?;
    }
    let temp = path.with_extension(format!("tmp-{}", uuid::Uuid::new_v4().simple()));
    fs::write(&temp, data).map_err(|e| format!("写入临时文件失败：{e}"))?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&temp, path).map_err(|e| {
        let _ = fs::remove_file(&temp);
        format!("替换文件失败：{e}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_and_filters_settings() {
        let s = Settings {
            workers: 0,
            limit: 999,
            sources: vec![
                "qq".into(),
                "removed-source".into(),
                "bad".into(),
                "qq".into(),
            ],
            loop_mode: 9,
            font_scale: 20,
            name_order: "bad".into(),
            ..Default::default()
        }
        .clamped();
        assert_eq!(s.workers, 1);
        assert_eq!(s.limit, 50);
        assert_eq!(s.sources, vec!["qq"]);
        assert_eq!(s.loop_mode, 2);
        assert_eq!(s.font_scale, 80);
        assert_eq!(s.name_order, "name_artist");
    }
}
