use super::crypto::netease_weapi_body;
use super::yinyueku;
use crate::models::Track;
use base64::{engine::general_purpose::STANDARD, Engine};
use encoding_rs::GBK;
use flate2::read::ZlibDecoder;
use reqwest::{header, Client};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;

const BOM: &str = "\u{feff}";
const KUWO_BASE: &str = "http://newlyric.kuwo.cn/newlyric.lrc?";
const KUWO_KEY: &[u8] = b"yeelion";

fn timestamp_tag(line: &str) -> Option<&str> {
    let s = line.trim_start_matches([' ', '\t']);
    if !s.starts_with('[') {
        return None;
    }
    let end = s.find(']')?;
    let tag = &s[..=end];
    let inner = &tag[1..end];
    if inner.len() < 5 || !inner.contains(':') {
        return None;
    }
    if inner
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, ':' | '.'))
    {
        Some(tag)
    } else {
        None
    }
}

fn after_timestamp<'a>(line: &'a str, tag: &str) -> &'a str {
    let s = line.trim_start_matches([' ', '\t']);
    s.strip_prefix(tag).unwrap_or("").trim_start()
}

fn to_crlf(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        if line.is_empty() {
            continue;
        }
        out.push_str(line);
        out.push_str("\r\n");
    }
    out
}

pub fn compose_lrc(original: &str, translated: &str, mode: &str) -> String {
    let original = original.replace("\r\n", "\n");
    let translated = translated.replace("\r\n", "\n");
    if original.trim().is_empty() {
        return String::new();
    }
    if mode == "orig" || translated.trim().is_empty() {
        return to_crlf(&original);
    }
    if mode == "trans" {
        return to_crlf(&translated);
    }
    let mut map: HashMap<String, String> = HashMap::new();
    for line in translated.lines() {
        if let Some(tag) = timestamp_tag(line) {
            let text = after_timestamp(line, tag);
            if !text.is_empty() {
                map.insert(tag.to_string(), text.to_string());
            }
        }
    }
    if map.is_empty() {
        return to_crlf(&original);
    }
    let mut out = String::new();
    for line in original.lines() {
        if line.is_empty() {
            continue;
        }
        out.push_str(line);
        out.push_str("\r\n");
        if let Some(tag) = timestamp_tag(line) {
            if let Some(trans) = map.get(tag) {
                out.push_str(tag);
                out.push_str(trans);
                out.push_str("\r\n");
            }
        }
    }
    out
}

pub async fn netease_lyric(client: &Client, song_id: &str, mode: &str) -> String {
    let payload =
        json!({"id": song_id, "lv": "-1", "kv": "-1", "tv": "-1", "csrf_token": ""}).to_string();
    let Ok(response) = client
        .post("https://music.163.com/weapi/song/lyric?csrf_token=")
        .header(header::REFERER, "https://music.163.com/")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(netease_weapi_body(&payload))
        .send()
        .await
    else {
        return String::new();
    };
    if !response.status().is_success() {
        return String::new();
    }
    let root: Value = response.json().await.unwrap_or(Value::Null);
    if root.get("code").and_then(Value::as_i64) != Some(200) {
        return String::new();
    }
    let lrc = root
        .pointer("/lrc/lyric")
        .and_then(Value::as_str)
        .unwrap_or("");
    let trans = root
        .pointer("/tlyric/lyric")
        .and_then(Value::as_str)
        .unwrap_or("");
    let composed = compose_lrc(lrc, trans, mode);
    if composed.is_empty() {
        String::new()
    } else {
        format!("{BOM}{composed}")
    }
}

pub async fn qq_lyric(client: &Client, song_id: &str) -> String {
    let mid = song_id.split('#').next().unwrap_or(song_id);
    if mid.is_empty() {
        return String::new();
    }
    let response = client
        .get("https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg")
        .header(header::REFERER, "https://y.qq.com/portal/player.html")
        .query(&[
            ("songmid", mid),
            ("format", "json"),
            ("g_tk", "5381"),
            ("loginUin", "0"),
            ("hostUin", "0"),
            ("inCharset", "utf8"),
            ("outCharset", "utf-8"),
            ("notice", "0"),
            ("platform", "yqq"),
            ("needNewCode", "0"),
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
    if root.get("retcode").and_then(Value::as_i64) != Some(0) {
        return String::new();
    }
    let encoded = root.get("lyric").and_then(Value::as_str).unwrap_or("");
    let Ok(bytes) = STANDARD.decode(encoded) else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    if text.trim().is_empty() {
        String::new()
    } else {
        format!("{BOM}{text}")
    }
}

pub async fn kugou_lyric(client: &Client, track: &Track) -> String {
    if track.id.is_empty() {
        return String::new();
    }
    let keyword = format!("{} - {}", track.title, track.artist);
    let duration = track.duration_sec.to_string();
    let response = client
        .get("https://krcs.kugou.com/search")
        .query(&[
            ("ver", "1"),
            ("man", "yes"),
            ("client", "mobi"),
            ("keyword", keyword.as_str()),
            ("duration", duration.as_str()),
            ("hash", track.id.as_str()),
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
    let Some(candidate) = root
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
    else {
        return String::new();
    };
    let id = candidate
        .get("id")
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .unwrap_or(0)
        .to_string();
    let access_key = candidate
        .get("accesskey")
        .and_then(Value::as_str)
        .unwrap_or("");
    if id == "0" || access_key.is_empty() {
        return String::new();
    }
    let response = client
        .get("https://lyrics.kugou.com/download")
        .query(&[
            ("ver", "1"),
            ("client", "pc"),
            ("id", id.as_str()),
            ("accesskey", access_key),
            ("fmt", "lrc"),
            ("charset", "utf8"),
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
    if root.get("status").and_then(Value::as_i64) != Some(200) {
        return String::new();
    }
    let encoded = root.get("content").and_then(Value::as_str).unwrap_or("");
    let Ok(bytes) = STANDARD.decode(encoded) else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&bytes).into_owned();
    if text.len() > 16 {
        text
    } else {
        String::new()
    }
}

pub async fn yinyueku_lyric(client: &Client, song_id: &str, mode: &str) -> String {
    let parts = yinyueku::parse_id(song_id);
    let lyric_id = if parts[3].is_empty() {
        &parts[1]
    } else {
        &parts[3]
    };
    if parts[0].is_empty() || lyric_id.is_empty() {
        return String::new();
    }
    let response = client
        .post("http://yinyueku.cn/api.php")
        .form(&[
            ("types", "lyric"),
            ("id", lyric_id.as_str()),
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
    let lrc = root.get("lyric").and_then(Value::as_str).unwrap_or("");
    let trans = root.get("tlyric").and_then(Value::as_str).unwrap_or("");
    let composed = compose_lrc(lrc, trans, mode);
    if composed.is_empty() {
        String::new()
    } else {
        format!("{BOM}{composed}")
    }
}

fn kuwo_encrypted_params(song_id: &str, lrcx: bool) -> String {
    let mut plain = format!("user=12345,web,web,web&requester=localhost&req=1&rid=MUSIC_{song_id}");
    if lrcx {
        plain.push_str("&lrcx=1");
    }
    let mixed = plain
        .as_bytes()
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ KUWO_KEY[i % KUWO_KEY.len()])
        .collect::<Vec<_>>();
    STANDARD.encode(mixed).replace('+', "%2B")
}

fn unzlib_kuwo(raw: &[u8]) -> Option<Vec<u8>> {
    if raw.len() < 16 || !raw.starts_with(b"tp=content") {
        return None;
    }
    let (index, skip) = if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
        (pos, 4)
    } else if let Some(pos) = raw.windows(2).position(|w| w == b"\n\n") {
        (pos, 2)
    } else {
        return None;
    };
    let compressed = &raw[index + skip..];
    let mut decoder = ZlibDecoder::new(compressed);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).ok()?;
    Some(out)
}

fn decode_kuwo_standard(raw: &[u8]) -> String {
    let Some(inflated) = unzlib_kuwo(raw) else {
        return String::new();
    };
    let (decoded, _, _) = GBK.decode(&inflated);
    let text = decoded.into_owned();
    if text.contains('[') {
        text
    } else {
        String::new()
    }
}

fn decode_kuwo_lrcx(raw: &[u8]) -> String {
    let Some(inflated) = unzlib_kuwo(raw) else {
        return String::new();
    };
    let Ok(inner_text) = std::str::from_utf8(&inflated) else {
        return String::new();
    };
    let Ok(encoded) = STANDARD.decode(inner_text.trim()) else {
        return String::new();
    };
    let xor = encoded
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ KUWO_KEY[i % KUWO_KEY.len()])
        .collect::<Vec<_>>();
    let (decoded, _, _) = GBK.decode(&xor);
    let text = decoded.into_owned();
    if text.contains('[') && text.contains('<') {
        text
    } else {
        String::new()
    }
}

async fn fetch_kuwo_raw(client: &Client, song_id: &str, lrcx: bool) -> Vec<u8> {
    let url = format!("{KUWO_BASE}{}", kuwo_encrypted_params(song_id, lrcx));
    let response = client
        .get(url)
        .header(header::REFERER, "http://www.kuwo.cn/")
        .send()
        .await;
    match response {
        Ok(resp) if resp.status().is_success() => {
            resp.bytes().await.map(|b| b.to_vec()).unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

fn filter_kuwo_lrcx(text: &str, mode: &str) -> String {
    if mode == "both" {
        return text.to_string();
    }
    let mut kept = Vec::new();
    let mut has_trans = false;
    for line in text.lines() {
        let Some(close) = line.find(']') else {
            if mode == "orig" {
                kept.push(line.to_string());
            }
            continue;
        };
        let rest = line[close + 1..].trim_start();
        let is_trans = rest.starts_with("<0,0>");
        if is_trans {
            has_trans = true;
        }
        if mode == "orig" && !is_trans {
            kept.push(line.to_string());
        } else if mode == "trans" && is_trans {
            kept.push(strip_angle_tags(line));
        }
    }
    if mode == "trans" && (!has_trans || kept.is_empty()) {
        return text.to_string();
    }
    kept.join("\r\n")
}

pub fn strip_angle_tags(line: &str) -> String {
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

pub async fn kuwo_lyric(client: &Client, song_id: &str, mode: &str) -> String {
    if song_id.is_empty() {
        return String::new();
    }
    let lrcx_raw = fetch_kuwo_raw(client, song_id, true).await;
    let lrcx = decode_kuwo_lrcx(&lrcx_raw);
    if !lrcx.is_empty() {
        return filter_kuwo_lrcx(&lrcx, mode);
    }
    let raw = fetch_kuwo_raw(client, song_id, false).await;
    decode_kuwo_standard(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_translation_by_timestamp() {
        let lrc = "[00:01.00]Hello\n[00:02.00]World\n";
        let trans = "[00:01.00]你好\n[00:02.00]世界\n";
        assert_eq!(
            compose_lrc(lrc, trans, "both"),
            "[00:01.00]Hello\r\n[00:01.00]你好\r\n[00:02.00]World\r\n[00:02.00]世界\r\n"
        );
        assert_eq!(
            compose_lrc(lrc, trans, "orig"),
            "[00:01.00]Hello\r\n[00:02.00]World\r\n"
        );
        assert_eq!(
            compose_lrc(lrc, trans, "trans"),
            "[00:01.00]你好\r\n[00:02.00]世界\r\n"
        );
    }

    #[test]
    fn strips_word_tags_and_filters_translation() {
        let raw = "[00:01.00]<10,20>你<30,40>好<50,60>\r\n[00:01.00]<0,0>Hello\r\n";
        let orig = filter_kuwo_lrcx(raw, "orig");
        assert!(orig.contains('你') && orig.contains('好'));
        assert!(!orig.contains("Hello"));
        let trans = filter_kuwo_lrcx(raw, "trans");
        assert!(trans.contains("[00:01.00]Hello"));
        assert!(!trans.contains('<'));
        assert_eq!(
            strip_angle_tags("[00:01.00]<1,2>你<3,4>好"),
            "[00:01.00]你好"
        );
    }

    #[test]
    fn kuwo_params_are_url_safe_base64() {
        let encoded = kuwo_encrypted_params("123", false);
        assert!(!encoded.contains('+'));
        assert!(!encoded.is_empty());
    }
}
