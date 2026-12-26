use std::path::{Path, PathBuf};

const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn sanitize_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        let invalid =
            ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*');
        out.push(if invalid { '_' } else { ch });
    }
    let mut out = out.trim().trim_end_matches(['.', ' ']).to_string();
    if out.is_empty() {
        out = "未命名".to_string();
    }
    let upper = out.to_uppercase();
    if RESERVED.iter().any(|name| upper == *name) {
        out.insert(0, '_');
    }
    if out.chars().count() > 120 {
        out = out
            .chars()
            .take(120)
            .collect::<String>()
            .trim_end()
            .to_string();
    }
    out
}

pub fn base_name(title: &str, artist: &str, order: &str) -> String {
    let title = title.trim();
    let artist = artist.trim();
    let raw = match (title.is_empty(), artist.is_empty()) {
        (true, true) => "未命名".to_string(),
        (false, true) => title.to_string(),
        (true, false) => artist.to_string(),
        (false, false) if order == "artist_name" => format!("{artist} - {title}"),
        (false, false) => format!("{title} - {artist}"),
    };
    sanitize_component(&raw)
}

pub fn extension_from_url(url: &str) -> String {
    let without_query = url.split(['?', '#']).next().unwrap_or(url).to_lowercase();
    for ext in [
        "flac", "mp3", "m4a", "ogg", "wav", "ape", "wma", "aac", "opus",
    ] {
        if without_query.ends_with(&format!(".{ext}")) {
            return ext.to_string();
        }
    }
    String::new()
}

pub fn unique_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let ext = ext.trim_start_matches('.');
    let first = if ext.is_empty() {
        dir.join(stem)
    } else {
        dir.join(format!("{stem}.{ext}"))
    };
    if !first.exists() {
        return first;
    }
    for n in 2..10_000 {
        let candidate = if ext.is_empty() {
            dir.join(format!("{stem} ({n})"))
        } else {
            dir.join(format!("{stem} ({n}).{ext}"))
        };
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{stem}-{}", uuid::Uuid::new_v4().simple()))
}

pub fn sidecar(path: &Path, ext: &str) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "untitled".to_string());
    path.with_file_name(format!("{stem}.{}", ext.trim_start_matches('.')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_windows_and_unicode_names() {
        assert_eq!(sanitize_component("  晴天?:*  "), "晴天___");
        assert_eq!(sanitize_component("CON"), "_CON");
        assert_eq!(sanitize_component("a/b\\c"), "a_b_c");
        assert!(!sanitize_component(&"歌".repeat(200))
            .chars()
            .count()
            .gt(&120));
    }

    #[test]
    fn builds_two_name_orders() {
        assert_eq!(base_name("晴天", "周杰伦", "name_artist"), "晴天 - 周杰伦");
        assert_eq!(base_name("晴天", "周杰伦", "artist_name"), "周杰伦 - 晴天");
        assert_eq!(base_name("", "周杰伦", "name_artist"), "周杰伦");
    }

    #[test]
    fn extracts_real_extension() {
        assert_eq!(extension_from_url("https://a/x.FLAC?q=1"), "flac");
        assert_eq!(extension_from_url("https://a/x.m4a#frag"), "m4a");
        assert_eq!(extension_from_url("https://a/noext"), "");
    }
}
