use super::thirdparty;
use crate::filenames::extension_from_url;
use crate::models::{format_size, Track};
use reqwest::Client;
use serde_json::{json, Value};
use std::time::Duration;

const API: &str = "http://yinyueku.cn/api.php";

pub fn make_id(source: &str, id: &str, sign: &str, lyric_id: &str, pic_id: &str) -> String {
    if pic_id.is_empty() {
        format!("{source}#{id}#{sign}#{lyric_id}")
    } else {
        format!("{source}#{id}#{sign}#{lyric_id}#{pic_id}")
    }
}

fn value_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

pub fn parse_id(song_id: &str) -> [String; 5] {
    let parts = song_id.splitn(5, '#').collect::<Vec<_>>();
    let mut out: [String; 5] = Default::default();
    for (i, part) in parts.into_iter().take(5).enumerate() {
        out[i] = part.to_string();
    }
    out
}

pub fn parse_search(body: &str) -> Vec<Track> {
    let root: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let Some(items) = root.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let id_owned = item.get("id").map(value_text).unwrap_or_default();
            let id = id_owned.as_str();
            let source = item.get("source").and_then(Value::as_str).unwrap_or("");
            if id.is_empty() || source.is_empty() {
                return None;
            }
            let sign = item.get("sign").and_then(Value::as_str).unwrap_or("");
            let lyric_owned = item.get("lyric_id").map(value_text).unwrap_or_default();
            let lyric_id = if lyric_owned.is_empty() {
                id
            } else {
                lyric_owned.as_str()
            };
            let pic_owned = item.get("pic_id").map(value_text).unwrap_or_default();
            let pic_id = pic_owned.as_str();
            let artist = item
                .get("artist")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .filter(|v| !v.is_empty())
                        .collect::<Vec<_>>()
                        .join("/")
                })
                .unwrap_or_default();
            let title = item.get("name").and_then(Value::as_str).unwrap_or("");
            if title.is_empty() {
                return None;
            }
            let album = item.get("album").and_then(Value::as_str).unwrap_or("");
            let composite = make_id(source, id, sign, lyric_id, pic_id);
            Some(Track::empty(composite, title, artist, album, "yinyueku"))
        })
        .collect()
}

pub async fn search(client: &Client, keyword: &str, limit: u32) -> Result<Vec<Track>, String> {
    let count = limit.to_string();
    let response = client
        .post(API)
        .timeout(Duration::from_secs(12))
        .form(&[
            ("types", "search"),
            ("count", count.as_str()),
            ("pages", "1"),
            ("name", keyword),
        ])
        .send()
        .await
        .map_err(|e| format!("音乐库搜索网络错误：{e:?}"))?;
    if !response.status().is_success() {
        return Err(format!("音乐库搜索返回 HTTP {}", response.status()));
    }
    let body = response
        .text()
        .await
        .map_err(|e| format!("音乐库响应读取失败：{e}"))?;
    Ok(parse_search(&body))
}

pub fn parse_url(body: &str) -> String {
    let trimmed = body.trim();
    if let Ok(root) = serde_json::from_str::<Value>(trimmed) {
        let link = root.get("url").and_then(Value::as_str).unwrap_or("").trim();
        if link.starts_with("http") {
            return link.to_string();
        }
    } else if trimmed.starts_with("http") {
        return trimmed.to_string();
    }
    String::new()
}

pub async fn direct_url(client: &Client, song_id: &str) -> String {
    let parts = parse_id(song_id);
    if parts[0].is_empty() || parts[1].is_empty() {
        return String::new();
    }
    let response = client
        .post(API)
        .timeout(Duration::from_secs(7))
        .form(&[
            ("types", "url"),
            ("id", parts[1].as_str()),
            ("source", parts[0].as_str()),
            ("sign", parts[2].as_str()),
        ])
        .send()
        .await;
    let Ok(response) = response else {
        return String::new();
    };
    if !response.status().is_success() {
        return String::new();
    }
    parse_url(&response.text().await.unwrap_or_default())
}

pub async fn cover_url(client: &Client, song_id: &str) -> String {
    let parts = parse_id(song_id);
    if parts[0].is_empty() || parts[1].is_empty() || parts[2].is_empty() || parts[4].is_empty() {
        return String::new();
    }
    let response = client
        .post(API)
        .timeout(Duration::from_secs(6))
        .form(&[
            ("types", "pic"),
            ("id", parts[4].as_str()),
            ("source", parts[0].as_str()),
            ("song", parts[1].as_str()),
            ("sign", parts[2].as_str()),
        ])
        .send()
        .await;
    let Ok(response) = response else {
        return String::new();
    };
    if !response.status().is_success() {
        return String::new();
    }
    let root: Value = response.json().await.unwrap_or(Value::Null);
    let link = root.get("url").and_then(Value::as_str).unwrap_or("");
    if link.is_empty() {
        return String::new();
    }
    format!("{}?param=500y500", link.split('?').next().unwrap_or(link))
}

pub async fn probe(client: &Client, track: &mut Track) {
    let id = track.id.clone();
    let (link, cover) = tokio::join!(direct_url(client, &id), cover_url(client, &id));
    if !cover.is_empty() {
        track.cover_url = cover;
    }
    if link.is_empty() {
        return;
    }
    track.url = link.clone();
    let ext = extension_from_url(&link);
    if !ext.is_empty() {
        track.format = ext;
    }
    let size = tokio::time::timeout(
        Duration::from_secs(8),
        thirdparty::remote_len(client, &link),
    )
    .await
    .unwrap_or(0);
    if size > 0 {
        track.size_bytes = size;
        track.size_text = format_size(size);
    }
}

pub fn protocol_payload_preview() -> Value {
    json!({"types":"search","pages":"1"})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compound_id_roundtrips() {
        let id = make_id("netease", "5257138", "sign==", "5257138", "pic9");
        assert_eq!(
            parse_id(&id),
            ["netease", "5257138", "sign==", "5257138", "pic9"]
        );
        let old = make_id("kugou", "7", "s", "7", "");
        assert_eq!(parse_id(&old), ["kugou", "7", "s", "7", ""]);
    }

    #[test]
    fn parses_search_array() {
        let body = r#"[{"id":"5257138","name":"屋顶","artist":["周杰伦","温岚"],"album":"男女情歌","source":"netease","sign":"abc","lyric_id":"5257138","pic_id":"99"}]"#;
        let tracks = parse_search(body);
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, "netease#5257138#abc#5257138#99");
        assert_eq!(tracks[0].artist, "周杰伦/温岚");
        assert_eq!(tracks[0].duration_sec, 0);
    }

    #[test]
    fn parses_url_responses() {
        assert_eq!(parse_url(r#"{"url":"https://x/a.mp3"}"#), "https://x/a.mp3");
        assert_eq!(parse_url(r#"{"url":"None"}"#), "");
        assert_eq!(parse_url("http://x/b.flac"), "http://x/b.flac");
    }
}
