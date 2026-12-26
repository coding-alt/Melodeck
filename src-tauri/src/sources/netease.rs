use super::crypto::netease_weapi_body;
use crate::models::{format_size, Track};
use reqwest::{header, Client};
use serde_json::{json, Value};
use std::collections::HashMap;

const BASE: &str = "https://music.163.com";
const SEARCH_PATH: &str = "/weapi/search/get?csrf_token=";
const URL_PATH: &str = "/weapi/song/enhance/player/url/v1?csrf_token=";
const LEVEL: &str = "exhigh";

async fn post_weapi(client: &Client, path: &str, payload: &str) -> Result<Value, String> {
    let response = client
        .post(format!("{BASE}{path}"))
        .header(header::REFERER, format!("{BASE}/"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(netease_weapi_body(payload))
        .send()
        .await
        .map_err(|e| format!("网易云网络错误：{e}"))?;
    if !response.status().is_success() {
        return Err(format!("网易云返回 HTTP {}", response.status()));
    }
    response
        .json::<Value>()
        .await
        .map_err(|e| format!("网易云响应解析失败：{e}"))
}

fn artists_of(item: &Value) -> String {
    let list = item
        .get("artists")
        .or_else(|| item.get("ar"))
        .and_then(Value::as_array);
    list.map(|items| {
        items
            .iter()
            .filter_map(|a| a.get("name").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("/")
    })
    .unwrap_or_default()
}

fn album_of(item: &Value) -> String {
    item.get("album")
        .or_else(|| item.get("al"))
        .and_then(|a| a.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

pub fn parse_search(body: &str) -> Vec<Track> {
    let root: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let Some(songs) = root.pointer("/result/songs").and_then(Value::as_array) else {
        return Vec::new();
    };
    songs
        .iter()
        .filter_map(|item| {
            let id = item
                .get("id")
                .and_then(|v| {
                    v.as_u64()
                        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
                })
                .filter(|v| *v > 0)?
                .to_string();
            let title = item.get("name").and_then(Value::as_str).unwrap_or("");
            if title.is_empty() {
                return None;
            }
            let mut ms = item.get("duration").and_then(Value::as_u64).unwrap_or(0);
            if ms == 0 {
                ms = item.get("dt").and_then(Value::as_u64).unwrap_or(0);
            }
            let mut track = Track::empty(id, title, artists_of(item), album_of(item), "netease");
            track.duration_sec = (ms / 1000) as u32;
            Some(track)
        })
        .collect()
}

fn batch_covers_payload(ids: &[String]) -> String {
    let items = ids
        .iter()
        .map(|id| format!("{{\"id\":{id}}}"))
        .collect::<Vec<_>>()
        .join(",");
    format!("[{items}]")
}

fn cover_with_size(pic: &str) -> String {
    if pic.is_empty() {
        return String::new();
    }
    let base = pic.split('?').next().unwrap_or(pic);
    format!("{base}?param=500y500")
}

async fn batch_covers(client: &Client, ids: &[String]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if ids.is_empty() {
        return out;
    }
    let payload = batch_covers_payload(ids);
    let Ok(response) = client
        .get(format!("{BASE}/api/v3/song/detail"))
        .header(header::REFERER, format!("{BASE}/"))
        .query(&[("c", payload.as_str())])
        .send()
        .await
    else {
        return out;
    };
    let Ok(root) = response.json::<Value>().await else {
        return out;
    };
    let Some(songs) = root.get("songs").and_then(Value::as_array) else {
        return out;
    };
    for item in songs {
        let Some(id) = item.get("id").and_then(Value::as_u64) else {
            continue;
        };
        let pic = item
            .pointer("/al/picUrl")
            .or_else(|| item.pointer("/album/picUrl"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if !pic.is_empty() {
            out.insert(id.to_string(), cover_with_size(pic));
        }
    }
    out
}

fn batch_sizes_payload(ids: &[String]) -> String {
    let joined = ids.join(",");
    json!({"ids": format!("[{joined}]"), "level": LEVEL, "encodeType": "mp3"}).to_string()
}

async fn batch_sizes(client: &Client, ids: &[String]) -> HashMap<String, u64> {
    let mut out = HashMap::new();
    if ids.is_empty() {
        return out;
    }
    let Ok(root) = post_weapi(client, URL_PATH, &batch_sizes_payload(ids)).await else {
        return out;
    };
    let Some(data) = root.get("data").and_then(Value::as_array) else {
        return out;
    };
    for item in data {
        let id = item
            .get("id")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .to_string();
        let size = item.get("size").and_then(Value::as_u64).unwrap_or(0);
        if id != "0" && size > 0 {
            out.insert(id, size);
        }
    }
    out
}

pub async fn search(client: &Client, keyword: &str, limit: u32) -> Result<Vec<Track>, String> {
    let payload = json!({
        "s": keyword,
        "type": "1",
        "limit": limit.to_string(),
        "offset": "0"
    })
    .to_string();
    let root = post_weapi(client, SEARCH_PATH, &payload).await?;
    if root.get("code").and_then(Value::as_i64) != Some(200) {
        return Err("网易云搜索被限流或返回异常".to_string());
    }
    let mut tracks = parse_search(&root.to_string());
    if tracks.is_empty() {
        return Ok(tracks);
    }
    let ids = tracks.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
    let (covers, sizes) = tokio::join!(batch_covers(client, &ids), batch_sizes(client, &ids));
    for track in &mut tracks {
        if let Some(cover) = covers.get(&track.id) {
            track.cover_url = cover.clone();
        }
        if let Some(size) = sizes.get(&track.id) {
            track.format = "mp3".to_string();
            track.size_bytes = *size;
            track.size_text = format_size(*size);
            track.normalized_availability();
        }
    }
    Ok(tracks)
}

pub async fn direct_url(client: &Client, song_id: &str) -> String {
    let payload = json!({
        "ids": format!("[{song_id}]"),
        "level": LEVEL,
        "encodeType": "mp3"
    })
    .to_string();
    let Ok(root) = post_weapi(client, URL_PATH, &payload).await else {
        return String::new();
    };
    let Some(data) = root.get("data").and_then(Value::as_array) else {
        return String::new();
    };
    data.iter()
        .find(|item| {
            item.get("id")
                .and_then(Value::as_u64)
                .map(|v| v.to_string())
                == Some(song_id.to_string())
        })
        .and_then(|item| item.get("url"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_new_and_old_schemas() {
        let body = r#"{"code":200,"result":{"songs":[{"id":509781655,"name":"想你就写信 (Live)","ar":[{"name":"周杰伦"},{"name":"李硕"}],"al":{"name":"中国新歌声"},"dt":254000}]}}"#;
        let tracks = parse_search(body);
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, "509781655");
        assert_eq!(tracks[0].artist, "周杰伦/李硕");
        assert_eq!(tracks[0].album, "中国新歌声");
        assert_eq!(tracks[0].duration_sec, 254);
    }

    #[test]
    fn batch_payload_matches_protocol_shape() {
        assert_eq!(
            batch_sizes_payload(&["1".into(), "2".into()]),
            r#"{"encodeType":"mp3","ids":"[1,2]","level":"exhigh"}"#
        );
        assert_eq!(
            batch_covers_payload(&["1".into(), "2".into()]),
            "[{\"id\":1},{\"id\":2}]"
        );
    }
}
