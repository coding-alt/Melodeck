use melodeck_lib::sources::{direct_url, http_client, search_source};
use std::time::Instant;

#[tokio::main]
async fn main() {
    let source = std::env::args().nth(1).unwrap_or_else(|| "kuwo".into());
    let keyword = std::env::args().nth(2).unwrap_or_else(|| "晴天".into());
    let client = http_client();
    let started = Instant::now();
    match search_source(&client, &source, &keyword, 5).await {
        Ok(tracks) => {
            let playable = tracks
                .iter()
                .filter(|t| t.availability == "playable")
                .count();
            println!(
                "{}: {} tracks, {} playable, {}ms",
                source,
                tracks.len(),
                playable,
                started.elapsed().as_millis()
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
