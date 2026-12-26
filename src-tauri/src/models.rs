use serde::{Deserialize, Serialize};

pub const SOURCE_CATALOG: [(&str, &str, bool, &str); 5] = [
    ("kuwo", "酷我", true, "官方接口与公开兜底"),
    ("netease", "网易云", true, "公开 weapi 与无损兜底"),
    ("kugou", "酷狗", true, "移动搜索与 CDN 取链"),
    ("qq", "QQ 音乐", true, "musicu 搜索与逐级取链"),
    ("yinyueku", "音乐库", true, "聚合站公开接口"),
];

pub fn source_name(id: &str) -> String {
    SOURCE_CATALOG
        .iter()
        .find(|(source, _, _, _)| *source == id)
        .map(|(_, name, _, _)| (*name).to_string())
        .unwrap_or_else(|| id.to_string())
}

pub fn is_active_source(id: &str) -> bool {
    SOURCE_CATALOG
        .iter()
        .any(|(source, _, available, _)| *source == id && *available)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    pub id: String,
    pub name: String,
    pub available: bool,
    pub description: String,
}

pub fn source_catalog() -> Vec<SourceInfo> {
    SOURCE_CATALOG
        .iter()
        .map(|(id, name, available, description)| SourceInfo {
            id: (*id).to_string(),
            name: (*name).to_string(),
            available: *available,
            description: (*description).to_string(),
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_sec: u32,
    pub format: String,
    pub size_text: String,
    pub size_bytes: u64,
    pub source: String,
    pub source_name: String,
    pub url: String,
    pub cover_url: String,
    /// playable | no_link | trial
    pub availability: String,
}

impl Track {
    pub fn empty(
        id: impl Into<String>,
        title: impl Into<String>,
        artist: impl Into<String>,
        album: impl Into<String>,
        source: &str,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            duration_sec: 0,
            format: String::new(),
            size_text: String::new(),
            size_bytes: 0,
            source: source.to_string(),
            source_name: source_name(source),
            url: String::new(),
            cover_url: String::new(),
            availability: "no_link".to_string(),
        }
    }

    pub fn key(&self) -> String {
        format!("{}:{}", self.source, self.id)
    }

    pub fn label(&self) -> String {
        format!("{} - {}", self.title, self.artist)
    }

    pub fn normalized_availability(&mut self) {
        if self.url.is_empty() && self.size_bytes == 0 {
            self.availability = "no_link".to_string();
        } else {
            self.availability = "playable".to_string();
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchSourceEvent {
    pub query_id: String,
    pub source: String,
    pub source_name: String,
    pub tracks: Vec<Track>,
    pub error: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchRequest {
    pub query_id: String,
    pub keyword: String,
    pub sources: Vec<String>,
    pub limit: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadJob {
    pub task_id: String,
    pub track: Track,
    /// download | stream | lyric_only
    pub mode: String,
    pub with_lyric: bool,
    pub with_cover: bool,
    pub embed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadEvent {
    pub task_id: String,
    pub mode: String,
    pub status: String,
    pub received_bytes: u64,
    pub total_bytes: u64,
    pub speed_bps: u64,
    pub path: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub track_key: String,
    pub title: String,
    pub artist: String,
    pub label: String,
    pub format: String,
    pub size_text: String,
    pub status: String,
    pub path: String,
    pub timestamp: u64,
}

impl HistoryEntry {
    pub fn new(
        track: &Track,
        format: impl Into<String>,
        size_text: impl Into<String>,
        status: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            track_key: track.key(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            label: track.label(),
            format: format.into(),
            size_text: size_text.into(),
            status: status.into(),
            path: path.into(),
            timestamp: now,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileItem {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub modified_sec: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapPayload {
    pub settings: crate::settings::Settings,
    pub history: Vec<HistoryEntry>,
    pub downloads: Vec<FileItem>,
    pub sources: Vec<SourceInfo>,
    pub paths: crate::settings::RuntimePaths,
    pub app_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerLoadRequest {
    pub path: String,
    pub autoplay: bool,
    pub start_pos: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSnapshot {
    pub path: String,
    pub playing: bool,
    pub paused: bool,
    pub position: f64,
    pub duration: f64,
    pub volume: f64,
    pub ended_seq: u64,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time: f64,
    pub text: String,
    pub translation: String,
    pub words: Vec<LyricWord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricWord {
    pub time: f64,
    pub duration: f64,
    pub text: String,
}

pub fn format_size(bytes: u64) -> String {
    if bytes == 0 {
        return String::new();
    }
    if bytes >= 1_073_741_824 {
        format!("{:.2} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.2} MB", bytes as f64 / 1_048_576.0)
    } else {
        format!("{} KB", bytes / 1024)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameResult {
    pub history: Vec<HistoryEntry>,
    pub renamed: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanLyricsResult {
    pub count: usize,
}
