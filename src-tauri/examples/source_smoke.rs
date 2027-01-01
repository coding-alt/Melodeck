use melodeck_lib::sources::{direct_url, enrich_source_tracks, http_client, search_source_base};
use std::time::Instant;

#[tokio::main]
async fn main() {
    let source = std::env::args().nth(1).unwrap_or_else(|| "kuwo".into());
    let keyword = std::env::args().nth(2).unwrap_or_else(|| "晴天".into());
    let client = http_client();
    let base_started = Instant::now();
    match search_source_base(&client, &source, &keyword, 20).await {
        Ok(base_tracks) => {
            let base_playable = base_tracks
                .iter()
                .filter(|t| t.availability == "playable")
                .count();
            println!(
                "{} base: {} tracks, {} playable, {}ms",
                source,
                base_tracks.len(),
                base_playable,
                base_started.elapsed().as_millis()
            );
            let enrich_started = Instant::now();
            let tracks = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                enrich_source_tracks(&client, &source, base_tracks),
            )
            .await
            .unwrap_or_default();
            let playable = tracks
                .iter()
                .filter(|t| t.availability == "playable")
                .count();
            println!(
                "{} enriched: {} tracks, {} playable, {}ms",
                source,
                tracks.len(),
                playable,
                enrich_started.elapsed().as_millis()
            );
            for track in tracks.iter().take(3) {
                println!(
                    "  [{}] {} - {} ({}, {}, {})",
                    track.availability,
                    track.title,
                    track.artist,
                    track.format,
                    track.size_text,
                    track.id
                );
            }
            if let Some(track) = tracks.iter().find(|t| t.availability == "playable") {
                let link_start = Instant::now();
                match direct_url(&client, track).await {
                    Ok(link) => println!(
                        "  URL OK in {}ms: {}",
                        link_start.elapsed().as_millis(),
                        &link[..link.len().min(100)]
                    ),
                    Err(err) => println!("  URL ERROR: {err}"),
                }
            }
        }
        Err(err) => println!("{} ERROR: {err}", source),
    }
}
