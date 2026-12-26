import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  BootstrapPayload,
  DownloadEvent,
  DownloadJob,
  FileItem,
  HistoryEntry,
  PlayerSnapshot,
  RenameResult,
  SearchRequest,
  SearchSourceEvent,
  Settings,
  SourceInfo,
  Track,
} from "../types";

export function isTauriRuntime(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

export async function bootstrap(): Promise<BootstrapPayload> {
  if (isTauriRuntime()) return invoke<BootstrapPayload>("bootstrap");
  return localPreviewBootstrap();
}

export async function saveSettings(settings: Settings): Promise<Settings> {
  if (!isTauriRuntime()) return settings;
  return invoke<Settings>("save_settings", { settings });
}

export async function resetSettings(): Promise<Settings> {
  if (!isTauriRuntime()) return localPreviewBootstrap().settings;
  return invoke<Settings>("reset_settings");
}

export async function startSearch(request: SearchRequest): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("start_search", { request });
}

export async function startDownload(jobs: DownloadJob[]): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("start_download", { jobs });
}

export async function pauseDownload(taskId: string): Promise<void> {
  return invoke<void>("pause_download", { taskId });
}

export async function resumeDownload(taskId: string): Promise<void> {
  return invoke<void>("resume_download", { taskId });
}

export async function cancelDownload(taskId: string): Promise<void> {
  return invoke<void>("cancel_download", { taskId });
}

export async function getHistory(): Promise<HistoryEntry[]> {
  if (!isTauriRuntime()) return localPreviewBootstrap().history;
  return invoke<HistoryEntry[]>("get_history");
}

export async function clearHistory(): Promise<void> {
  return invoke<void>("clear_history");
}

export async function removeHistory(id: string): Promise<HistoryEntry[]> {
  return invoke<HistoryEntry[]>("remove_history", { id });
}

export async function renameHistoryFiles(order: Settings["nameOrder"]): Promise<RenameResult> {
  return invoke<RenameResult>("rename_history_files", { order });
}

export async function listDownloads(): Promise<FileItem[]> {
  if (!isTauriRuntime()) return localPreviewBootstrap().downloads;
  return invoke<FileItem[]>("list_downloads");
}

export async function deleteDownload(path: string): Promise<void> {
  return invoke<void>("delete_download", { path });
}

export async function cleanLyrics(): Promise<{ count: number }> {
  return invoke<{ count: number }>("clean_lyrics");
}

export async function clearCache(): Promise<number> {
  return invoke<number>("clear_cache");
}

export async function findLocalMedia(track: Track): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string | null>("find_local_media", { track });
}

export async function readLyric(path: string): Promise<string | null> {
  return invoke<string | null>("read_lyric", { path });
}

export async function getLyric(track: Track, mode: Settings["lyricMode"]): Promise<string> {
  return invoke<string>("get_lyric", { track, mode });
}

export async function playerLoad(
  path: string,
  autoplay = true,
  startPos?: number,
): Promise<PlayerSnapshot> {
  return invoke<PlayerSnapshot>("player_load", {
    request: { path, autoplay, startPos: startPos ?? null },
  });
}

export async function playerPlay(): Promise<PlayerSnapshot> {
  return invoke<PlayerSnapshot>("player_play");
}

export async function playerPause(): Promise<PlayerSnapshot> {
  return invoke<PlayerSnapshot>("player_pause");
}

export async function playerStop(): Promise<PlayerSnapshot> {
  return invoke<PlayerSnapshot>("player_stop");
}

export async function playerSeek(seconds: number): Promise<PlayerSnapshot> {
  return invoke<PlayerSnapshot>("player_seek", { seconds });
}

export async function playerSetVolume(volume: number): Promise<PlayerSnapshot> {
  return invoke<PlayerSnapshot>("player_set_volume", { volume });
}

export async function playerState(): Promise<PlayerSnapshot> {
  if (!isTauriRuntime()) {
    return {
      path: "",
      playing: false,
      paused: false,
      position: 0,
      duration: 0,
      volume: 0.8,
      endedSeq: 0,
      error: "",
    };
  }
  return invoke<PlayerSnapshot>("player_state");
}

export async function onSearchSource(
  handler: (event: SearchSourceEvent) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<SearchSourceEvent>("search://source", (event) => handler(event.payload));
}

export async function onSearchComplete(handler: (queryId: string) => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<string>("search://complete", (event) => handler(event.payload));
}

export async function onDownloadEvent(
  handler: (event: DownloadEvent) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<DownloadEvent>("download://event", (event) => handler(event.payload));
}

export async function onPlayerState(
  handler: (snapshot: PlayerSnapshot) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<PlayerSnapshot>("player://state", (event) => handler(event.payload));
}

export async function pickDirectory(defaultPath?: string): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await open({ directory: true, multiple: false, defaultPath });
  return typeof selected === "string" ? selected : null;
}

export async function openFolder(path: string): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("open_folder", { path });
}

export async function revealFile(path: string): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("reveal_path", { path });
}

export async function writeClipboard(text: string): Promise<void> {
  await navigator.clipboard.writeText(text);
}

function localPreviewBootstrap(): BootstrapPayload {
  const sources: SourceInfo[] = [
    { id: "kuwo", name: "酷我", available: true, description: "官方接口与公开兜底" },
    { id: "netease", name: "网易云", available: true, description: "公开 weapi 与无损兜底" },
    { id: "kugou", name: "酷狗", available: true, description: "移动搜索与 CDN 取链" },
    { id: "qq", name: "QQ 音乐", available: true, description: "musicu 搜索与逐级取链" },
    { id: "yinyueku", name: "音乐库", available: true, description: "聚合站公开接口" },
  ];
  return {
    settings: {
      workers: 4,
      lyric: true,
      limit: 20,
      sources: ["kuwo", "netease", "kugou", "qq", "yinyueku"],
      sourcesSet: false,
      volume: 80,
      loopMode: 1,
      outdir: "",
      fmt: "",
      winW: 1180,
      winH: 760,
      cachedir: "",
      nameOrder: "name_artist",
      fontScale: 100,
      lyricMode: "both",
      cover: true,
      embed: false,
      theme: "system",
    },
    history: [],
    downloads: [],
    sources,
    paths: {
      configDir: "~/Library/Application Support/Melodeck",
      outDir: "~/Music/Melodeck",
      cacheDir: "~/Library/Caches/Melodeck/streams",
      defaultOutDir: "~/Music/Melodeck",
      defaultCacheDir: "~/Library/Caches/Melodeck/streams",
    },
    appVersion: "0.1.0",
  };
}
