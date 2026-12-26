export type SourceId = "kuwo" | "netease" | "kugou" | "qq" | "yinyueku";
export type Page = "search" | "downloads";
export type ThemeMode = "system" | "light" | "dark";
export type LoopMode = 0 | 1 | 2;
export type Availability = "playable" | "no_link" | "trial";
export type DownloadMode = "download" | "stream" | "lyric_only";

export interface SourceInfo {
  id: SourceId;
  name: string;
  available: boolean;
  description: string;
}

export interface Track {
  id: string;
  title: string;
  artist: string;
  album: string;
  durationSec: number;
  format: string;
  sizeText: string;
  sizeBytes: number;
  source: SourceId;
  sourceName: string;
  url: string;
  coverUrl: string;
  availability: Availability;
  localPath?: string;
}

export interface Settings {
  workers: number;
  lyric: boolean;
  limit: number;
  sources: SourceId[];
  sourcesSet: boolean;
  volume: number;
  loopMode: LoopMode;
  outdir: string;
  fmt: string;
  winW: number;
  winH: number;
  cachedir: string;
  nameOrder: "name_artist" | "artist_name";
  fontScale: number;
  lyricMode: "both" | "orig" | "trans";
  cover: boolean;
  embed: boolean;
  theme: ThemeMode;
}

export interface RuntimePaths {
  configDir: string;
  outDir: string;
  cacheDir: string;
  defaultOutDir: string;
  defaultCacheDir: string;
}

export interface SearchSourceEvent {
  queryId: string;
  source: SourceId;
  sourceName: string;
  tracks: Track[];
  error: string;
  elapsedMs: number;
}

export interface SearchRequest {
  queryId: string;
  keyword: string;
  sources: SourceId[];
  limit: number;
}

export interface DownloadJob {
  taskId: string;
  track: Track;
  mode: DownloadMode;
  withLyric: boolean;
  withCover: boolean;
  embed: boolean;
}

export interface DownloadEvent {
  taskId: string;
  mode: DownloadMode;
  status: "resolving" | "downloading" | "paused" | "done" | "failed" | "cancelled";
  receivedBytes: number;
  totalBytes: number;
  speedBps: number;
  path: string;
  error: string;
}

export interface DownloadTask extends DownloadJob {
  status: DownloadEvent["status"] | "queued";
  receivedBytes: number;
  totalBytes: number;
  speedBps: number;
  path: string;
  error: string;
  createdAt: number;
}

export interface HistoryEntry {
  id: string;
  trackKey: string;
  title: string;
  artist: string;
  label: string;
  format: string;
  sizeText: string;
  status: string;
  path: string;
  timestamp: number;
}

export interface FileItem {
  name: string;
  path: string;
  sizeBytes: number;
  modifiedSec: number;
}

export interface PlayerSnapshot {
  path: string;
  playing: boolean;
  paused: boolean;
  position: number;
  duration: number;
  volume: number;
  endedSeq: number;
  error: string;
}

export interface BootstrapPayload {
  settings: Settings;
  history: HistoryEntry[];
  downloads: FileItem[];
  sources: SourceInfo[];
  paths: RuntimePaths;
  appVersion: string;
}

export interface RenameResult {
  history: HistoryEntry[];
  renamed: number;
  skipped: number;
}

export interface LyricWord {
  time: number;
  duration: number;
  text: string;
}

export interface LyricLine {
  time: number;
  text: string;
  translation: string;
  words: LyricWord[];
}
