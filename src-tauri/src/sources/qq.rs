use super::thirdparty;
use crate::models::{format_size, Track};
use reqwest::{header, Client};
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

const API: &str = "https://u.y.qq.com/cgi-bin/musicu.fcg";
const MOD_SEARCH: &str = "music.search.SearchCgiService";
const METH_SEARCH: &str = "DoSearchForQQMusicMobile";
const MOD_VKEY: &str = "music.vkey.GetVkey";
const METH_VKEY: &str = "UrlGetVkey";
const CV: &str = "13020508";
const UID: &str = "3931641530";
const GUID: &str = "1000000000";
const FALLBACK_Q36: &str = "6c9d3cd110abca9b16311cee10001e717614";

fn fallback_q36() -> &'static str {
    FALLBACK_Q36
}

fn random_search_id() -> String {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let random = uuid::Uuid::new_v4().as_u128() as u64;
    format!("{}{}", stamp, random)
}

fn comm(ct: u8) -> Value {
    json!({
        "ct": ct,
        "cv": CV,
        "v": CV,
        "QIMEI36": fallback_q36(),
        "tmeAppID": "qqmusic",
        "format": "json",
        "inCharset": "-utf-8",
        "outCharset": "-utf-8",
        "uid": UID,
    })
}

fn tiers() -> [(&'static str, &'static str, &'static str); 5] {
    [
        ("F000", "flac", "size_flac"),
        ("A000", "ape", "size_ape"),
        ("M800", "mp3", "size_320mp3"),
        ("O600", "ogg", "size_192ogg"),
        ("M500", "mp3", "size_128mp3"),
    ]
}

fn ext_from_prefix(prefix: &str) -> &'static str {
    match prefix {
        "F000" => "flac",
        "A000" => "ape",
        "O600" => "ogg",
        _ => "mp3",
    }
}

fn get_int(value: &Value, key: &str) -> i64 {
    value
        .get(key)
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .unwrap_or(0)
}

fn get_str<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn parse_id(song_id: &str) -> (String, String) {
    match song_id.split_once('#') {
        Some((mid, prefix)) if !prefix.is_empty() => (mid.to_string(), prefix.to_string()),
        Some((mid, _)) => (mid.to_string(), "M500".to_string()),
        None => (song_id.to_string(), "M500".to_string()),
    }
}

fn cover_from_album(album_mid: &str) -> String {
    let mid = album_mid.trim();
    if mid.is_empty() {
        String::new()
    } else {
        format!("https://y.gtimg.cn/music/photo_new/T002R500x500M000{mid}.jpg")
    }
}

pub fn parse_search(body: &str) -> Vec<Track> {
    let root: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let key = format!("{MOD_SEARCH}.{METH_SEARCH}");
    let Some(items) = root
        .get(&key)
        .and_then(|m| m.get("data"))
        .and_then(|d| d.get("body"))
        .and_then(|b| b.get("item_song"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let mid = get_str(item, "mid");
            if mid.is_empty() {
                return None;
            }
            let file = item.get("file")?;
            let pay_down = item
                .pointer("/pay/pay_down")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let artist = item
                .get("singer")
                .and_then(Value::as_array)
                .map(|singers| {
                    singers
                        .iter()
                        .filter_map(|s| s.get("name").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join("/")
                })
                .unwrap_or_default();
            let album_obj = item.get("album");
            let album = album_obj
                .map(|a| get_str(a, "name"))
                .unwrap_or("")
                .to_string();
            let album_mid = album_obj
                .map(|a| {
                    let mid = get_str(a, "mid");
                    if mid.is_empty() {
                        get_str(a, "albummid")
                    } else {
                        mid
                    }
                })
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| get_str(item, "albummid"))
                .to_string();

            let mut chosen_prefix = "";
            let mut chosen_ext = "";
            let mut chosen_size = 0u64;
            if pay_down == 0 {
                for (prefix, ext, size_key) in tiers() {
                    let size = get_int(file, size_key).max(0) as u64;
                    if size > 0 {
                        chosen_prefix = prefix;
                        chosen_ext = ext;
                        chosen_size = size;
                        break;
                    }
                }
            }
            let id = format!("{mid}#{chosen_prefix}");
            let mut track = Track::empty(id, get_str(item, "name"), artist, album, "qq");
            track.duration_sec = get_int(item, "interval").max(0) as u32;
            track.format = chosen_ext.to_string();
            track.size_bytes = chosen_size;
            track.size_text = format_size(chosen_size);
            track.cover_url = cover_from_album(&album_mid);
            Some(track)
        })
        .collect()
}

async fn search_once(client: &Client, keyword: &str, limit: u32) -> Vec<Track> {
    let param = json!({
        "searchid": random_search_id(),
        "query": keyword,
        "search_type": 0,
        "num_per_page": limit,
        "page_num": 1,
        "highlight": 1,
        "grp": 1,
    });
    let section = format!("{MOD_SEARCH}.{METH_SEARCH}");
    let body = json!({
        "comm": comm(11),
        section.clone(): {
            "module": MOD_SEARCH,
            "method": METH_SEARCH,
            "param": param,
        }
    });
    let Ok(response) = client
        .post(API)
        .header(header::REFERER, "https://y.qq.com/")
        .header(header::ORIGIN, "https://y.qq.com")
        .json(&body)
        .send()
        .await
    else {
        return Vec::new();
    };
    if !response.status().is_success() {
        return Vec::new();
    }
    let Ok(body) = response.text().await else {
        return Vec::new();
    };
    parse_search(&body)
}

pub async fn search(client: &Client, keyword: &str, limit: u32) -> Result<Vec<Track>, String> {
    let mut wait_ms = 300u64;
    for attempt in 0..4 {
        let tracks = search_once(client, keyword, limit).await;
        if !tracks.is_empty() {
            return Ok(tracks);
        }
        if attempt < 3 {
            tokio::time::sleep(std::time::Duration::from_millis(wait_ms)).await;
            wait_ms *= 2;
        }
    }
    Err("QQ 音乐暂无结果或接口限流".to_string())
}

async fn vkey(client: &Client, mid: &str, prefix: &str) -> String {
    let filename = format!("{prefix}{mid}.{}", ext_from_prefix(prefix));
    let param = json!({
        "guid": GUID,
        "songmid": [mid],
        "songtype": [0],
        "uin": "0",
        "loginflag": 1,
        "platform": "20",
        "filename": [filename],
    });
    let section = format!("{MOD_VKEY}.{METH_VKEY}");
    let body = json!({
        "comm": comm(19),
        section.clone(): {
            "module": MOD_VKEY,
            "method": METH_VKEY,
            "param": param,
        }
    });
    let Ok(response) = client
        .post(API)
        .header(header::REFERER, "https://y.qq.com/")
        .header(header::ORIGIN, "https://y.qq.com")
        .json(&body)
        .send()
        .await
    else {
        return String::new();
    };
    if !response.status().is_success() {
        return String::new();
    }
    let Ok(root) = response.json::<Value>().await else {
        return String::new();
    };
    let data = root.get(&section).and_then(|m| m.get("data"));
    let sip = data
        .and_then(|d| d.get("sip"))
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(Value::as_str)
        .unwrap_or("");
    let purl = data
        .and_then(|d| d.get("midurlinfo"))
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(|i| i.get("purl"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if sip.is_empty() || purl.is_empty() {
        String::new()
    } else {
        format!("{sip}{purl}")
    }
}

pub async fn direct_url(client: &Client, song_id: &str) -> String {
    let (mid, wanted) = parse_id(song_id);
    let first = vkey(client, &mid, &wanted).await;
    if !first.is_empty() {
        return first;
    }
    for fallback in ["M800", "M500"] {
        if fallback == wanted {
            continue;
        }
        let link = vkey(client, &mid, fallback).await;
        if !link.is_empty() {
            return link;
        }
    }
    thirdparty::resolve(client, "qq", &mid)
        .await
        .map(|(url, _, _)| url)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_compound_id() {
        assert_eq!(
            parse_id("0039MnYb0qxYhV#F000"),
            ("0039MnYb0qxYhV".into(), "F000".into())
        );
        assert_eq!(parse_id("abc"), ("abc".into(), "M500".into()));
    }

    #[test]
    fn chooses_first_available_tier() {
        let body = r#"{"music.search.SearchCgiService.DoSearchForQQMusicMobile":{"data":{"body":{"item_song":[{"mid":"abc","name":"晴天","singer":[{"name":"周杰伦"}],"album":{"name":"叶惠美","mid":"album1"},"interval":269,"pay":{"pay_down":0},"file":{"size_flac":0,"size_ape":0,"size_320mp3":9000000,"size_192ogg":6000000,"size_128mp3":4000000}}]}}}}"#;
        let tracks = parse_search(body);
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, "abc#M800");
        assert_eq!(tracks[0].format, "mp3");
        assert_eq!(tracks[0].size_bytes, 9_000_000);
        assert_eq!(
            tracks[0].cover_url,
            "https://y.gtimg.cn/music/photo_new/T002R500x500M000album1.jpg"
        );
    }

    #[test]
    fn paid_song_has_no_tier() {
        let body = r#"{"music.search.SearchCgiService.DoSearchForQQMusicMobile":{"data":{"body":{"item_song":[{"mid":"abc","name":"晴天","singer":[{"name":"周杰伦"}],"album":{"name":"叶惠美"},"interval":269,"pay":{"pay_down":1},"file":{"size_flac":100000000,"size_320mp3":9000000}}]}}}}"#;
        let tracks = parse_search(body);
        assert_eq!(tracks[0].id, "abc#");
        assert_eq!(tracks[0].format, "");
        assert_eq!(tracks[0].size_bytes, 0);
    }
}
