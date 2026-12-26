use crate::{
    filenames::{base_name, extension_from_url, sidecar, unique_path},
    history,
    metadata::{embed_tags, image_extension},
    models::{format_size, DownloadEvent, DownloadJob, HistoryEntry},
    settings::atomic_write,
    sources,
    state::AppState,
};
use futures::{stream, StreamExt};
use reqwest::{header, Client, StatusCode};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex as StdMutex},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};
use tokio::{io::AsyncWriteExt, sync::watch};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskSignal {
    Running,
    Pause,
    Cancel,
}

#[derive(Clone)]
pub struct TaskEntry {
    pub job: DownloadJob,
    pub signal: watch::Sender<TaskSignal>,
    pub files: Arc<StdMutex<Vec<PathBuf>>>,
}

#[derive(Debug)]
enum CoreOutcome {
    Done {
        path: PathBuf,
        bytes: u64,
        lyric: Option<String>,
        cover: Option<Vec<u8>>,
    },
    Paused {
        bytes: u64,
        total: u64,
        path: PathBuf,
    },
    Cancelled,
    Failed {
        bytes: u64,
        total: u64,
        error: String,
    },
}

struct JobRuntime {
    app: AppHandle,
    state: Arc<AppState>,
    job: DownloadJob,
    signal: watch::Receiver<TaskSignal>,
    files: Arc<StdMutex<Vec<PathBuf>>>,
}

impl JobRuntime {
    fn signal(&self) -> TaskSignal {
        *self.signal.borrow()
    }

    fn emit(
        &self,
        status: &str,
        received_bytes: u64,
        total_bytes: u64,
        speed_bps: u64,
        path: impl Into<String>,
        error: impl Into<String>,
    ) {
        let _ = self.app.emit(
            "download://event",
            DownloadEvent {
                task_id: self.job.task_id.clone(),
                mode: self.job.mode.clone(),
                status: status.to_string(),
                received_bytes,
                total_bytes,
                speed_bps,
                path: path.into(),
                error: error.into(),
            },
        );
    }

    fn register_file(&self, path: &Path) {
        if let Ok(mut files) = self.files.lock() {
            if !files.iter().any(|existing| existing == path) {
                files.push(path.to_path_buf());
            }
        }
    }
}

fn spawn_job(
    app: AppHandle,
    state: Arc<AppState>,
    job: DownloadJob,
    signal: watch::Receiver<TaskSignal>,
    files: Arc<StdMutex<Vec<PathBuf>>>,
) {
    let task_id = job.task_id.clone();
    let mut runtime = JobRuntime {
        app,
        state: state.clone(),
        job,
        signal,
        files,
    };
    tauri::async_runtime::spawn(async move {
        let terminal = run_job(&mut runtime).await;
        if terminal {
            if let Ok(mut tasks) = runtime.state.tasks.lock() {
                tasks.remove(&task_id);
            }
        }
    });
}

pub fn start_jobs(
    app: AppHandle,
    state: Arc<AppState>,
    jobs: Vec<DownloadJob>,
) -> Result<(), String> {
    if jobs.is_empty() {
        return Ok(());
    }
    let workers = state
        .settings
        .read()
        .map(|s| s.workers as usize)
        .unwrap_or(4)
        .clamp(1, 16);
    let mut runnable = Vec::with_capacity(jobs.len());
    for job in jobs {
        let (tx, rx) = watch::channel(TaskSignal::Running);
        let files = Arc::new(StdMutex::new(Vec::new()));
        if let Ok(mut tasks) = state.tasks.lock() {
            tasks.insert(
                job.task_id.clone(),
                TaskEntry {
                    job: job.clone(),
                    signal: tx,
                    files: files.clone(),
                },
            );
        } else {
            return Err("下载任务表暂时不可用".into());
        }
        runnable.push((job, rx, files));
    }
    let app_for_jobs = app.clone();
    let state_for_jobs = state.clone();
    tauri::async_runtime::spawn(async move {
        stream::iter(runnable)
            .for_each_concurrent(workers, |(job, rx, files)| {
                let app = app_for_jobs.clone();
                let state = state_for_jobs.clone();
                async move {
                    spawn_job(app, state, job, rx, files);
                }
            })
            .await;
    });
    Ok(())
}

pub fn pause_job(state: &AppState, task_id: &str) -> Result<(), String> {
    let tasks = state.tasks.lock().map_err(|_| "任务表不可用")?;
    let entry = tasks
        .get(task_id)
        .ok_or_else(|| "找不到下载任务".to_string())?;
    entry
        .signal
        .send(TaskSignal::Pause)
        .map_err(|_| "下载任务已经结束".to_string())
}

pub fn resume_job(app: AppHandle, state: &Arc<AppState>, task_id: &str) -> Result<(), String> {
    let job = {
        let tasks = state.tasks.lock().map_err(|_| "任务表不可用")?;
        tasks
            .get(task_id)
            .map(|entry| entry.job.clone())
            .ok_or_else(|| "找不到可继续的任务".to_string())?
    };
    let (tx, rx) = watch::channel(TaskSignal::Running);
    let files = Arc::new(StdMutex::new(Vec::new()));
    {
        let mut tasks = state.tasks.lock().map_err(|_| "任务表不可用")?;
        tasks.insert(
            task_id.to_string(),
            TaskEntry {
                job: job.clone(),
                signal: tx,
                files: files.clone(),
            },
        );
    }
    spawn_job(app, state.clone(), job, rx, files);
    Ok(())
}

pub fn cancel_job(state: &AppState, task_id: &str) -> Result<(), String> {
    let entry = state
        .tasks
        .lock()
        .map_err(|_| "任务表不可用")?
        .remove(task_id);
    let Some(entry) = entry else {
        return Ok(());
    };
    let _ = entry.signal.send(TaskSignal::Cancel);
    if let Ok(files) = entry.files.lock() {
        for path in files.iter() {
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(())
}

async fn run_job(runtime: &mut JobRuntime) -> bool {
    if runtime.job.mode == "lyric_only" {
        return run_lyric_only(runtime).await;
    }
    match download_core(runtime).await {
        CoreOutcome::Done {
            path,
            bytes,
            lyric,
            cover,
        } => {
            let mut final_lyric = lyric;
            let mut final_cover = cover;
            let audio_path = path;

            if runtime.job.mode == "download" {
                if runtime.job.with_lyric && final_lyric.is_none() {
                    final_lyric = fetch_and_write_lyric(runtime, &audio_path).await;
                } else if let Some(text) = &final_lyric {
                    if runtime.job.with_lyric {
                        let _ = write_lyric_files(&audio_path, text);
                    }
                }
                if runtime.job.with_cover && final_cover.is_none() {
                    final_cover = fetch_and_write_cover(runtime, &audio_path).await;
                } else if let Some(bytes) = &final_cover {
                    if runtime.job.with_cover {
                        let _ = write_cover_file(&audio_path, bytes);
                    }
                }
                if runtime.job.embed {
                    let _ = embed_tags(
                        &audio_path,
                        Some(&runtime.job.track.title),
                        Some(&runtime.job.track.artist),
                        Some(&runtime.job.track.album),
                        final_cover.as_deref(),
                        final_lyric.as_deref(),
                    );
                }
                let size = tokio::fs::metadata(&audio_path)
                    .await
                    .map(|m| m.len())
                    .unwrap_or(bytes);
                let _ = history::append(vec![HistoryEntry::new(
                    &runtime.job.track,
                    audio_path
                        .extension()
                        .and_then(|v| v.to_str())
                        .unwrap_or(&runtime.job.track.format),
                    format_size(size),
                    "完成",
                    audio_path.to_string_lossy(),
                )]);
            }
            runtime.emit("done", bytes, bytes, 0, audio_path.to_string_lossy(), "");
            true
        }
        CoreOutcome::Paused { bytes, total, path } => {
            runtime.emit("paused", bytes, total, 0, path.to_string_lossy(), "");
            false
        }
        CoreOutcome::Cancelled => {
            if runtime.job.mode != "stream" {
                let _ = history::append(vec![HistoryEntry::new(
                    &runtime.job.track,
                    runtime.job.track.format.clone(),
                    "-",
                    "已取消",
                    "",
                )]);
            }
            runtime.emit("cancelled", 0, 0, 0, "", "");
            true
        }
        CoreOutcome::Failed {
            bytes,
            total,
            error,
        } => {
            if runtime.job.mode != "stream" {
                let _ = history::append(vec![HistoryEntry::new(
                    &runtime.job.track,
                    runtime.job.track.format.clone(),
                    if bytes > 0 {
                        format_size(bytes)
                    } else {
                        "-".into()
                    },
                    "失败",
                    "",
                )]);
            }
            runtime.emit("failed", bytes, total, 0, "", error);
            true
        }
    }
}

async fn run_lyric_only(runtime: &mut JobRuntime) -> bool {
    runtime.emit("resolving", 0, 0, 0, "", "");
    let settings = runtime
        .state
        .settings
        .read()
        .map(|s| s.clone())
        .unwrap_or_default();
    let out_dir = PathBuf::from(settings.resolved_out_dir());
    if let Err(error) = tokio::fs::create_dir_all(&out_dir).await {
        note_lyric_history(runtime, "失败", "-", "");
        runtime.emit("failed", 0, 0, 0, "", format!("无法创建下载目录：{error}"));
        return true;
    }
    match runtime.signal() {
        TaskSignal::Cancel => {
            note_lyric_history(runtime, "已取消", "-", "");
            runtime.emit("cancelled", 0, 0, 0, "", "");
            return true;
        }
        TaskSignal::Pause => {
            runtime.emit("paused", 0, 0, 0, "", "");
            return false;
        }
        TaskSignal::Running => {}
    }
    let stem = base_name(
        &runtime.job.track.title,
        &runtime.job.track.artist,
        &settings.name_order,
    );
    let anchor = out_dir.join(format!(
        "{stem}.{}",
        fallback_ext(&runtime.job.track.format)
    ));
    let fetch = sources::fetch_lyric(
        &runtime.state.client,
        &runtime.job.track,
        &settings.lyric_mode,
    );
    tokio::pin!(fetch);
    let fetched = tokio::select! {
        _ = runtime.signal.changed() => {
            match runtime.signal() {
                TaskSignal::Cancel => {
                    note_lyric_history(runtime, "已取消", "-", "");
                    runtime.emit("cancelled", 0, 0, 0, "", "");
                    return true;
                }
                TaskSignal::Pause => {
                    runtime.emit("paused", 0, 0, 0, "", "");
                    return false;
                }
                TaskSignal::Running => return false,
            }
        }
        result = &mut fetch => result,
    };
    match fetched {
        Ok(text) => match write_lyric_files(&anchor, &text) {
            Ok((clean, clean_path)) => {
                let bytes = clean.len() as u64;
                let _ = history::append(vec![HistoryEntry::new(
                    &runtime.job.track,
                    "lrc",
                    format_size(bytes),
                    "完成",
                    clean_path.to_string_lossy(),
                )]);
                runtime.emit("done", bytes, bytes, 0, clean_path.to_string_lossy(), "");
            }
            Err(error) => {
                note_lyric_history(runtime, "失败", "-", "");
                runtime.emit("failed", 0, 0, 0, "", error);
            }
        },
        Err(error) => {
            note_lyric_history(runtime, "失败", "-", "");
            runtime.emit("failed", 0, 0, 0, "", error);
        }
    }
    true
}

fn note_lyric_history(runtime: &JobRuntime, status: &str, size_text: &str, path: &str) {
    let _ = history::append(vec![HistoryEntry::new(
        &runtime.job.track,
        "lrc",
        size_text,
        status,
        path,
    )]);
}

fn fallback_ext(format: &str) -> &str {
    if format.is_empty() {
        "mp3"
    } else {
        format
    }
}

async fn download_core(runtime: &mut JobRuntime) -> CoreOutcome {
    let settings = runtime
        .state
        .settings
        .read()
        .map(|s| s.clone())
        .unwrap_or_default();
    runtime.emit("resolving", 0, runtime.job.track.size_bytes, 0, "", "");
    match runtime.signal() {
        TaskSignal::Cancel => return CoreOutcome::Cancelled,
        TaskSignal::Pause => {
            return CoreOutcome::Paused {
                bytes: 0,
                total: runtime.job.track.size_bytes,
                path: PathBuf::new(),
            }
        }
        TaskSignal::Running => {}
    }
    let resolved = {
        let resolve_client = runtime.state.client.clone();
        let resolve_track = runtime.job.track.clone();
        let direct = sources::direct_url(&resolve_client, &resolve_track);
        tokio::pin!(direct);
        tokio::select! {
            _ = runtime.signal.changed() => {
                return match runtime.signal() {
                    TaskSignal::Cancel => CoreOutcome::Cancelled,
                    TaskSignal::Pause => CoreOutcome::Paused {
                        bytes: 0,
                        total: runtime.job.track.size_bytes,
                        path: PathBuf::new(),
                    },
                    TaskSignal::Running => CoreOutcome::Failed {
                        bytes: 0,
                        total: runtime.job.track.size_bytes,
                        error: "取直链被中断".into(),
                    },
                };
            }
            result = &mut direct => result,
        }
    };
    let link = match resolved {
        Ok(link) => link,
        Err(error) => {
            return CoreOutcome::Failed {
                bytes: 0,
                total: runtime.job.track.size_bytes,
                error,
            }
        }
    };
    if !valid_http_url(&link) {
        return CoreOutcome::Failed {
            bytes: 0,
            total: runtime.job.track.size_bytes,
            error: "下载链接不是有效的 http/https 地址".into(),
        };
    }
    let ext = {
        let actual = extension_from_url(&link);
        if actual.is_empty() {
            fallback_ext(&runtime.job.track.format).to_ascii_lowercase()
        } else {
            actual
        }
    };
    let (partial_path, destination_dir, is_stream) = if runtime.job.mode == "stream" {
        let cache_dir = PathBuf::from(settings.resolved_cache_dir());
        if let Err(error) = tokio::fs::create_dir_all(&cache_dir).await {
            return CoreOutcome::Failed {
                bytes: 0,
                total: runtime.job.track.size_bytes,
                error: format!("无法创建试听缓存目录：{error}"),
            };
        }
        let key = format!("{}:{}", runtime.job.track.source, runtime.job.track.id);
        let hash = &sources::crypto::md5_hex(&key)[..16];
        let stem = format!("stream-{hash}");
        (cache_dir.join(format!("{stem}.{ext}")), cache_dir, true)
    } else {
        let out_dir = PathBuf::from(settings.resolved_out_dir());
        if let Err(error) = tokio::fs::create_dir_all(&out_dir).await {
            return CoreOutcome::Failed {
                bytes: 0,
                total: runtime.job.track.size_bytes,
                error: format!("无法创建下载目录：{error}"),
            };
        }
        (
            out_dir.join(format!(".mld-{}.part", runtime.job.task_id)),
            out_dir,
            false,
        )
    };
    runtime.register_file(&partial_path);

    let expected_hint = runtime.job.track.size_bytes;
    let client_for_download = runtime.state.client.clone();
    let outcome = download_to_file(
        runtime,
        &client_for_download,
        &link,
        &partial_path,
        expected_hint,
    )
    .await;
    let (bytes, total) = match &outcome {
        DownloadPartOutcome::Done { bytes, total, .. } => (*bytes, *total),
        DownloadPartOutcome::Paused { bytes, total } => {
            return CoreOutcome::Paused {
                bytes: *bytes,
                total: *total,
                path: partial_path,
            }
        }
        DownloadPartOutcome::Cancelled => {
            let _ = tokio::fs::remove_file(&partial_path).await;
            return CoreOutcome::Cancelled;
        }
        DownloadPartOutcome::Failed {
            bytes,
            total,
            error,
        } => {
            return CoreOutcome::Failed {
                bytes: *bytes,
                total: *total,
                error: error.clone(),
            }
        }
    };
    let final_path = if is_stream {
        partial_path.clone()
    } else {
        let stem = base_name(
            &runtime.job.track.title,
            &runtime.job.track.artist,
            &settings.name_order,
        );
        let target = unique_path(&destination_dir, &stem, &ext);
        if let Err(error) = tokio::fs::rename(&partial_path, &target).await {
            return CoreOutcome::Failed {
                bytes,
                total,
                error: format!("保存最终文件失败：{error}"),
            };
        }
        if let Ok(mut files) = runtime.files.lock() {
            files.retain(|p| p != &partial_path);
        }
        target
    };
    let track = &runtime.job.track;
    let want_cover =
        runtime.job.mode == "download" && (runtime.job.with_cover || runtime.job.embed);
    let want_lyric =
        runtime.job.mode == "download" && (runtime.job.with_lyric || runtime.job.embed);
    let (cover_result, lyric_result) = tokio::join!(
        async {
            if want_cover {
                fetch_cover_bytes(&runtime.state.client, &track.cover_url).await
            } else {
                None
            }
        },
        async {
            if want_lyric {
                sources::fetch_lyric(&runtime.state.client, track, &settings.lyric_mode)
                    .await
                    .ok()
            } else {
                None
            }
        }
    );
    CoreOutcome::Done {
        path: final_path,
        bytes,
        lyric: lyric_result,
        cover: cover_result,
    }
}

enum DownloadPartOutcome {
    Done {
        bytes: u64,
        total: u64,
    },
    Paused {
        bytes: u64,
        total: u64,
    },
    Cancelled,
    Failed {
        bytes: u64,
        total: u64,
        error: String,
    },
}

async fn download_to_file(
    runtime: &mut JobRuntime,
    client: &Client,
    link: &str,
    path: &Path,
    expected_hint: u64,
) -> DownloadPartOutcome {
    let mut offset = tokio::fs::metadata(path)
        .await
        .map(|m| m.len())
        .unwrap_or(0);
    let mut total = expected_hint;
    let mut attempts = 0u8;
    let mut started = Instant::now();
    let mut speed_sample = (Instant::now(), offset);
    let mut last_emit = Instant::now() - Duration::from_secs(1);
    let mut last_emit_bytes = offset;

    loop {
        if attempts >= 3 {
            return DownloadPartOutcome::Failed {
                bytes: offset,
                total,
                error: "下载中断，重试后仍未完成".into(),
            };
        }
        match runtime.signal() {
            TaskSignal::Pause => {
                return DownloadPartOutcome::Paused {
                    bytes: offset,
                    total,
                };
            }
            TaskSignal::Cancel => return DownloadPartOutcome::Cancelled,
            TaskSignal::Running => {}
        }
        attempts += 1;
        let range = format!("bytes={offset}-");
        let request = client.get(link).header(header::RANGE, range);
        let response = match request.send().await {
            Ok(response) => response,
            Err(error) => {
                if attempts >= 3 {
                    return DownloadPartOutcome::Failed {
                        bytes: offset,
                        total,
                        error: format!("网络请求失败：{error}"),
                    };
                }
                tokio::time::sleep(Duration::from_millis(400 * attempts as u64)).await;
                continue;
            }
        };
        let status = response.status();
        if status == StatusCode::RANGE_NOT_SATISFIABLE {
            if total > 0 && offset >= total {
                return DownloadPartOutcome::Done {
                    bytes: offset,
                    total,
                };
            }
            offset = 0;
            let _ = tokio::fs::write(path, []).await;
            continue;
        }
        if !status.is_success() {
            if attempts >= 3 {
                return DownloadPartOutcome::Failed {
                    bytes: offset,
                    total,
                    error: format!("下载服务器返回 HTTP {status}"),
                };
            }
            tokio::time::sleep(Duration::from_millis(400 * attempts as u64)).await;
            continue;
        }
        let content_range_total = response
            .headers()
            .get(header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next())
            .and_then(|v| v.trim().parse::<u64>().ok());
        let content_length = response
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        if let Some(value) = content_range_total {
            total = value;
        } else if status == StatusCode::OK {
            if offset > 0 {
                offset = 0;
                let _ = tokio::fs::write(path, []).await;
            }
            if let Some(length) = content_length {
                total = length;
            }
        }
        let mut file = match tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(offset > 0)
            .truncate(offset == 0)
            .open(path)
            .await
        {
            Ok(file) => file,
            Err(error) => {
                return DownloadPartOutcome::Failed {
                    bytes: offset,
                    total,
                    error: format!("打开临时文件失败：{error}"),
                }
            }
        };
        let mut body = response.bytes_stream();
        loop {
            tokio::select! {
                changed = runtime.signal.changed() => {
                    let signal = *runtime.signal.borrow();
                    if signal == TaskSignal::Pause || signal == TaskSignal::Cancel || changed.is_err() {
                        let _ = file.flush().await;
                        drop(file);
                        if signal == TaskSignal::Cancel {
                            let _ = tokio::fs::remove_file(path).await;
                            return DownloadPartOutcome::Cancelled;
                        }
                        return DownloadPartOutcome::Paused { bytes: offset, total };
                    }
                }
                chunk = body.next() => {
                    match chunk {
                        Some(Ok(bytes)) => {
                            if let Err(error) = file.write_all(&bytes).await {
                                return DownloadPartOutcome::Failed {
                                    bytes: offset,
                                    total,
                                    error: format!("写入临时文件失败：{error}"),
                                };
                            }
                            offset += bytes.len() as u64;
                            let now = Instant::now();
                            if now.duration_since(last_emit).as_millis() >= 120 {
                                let elapsed = speed_sample.0.elapsed().as_secs_f64().max(0.001);
                                let speed = ((offset.saturating_sub(speed_sample.1)) as f64 / elapsed) as u64;
                                speed_sample = (now, offset);
                                last_emit = now;
                                last_emit_bytes = offset;
                                runtime.emit("downloading", offset, total, speed, path.to_string_lossy(), "");
                            }
                        }
                        Some(Err(error)) => {
                            let _ = file.flush().await;
                            if attempts >= 3 {
                                return DownloadPartOutcome::Failed {
                                    bytes: offset,
                                    total,
                                    error: format!("传输中断：{error}"),
                                };
                            }
                            tokio::time::sleep(Duration::from_millis(300)).await;
                            break;
                        }
                        None => {
                            let _ = file.flush().await;
                            let complete = (total > 0 && offset >= total) || total == 0;
                            if complete {
                                if last_emit_bytes != offset {
                                    let speed = if started.elapsed().as_secs_f64() > 0.0 {
                                        ((offset.saturating_sub(speed_sample.1)) as f64
                                            / speed_sample.0.elapsed().as_secs_f64().max(0.001))
                                            as u64
                                    } else { 0 };
                                    runtime.emit("downloading", offset, total, speed, path.to_string_lossy(), "");
                                }
                                return DownloadPartOutcome::Done { bytes: offset, total };
                            }
                            if attempts >= 3 {
                                return DownloadPartOutcome::Failed {
                                    bytes: offset,
                                    total,
                                    error: if total > 0 {
                                        format!("文件不完整：已下载 {offset} / {total} 字节")
                                    } else {
                                        "下载连接提前结束".into()
                                    },
                                };
                            }
                            break;
                        }
                    }
                }
            }
        }
        started = Instant::now();
    }
}

async fn fetch_and_write_lyric(runtime: &JobRuntime, audio_path: &Path) -> Option<String> {
    let settings = runtime.state.settings.read().ok()?.clone();
    let text = sources::fetch_lyric(
        &runtime.state.client,
        &runtime.job.track,
        &settings.lyric_mode,
    )
    .await
    .ok()?;
    write_lyric_files(audio_path, &text)
        .ok()
        .map(|(clean, _)| clean)
}

fn write_lyric_files(audio_path: &Path, text: &str) -> Result<(String, PathBuf), String> {
    let (clean, wordy) = history::normalize_lyric(text);
    if clean.is_empty() {
        return Err("歌词内容为空".into());
    }
    let clean = if clean.starts_with('\u{feff}') {
        clean
    } else {
        format!("\u{feff}{clean}")
    };
    let lrc_path = sidecar(audio_path, "lrc");
    atomic_write(&lrc_path, clean.as_bytes())?;
    if let Some(wordy) = wordy {
        let word_path = sidecar(audio_path, "lrcx");
        atomic_write(&word_path, wordy.as_bytes())?;
    }
    Ok((clean, lrc_path))
}

async fn fetch_cover_bytes(client: &Client, cover_url: &str) -> Option<Vec<u8>> {
    if cover_url.is_empty() {
        return None;
    }
    let response = client
        .get(cover_url)
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let bytes = response.bytes().await.ok()?;
    if bytes.len() > 12 * 1024 * 1024 || image_extension(&bytes).is_none() {
        return None;
    }
    Some(bytes.to_vec())
}

async fn fetch_and_write_cover(runtime: &JobRuntime, audio_path: &Path) -> Option<Vec<u8>> {
    let bytes = fetch_cover_bytes(&runtime.state.client, &runtime.job.track.cover_url).await?;
    write_cover_file(audio_path, &bytes).ok()?;
    Some(bytes)
}

fn write_cover_file(audio_path: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    let ext = image_extension(bytes).ok_or_else(|| "封面不是受支持的图片格式".to_string())?;
    let cover_path = sidecar(audio_path, ext);
    atomic_write(&cover_path, bytes)?;
    Ok(cover_path)
}

fn valid_http_url(link: &str) -> bool {
    reqwest::Url::parse(link)
        .map(|url| matches!(url.scheme(), "http" | "https"))
        .unwrap_or(false)
}

pub fn find_local_media(state: &AppState, track: &crate::models::Track) -> Option<String> {
    let settings = state.settings.read().ok()?.clone();
    let out_dir = PathBuf::from(settings.resolved_out_dir());
    let cache_dir = PathBuf::from(settings.resolved_cache_dir());
    for order in ["name_artist", "artist_name"] {
        let stem = base_name(&track.title, &track.artist, order);
        for ext in ["flac", "mp3", "m4a", "ogg", "wav", "ape", "aac", "opus"] {
            let candidate = out_dir.join(format!("{stem}.{ext}"));
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().into_owned());
            }
        }
    }
    let key = format!("{}:{}", track.source, track.id);
    let hash = &sources::crypto::md5_hex(&key)[..16];
    if let Ok(entries) = std::fs::read_dir(&cache_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_file() && name.starts_with(&format!("stream-{hash}.")) {
                return Some(entry.path().to_string_lossy().into_owned());
            }
        }
    }
    None
}

pub fn list_downloads(out_dir: &Path) -> Vec<crate::models::FileItem> {
    let mut items = Vec::new();
    let Ok(entries) = std::fs::read_dir(out_dir) else {
        return items;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name.starts_with('@') {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(
            ext.as_str(),
            "mp3" | "flac" | "wav" | "ogg" | "m4a" | "ape" | "wma" | "aac" | "opus"
        ) {
            continue;
        }
        let meta = entry.metadata().ok();
        let modified_sec = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        items.push(crate::models::FileItem {
            name,
            path: path.to_string_lossy().into_owned(),
            size_bytes: meta.map(|m| m.len()).unwrap_or(0),
            modified_sec,
        });
    }
    items.sort_by_key(|item| item.name.to_lowercase());
    items
}

pub fn read_lyric_for_path(audio_path: &str) -> Option<String> {
    let path = Path::new(audio_path);
    let wordy = sidecar(path, "lrcx");
    if wordy.is_file() {
        if let Ok(text) = std::fs::read_to_string(wordy) {
            if !text.trim().is_empty() {
                return Some(text);
            }
        }
    }
    let clean = sidecar(path, "lrc");
    std::fs::read_to_string(clean).ok()
}

pub fn delete_media(path: &Path, settings: &crate::settings::Settings) -> Result<(), String> {
    let out_dir = std::fs::canonicalize(settings.resolved_out_dir()).ok();
    let parent = std::fs::canonicalize(path.parent().unwrap_or_else(|| Path::new("."))).ok();
    if out_dir.is_none() || parent.is_none() || out_dir != parent {
        return Err("拒绝删除下载目录之外的文件".into());
    }
    std::fs::remove_file(path).map_err(|e| format!("删除文件失败：{e}"))?;
    for ext in ["lrc", "lrcx", "jpg", "png"] {
        let extra = sidecar(path, ext);
        if extra.exists() {
            let _ = std::fs::remove_file(extra);
        }
    }
    Ok(())
}

pub fn stable_hash_map(tasks: &HashMap<String, TaskEntry>) -> usize {
    tasks.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_url_schemes() {
        assert!(valid_http_url("https://example.com/a.mp3"));
        assert!(valid_http_url("http://example.com/a.mp3"));
        assert!(!valid_http_url("file:///tmp/a.mp3"));
        assert!(!valid_http_url("javascript:alert(1)"));
        assert!(!valid_http_url(""));
    }

    #[test]
    fn discovers_audio_files_and_ignores_partials() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.mp3"), b"abc").unwrap();
        std::fs::write(dir.path().join(".mld-x.part"), b"abc").unwrap();
        std::fs::write(dir.path().join("cover.jpg"), b"abc").unwrap();
        let items = list_downloads(dir.path());
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "a.mp3");
    }
}
