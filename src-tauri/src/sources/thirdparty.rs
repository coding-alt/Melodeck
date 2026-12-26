use super::{crypto::md5_hex, USER_AGENT};
use crate::filenames::extension_from_url;
use reqwest::{header, redirect::Policy, Client};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const NETEASE_LEVELS: [&str; 5] = ["jymaster", "hires", "lossless", "exhigh", "standard"];
const QQ_QUALITIES: [u8; 6] = [14, 13, 12, 11, 10, 9];
const KUGOU_BRS: [&str; 2] = ["2000", "999000"];
static NETEASE_QUOTA_SPENT: AtomicBool = AtomicBool::new(false);

fn value_str<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn value_i64(value: &Value, key: &str) -> i64 {
    value
        .get(key)
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .unwrap_or(0)
}

pub async fn remote_len(client: &Client, url: &str) -> u64 {
    if let Ok(resp) = client
        .head(url)
        .timeout(Duration::from_secs(6))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Some(len) = resp
                .headers()
                .get(header::CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
            {
                if len > 0 {
                    return len;
                }
            }
        }
    }
    if let Ok(resp) = client
        .head(url)
        .header(header::RANGE, "bytes=0-0")
        .timeout(Duration::from_secs(6))
        .send()
        .await
    {
        if resp.status().as_u16() == 206 {
            if let Some(total) = resp
                .headers()
                .get(header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.rsplit('/').next())
                .and_then(|v| v.trim().parse::<u64>().ok())
            {
                return total;
            }
        }
        if resp.status().is_success() {
            if let Some(len) = resp
                .headers()
                .get(header::CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
            {
                return len;
            }
        }
    }
    0
}

async fn payload(client: &Client, link: String, reported_size: u64) -> (String, String, u64) {
    let size = if reported_size > 0 {
        reported_size
    } else {
        remote_len(client, &link).await
    };
    let ext = extension_from_url(&link);
    (link, ext, size)
}

fn parse_qinglvai(body: &str) -> Result<(String, u64), i64> {
    let root: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let code = value_i64(&root, "code");
    if code != 0 {
        return Err(code);
    }
    let song = &root["data"]["song"];
    let link = value_str(song, "url").to_string();
    if !link.starts_with("http") {
        return Err(-1);
    }
    Ok((link, value_i64(song, "size").max(0) as u64))
}

fn parse_data_url(body: &str) -> String {
    let root: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let link = value_str(&root["data"], "url").to_string();
    if link.starts_with("http") {
        link
    } else {
        String::new()
    }
}

fn parse_haitangw(body: &str) -> String {
    let root: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let link = value_str(&root["data"], "url").to_string();
    if link.starts_with("http") {
        link
    } else {
        String::new()
    }
}

async fn netease_urls(client: &Client, song_id: &str) -> Option<(String, String, u64)> {
    if !NETEASE_QUOTA_SPENT.load(Ordering::Relaxed) {
        for level in NETEASE_LEVELS {
            let url = format!(
                "https://music.qinglvai.top/api/index.php?route=/music/url&id={song_id}&level={level}&use=play&source=netease"
            );
            let Ok(resp) = client.get(url).send().await else {
                continue;
            };
            if !resp.status().is_success() {
                continue;
            }
            let body = resp.text().await.unwrap_or_default();
            match parse_qinglvai(&body) {
                Ok((link, size)) => return Some(payload(client, link, size).await),
                Err(42903) => {
                    NETEASE_QUOTA_SPENT.store(true, Ordering::Relaxed);
                    break;
                }
                Err(_) => continue,
            }
        }
    }
    let fallback =
        format!("https://musicapi.haitangw.net/music/wy.php?id={song_id}&level=jymaster&type=json");
    if let Ok(resp) = client.get(fallback).send().await {
        if resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            let link = parse_haitangw(&body);
            if !link.is_empty() {
                return Some(payload(client, link, 0).await);
            }
        }
    }
    None
}

async fn qq_urls(client: &Client, mid: &str) -> Option<(String, String, u64)> {
    for quality in QQ_QUALITIES {
        let url =
            format!("https://api.vkeys.cn/music/tencent/song/link?mid={mid}&quality={quality}");
        let Ok(resp) = client.get(url).send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let body = resp.text().await.unwrap_or_default();
        let link = parse_data_url(&body);
        if !link.is_empty() {
            return Some(payload(client, link, 0).await);
        }
    }
    let api = format!("https://api.baka.plus/meting/?server=tencent&type=url&id={mid}&br=999000");
    if let Some(link) = redirect_target(&api).await {
        return Some(payload(client, link, 0).await);
    }
    None
}

async fn redirect_target(api: &str) -> Option<String> {
    let client = Client::builder()
        .user_agent(USER_AGENT)
        .redirect(Policy::none())
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .ok()?;
    let resp = client.get(api).send().await.ok()?;
    if let Some(location) = resp.headers().get(header::LOCATION) {
        let link = location.to_str().ok()?.trim().to_string();
        if link.starts_with("http") && link != api {
            return Some(link);
        }
    }
    let body = resp.text().await.ok()?;
    if body.trim_start().starts_with('{') {
        let root: Value = serde_json::from_str(&body).ok()?;
        let link = value_str(&root, "url").trim().to_string();
        if link.starts_with("http") && link != api {
            return Some(link);
        }
    }
    None
}

async fn kugou_urls(client: &Client, hash: &str) -> Option<(String, String, u64)> {
    for br in KUGOU_BRS {
        let api = format!("https://api.baka.plus/meting/?server=kugou&type=url&id={hash}&br={br}");
        if let Some(link) = redirect_target(&api).await {
            return Some(payload(client, link, 0).await);
        }
    }
    None
}

pub async fn resolve(
    client: &Client,
    source: &str,
    song_id: &str,
) -> Option<(String, String, u64)> {
    if song_id.is_empty() {
        return None;
    }
    match source {
        "netease" => netease_urls(client, song_id).await,
        "qq" => qq_urls(client, song_id).await,
        "kugou" => kugou_urls(client, song_id).await,
        _ => None,
    }
}

pub fn kugou_signed_recipe(hash: &str) -> String {
    md5_hex(&format!("{hash}kgcloudv2"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_qinglvai_codes() {
        let body = r#"{"code":0,"data":{"song":{"url":"https://x/a.flac","size":123}}}"#;
        assert_eq!(
            parse_qinglvai(body).unwrap(),
            ("https://x/a.flac".into(), 123)
        );
        assert_eq!(parse_qinglvai(r#"{"code":42903}"#), Err(42903));
    }

    #[test]
    fn accepts_only_http_links() {
        assert_eq!(
            parse_haitangw(r#"{"data":{"url":"https://x/a.mp3"}}"#),
            "https://x/a.mp3"
        );
        assert_eq!(parse_haitangw(r#"{"data":{"url":"None"}}"#), "");
    }

    #[test]
    fn kugou_recipe_matches_reference() {
        assert_eq!(kugou_signed_recipe("ABC"), md5_hex("ABCkgcloudv2"));
    }
}
