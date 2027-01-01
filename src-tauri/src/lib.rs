pub mod downloads;
pub mod filenames;
pub mod history;
pub mod metadata;
pub mod models;
pub mod paths;
pub mod player;
pub mod settings;
pub mod sources;
pub mod state;

use crate::{
    models::{
        BootstrapPayload, CleanLyricsResult, DownloadJob, FileItem, HistoryEntry,
        PlayerLoadRequest, PlayerSnapshot, RenameResult, SearchRequest, SearchSourceEvent, Track,
    },
    state::AppState,
};
use futures::{stream, StreamExt};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::time::Duration;

fn emit_source_event(
    app: &AppHandle,
    query_id: &str,
    source: &str,
    tracks: Vec<Track>,
    error: String,
    elapsed_ms: u64,
) {
    let _ = app.emit(
        "search://source",
        SearchSourceEvent {
            query_id: query_id.to_string(),
            source: source.to_string(),
            source_name: models::source_name(source),
            tracks,
            error,
            elapsed_ms,
        },
    );
}

async fn run_source_search(
    app: AppHandle,
    client: reqwest::Client,
    query_id: String,
    source: String,
    keyword: String,
    limit: u32,
) {
    let started = std::time::Instant::now();
    let base = match sources::search_source_base(&client, &source, &keyword, limit).await {
        Ok(tracks) => tracks,
        Err(error) => {
            emit_source_event(
                &app,
                &query_id,
                &source,
                Vec::new(),
                error,
                started.elapsed().as_millis() as u64,
            );
            return;
        }
    };

    if source == "yinyueku" {
        let enriched = sources::enrich_source_tracks(&client, &source, base).await;
        emit_source_event(
            &app,
            &query_id,
            &source,
            enriched,
            String::new(),
            started.elapsed().as_millis() as u64,
        );
        return;
    }

    emit_source_event(
        &app,
        &query_id,
        &source,
        base.clone(),
        String::new(),
        started.elapsed().as_millis() as u64,
    );

    if matches!(source.as_str(), "netease" | "qq" | "kugou") && !base.is_empty() {
        let enrich_app = app.clone();
        tauri::async_runtime::spawn(async move {
            let enrichment = sources::enrich_source_tracks(&client, &source, base);
            if let Ok(enriched) = tokio::time::timeout(Duration::from_secs(5), enrichment).await {
                if !enriched.is_empty() {
                    emit_source_event(
                        &enrich_app,
                        &query_id,
                        &source,
                        enriched,
                        String::new(),
                        started.elapsed().as_millis() as u64,
                    );
                }
            }
        });
    }
}

#[tauri::command]
fn bootstrap(state: State<'_, Arc<AppState>>) -> BootstrapPayload {
    let current_settings = state.settings.read().map(|s| s.clone()).unwrap_or_default();
    let out_dir = std::path::PathBuf::from(current_settings.resolved_out_dir());
    BootstrapPayload {
        history: history::load(),
        downloads: downloads::list_downloads(&out_dir),
        paths: settings::runtime_paths(&current_settings),
        settings: current_settings,
        sources: models::source_catalog(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
    }
}

#[tauri::command]
fn save_settings(
    state: State<'_, Arc<AppState>>,
    settings: settings::Settings,
) -> Result<settings::Settings, String> {
    let saved = settings::save(settings)?;
    if let Ok(mut current) = state.settings.write() {
        *current = saved.clone();
    }
    let _ = state.player.set_volume(saved.volume as f64 / 100.0);
    Ok(saved)
}

#[tauri::command]
fn reset_settings(state: State<'_, Arc<AppState>>) -> Result<settings::Settings, String> {
    let saved = settings::save(settings::Settings::default())?;
    if let Ok(mut current) = state.settings.write() {
        *current = saved.clone();
    }
    Ok(saved)
}

#[tauri::command]
fn start_search(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    request: SearchRequest,
) -> Result<(), String> {
    let keyword = request.keyword.trim().to_string();
    if keyword.is_empty() {
        return Err("请输入歌名、歌手或专辑".into());
    }
    let sources = request
        .sources
        .into_iter()
        .filter(|source| models::is_active_source(source))
        .collect::<Vec<_>>();
    if sources.is_empty() {
        return Err("请至少选择一个可用音源".into());
    }
    let client = state.client.clone();
    let limit = request.limit.clamp(5, 50);
    let query_id = request.query_id;
    tauri::async_runtime::spawn(async move {
        let (slow_sources, fast_sources): (Vec<_>, Vec<_>) =
            sources.into_iter().partition(|source| source == "yinyueku");

        for source in slow_sources {
            tauri::async_runtime::spawn(run_source_search(
                app.clone(),
                client.clone(),
                query_id.clone(),
                source,
                keyword.clone(),
                limit,
            ));
        }

        stream::iter(fast_sources)
            .for_each_concurrent(Some(4), |source| {
                let app = app.clone();
                let client = client.clone();
                let query_id = query_id.clone();
                let keyword = keyword.clone();
                async move {
                    run_source_search(app, client, query_id, source, keyword, limit).await;
                }
            })
            .await;
        let _ = app.emit("search://complete", query_id);
    });
    Ok(())
}

#[tauri::command]
fn start_download(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    jobs: Vec<DownloadJob>,
) -> Result<(), String> {
    downloads::start_jobs(app, state.inner().clone(), jobs)
}

#[tauri::command]
fn pause_download(state: State<'_, Arc<AppState>>, task_id: String) -> Result<(), String> {
    downloads::pause_job(&state, &task_id)
}

#[tauri::command]
fn resume_download(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    task_id: String,
) -> Result<(), String> {
    downloads::resume_job(app, state.inner(), &task_id)
}

#[tauri::command]
fn cancel_download(state: State<'_, Arc<AppState>>, task_id: String) -> Result<(), String> {
    downloads::cancel_job(&state, &task_id)
}

#[tauri::command]
fn get_history() -> Vec<HistoryEntry> {
    history::load()
}

#[tauri::command]
fn clear_history() -> Result<(), String> {
    history::clear()
}

#[tauri::command]
fn remove_history(id: String) -> Result<Vec<HistoryEntry>, String> {
    history::remove(&id)
}

#[tauri::command]
fn rename_history_files(
    state: State<'_, Arc<AppState>>,
    order: String,
) -> Result<RenameResult, String> {
    let order = if order == "artist_name" {
        "artist_name"
    } else {
        "name_artist"
    };
    let (history, renamed, skipped) = history::batch_rename(order)?;
    let _ = state;
    Ok(RenameResult {
        history,
        renamed,
        skipped,
    })
}

#[tauri::command]
fn list_downloads(state: State<'_, Arc<AppState>>) -> Vec<FileItem> {
    let current = state.settings.read().map(|s| s.clone()).unwrap_or_default();
    downloads::list_downloads(std::path::Path::new(&current.resolved_out_dir()))
}

#[tauri::command]
fn delete_download(state: State<'_, Arc<AppState>>, path: String) -> Result<(), String> {
    let current = state.settings.read().map(|s| s.clone()).unwrap_or_default();
    downloads::delete_media(std::path::Path::new(&path), &current)
}

#[tauri::command]
fn clean_lyrics(state: State<'_, Arc<AppState>>) -> Result<CleanLyricsResult, String> {
    let current = state.settings.read().map(|s| s.clone()).unwrap_or_default();
    let count = history::clean_old_lyrics(std::path::Path::new(&current.resolved_out_dir()))?;
    Ok(CleanLyricsResult { count })
}

#[tauri::command]
fn find_local_media(state: State<'_, Arc<AppState>>, track: Track) -> Option<String> {
    downloads::find_local_media(&state, &track)
}

#[tauri::command]
fn read_lyric(path: String) -> Option<String> {
    downloads::read_lyric_for_path(&path)
}

#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    let dir = std::path::PathBuf::from(path);
    std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建或打开目录：{e}"))?;
    spawn_file_manager(&dir, false)
}

#[tauri::command]
fn reveal_path(path: String) -> Result<(), String> {
    let target = std::path::PathBuf::from(path);
    if !target.exists() {
        return Err("文件不存在或已被移动".to_string());
    }
    spawn_file_manager(&target, true)
}

fn spawn_file_manager(path: &std::path::Path, reveal: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut cmd = std::process::Command::new("open");
        if reveal {
            cmd.arg("-R");
        }
        cmd.arg(path);
        cmd
    };
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut cmd = std::process::Command::new("explorer");
        if reveal {
            cmd.arg("/select,");
            cmd.arg(path);
        } else {
            cmd.arg(path);
        }
        cmd
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let folder = if reveal && path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        let mut cmd = std::process::Command::new("xdg-open");
        cmd.arg(folder);
        cmd
    };
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("无法调用系统文件管理器：{e}"))
}

#[tauri::command]
async fn get_lyric(
    state: State<'_, Arc<AppState>>,
    track: Track,
    mode: String,
) -> Result<String, String> {
    sources::fetch_lyric(&state.client, &track, &mode).await
}

#[tauri::command]
fn clear_cache(state: State<'_, Arc<AppState>>) -> Result<u64, String> {
    let current = state.settings.read().map(|s| s.clone()).unwrap_or_default();
    let cache_dir = std::path::PathBuf::from(current.resolved_cache_dir());
    if !cache_dir.exists() {
        return Ok(0);
    }
    let mut removed = 0u64;
    for entry in std::fs::read_dir(&cache_dir)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let path = entry.path();
        if path.is_file() {
            removed += entry.metadata().map(|m| m.len()).unwrap_or(0);
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(removed)
}

#[tauri::command]
fn player_load(
    state: State<'_, Arc<AppState>>,
    request: PlayerLoadRequest,
) -> Result<PlayerSnapshot, String> {
    state.player.load(request)
}

#[tauri::command]
fn player_play(state: State<'_, Arc<AppState>>) -> Result<PlayerSnapshot, String> {
    state.player.play()
}

#[tauri::command]
fn player_pause(state: State<'_, Arc<AppState>>) -> Result<PlayerSnapshot, String> {
    state.player.pause()
}

#[tauri::command]
fn player_stop(state: State<'_, Arc<AppState>>) -> Result<PlayerSnapshot, String> {
    state.player.stop()
}

#[tauri::command]
fn player_seek(state: State<'_, Arc<AppState>>, seconds: f64) -> Result<PlayerSnapshot, String> {
    state.player.seek(seconds)
}

#[tauri::command]
fn player_set_volume(
    state: State<'_, Arc<AppState>>,
    volume: f64,
) -> Result<PlayerSnapshot, String> {
    state.player.set_volume(volume)
}

#[tauri::command]
fn player_state(state: State<'_, Arc<AppState>>) -> PlayerSnapshot {
    state.player.snapshot()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(AppState::new()))
        .setup(|app| {
            let state = app.state::<Arc<AppState>>().inner().clone();
            let player = state.player.clone();
            let window = app.get_webview_window("main");
            if let Some(window) = &window {
                let current = state.settings.read().map(|s| s.clone()).unwrap_or_default();
                let _ = window.set_size(tauri::LogicalSize::new(
                    current.win_w.max(800) as f64,
                    current.win_h.max(560) as f64,
                ));
                let resize_window = window.clone();
                let resize_state = state.clone();
                window.on_window_event(move |event| match event {
                    tauri::WindowEvent::Resized(size) => {
                        let scale = resize_window.scale_factor().unwrap_or(1.0);
                        let logical = size.to_logical::<f64>(scale);
                        if let Ok(mut current) = resize_state.settings.write() {
                            current.win_w = logical.width.round().clamp(800.0, 3840.0) as u32;
                            current.win_h = logical.height.round().clamp(560.0, 2160.0) as u32;
                        }
                    }
                    tauri::WindowEvent::CloseRequested { .. } => {
                        if let Ok(current) = resize_state.settings.read() {
                            let _ = settings::save(current.clone());
                        }
                    }
                    _ => {}
                });
            }
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    let _ = app_handle.emit("player://state", player.snapshot());
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            save_settings,
            reset_settings,
            start_search,
            start_download,
            pause_download,
            resume_download,
            cancel_download,
            get_history,
            clear_history,
            remove_history,
            rename_history_files,
            list_downloads,
            delete_download,
            clean_lyrics,
            find_local_media,
            read_lyric,
            open_folder,
            reveal_path,
            get_lyric,
            clear_cache,
            player_load,
            player_play,
            player_pause,
            player_stop,
            player_seek,
            player_set_volume,
            player_state,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Melodeck");
}
