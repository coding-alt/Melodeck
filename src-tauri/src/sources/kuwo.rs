use crate::models::Track;
use reqwest::Client;
use serde_json::Value;

const SEARCH_BASE: &str = "http://www.kuwo.cn/search/searchMusicBykeyWord";
const SIGNED_URL: &str = "http://nmobi.kuwo.cn/mobi.s?f=web&type=convert_url_with_sign";
const SIGNED_SOURCES: [&str; 4] = [
    "kwplayerhd_ar_4.3.0.8_tianbao_T1A_qirui.apk",
    "kwplayercar_ar_6.0.0.9_B_jiakong_vh.apk",
    "kwplayercar_ar_6.0.1.0_apk_keluze.apk",
    "kwplayer_ar_4.4.2.7_B_nuoweida_vh.apk",
];

fn field_of<'a>(text: &'a str, key: &str) -> &'a str {
    let needle = format!("{key}:");
    let Some(pos) = text.find(&needle) else {
        return "";
    };
    let rest = &text[pos + needle.len()..];
    let end = rest.find([',', ';']).unwrap_or(rest.len());
    rest[..end].trim()
}

pub fn parse_cell_size(raw: &str) -> Option<u64> {
    let lower = raw.trim().to_ascii_lowercase();
    let (number, factor) = if let Some(value) = lower.strip_suffix("kb") {
        (value.trim(), 1024.0_f64)
    } else if let Some(value) = lower.strip_suffix("mb") {
        (value.trim(), 1_048_576.0_f64)
    } else if let Some(value) = lower.strip_suffix("gb") {
        (value.trim(), 1_073_741_824.0_f64)
    } else if let Some(value) = lower.strip_suffix('b') {
        (value.trim(), 1.0_f64)
    } else {
        return None;
    };
    number.parse::<f64>().ok().map(|v| (v * factor) as u64)
}

fn best_minfo(minfo: &str) -> (String, String, u64) {
    let mut best_size = 0u64;
    let mut best_format = String::new();
    let mut best_size_text = String::new();
    for level in minfo.split(';').filter(|v| !v.trim().is_empty()) {
        let size_text = field_of(level, "size").trim();
        let Some(size) = parse_cell_size(size_text) else {
            continue;
        };
        if size >= best_size {
            best_size = size;
            best_format = field_of(level, "format").to_ascii_lowercase();
            best_size_text = normalize_size_text(size_text);
        }
    }
    (best_format, best_size_text, best_size)
}

fn normalize_size_text(raw: &str) -> String {
    let text = raw.trim();
    let lower = text.to_ascii_lowercase();
    for suffix in ["kb", "mb", "gb"] {
        if lower.ends_with(suffix) {
            return format!(
                "{} {}",
                text[..text.len() - 2].trim(),
                suffix.to_ascii_uppercase()
            );
        }
    }
    text.to_string()
}

fn cover_from_short(short: &str) -> String {
    let s = short.trim();
    if s.is_empty() {
        return String::new();
    }
    if s.starts_with("http://") || s.starts_with("https://") {
        return s.to_string();
    }
    let s = if let Some(rest) = s.strip_prefix("120/") {
        format!("500/{rest}")
    } else {
        s.to_string()
    };
    format!("https://img2.kuwo.cn/star/albumcover/{s}")
}

pub fn parse_search(body: &str) -> Vec<Track> {
    let root: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let Some(items) = root.get("abslist").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let id = item
                .get("MUSICRID")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim_start_matches("MUSIC_")
                .to_string();
            if id.is_empty() {
                return None;
            }
            let title = item
                .get("SONGNAME")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if title.is_empty() {
                return None;
            }
            let artist = item
                .get("ARTIST")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let album = item
                .get("ALBUM")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let duration = item
                .get("DURATION")
                .and_then(|v| {
                    v.as_u64()
                        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
                })
                .unwrap_or(0) as u32;
            let minfo = item.get("MINFO").and_then(Value::as_str).unwrap_or("");
            let (format, size_text, size_bytes) = best_minfo(minfo);
            let cover = cover_from_short(
                item.get("web_albumpic_short")
                    .and_then(Value::as_str)
                    .unwrap_or(""),
            );
            let mut track = Track::empty(id, title, artist, album, "kuwo");
            track.duration_sec = duration;
            track.format = format;
            track.size_text = size_text;
            track.size_bytes = size_bytes;
            track.cover_url = cover;
            track.normalized_availability();
            Some(track)
        })
        .collect()
}

pub async fn search(client: &Client, keyword: &str, limit: u32) -> Result<Vec<Track>, String> {
    let limit_text = limit.to_string();
    let response = client
        .get(SEARCH_BASE)
        .query(&[
            ("vipver", "1"),
            ("client", "kt"),
            ("ft", "music"),
            ("cluster", "0"),
            ("strategy", "2012"),
            ("encoding", "utf8"),
            ("rformat", "json"),
            ("mobi", "1"),
            ("issubtitle", "1"),
            ("show_copyright_off", "1"),
            ("pn", "0"),
            ("rn", &limit_text),
            ("all", keyword),
        ])
        .send()
        .await
        .map_err(|e| format!("酷我搜索网络错误：{e}"))?;
    if !response.status().is_success() {
        return Err(format!("酷我搜索返回 HTTP {}", response.status()));
    }
    let body = response
        .text()
        .await
        .map_err(|e| format!("酷我响应读取失败：{e}"))?;
    Ok(parse_search(&body))
}

fn signed_br(format: &str) -> &'static str {
    match format {
        "flac" | "2000kflac" => "2000kflac",
        "mp3128" | "128kmp3" => "128kmp3",
        _ => "320kmp3",
    }
}

fn playable_format(format: &str) -> bool {
    matches!(
        format.to_ascii_lowercase().as_str(),
        "" | "mp3" | "flac" | "m4a" | "ogg" | "wav" | "ape"
    )
}

async fn signed_url(client: &Client, song_id: &str, format: &str) -> String {
    let br = signed_br(format);
    for source in SIGNED_SOURCES {
        let response = client
            .get(SIGNED_URL)
            .query(&[
                ("br", br),
                ("rid", song_id),
                ("source", source),
                ("user", "0"),
            ])
            .send()
            .await;
        let Ok(response) = response else { continue };
        if !response.status().is_success() {
            continue;
        }
        let Ok(root) = response.json::<Value>().await else {
            continue;
        };
        if root.get("code").and_then(Value::as_i64) != Some(200) {
            continue;
        }
        let Some(data) = root.get("data") else {
            continue;
        };
        let link = data.get("url").and_then(Value::as_str).unwrap_or("");
        let actual_format = data.get("format").and_then(Value::as_str).unwrap_or("");
        let bitrate = data.get("bitrate").and_then(Value::as_i64).unwrap_or(0);
        if !link.starts_with("http")
            || !playable_format(actual_format)
            || bitrate <= 1
            || crate::filenames::extension_from_url(link).is_empty()
        {
            continue;
        }
        return link.to_string();
    }
    String::new()
}

async fn third_party_url(client: &Client, song_id: &str) -> String {
    let apis = [
        format!("http://music.nxinxz.com/kw.php?id={song_id}&level=lossless&type=json"),
        format!("https://musicapi.haitangw.net/music/kw.php?id={song_id}&level=lossless&type=json"),
    ];
    for api in apis {
        let Ok(response) = client.get(api).send().await else {
            continue;
        };
        if !response.status().is_success() {
            continue;
        }
        let Ok(root) = response.json::<Value>().await else {
            continue;
        };
        let link = root
            .get("data")
            .and_then(|v| v.get("url"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if link.starts_with("http") {
            return link.to_string();
        }
    }
    String::new()
}

pub async fn direct_url(client: &Client, song_id: &str) -> String {
    if song_id.is_empty() {
        return String::new();
    }
    let flac = signed_url(client, song_id, "flac").await;
    if !flac.is_empty() {
        return flac;
    }
    let mp3 = signed_url(client, song_id, "mp3").await;
    if !mp3.is_empty() {
        return mp3;
    }
    third_party_url(client, song_id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cell_sizes() {
        assert_eq!(parse_cell_size("43.64Mb"), Some(45_759_856));
        assert_eq!(parse_cell_size("999.06Kb"), Some(1_023_037));
        assert_eq!(parse_cell_size("zpMb"), None);
    }

    #[test]
    fn picks_largest_valid_minfo_tier() {
        let minfo = "level:h,format:mp3,size:7.73Mb;level:z,format:mflac,size:zpMb;level:s,format:flac,size:52.83Mb";
        let (format, size_text, bytes) = best_minfo(minfo);
        assert_eq!(format, "flac");
        assert_eq!(size_text, "52.83 MB");
        assert_eq!(bytes, 55_396_270);
    }

    #[test]
    fn parses_kuwo_response_and_cover() {
        let body = r#"{"abslist":[{"MUSICRID":"MUSIC_123","SONGNAME":"晴天","ARTIST":"周杰伦","ALBUM":"叶惠美","DURATION":269,"MINFO":"level:h,format:mp3,size:7.73Mb","web_albumpic_short":"120/s3s94/93/1.jpg"}]}"#;
        let tracks = parse_search(body);
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, "123");
        assert_eq!(tracks[0].format, "mp3");
        assert_eq!(tracks[0].size_bytes, 8_105_492);
        assert_eq!(
            tracks[0].cover_url,
            "https://img2.kuwo.cn/star/albumcover/500/s3s94/93/1.jpg"
        );
        assert_eq!(tracks[0].availability, "playable");
    }
}
