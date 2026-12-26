use crate::{
    filenames::{base_name, sanitize_component, sidecar},
    models::HistoryEntry,
    paths,
    settings::atomic_write,
};
use std::{fs, path::Path, sync::Mutex};

pub const MAX_ITEMS: usize = 500;
static HISTORY_LOCK: Mutex<()> = Mutex::new(());

pub fn history_file() -> std::path::PathBuf {
    paths::config_dir().join("history.json")
}

pub fn load() -> Vec<HistoryEntry> {
    let Ok(text) = fs::read_to_string(history_file()) else {
        return Vec::new();
    };
    let Ok(mut items) = serde_json::from_str::<Vec<HistoryEntry>>(&text) else {
        return Vec::new();
    };
    items.truncate(MAX_ITEMS);
    items
}

pub fn save(items: &[HistoryEntry]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    atomic_write(&history_file(), json.as_bytes())
}

pub fn append(mut entries: Vec<HistoryEntry>) -> Result<Vec<HistoryEntry>, String> {
    if entries.is_empty() {
        return Ok(load());
    }
    let _guard = HISTORY_LOCK.lock().map_err(|_| "历史记录锁不可用")?;
    entries.append(&mut load());
    entries.truncate(MAX_ITEMS);
    save(&entries)?;
    Ok(entries)
}

pub fn clear() -> Result<(), String> {
    let _guard = HISTORY_LOCK.lock().map_err(|_| "历史记录锁不可用")?;
    save(&[])
}

pub fn remove(id: &str) -> Result<Vec<HistoryEntry>, String> {
    let _guard = HISTORY_LOCK.lock().map_err(|_| "历史记录锁不可用")?;
    let mut items = load();
    items.retain(|entry| entry.id != id);
    save(&items)?;
    Ok(items)
}

pub fn batch_rename(order: &str) -> Result<(Vec<HistoryEntry>, usize, usize), String> {
    let _guard = HISTORY_LOCK.lock().map_err(|_| "历史记录锁不可用")?;
    let mut items = load();
    let mut renamed = 0usize;
    let mut skipped = 0usize;
    for entry in &mut items {
        let src = Path::new(&entry.path);
        if entry.path.is_empty() || !src.is_file() {
            skipped += 1;
            continue;
        }
        let stem = base_name(&entry.title, &entry.artist, order);
        let Some(ext) = src.extension().and_then(|s| s.to_str()) else {
            skipped += 1;
            continue;
        };
        let parent = src.parent().unwrap_or_else(|| Path::new("."));
        let dst = parent.join(format!("{stem}.{ext}"));
        if dst == src {
            renamed += 1;
            continue;
        }
        if dst.exists() {
            skipped += 1;
            continue;
        }
        if fs::rename(src, &dst).is_err() {
            skipped += 1;
            continue;
        }
        for side_ext in ["lrc", "lrcx", "jpg", "png"] {
            let old_side = sidecar(src, side_ext);
            let new_side = sidecar(&dst, side_ext);
            if old_side.exists() && !new_side.exists() {
                let _ = fs::rename(old_side, new_side);
            }
        }
        entry.path = dst.to_string_lossy().into_owned();
        renamed += 1;
    }
    save(&items)?;
    Ok((items, renamed, skipped))
}

fn strip_word_tags(line: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for ch in line.chars() {
        match ch {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_string()
}

pub fn normalize_lyric(text: &str) -> (String, Option<String>) {
    let has_tags = text.contains('<') && text.contains('>');
    let mut clean = String::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        clean.push_str(&strip_word_tags(line));
        clean.push_str("\r\n");
    }
    let wordy = has_tags.then(|| {
        text.lines()
            .filter(|line| !line.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\r\n")
            + "\r\n"
    });
    (clean, wordy)
}

pub fn clean_old_lyrics(out_dir: &Path) -> Result<usize, String> {
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let mut count = 0usize;
    for entry in fs::read_dir(out_dir).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.eq_ignore_ascii_case("lrc"))
            != Some(true)
        {
            continue;
        }
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => continue,
        };
        let (clean, wordy) = normalize_lyric(&text);
        if clean.is_empty() || clean == text {
            continue;
        }
        if let Some(wordy) = wordy {
            let word_path = sidecar(&path, "lrcx");
            if !word_path.exists() {
                fs::write(&word_path, wordy).map_err(|e| e.to_string())?;
            }
        }
        atomic_write(&path, clean.as_bytes())?;
        count += 1;
    }
    Ok(count)
}

pub fn build_for_rename(title: &str, artist: &str, order: &str) -> String {
    sanitize_component(&base_name(title, artist, order))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_word_tags_into_clean_and_sidecar() {
        let raw = "[00:01.00]<0,0>你<10,0>好<20,0>\r\n[00:01.00]<0,0>Hello\r\n";
        let (clean, wordy) = normalize_lyric(raw);
        assert_eq!(clean, "[00:01.00]你好\r\n[00:01.00]Hello\r\n");
        assert!(wordy.unwrap().contains("<10,0>"));
    }

    #[test]
    fn no_word_tags_has_no_sidecar() {
        let (clean, wordy) = normalize_lyric("[00:01.00]你好\r\n");
        assert_eq!(clean, "[00:01.00]你好\r\n");
        assert!(wordy.is_none());
    }
}
