pub mod crypto;
pub mod kugou;
pub mod kuwo;
pub mod lyrics;
pub mod netease;
pub mod qq;
pub mod thirdparty;
pub mod yinyueku;

use crate::models::{source_name, Track};
use futures::{stream, StreamExt};
use reqwest::Client;
use std::time::{Duration, Instant};

pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36";

pub fn http_client() -> Client {
    Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(22))
        .build()
        .expect("build HTTP client")
}

pub async fn search_source_base(
    client: &Client,
    source: &str,
    keyword: &str,
    limit: u32,
) -> Result<Vec<Track>, String> {
    let limit = limit.clamp(5, 50);
    let mut tracks = match source {
        "kuwo" => kuwo::search(client, keyword, limit).await?,
        "netease" => netease::search(client, keyword, limit).await?,
        "kugou" => kugou::search(client, keyword, limit).await?,
        "qq" => qq::search(client, keyword, limit).await?,
        "yinyueku" => yinyueku::search(client, keyword, limit).await?,
        other => return Err(format!("不支持的音源：{other}")),
    };
    normalize_tracks(&mut tracks);
    Ok(tracks)
}

pub async fn enrich_source_tracks(
    client: &Client,
    source: &str,
    mut tracks: Vec<Track>,
) -> Vec<Track> {
    if matches!(source, "netease" | "qq" | "kugou" | "yinyueku") {
        tracks = probe_candidates(client, source, tracks).await;
    }
    normalize_tracks(&mut tracks);
    tracks
}

pub async fn search_source(
    client: &Client,
    source: &str,
    keyword: &str,
    limit: u32,
) -> Result<Vec<Track>, String> {
    let tracks = search_source_base(client, source, keyword, limit).await?;
    if matches!(source, "netease" | "qq" | "kugou" | "yinyueku") {
        Ok(enrich_source_tracks(client, source, tracks).await)
    } else {
        Ok(tracks)
    }
}

fn normalize_tracks(tracks: &mut [Track]) {
    for track in tracks {
        track.source_name = source_name(&track.source);
        track.normalized_availability();
    }
}

pub async fn direct_url(client: &Client, track: &Track) -> Result<String, String> {
    if !track.url.is_empty() {
        return Ok(track.url.clone());
    }
    let link = match track.source.as_str() {
        "kuwo" => kuwo::direct_url(client, &track.id).await,
        "netease" => netease::direct_url(client, &track.id).await,
        "kugou" => kugou::direct_url(client, &track.id).await,
        "qq" => qq::direct_url(client, &track.id).await,
        "yinyueku" => yinyueku::direct_url(client, &track.id).await,
        other => return Err(format!("不支持的音源：{other}")),
    };
    if link.is_empty() {
        Err("取直链失败".to_string())
    } else {
        Ok(link)
    }
}

pub async fn fetch_lyric(client: &Client, track: &Track, mode: &str) -> Result<String, String> {
    let text = match track.source.as_str() {
        "kuwo" => lyrics::kuwo_lyric(client, &track.id, mode).await,
        "netease" => lyrics::netease_lyric(client, &track.id, mode).await,
        "kugou" => lyrics::kugou_lyric(client, track).await,
        "qq" => lyrics::qq_lyric(client, &track.id).await,
        "yinyueku" => lyrics::yinyueku_lyric(client, &track.id, mode).await,
        _ => String::new(),
    };
    if text.is_empty() {
        Err("没有找到歌词".to_string())
    } else {
        Ok(text)
    }
}

pub async fn probe_candidates(client: &Client, source: &str, tracks: Vec<Track>) -> Vec<Track> {
    let concurrency = if source == "yinyueku" { 20 } else { 12 };
    stream::iter(tracks.into_iter().enumerate())
        .map(|(index, track)| {
            let client = client.clone();
            let source = source.to_string();
            async move {
                let mut track = track;
                if source == "kuwo" && (track.format.is_empty() || track.size_bytes == 0) {
                    let link = kuwo::direct_url(&client, &track.id).await;
                    if !link.is_empty() {
                        track.url = link.clone();
                        let ext = crate::filenames::extension_from_url(&link);
                        if !ext.is_empty() {
                            track.format = ext;
                        }
                        let bytes = crate::sources::thirdparty::remote_len(&client, &link).await;
                        if bytes > 0 {
                            track.size_bytes = bytes;
                            track.size_text = crate::models::format_size(bytes);
                        }
                    }
                } else if source == "netease" {
                    let resolved = tokio::time::timeout(
                        Duration::from_secs(2),
                        thirdparty::resolve(&client, "netease", &track.id),
                    )
                    .await
                    .ok()
                    .flatten();
                    if let Some((url, ext, bytes)) = resolved {
                        track.url = url;
                        if !ext.is_empty() {
                            track.format = ext;
                        }
                        if bytes > 0 {
                            track.size_bytes = bytes;
                            track.size_text = crate::models::format_size(bytes);
                        }
                    }
                } else if source == "qq" {
                    let mid = track.id.split('#').next().unwrap_or(&track.id).to_string();
                    let resolved = tokio::time::timeout(
                        Duration::from_secs(2),
                        thirdparty::resolve(&client, "qq", &mid),
                    )
                    .await
                    .ok()
                    .flatten();
                    if let Some((url, ext, bytes)) = resolved {
                        let old_ext = track.format.clone();
                        track.url = url;
                        track.format = ext.clone();
                        if bytes > 0 {
                            track.size_bytes = bytes;
                            track.size_text = crate::models::format_size(bytes);
                        } else if !old_ext.is_empty() && old_ext != ext {
                            track.size_bytes = 0;
                            track.size_text.clear();
                        }
                    }
                } else if source == "kugou" && track.format.is_empty() {
                    let resolved = tokio::time::timeout(
                        Duration::from_secs(2),
                        thirdparty::resolve(&client, "kugou", &track.id),
                    )
                    .await
                    .ok()
                    .flatten();
                    if let Some((url, ext, bytes)) = resolved {
                        track.url = url;
                        track.format = ext;
                        if bytes > 0 {
                            track.size_bytes = bytes;
                            track.size_text = crate::models::format_size(bytes);
                        }
                    }
                } else if source == "yinyueku" {
                    let _ = tokio::time::timeout(
                        Duration::from_secs(4),
                        yinyueku::probe(&client, &mut track),
                    )
                    .await;
                }
                track.normalized_availability();
                (index, track)
            }
        })
        .buffer_unordered(concurrency)
        .collect::<Vec<_>>()
        .await
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_values()
        .collect()
}

pub async fn timed_source_search(
    client: &Client,
    source: String,
    keyword: String,
    limit: u32,
) -> (String, Vec<Track>, String, u64) {
    let started = Instant::now();
    let result = search_source(client, &source, &keyword, limit).await;
    let elapsed = started.elapsed().as_millis() as u64;
    match result {
        Ok(tracks) => (source, tracks, String::new(), elapsed),
        Err(error) => (source, Vec::new(), error, elapsed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_source_names() {
        assert_eq!(crate::models::source_name("qq"), "QQ 音乐");
        assert!(!crate::models::is_active_source("removed-source"));
    }

    #[test]
    fn http_client_builds() {
        let _ = http_client();
    }
}
