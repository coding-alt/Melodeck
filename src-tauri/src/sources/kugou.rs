use super::{crypto::md5_hex, thirdparty};
use crate::models::{format_size, Track};
use reqwest::Client;
use serde_json::Value;
use std::collections::HashMap;

const SEARCH_API: &str = "http://mobilecdn.kugou.com/api/v3/search/song";
const CDN_API: &str = "https://trackercdn.kugou.com/i/v2/";
const WEB_SEARCH_API: &str = "https://songsearch.kugou.com/song_search_v2";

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

fn tier_ok(
    item: &Value,
    hash_key: &str,
    size_key: &str,
    pay_key: &str,
    price_key: &str,
    priv_key: &str,
) -> bool {
    !get_str(item, hash_key).is_empty()
        && get_int(item, size_key) > 0
        && get_int(item, pay_key) == 0
        && get_int(item, price_key) == 0
        && get_int(item, priv_key) == 0
}

pub fn parse_mobile_search(body: &str) -> Vec<Track> {
    let root: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let Some(items) = root.pointer("/data/info").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let hash_128 = get_str(item, "hash");
            if hash_128.is_empty() {
                return None;
            }
            let (id, format, size) = if tier_ok(
                item,
                "sqhash",
                "sqfilesize",
                "pay_type_sq",
                "price_sq",
                "sqprivilege",
            ) {
                (
                    get_str(item, "sqhash").to_string(),
                    "flac".to_string(),
                    get_int(item, "sqfilesize") as u64,
                )
            } else if tier_ok(
                item,
                "320hash",
                "320filesize",
                "pay_type_320",
                "price_320",
                "320privilege",
            ) {
                (
                    get_str(item, "320hash").to_string(),
                    "mp3".to_string(),
                    get_int(item, "320filesize") as u64,
                )
            } else if tier_ok(item, "hash", "filesize", "pay_type", "price", "privilege") {
                (
                    hash_128.to_string(),
                    "mp3".to_string(),
                    get_int(item, "filesize") as u64,
                )
            } else {
                (hash_128.to_string(), String::new(), 0)
            };
            let mut track = Track::empty(
                id,
                get_str(item, "songname"),
                get_str(item, "singername"),
                get_str(item, "album_name"),
                "kugou",
            );
            track.duration_sec = get_int(item, "duration").max(0) as u32;
            track.format = format;
            track.size_bytes = size;
            track.size_text = format_size(size);
            track.normalized_availability();
            Some(track)
        })
        .collect()
}

fn hash_keys(item: &Value) -> Vec<String> {
    ["FileHash", "HQFileHash", "SQFileHash"]
        .into_iter()
        .map(|key| get_str(item, key).to_ascii_uppercase())
        .filter(|v| !v.is_empty())
        .collect()
}

fn parse_web_maps(body: &str) -> (HashMap<String, (String, u64)>, HashMap<String, String>) {
    let mut res_map = HashMap::new();
    let mut image_map = HashMap::new();
    let root: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let Some(items) = root.pointer("/data/lists").and_then(Value::as_array) else {
        return (res_map, image_map);
    };
    for item in items {
        let res_hash = get_str(item, "ResFileHash").to_ascii_uppercase();
        let res_size = get_int(item, "ResFileSize").max(0) as u64;
        if !res_hash.is_empty() && res_size > 0 {
            for key in hash_keys(item) {
                res_map.insert(key, (res_hash.clone(), res_size));
            }
        }
        let mut image = get_str(item, "Image").to_string();
        if image.is_empty() {
            image = get_str(item, "AlbumImage").to_string();
        }
        if image.contains("imge.kugou.com/stdmusic") {
            image = image.replace("{size}", "480");
            for key in hash_keys(item).into_iter().chain(std::iter::once(res_hash)) {
                if !key.is_empty() {
                    image_map.insert(key, image.clone());
                }
            }
        }
    }
    (res_map, image_map)
}

fn merge_web(tracks: &mut [Track], body: &str) {
    let (res_map, image_map) = parse_web_maps(body);
    for track in tracks {
        let key = track.id.to_ascii_uppercase();
        if !track.format.is_empty() && track.size_bytes > 0 {
            if let Some((res_hash, res_size)) = res_map.get(&key) {
                if *res_size > track.size_bytes {
                    track.id = res_hash.clone();
                    track.format = "flac".to_string();
                    track.size_bytes = *res_size;
                    track.size_text = format_size(*res_size);
                    track.url.clear();
                }
            }
        }
        if track.cover_url.is_empty() {
            if let Some(image) = image_map.get(&track.id.to_ascii_uppercase()) {
                track.cover_url = image.clone();
            }
        }
    }
}

pub async fn search(client: &Client, keyword: &str, limit: u32) -> Result<Vec<Track>, String> {
    let limit_text = limit.to_string();
    let response = client
        .get(SEARCH_API)
        .query(&[
            ("format", "json"),
            ("keyword", keyword),
            ("page", "1"),
            ("pagesize", &limit_text),
            ("showtype", "1"),
        ])
        .send()
        .await
        .map_err(|e| format!("酷狗搜索网络错误：{e}"))?;
    if !response.status().is_success() {
        return Err(format!("酷狗搜索返回 HTTP {}", response.status()));
    }
    let body = response
        .text()
        .await
        .map_err(|e| format!("酷狗响应读取失败：{e}"))?;
    let mut tracks = parse_mobile_search(&body);
    if !tracks.is_empty() {
        let web = client
            .get(WEB_SEARCH_API)
            .query(&[
                ("format", "json"),
                ("keyword", keyword),
                ("platform", "WebFilter"),
                ("page", "1"),
                ("pagesize", &limit_text),
            ])
            .send()
            .await;
        if let Ok(resp) = web {
            if resp.status().is_success() {
                if let Ok(web_body) = resp.text().await {
                    merge_web(&mut tracks, &web_body);
                }
            }
        }
    }
    Ok(tracks)
}

pub fn cdn_key(hash: &str) -> String {
    md5_hex(&format!("{hash}kgcloudv2"))
}

pub fn cdn_url(hash: &str) -> String {
    format!(
        "{CDN_API}?cdnBackup=1&behavior=download&pid=1&cmd=21&appid=1001&hash={hash}&key={}",
        cdn_key(hash)
    )
}

pub async fn direct_url(client: &Client, hash: &str) -> String {
    if !hash.is_empty() {
        if let Ok(response) = client.get(cdn_url(hash)).send().await {
            if response.status().is_success() {
                if let Ok(root) = response.json::<Value>().await {
                    if root.get("status").and_then(Value::as_i64) == Some(1) {
                        if let Some(urls) = root.get("mp3Url").and_then(Value::as_array) {
                            if let Some(link) = urls
                                .iter()
                                .filter_map(Value::as_str)
                                .find(|s| !s.is_empty())
                            {
                                return link.to_string();
                            }
                        }
                    }
                }
            }
        }
    }
    thirdparty::resolve(client, "kugou", hash)
        .await
        .map(|(url, _, _)| url)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_highest_free_tier() {
        let body = r#"{"data":{"info":[{"hash":"h128","filesize":4000000,"pay_type":0,"price":0,"privilege":0,"320hash":"h320","320filesize":8000000,"pay_type_320":0,"price_320":0,"320privilege":0,"sqhash":"hsq","sqfilesize":20000000,"pay_type_sq":0,"price_sq":0,"sqprivilege":0,"songname":"晴天","singername":"周杰伦","album_name":"叶惠美","duration":269}]}}"#;
        let tracks = parse_mobile_search(body);
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, "hsq");
        assert_eq!(tracks[0].format, "flac");
        assert_eq!(tracks[0].size_bytes, 20_000_000);
    }

    #[test]
    fn paid_song_stays_unavailable() {
        let body = r#"{"data":{"info":[{"hash":"h128","filesize":4000000,"pay_type":1,"price":200,"privilege":1,"songname":"晴天","singername":"周杰伦","duration":269}]}}"#;
        let tracks = parse_mobile_search(body);
        assert_eq!(tracks[0].format, "");
        assert_eq!(tracks[0].availability, "no_link");
    }

    #[test]
    fn merges_res_tier_and_cover() {
        let mut tracks = vec![Track::empty("SQHASH", "歌", "手", "专辑", "kugou")];
        tracks[0].format = "flac".into();
        tracks[0].size_bytes = 10;
        let web = r#"{"data":{"lists":[{"FileHash":"FILE","HQFileHash":"HQ","SQFileHash":"sqhash","ResFileHash":"RESHASH","ResFileSize":99,"Image":"http://imge.kugou.com/stdmusic/{size}/x.jpg"}]}}"#;
        merge_web(&mut tracks, web);
        assert_eq!(tracks[0].id, "RESHASH");
        assert_eq!(tracks[0].size_bytes, 99);
        assert_eq!(
            tracks[0].cover_url,
            "http://imge.kugou.com/stdmusic/480/x.jpg"
        );
    }

    #[test]
    fn cdn_recipe_is_stable() {
        assert_eq!(cdn_key("ABC"), md5_hex("ABCkgcloudv2"));
    }
}
