import { create } from "zustand";
import * as api from "../lib/api";
import { parseLrc } from "../lib/lyrics";
import { fileNameWithoutExtension, friendlyError } from "../lib/format";
import type {
  BootstrapPayload,
  DownloadEvent,
  DownloadJob,
  DownloadMode,
  DownloadTask,
  FileItem,
  HistoryEntry,
  LyricLine,
  Page,
  PlayerSnapshot,
  RuntimePaths,
  SearchSourceEvent,
  Settings,
  SourceId,
  SourceInfo,
  Track,
} from "../types";

export interface SourceSearchState {
  loading: boolean;
  count: number;
  error: string;
  elapsedMs: number;
}

export interface SnackbarState {
  id: number;
  message: string;
  actionLabel?: string;
  action?: () => void;
}

export interface ConfirmState {
  title: string;
  body: string;
  confirmLabel: string;
  danger: boolean;
  onConfirm: () => void | Promise<void>;
}

interface PlayerUiState extends PlayerSnapshot {
  queue: Track[];
  currentIndex: number;
  streaming: boolean;
  activeStreamTaskId: string;
  streamLoadedBytes: number;
  lastStreamLoadErrorAt: number;
  waitingBuffer: boolean;
  pendingSeekSec: number | null;
  resumePosition: number;
}

interface LyricsState {
  raw: string;
  lines: LyricLine[];
  loading: boolean;
  error: string;
}

interface AppStore {
  ready: boolean;
  bootError: string;
  page: Page;
  settings: Settings;
  paths: RuntimePaths;
  sources: SourceInfo[];
  appVersion: string;
  history: HistoryEntry[];
  downloads: FileItem[];

  tracks: Track[];
  searchKeyword: string;
  submittedKeyword: string;
  searchId: string;
  searching: boolean;
  sourceStates: Record<string, SourceSearchState>;
  selected: Record<string, true>;
  formatFilter: string;
  filterText: string;
  sortKey: keyof Track;
  sortDir: "asc" | "desc";

  tasks: Record<string, DownloadTask>;
  taskOrder: string[];

  player: PlayerUiState;
  lyrics: LyricsState;

  settingsOpen: boolean;
  queueOpen: boolean;
  lyricOpen: boolean;
  snackbar: SnackbarState | null;
  confirm: ConfirmState | null;

  initialize: () => Promise<void>;
  setPage: (page: Page) => void;
  setSettingsOpen: (open: boolean) => void;
  setQueueOpen: (open: boolean) => void;
  setLyricOpen: (open: boolean) => void;
  showSnackbar: (message: string, actionLabel?: string, action?: () => void) => void;
  dismissSnackbar: () => void;
  askConfirm: (confirm: Omit<ConfirmState, "danger"> & { danger?: boolean }) => void;
  acceptConfirm: () => Promise<void>;
  cancelConfirm: () => void;

  patchSettings: (patch: Partial<Settings>, persist?: boolean) => void;
  replaceSettings: (settings: Settings) => Promise<void>;
  resetAllSettings: () => Promise<void>;
  toggleSearchSource: (source: SourceId) => void;

  setSearchKeyword: (value: string) => void;
  setFormatFilter: (value: string) => void;
  setFilterText: (value: string) => void;
  changeSort: (key: keyof Track) => void;
  startSearch: (keyword?: string) => Promise<void>;
  handleSearchSource: (event: SearchSourceEvent) => void;
  handleSearchComplete: (queryId: string) => void;
  toggleSelected: (key: string) => void;
  setSelectedKeys: (keys: string[], checked: boolean) => void;
  clearSelection: () => void;

  enqueueTracks: (tracks: Track[], mode: DownloadMode) => Promise<void>;
  pauseTask: (taskId: string) => Promise<void>;
  resumeTask: (taskId: string) => Promise<void>;
  cancelTask: (taskId: string) => Promise<void>;
  retryTask: (taskId: string) => Promise<void>;
  clearFinishedTasks: () => void;
  handleDownloadEvent: (event: DownloadEvent) => void;
  refreshHistoryAndDownloads: () => Promise<void>;
  refreshHistory: () => Promise<void>;
  refreshDownloads: () => Promise<void>;
  clearHistory: () => Promise<void>;
  removeHistoryEntry: (id: string) => Promise<void>;
  renameHistoryFiles: () => Promise<void>;
  deleteDownloadFile: (item: FileItem) => Promise<void>;
  cleanLyricsFiles: () => Promise<void>;

  playTracks: (queue: Track[], startIndex: number) => void;
  playLocalFile: (item: FileItem) => void;
  togglePlay: () => Promise<void>;
  playNext: () => void;
  playPrevious: () => void;
  seekTo: (seconds: number) => Promise<void>;
  setVolumePercent: (percent: number) => Promise<void>;
  cycleLoopMode: () => void;
  clearPlaybackQueue: () => Promise<void>;
  handlePlayerState: (snapshot: PlayerSnapshot) => void;
  loadLyricsForCurrent: () => Promise<void>;
}

let settingsSaveTimer: ReturnType<typeof setTimeout> | undefined;
let snackbarTimer: ReturnType<typeof setTimeout> | undefined;
let playRequestSeq = 0;

const defaultSettings: Settings = {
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
};

const defaultPaths: RuntimePaths = {
  configDir: "",
  outDir: "",
  cacheDir: "",
  defaultOutDir: "",
  defaultCacheDir: "",
};

const defaultPlayer: PlayerUiState = {
  path: "",
  playing: false,
  paused: false,
  position: 0,
  duration: 0,
  volume: 0.8,
  endedSeq: 0,
  error: "",
  queue: [],
  currentIndex: -1,
  streaming: false,
  activeStreamTaskId: "",
  streamLoadedBytes: 0,
  lastStreamLoadErrorAt: 0,
  waitingBuffer: false,
  pendingSeekSec: null,
  resumePosition: 0,
};

const defaultLyrics: LyricsState = { raw: "", lines: [], loading: false, error: "" };

function newId(): string {
  if (typeof crypto !== "undefined" && "randomUUID" in crypto) return crypto.randomUUID();
  return `${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

export function trackKey(track: Track): string {
  return `${track.source}:${track.id}`;
}

function buildDownloadJob(
  taskId: string,
  track: Track,
  mode: DownloadMode,
  settings: Settings,
): DownloadJob {
  return {
    taskId,
    track,
    mode,
    withLyric: mode === "lyric_only" ? true : mode === "download" && settings.lyric,
    withCover: mode === "download" && settings.cover,
    embed: mode === "download" && settings.embed,
  };
}

function createTask(job: DownloadJob): DownloadTask {
  return {
    ...job,
    status: "queued",
    receivedBytes: 0,
    totalBytes: job.track.sizeBytes,
    speedBps: 0,
    path: "",
    error: "",
    createdAt: Date.now(),
  };
}

function scheduleSettingsSave(get: () => AppStore) {
  if (settingsSaveTimer) clearTimeout(settingsSaveTimer);
  settingsSaveTimer = setTimeout(async () => {
    try {
      const saved = await api.saveSettings(get().settings);
      get().patchSettings(saved, false);
    } catch (error) {
      get().showSnackbar(`保存设置失败：${String(error)}`);
    }
  }, 350);
}

function patchPaths(paths: RuntimePaths, settings: Settings): RuntimePaths {
  return {
    ...paths,
    outDir: settings.outdir || paths.defaultOutDir,
    cacheDir: settings.cachedir || paths.defaultCacheDir,
  };
}

export const useAppStore = create<AppStore>((set, get) => ({
  ready: false,
  bootError: "",
  page: "search",
  settings: defaultSettings,
  paths: defaultPaths,
  sources: [],
  appVersion: "0.1.0",
  history: [],
  downloads: [],

  tracks: [],
  searchKeyword: "",
  submittedKeyword: "",
  searchId: "",
  searching: false,
  sourceStates: {},
  selected: {},
  formatFilter: "",
  filterText: "",
  sortKey: "title",
  sortDir: "asc",

  tasks: {},
  taskOrder: [],
  player: defaultPlayer,
  lyrics: defaultLyrics,
  settingsOpen: false,
  queueOpen: false,
  lyricOpen: false,
  snackbar: null,
  confirm: null,

  initialize: async () => {
    try {
      const payload: BootstrapPayload = await api.bootstrap();
      const snapshot = await api.playerState();
      set({
        ready: true,
        settings: payload.settings,
        paths: patchPaths(payload.paths, payload.settings),
        sources: payload.sources,
        appVersion: payload.appVersion,
        history: payload.history,
        downloads: payload.downloads,
        searchKeyword: "",
        player: {
          ...defaultPlayer,
          ...snapshot,
          volume: payload.settings.volume / 100,
        },
      });
      if (api.isTauriRuntime()) {
        await api.playerSetVolume(payload.settings.volume / 100).catch(() => {});
      }
    } catch (error) {
      set({ ready: true, bootError: String(error) });
      get().showSnackbar(`启动失败：${String(error)}`);
    }
  },

  setPage: (page) => set({ page }),
  setSettingsOpen: (settingsOpen) => set({ settingsOpen }),
  setQueueOpen: (queueOpen) => set((state) => ({ queueOpen, lyricOpen: queueOpen ? false : state.lyricOpen })),
  setLyricOpen: (lyricOpen) => {
    set((state) => ({ lyricOpen, queueOpen: lyricOpen ? false : state.queueOpen }));
    if (lyricOpen) void get().loadLyricsForCurrent();
  },

  showSnackbar: (message, actionLabel, action) => {
    if (snackbarTimer) clearTimeout(snackbarTimer);
    const snackbar = { id: Date.now(), message, actionLabel, action };
    set({ snackbar });
    snackbarTimer = setTimeout(() => {
      if (get().snackbar?.id === snackbar.id) set({ snackbar: null });
    }, actionLabel ? 6500 : 3800);
  },
  dismissSnackbar: () => set({ snackbar: null }),

  askConfirm: (confirm) =>
    set({
      confirm: {
        ...confirm,
        danger: confirm.danger ?? false,
      },
    }),
  acceptConfirm: async () => {
    const confirm = get().confirm;
    if (!confirm) return;
    set({ confirm: null });
    try {
      await confirm.onConfirm();
    } catch (error) {
      get().showSnackbar(String(error));
    }
  },
  cancelConfirm: () => set({ confirm: null }),

  patchSettings: (patch, persist = true) => {
    set((state) => {
      const settings = { ...state.settings, ...patch };
      return { settings, paths: patchPaths(state.paths, settings) };
    });
    if (persist) scheduleSettingsSave(get);
  },

  replaceSettings: async (settings) => {
    try {
      const saved = await api.saveSettings(settings);
      set((state) => ({
        settings: saved,
        paths: patchPaths(state.paths, saved),
      }));
      await api.playerSetVolume(saved.volume / 100).catch(() => {});
      get().showSnackbar("设置已保存");
    } catch (error) {
      get().showSnackbar(`保存设置失败：${String(error)}`);
    }
  },

  resetAllSettings: async () => {
    try {
      const saved = await api.resetSettings();
      set((state) => ({ settings: saved, paths: patchPaths(state.paths, saved) }));
      await api.playerSetVolume(saved.volume / 100).catch(() => {});
      get().showSnackbar("已恢复默认设置");
    } catch (error) {
      get().showSnackbar(`恢复默认失败：${String(error)}`);
    }
  },

  toggleSearchSource: (source) => {
    const current = get().settings.sources;
    const next = current.includes(source)
      ? current.filter((item) => item !== source)
      : [...current, source];
    get().patchSettings({ sources: next, sourcesSet: true }, true);
  },

  setSearchKeyword: (searchKeyword) => set({ searchKeyword }),
  setFormatFilter: (formatFilter) => {
    set({ formatFilter });
    get().patchSettings({ fmt: formatFilter }, true);
  },
  setFilterText: (filterText) => set({ filterText }),
  changeSort: (key) =>
    set((state) => ({
      sortKey: key,
      sortDir: state.sortKey === key ? (state.sortDir === "asc" ? "desc" : "asc") : "asc",
    })),

  startSearch: async (keywordInput) => {
    const state = get();
    const keyword = (keywordInput ?? state.searchKeyword).trim();
    if (!keyword) {
      state.showSnackbar("请输入歌名、歌手或专辑");
      return;
    }
    const sources = state.settings.sources.filter((id) =>
      state.sources.some((source) => source.id === id && source.available),
    );
    if (sources.length === 0) {
      state.showSnackbar("请至少选择一个可用音源");
      return;
    }
    const queryId = newId();
    const sourceStates = Object.fromEntries(
      sources.map((source) => [
        source,
        { loading: true, count: 0, error: "", elapsedMs: 0 },
      ]),
    );
    set({
      searchId: queryId,
      submittedKeyword: keyword,
      searchKeyword: keyword,
      searching: true,
      tracks: [],
      selected: {},
      filterText: "",
      sourceStates,
    });
    try {
      await api.startSearch({
        queryId,
        keyword,
        sources,
        limit: state.settings.limit,
      });
    } catch (error) {
      set({ searching: false });
      const errorText = String(error);
      set((current) => ({
        sourceStates: Object.fromEntries(
          Object.entries(current.sourceStates).map(([key, value]) => [
            key,
            { ...value, loading: false, error: errorText },
          ]),
        ),
      }));
      state.showSnackbar(`搜索启动失败：${friendlyError(errorText)}`);
    }
  },

  handleSearchSource: (event) => {
    const state = get();
    if (event.queryId !== state.searchId) return;
    const playableTracks = event.tracks.filter(
      (track) => track.availability === "playable",
    );
    set((current) => ({
      tracks: [
        ...current.tracks.filter((track) => track.source !== event.source),
        ...playableTracks,
      ],
      sourceStates: {
        ...current.sourceStates,
        [event.source]: {
          loading: false,
          count: playableTracks.length,
          error: event.error,
          elapsedMs: event.elapsedMs,
        },
      },
    }));
  },

  handleSearchComplete: (queryId) => {
    const state = get();
    if (queryId !== state.searchId) return;
    set((current) => ({
      searching: false,
      sourceStates: Object.fromEntries(
        Object.entries(current.sourceStates).map(([key, value]) => [
          key,
          { ...value, loading: false },
        ]),
      ),
    }));
    const after = get();
    if (after.tracks.length === 0) {
      const errors = Object.values(after.sourceStates).filter((item) => item.error);
      after.showSnackbar(
        errors.length
          ? `搜索失败：${friendlyError(errors[0].error, "请稍后重试")}`
          : "没有找到可用歌曲",
      );
    }
  },

  toggleSelected: (key) =>
    set((state) => {
      const next = { ...state.selected };
      if (next[key]) delete next[key];
      else next[key] = true;
      return { selected: next };
    }),
  setSelectedKeys: (keys, checked) =>
    set((state) => {
      const next = { ...state.selected };
      for (const key of keys) {
        if (checked) next[key] = true;
        else delete next[key];
      }
      return { selected: next };
    }),
  clearSelection: () => set({ selected: {} }),
  enqueueTracks: async (tracks, mode) => {
    if (tracks.length === 0) {
      get().showSnackbar("还没有选中歌曲");
      return;
    }
    const available =
      mode === "lyric_only"
        ? tracks
        : tracks.filter((track) => track.availability === "playable");
    if (available.length === 0) {
      get().showSnackbar(mode === "lyric_only" ? "所选歌曲无法获取歌词" : "所选歌曲没有可下载的完整直链");
      return;
    }
    const state = get();
    const jobs = available.map((track) => buildDownloadJob(newId(), track, mode, state.settings));
    const tasks = Object.fromEntries(jobs.map((job) => [job.taskId, createTask(job)]));
    set((current) => ({
      tasks: { ...tasks, ...current.tasks },
      taskOrder: [...jobs.map((job) => job.taskId), ...current.taskOrder],
    }));
    try {
      await api.startDownload(jobs);
      const skipped = tracks.length - available.length;
      state.showSnackbar(
        mode === "lyric_only"
          ? `已开始下载 ${jobs.length} 首歌词${skipped ? `，跳过 ${skipped} 首不可用歌曲` : ""}`
          : `已加入 ${jobs.length} 个下载任务${skipped ? `，跳过 ${skipped} 首` : ""}`,
        "查看任务",
        () => get().setPage("downloads"),
      );
    } catch (error) {
      state.showSnackbar(`启动下载失败：${friendlyError(error, "请稍后重试")}`);
    }
  },

  pauseTask: async (taskId) => {
    await api
      .pauseDownload(taskId)
      .catch(() => get().showSnackbar("暂停失败，请稍后重试"));
  },
  resumeTask: async (taskId) => {
    set((state) =>
      state.tasks[taskId]
        ? { tasks: { ...state.tasks, [taskId]: { ...state.tasks[taskId], status: "queued", error: "" } } }
        : {},
    );
    await api
      .resumeDownload(taskId)
      .catch(() => get().showSnackbar("继续下载失败，请稍后重试"));
  },
  cancelTask: async (taskId) => {
    await api
      .cancelDownload(taskId)
      .catch(() => get().showSnackbar("取消任务失败，请稍后重试"));
  },
  retryTask: async (taskId) => {
    const old = get().tasks[taskId];
    if (!old) return;
    const job = buildDownloadJob(taskId, old.track, old.mode, get().settings);
    set((state) => ({
      tasks: {
        ...state.tasks,
        [taskId]: createTask(job),
      },
      taskOrder: [taskId, ...state.taskOrder.filter((id) => id !== taskId)],
    }));
    try {
      await api.startDownload([job]);
    } catch (error) {
      get().showSnackbar(`重试失败：${friendlyError(error, "请稍后重试")}`);
    }
  },
  clearFinishedTasks: () =>
    set((state) => {
      const terminal = new Set(["done", "failed", "cancelled"]);
      const tasks = Object.fromEntries(
        Object.entries(state.tasks).filter(([, task]) => !terminal.has(task.status)),
      );
      return {
        tasks,
        taskOrder: state.taskOrder.filter((id) => tasks[id]),
      };
    }),

  handleDownloadEvent: (event) => {
    const state = get();
    const existing = state.tasks[event.taskId];
    if (existing) {
      const status =
        event.status === "done" || event.status === "failed" || event.status === "cancelled"
          ? event.status
          : event.status;
      set((current) => ({
        tasks: {
          ...current.tasks,
          [event.taskId]: {
            ...current.tasks[event.taskId],
            status,
            receivedBytes: event.receivedBytes || current.tasks[event.taskId].receivedBytes,
            totalBytes: event.totalBytes || current.tasks[event.taskId].totalBytes,
            speedBps: event.status === "downloading" ? event.speedBps : 0,
            path: event.path || current.tasks[event.taskId].path,
            error: event.error ? friendlyError(event.error, "下载失败，请稍后重试") : "",
          },
        },
      }));
    }

    const terminal = event.status === "done" || event.status === "failed" || event.status === "cancelled";
    if (event.mode !== "stream" && terminal) {
      void get().refreshHistoryAndDownloads();
    }

    if (event.mode === "stream") {
      void handleStreamEvent(get, event);
    }
  },

  refreshHistoryAndDownloads: async () => {
    try {
      const [history, downloads] = await Promise.all([api.getHistory(), api.listDownloads()]);
      set({ history, downloads });
    } catch (error) {
      get().showSnackbar(`刷新本地记录失败：${String(error)}`);
    }
  },
  refreshHistory: async () => {
    try {
      set({ history: await api.getHistory() });
    } catch (error) {
      get().showSnackbar(String(error));
    }
  },
  refreshDownloads: async () => {
    try {
      set({ downloads: await api.listDownloads() });
    } catch (error) {
      get().showSnackbar(String(error));
    }
  },

  clearHistory: async () => {
    try {
      await api.clearHistory();
      set({ history: [] });
      get().showSnackbar("下载历史已清空");
    } catch (error) {
      get().showSnackbar(`清空历史失败：${String(error)}`);
    }
  },
  removeHistoryEntry: async (id) => {
    try {
      set({ history: await api.removeHistory(id) });
    } catch (error) {
      get().showSnackbar(String(error));
    }
  },
  renameHistoryFiles: async () => {
    try {
      const result = await api.renameHistoryFiles(get().settings.nameOrder);
      set({ history: result.history });
      await get().refreshDownloads();
      get().showSnackbar(`已改名 ${result.renamed} 个文件，跳过 ${result.skipped} 个`);
    } catch (error) {
      get().showSnackbar(`批量改名失败：${String(error)}`);
    }
  },
  deleteDownloadFile: async (item) => {
    try {
      await api.deleteDownload(item.path);
      await get().refreshDownloads();
      get().showSnackbar(`已删除：${item.name}`);
    } catch (error) {
      get().showSnackbar(`删除失败：${String(error)}`);
    }
  },
  cleanLyricsFiles: async () => {
    try {
      const result = await api.cleanLyrics();
      get().showSnackbar(`已整理 ${result.count} 个歌词文件`);
    } catch (error) {
      get().showSnackbar(`整理歌词失败：${String(error)}`);
    }
  },

  playTracks: (queue, startIndex) => {
    const safeIndex = Math.max(0, Math.min(startIndex, queue.length - 1));
    set((state) => ({
      player: {
        ...state.player,
        queue,
        currentIndex: safeIndex,
        path: "",
        playing: false,
        paused: false,
        position: 0,
        duration: queue[safeIndex]?.durationSec ?? 0,
        streaming: false,
        activeStreamTaskId: "",
        streamLoadedBytes: 0,
        waitingBuffer: false,
        pendingSeekSec: null,
        resumePosition: 0,
        error: "",
      },
      lyrics: defaultLyrics,
    }));
    void loadAndPlayCurrent(get);
  },

  playLocalFile: (item) => {
    const title = fileNameWithoutExtension(item.name);
    const track: Track = {
      id: item.path,
      title,
      artist: "本地音乐",
      album: "",
      durationSec: 0,
      format: item.name.split(".").pop()?.toLowerCase() ?? "",
      sizeText: "",
      sizeBytes: item.sizeBytes,
      source: "kuwo",
      sourceName: "本地",
      url: "",
      coverUrl: "",
      availability: "playable",
      localPath: item.path,
    };
    set((state) => ({
      player: {
        ...state.player,
        queue: [track],
        currentIndex: 0,
        path: item.path,
        position: 0,
        duration: 0,
        streaming: false,
        activeStreamTaskId: "",
        streamLoadedBytes: 0,
        waitingBuffer: false,
        pendingSeekSec: null,
        error: "",
      },
      lyrics: defaultLyrics,
    }));
    void api
      .playerLoad(item.path, true)
      .then((snapshot) => get().handlePlayerState(snapshot))
      .catch((error) => get().showSnackbar(`无法播放本地文件：${String(error)}`));
    void get().loadLyricsForCurrent();
  },

  togglePlay: async () => {
    const player = get().player;
    if (player.path) {
      try {
        const snapshot = player.playing ? await api.playerPause() : await api.playerPlay();
        get().handlePlayerState(snapshot);
      } catch (error) {
        get().showSnackbar(`播放控制失败：${String(error)}`);
      }
      return;
    }
    if (player.currentIndex >= 0) void loadAndPlayCurrent(get);
  },

  playNext: () => {
    const state = get();
    const { queue, currentIndex, streaming, waitingBuffer } = state.player;
    if (queue.length === 0) return;
    if (streaming && waitingBuffer) {
      set((current) => ({
        player: { ...current.player, waitingBuffer: false, pendingSeekSec: null },
      }));
    }
    let next = currentIndex + 1;
    if (next >= queue.length) {
      if (state.settings.loopMode === 0) return;
      next = 0;
    }
    state.playTracks(queue, next);
  },

  playPrevious: () => {
    const state = get();
    const { queue, currentIndex } = state.player;
    if (queue.length === 0) return;
    let previous = currentIndex - 1;
    if (previous < 0) previous = state.settings.loopMode === 0 ? 0 : queue.length - 1;
    state.playTracks(queue, previous);
  },

  seekTo: async (seconds) => {
    const state = get();
    const player = state.player;
    if (!player.path) return;
    const duration = player.duration || player.queue[player.currentIndex]?.durationSec || 0;
    const safe = Math.max(0, Math.min(seconds, duration || seconds));
    if (player.streaming && player.activeStreamTaskId) {
      const task = state.tasks[player.activeStreamTaskId];
      const received = task?.receivedBytes ?? 0;
      const total = task?.totalBytes || player.queue[player.currentIndex]?.sizeBytes || 0;
      const buffered = total > 0 && player.duration > 0 ? (player.duration * received) / total : player.duration;
      if (task && task.status !== "done" && safe > Math.max(0, buffered - 1.5)) {
        set((current) => ({
          player: {
            ...current.player,
            waitingBuffer: true,
            pendingSeekSec: safe,
            resumePosition: safe,
          },
        }));
        state.showSnackbar("目标位置尚未缓冲，下载到位后会自动跳转");
        return;
      }
    }
    try {
      get().handlePlayerState(await api.playerSeek(safe));
    } catch (error) {
      state.showSnackbar(`跳转失败：${String(error)}`);
    }
  },

  setVolumePercent: async (percent) => {
    const volume = Math.max(0, Math.min(100, Math.round(percent)));
    get().patchSettings({ volume }, true);
    set((state) => ({ player: { ...state.player, volume: volume / 100 } }));
    await api.playerSetVolume(volume / 100).catch(() => {});
  },

  cycleLoopMode: () => {
    const next = ((get().settings.loopMode + 1) % 3) as 0 | 1 | 2;
    get().patchSettings({ loopMode: next }, true);
  },

  clearPlaybackQueue: async () => {
    playRequestSeq += 1;
    await api.playerStop().catch(() => {});
    set((state) => ({
      player: {
        ...defaultPlayer,
        volume: state.player.volume,
        endedSeq: state.player.endedSeq,
      },
      lyrics: defaultLyrics,
      queueOpen: false,
    }));
  },

  handlePlayerState: (snapshot) => {
    const state = get();
    const previousEnded = state.player.endedSeq;
    const endedNow = snapshot.endedSeq > previousEnded;
    set((current) => ({
      player: {
        ...current.player,
        ...snapshot,
        volume: current.player.volume,
      },
      lyrics: emptyLyricIfPathChanged(state.player.path, snapshot.path, current.lyrics),
    }));
    if (endedNow) void handleTrackEnded(get);
  },

  loadLyricsForCurrent: async () => {
    const state = get();
    const track = state.player.queue[state.player.currentIndex];
    if (!track) {
      set({ lyrics: { raw: "", lines: [], loading: false, error: "当前没有播放歌曲" } });
      return;
    }
    const requestTrackKey = trackKey(track);
    void requestTrackKey;
    set({ lyrics: { raw: "", lines: [], loading: true, error: "" } });
    try {
      let raw: string | null = null;
      if (state.player.path) raw = await api.readLyric(state.player.path).catch(() => null);
      if (!raw) raw = await api.getLyric(track, state.settings.lyricMode);
      const lines = parseLrc(raw ?? "");
      set({ lyrics: { raw: raw ?? "", lines, loading: false, error: lines.length ? "" : "这首歌暂时没有歌词" } });
    } catch (error) {
      set({ lyrics: { raw: "", lines: [], loading: false, error: String(error) } });
    }
  },
}));

function emptyLyricIfPathChanged(
  previousPath: string,
  nextPath: string,
  current: LyricsState,
): LyricsState {
  if (previousPath && nextPath && previousPath !== nextPath) return defaultLyrics;
  return current;
}

async function loadAndPlayCurrent(get: () => AppStore) {
  const state = get();
  const track = state.player.queue[state.player.currentIndex];
  if (!track) return;
  const requestSeq = ++playRequestSeq;
  state.setQueueOpen(false);
  await api.playerStop().catch(() => {});
  if (requestSeq !== playRequestSeq) return;
  void state.loadLyricsForCurrent();

  if (track.localPath) {
    try {
      const snapshot = await api.playerLoad(track.localPath, true);
      if (requestSeq !== playRequestSeq) return;
      get().handlePlayerState(snapshot);
    } catch (error) {
      get().showSnackbar(`无法播放：${String(error)}`);
    }
    return;
  }

  let localPath: string | null = null;
  try {
    localPath = await api.findLocalMedia(track);
  } catch {
    localPath = null;
  }
  if (requestSeq !== playRequestSeq) return;
  if (localPath) {
    try {
      const snapshot = await api.playerLoad(localPath, true);
      if (requestSeq !== playRequestSeq) return;
      setLocalPathInQueue(get, track, localPath);
      get().handlePlayerState(snapshot);
    } catch (error) {
      get().showSnackbar(`无法播放本地文件：${String(error)}`);
    }
    return;
  }
  if (track.availability !== "playable") {
    get().showSnackbar("这首歌没有可用的完整直链");
    return;
  }

  const job = buildDownloadJob(newId(), track, "stream", state.settings);
  const task = createTask(job);
  state.tasks[job.taskId] = task;
  useAppStore.setState((current) => ({
    tasks: { ...current.tasks, [job.taskId]: task },
    taskOrder: [job.taskId, ...current.taskOrder.filter((id) => id !== job.taskId)],
    player: {
      ...current.player,
      streaming: true,
      activeStreamTaskId: job.taskId,
      streamLoadedBytes: 0,
      lastStreamLoadErrorAt: 0,
      waitingBuffer: false,
      pendingSeekSec: null,
      resumePosition: 0,
      error: "",
    },
  }));
  try {
    await api.startDownload([job]);
  } catch (error) {
    get().showSnackbar(`边下边播启动失败：${String(error)}`);
  }
}

function setLocalPathInQueue(get: () => AppStore, track: Track, path: string) {
  useAppStore.setState((state) => ({
    player: {
      ...state.player,
      queue: state.player.queue.map((item) => (trackKey(item) === trackKey(track) ? { ...item, localPath: path } : item)),
    },
  }));
}

async function handleStreamEvent(get: () => AppStore, event: DownloadEvent) {
  const state = get();
  const player = state.player;
  if (event.taskId !== player.activeStreamTaskId) return;
  const track = player.queue[player.currentIndex];
  if (!track) return;

  if (event.status === "failed") {
    useAppStore.setState((current) => ({
      player: { ...current.player, streaming: false, playing: false, error: friendlyError(event.error, "试听失败") },
    }));
    const friendly = friendlyError(event.error, "试听失败，请稍后重试");
    state.showSnackbar(`边下边播失败：${friendly}`);
    return;
  }
  if (!event.path) return;
  const threshold = Math.min(768 * 1024, Math.max(128 * 1024, Math.floor((event.totalBytes || track.sizeBytes) * 0.12)));
  const loaded = player.streamLoadedBytes;

  try {
    if (loaded === 0 && event.receivedBytes >= threshold) {
      const snapshot = await api.playerLoad(event.path, true);
      if (get().player.activeStreamTaskId !== event.taskId) return;
      useAppStore.setState((current) => ({
        player: {
          ...current.player,
          path: event.path,
          streamLoadedBytes: event.receivedBytes,
          streaming: true,
          waitingBuffer: false,
        },
      }));
      get().handlePlayerState(snapshot);
      return;
    }
    if (event.status === "done" && loaded === 0) {
      const snapshot = await api.playerLoad(event.path, true);
      useAppStore.setState((current) => ({
        player: {
          ...current.player,
          path: event.path,
          streamLoadedBytes: event.receivedBytes,
          streaming: true,
        },
      }));
      get().handlePlayerState(snapshot);
      return;
    }
    if (
      loaded > 0 &&
      player.waitingBuffer &&
      (event.status === "done" || event.receivedBytes >= loaded + 160 * 1024)
    ) {
      const target = player.pendingSeekSec ?? player.resumePosition;
      const snapshot = await api.playerLoad(event.path, true, target > 0 ? target : undefined);
      if (get().player.activeStreamTaskId !== event.taskId) return;
      useAppStore.setState((current) => ({
        player: {
          ...current.player,
          path: event.path,
          streamLoadedBytes: event.receivedBytes,
          waitingBuffer: false,
          pendingSeekSec: null,
          resumePosition: 0,
        },
      }));
      get().handlePlayerState(snapshot);
    }
  } catch (error) {
    const now = Date.now();
    if (now - player.lastStreamLoadErrorAt > 800) {
      useAppStore.setState((current) => ({
        player: {
          ...current.player,
          lastStreamLoadErrorAt: now,
          error: friendlyError(error, "播放缓冲失败，请稍后重试"),
        },
      }));
    }
  }
}

async function handleTrackEnded(get: () => AppStore) {
  const state = get();
  const player = state.player;
  const track = player.queue[player.currentIndex];
  if (!track) return;

  if (player.streaming && player.activeStreamTaskId) {
    const task = state.tasks[player.activeStreamTaskId];
    const loaded = player.streamLoadedBytes;
    const hasMore = task && task.status !== "done" && task.receivedBytes > loaded;
    if (hasMore) {
      useAppStore.setState((current) => ({
        player: {
          ...current.player,
          playing: false,
          paused: false,
          waitingBuffer: true,
          resumePosition: current.player.position,
        },
      }));
      return;
    }
    if (task && task.status !== "done") {
      useAppStore.setState((current) => ({
        player: {
          ...current.player,
          playing: false,
          paused: false,
          waitingBuffer: true,
          resumePosition: current.player.position,
        },
      }));
      return;
    }
    if (player.duration > 0 && player.position < player.duration - 0.6) {
      try {
        const snapshot = await api.playerLoad(player.path, true, player.position);
        get().handlePlayerState(snapshot);
        return;
      } catch {
        // fall through to normal next-track behavior
      }
    }
  }

  const loopMode = state.settings.loopMode;
  if (loopMode === 0) {
    if (player.currentIndex + 1 < player.queue.length) {
      state.playTracks(player.queue, player.currentIndex + 1);
    } else {
      useAppStore.setState((current) => ({ player: { ...current.player, playing: false, paused: false } }));
    }
    return;
  }
  if (loopMode === 2) {
    state.playTracks(player.queue, player.currentIndex);
    return;
  }
  const next = (player.currentIndex + 1) % player.queue.length;
  state.playTracks(player.queue, next);
}
