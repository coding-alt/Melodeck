import { useMemo, useState } from "react";
import {
  Ban,
  CheckCircle2,
  CircleAlert,
  Clock3,
  Copy,
  DownloadCloud,
  FileAudio,
  FileClock,
  FileMusic,
  FolderOpen,
  History,
  ListChecks,
  LoaderCircle,
  Pause,
  Play,
  RefreshCw,
  RotateCcw,
  Search,
  Trash2,
  Wrench,
} from "lucide-react";
import * as api from "../lib/api";
import { formatBytes, formatClock, formatDuration, formatSpeed, friendlyError } from "../lib/format";
import { useAppStore } from "../store/appStore";
import type { DownloadTask, FileItem, HistoryEntry } from "../types";
import { TrackArtwork } from "../components/TrackArtwork";

type TabKey = "tasks" | "history" | "files";

const statusText: Record<DownloadTask["status"], string> = {
  queued: "等待中",
  resolving: "获取直链",
  downloading: "下载中",
  paused: "已暂停",
  done: "已完成",
  failed: "下载失败",
  cancelled: "已取消",
};

export function DownloadsPage() {
  const [tab, setTab] = useState<TabKey>("tasks");
  const tasks = useAppStore((state) => state.tasks);
  const taskOrder = useAppStore((state) => state.taskOrder);
  const history = useAppStore((state) => state.history);
  const downloads = useAppStore((state) => state.downloads);
  const paths = useAppStore((state) => state.paths);
  const setPage = useAppStore((state) => state.setPage);
  const pauseTask = useAppStore((state) => state.pauseTask);
  const resumeTask = useAppStore((state) => state.resumeTask);
  const cancelTask = useAppStore((state) => state.cancelTask);
  const retryTask = useAppStore((state) => state.retryTask);
  const clearFinishedTasks = useAppStore((state) => state.clearFinishedTasks);
  const refreshHistory = useAppStore((state) => state.refreshHistory);
  const refreshDownloads = useAppStore((state) => state.refreshDownloads);
  const clearHistory = useAppStore((state) => state.clearHistory);
  const removeHistoryEntry = useAppStore((state) => state.removeHistoryEntry);
  const renameHistoryFiles = useAppStore((state) => state.renameHistoryFiles);
  const deleteDownloadFile = useAppStore((state) => state.deleteDownloadFile);
  const cleanLyricsFiles = useAppStore((state) => state.cleanLyricsFiles);
  const playLocalFile = useAppStore((state) => state.playLocalFile);
  const askConfirm = useAppStore((state) => state.askConfirm);
  const showSnackbar = useAppStore((state) => state.showSnackbar);

  const visibleTasks = useMemo(
    () => taskOrder.map((id) => tasks[id]).filter((task): task is DownloadTask => Boolean(task && task.mode !== "stream")),
    [taskOrder, tasks],
  );
  const activeTasks = visibleTasks.filter((task) => ["queued", "resolving", "downloading"].includes(task.status));
  const completedTasks = visibleTasks.filter((task) => task.status === "done");
  const totalSpeed = activeTasks.reduce((sum, task) => sum + task.speedBps, 0);

  const openOutDir = () => void api.openFolder(paths.outDir).catch((error) => showSnackbar(`无法打开下载目录：${String(error)}`));

  const confirmDeleteFile = (item: FileItem) => {
    askConfirm({
      title: "删除本地音乐",
      body: `将删除“${item.name}”以及同名 .lrc、.lrcx 歌词与封面文件，此操作不可撤销。`,
      confirmLabel: "删除文件",
      danger: true,
      onConfirm: () => deleteDownloadFile(item),
    });
  };

  const confirmClearHistory = () => {
    askConfirm({
      title: "清空下载历史",
      body: `将移除 ${history.length} 条历史记录，已经下载好的音乐文件不会受到影响。`,
      confirmLabel: "清空历史",
      danger: true,
      onConfirm: clearHistory,
    });
  };

  const confirmCleanLyrics = () => {
    askConfirm({
      title: "整理旧歌词",
      body: "会扫描下载目录：把 .lrc 中的逐字标签移除，并把逐字时间另存为同名 .lrcx。干净的歌词不会修改。",
      confirmLabel: "开始整理",
      danger: false,
      onConfirm: cleanLyricsFiles,
    });
  };

  return (
    <div className="page-page downloads-page">
      <section className="downloads-hero">
        <div>
          <span className="hero-eyebrow">
            <DownloadCloud size={15} />
            下载工作台
          </span>
          <h2>每一首，都有迹可循。</h2>
          <p>任务进度、历史记录和本地音乐集中管理；所有数据只写入这台电脑。</p>
        </div>
        <div className="downloads-hero__actions">
          <button type="button" className="m3-button m3-button--tonal" onClick={() => void refreshHistory().then(refreshDownloads)}>
            <RefreshCw size={16} />
            刷新
          </button>
          <button type="button" className="m3-button m3-button--filled" onClick={openOutDir}>
            <FolderOpen size={17} />
            打开下载目录
          </button>
        </div>
      </section>

      <section className="stats-grid" aria-label="下载概览">
        <StatCard icon={<DownloadCloud size={21} />} label="进行中" value={String(activeTasks.length)} note={totalSpeed > 0 ? formatSpeed(totalSpeed) : "等待新任务"} tone="primary" />
        <StatCard icon={<CheckCircle2 size={21} />} label="已完成" value={String(completedTasks.length)} note={`本次运行 ${visibleTasks.length} 个任务`} tone="mint" />
        <StatCard icon={<FileAudio size={21} />} label="本地音乐" value={String(downloads.length)} note={paths.outDir} tone="peach" />
        <StatCard icon={<History size={21} />} label="历史记录" value={String(history.length)} note={`最多保留 500 条`} tone="violet" />
      </section>

      <section className="download-tabs surface-card">
        <div className="tab-bar" role="tablist" aria-label="下载中心分区">
          <TabButton active={tab === "tasks"} onClick={() => setTab("tasks")} icon={<ListChecks size={17} />} label="任务" count={visibleTasks.length} />
          <TabButton active={tab === "history"} onClick={() => setTab("history")} icon={<History size={17} />} label="历史" count={history.length} />
          <TabButton active={tab === "files"} onClick={() => setTab("files")} icon={<FileMusic size={17} />} label="已下载" count={downloads.length} />
          <div className="tab-bar__spacer" />
          {tab === "tasks" && (
            <button type="button" className="text-icon-button" onClick={clearFinishedTasks} disabled={!visibleTasks.some((task) => ["done", "failed", "cancelled"].includes(task.status))}>
              <Trash2 size={15} />
              清除已结束
            </button>
          )}
          {tab === "history" && (
            <>
              <button type="button" className="text-icon-button" onClick={() => void renameHistoryFiles()} disabled={history.length === 0}>
                <Wrench size={15} />
                批量改名
              </button>
              <button type="button" className="text-icon-button text-icon-button--danger" onClick={confirmClearHistory} disabled={history.length === 0}>
                <Trash2 size={15} />
                清空历史
              </button>
            </>
          )}
          {tab === "files" && (
            <>
              <button type="button" className="text-icon-button" onClick={() => void renameHistoryFiles()} disabled={history.length === 0}>
                <Wrench size={15} />
                按历史改名
              </button>
              <button type="button" className="text-icon-button" onClick={confirmCleanLyrics} disabled={downloads.length === 0}>
                整理歌词
              </button>
              <button type="button" className="text-icon-button" onClick={() => void refreshDownloads()}>
                <RefreshCw size={15} />
                刷新
              </button>
            </>
          )}
        </div>

        {tab === "tasks" && (
          <TasksPanel
            tasks={visibleTasks}
            onPause={(id) => void pauseTask(id)}
            onResume={(id) => void resumeTask(id)}
            onCancel={(id) => void cancelTask(id)}
            onRetry={(id) => void retryTask(id)}
            onReveal={(path) => void api.revealFile(path).catch(() => showSnackbar("文件可能已被移动或删除"))}
            onSearch={() => setPage("search")}
          />
        )}
        {tab === "history" && (
          <HistoryPanel
            history={history}
            downloads={downloads}
            onPlay={playLocalFile}
            onReveal={(path) => void api.revealFile(path).catch(() => showSnackbar("文件可能已被移动或删除"))}
            onCopy={async (entry) => {
              await api.writeClipboard(entry.label);
              showSnackbar(`已复制：${entry.label}`);
            }}
            onRemove={(entry) => void removeHistoryEntry(entry.id)}
            onGoSearch={() => setPage("search")}
          />
        )}
        {tab === "files" && (
          <FilesPanel
            files={downloads}
            onPlay={playLocalFile}
            onReveal={(path) => void api.revealFile(path).catch(() => showSnackbar("无法定位该文件"))}
            onCopy={async (item) => {
              await api.writeClipboard(item.name);
              showSnackbar(`已复制文件名：${item.name}`);
            }}
            onDelete={confirmDeleteFile}
            onGoSearch={() => setPage("search")}
          />
        )}
      </section>
    </div>
  );
}

function StatCard({
  icon,
  label,
  value,
  note,
  tone,
}: {
  icon: React.ReactNode;
  label: string;
  value: string;
  note: string;
  tone: "primary" | "mint" | "peach" | "violet";
}) {
  return (
    <div className={`stat-card stat-card--${tone}`}>
      <div className="stat-card__icon">{icon}</div>
      <div>
        <span>{label}</span>
        <strong>{value}</strong>
        <small title={note}>{note}</small>
      </div>
    </div>
  );
}

function TabButton({
  active,
  onClick,
  icon,
  label,
  count,
}: {
  active: boolean;
  onClick: () => void;
  icon: React.ReactNode;
  label: string;
  count: number;
}) {
  return (
    <button type="button" role="tab" aria-selected={active} className={`tab-button ${active ? "is-active" : ""}`} onClick={onClick}>
      {icon}
      {label}
      <span>{count}</span>
    </button>
  );
}

function TasksPanel({
  tasks,
  onPause,
  onResume,
  onCancel,
  onRetry,
  onReveal,
  onSearch,
}: {
  tasks: DownloadTask[];
  onPause: (id: string) => void;
  onResume: (id: string) => void;
  onCancel: (id: string) => void;
  onRetry: (id: string) => void;
  onReveal: (path: string) => void;
  onSearch: () => void;
}) {
  if (tasks.length === 0) {
    return (
      <div className="empty-state empty-state--inside">
        <div className="empty-state__icon">
          <DownloadCloud size={30} />
        </div>
        <h3>还没有下载任务</h3>
        <p>回到搜索页勾选歌曲，音频、歌词与封面会自动进入这里。</p>
        <button type="button" className="m3-button m3-button--tonal" onClick={onSearch}>
          <Search size={16} />
          去搜索音乐
        </button>
      </div>
    );
  }
  return (
    <div className="task-list">
      {tasks.map((task) => (
        <TaskRow key={task.taskId} task={task} onPause={onPause} onResume={onResume} onCancel={onCancel} onRetry={onRetry} onReveal={onReveal} />
      ))}
    </div>
  );
}

function TaskRow({
  task,
  onPause,
  onResume,
  onCancel,
  onRetry,
  onReveal,
}: {
  task: DownloadTask;
  onPause: (id: string) => void;
  onResume: (id: string) => void;
  onCancel: (id: string) => void;
  onRetry: (id: string) => void;
  onReveal: (path: string) => void;
}) {
  const total = task.totalBytes || task.track.sizeBytes;
  const progress = task.status === "done" ? 100 : total > 0 ? Math.min(100, (task.receivedBytes / total) * 100) : 0;
  const active = ["queued", "resolving", "downloading"].includes(task.status);
  const errorText = task.error ? friendlyError(task.error, "下载失败，请稍后重试") : "";
  return (
    <article className={`task-row task-row--${task.status}`}>
      <TrackArtwork coverUrl={task.track.coverUrl} title={task.track.title} source={task.track.source} className="task-row__art" rounded="lg" />
      <div className="task-row__main">
        <div className="task-row__title">
          <div>
            <strong>{task.track.title}</strong>
            <span>
              {task.track.artist}
              {task.track.album ? ` · ${task.track.album}` : ""}
            </span>
          </div>
          <StatusBadge status={task.status} />
        </div>
        <div className="task-progress">
          <div className="task-progress__track">
            <span style={{ width: `${progress}%` }} className={task.status === "failed" ? "is-failed" : ""} />
          </div>
          <div className="task-progress__meta">
            <span>
              {task.mode === "lyric_only" ? "仅下载歌词" : `${formatBytes(task.receivedBytes)} / ${total > 0 ? formatBytes(total) : "大小未知"}`}
              {task.speedBps > 0 ? ` · ${formatSpeed(task.speedBps)}` : ""}
            </span>
            <span>{progress > 0 ? `${Math.round(progress)}%` : task.track.format.toUpperCase() || "—"}</span>
          </div>
        </div>
        {errorText && (
          <div className="task-row__error" title={errorText}>
            <CircleAlert size={14} />
            <span>{errorText}</span>
          </div>
        )}
        {task.path && task.status === "done" && (
          <button type="button" className="task-row__path" onClick={() => onReveal(task.path)} title={task.path}>
            <FolderOpen size={14} />
            {task.path}
          </button>
        )}
      </div>
      <div className="task-row__actions">
        {active && (
          <button type="button" className="icon-action-button" onClick={() => onPause(task.taskId)} title="暂停" aria-label="暂停下载">
            <Pause size={17} />
          </button>
        )}
        {task.status === "paused" && (
          <button type="button" className="icon-action-button icon-action-button--primary" onClick={() => onResume(task.taskId)} title="继续" aria-label="继续下载">
            <Play size={17} fill="currentColor" />
          </button>
        )}
        {(active || task.status === "paused") && (
          <button type="button" className="icon-action-button icon-action-button--danger" onClick={() => onCancel(task.taskId)} title="取消" aria-label="取消下载">
            <Ban size={17} />
          </button>
        )}
        {(task.status === "failed" || task.status === "cancelled") && (
          <button type="button" className="m3-button m3-button--tonal m3-button--compact" onClick={() => onRetry(task.taskId)}>
            <RotateCcw size={15} />
            重试
          </button>
        )}
        {task.status === "done" && task.path && (
          <button type="button" className="icon-action-button" onClick={() => onReveal(task.path)} title="在文件夹中显示" aria-label="在文件夹中显示">
            <FolderOpen size={17} />
          </button>
        )}
      </div>
    </article>
  );
}

function StatusBadge({ status }: { status: DownloadTask["status"] }) {
  const icon =
    status === "downloading" || status === "resolving" || status === "queued" ? (
      <LoaderCircle size={13} className={status === "queued" ? "" : "spin"} />
    ) : status === "done" ? (
      <CheckCircle2 size={13} />
    ) : status === "paused" ? (
      <Clock3 size={13} />
    ) : (
      <CircleAlert size={13} />
    );
  return (
    <span className={`task-status task-status--${status}`}>
      {icon}
      {statusText[status]}
    </span>
  );
}

function HistoryPanel({
  history,
  downloads,
  onPlay,
  onReveal,
  onCopy,
  onRemove,
  onGoSearch,
}: {
  history: HistoryEntry[];
  downloads: FileItem[];
  onPlay: (item: FileItem) => void;
  onReveal: (path: string) => void;
  onCopy: (entry: HistoryEntry) => void;
  onRemove: (entry: HistoryEntry) => void;
  onGoSearch: () => void;
}) {
  if (history.length === 0) {
    return (
      <div className="empty-state empty-state--inside">
        <div className="empty-state__icon">
          <FileClock size={30} />
        </div>
        <h3>下载历史还是空的</h3>
        <p>完成、失败或取消的任务都会在这里留下一条本地记录。</p>
        <button type="button" className="m3-button m3-button--tonal" onClick={onGoSearch}>
          <Search size={16} />
          去搜索音乐
        </button>
      </div>
    );
  }
  return (
    <div className="data-table">
      <div className="data-table__head data-table__grid--history">
        <span>状态</span>
        <span>歌曲</span>
        <span>格式</span>
        <span>大小</span>
        <span>时间</span>
        <span className="align-right">操作</span>
      </div>
      <div className="data-table__body">
        {history.map((entry) => {
          const local = downloads.find((item) => item.path === entry.path);
          const success = entry.status === "完成";
          const statusText = entry.status.startsWith("失败") ? "失败" : entry.status;
          return (
            <div className="data-table__row data-table__grid--history" key={entry.id}>
              <span
                className={`history-status ${success ? "is-success" : entry.status.startsWith("失败") ? "is-failed" : "is-muted"}`}
                title={statusText}
              >
                {success ? <CheckCircle2 size={14} /> : entry.status.startsWith("失败") ? <CircleAlert size={14} /> : <Ban size={14} />}
                {statusText}
              </span>
              <span className="history-song">
                <strong>{entry.title}</strong>
                <small>{entry.artist}</small>
              </span>
              <span className="format-badge">{entry.format ? entry.format.toUpperCase() : "—"}</span>
              <span>{entry.sizeText || "—"}</span>
              <span>{formatClock(entry.timestamp)}</span>
              <span className="row-actions">
                {local && (
                  <button type="button" className="icon-action-button" onClick={() => onPlay(local)} title="播放本地文件" aria-label="播放">
                    <Play size={16} fill="currentColor" />
                  </button>
                )}
                {entry.path && (
                  <button type="button" className="icon-action-button" onClick={() => onReveal(entry.path)} title="定位文件" aria-label="定位文件">
                    <FolderOpen size={16} />
                  </button>
                )}
                <button type="button" className="icon-action-button" onClick={() => onCopy(entry)} title="复制歌曲信息" aria-label="复制歌曲信息">
                  <Copy size={16} />
                </button>
                <button type="button" className="icon-action-button icon-action-button--danger" onClick={() => onRemove(entry)} title="移除这条记录（不删除文件）" aria-label="移除记录">
                  <Trash2 size={16} />
                </button>
              </span>
            </div>
          );
        })}
      </div>
    </div>
  );
}

function FilesPanel({
  files,
  onPlay,
  onReveal,
  onCopy,
  onDelete,
  onGoSearch,
}: {
  files: FileItem[];
  onPlay: (item: FileItem) => void;
  onReveal: (path: string) => void;
  onCopy: (item: FileItem) => void;
  onDelete: (item: FileItem) => void;
  onGoSearch: () => void;
}) {
  if (files.length === 0) {
    return (
      <div className="empty-state empty-state--inside">
        <div className="empty-state__icon">
          <FileMusic size={30} />
        </div>
        <h3>下载目录里还没有音乐</h3>
        <p>完成下载后，音频文件会自动出现在这里，双击即可播放。</p>
        <button type="button" className="m3-button m3-button--tonal" onClick={onGoSearch}>
          <Search size={16} />
          去搜索音乐
        </button>
      </div>
    );
  }
  return (
    <div className="data-table">
      <div className="data-table__head data-table__grid--files">
        <span>文件名</span>
        <span>格式</span>
        <span>大小</span>
        <span>修改时间</span>
        <span className="align-right">操作</span>
      </div>
      <div className="data-table__body">
        {files.map((item) => (
          <div className="data-table__row data-table__grid--files" key={item.path} onDoubleClick={() => onPlay(item)}>
            <span className="file-cell">
              <span className="file-icon">
                <FileAudio size={17} />
              </span>
              <strong title={item.name}>{item.name}</strong>
            </span>
            <span className="format-badge">{item.name.split(".").pop()?.toUpperCase() ?? "—"}</span>
            <span>{formatBytes(item.sizeBytes)}</span>
            <span>{formatClock(item.modifiedSec)}</span>
            <span className="row-actions">
              <button type="button" className="icon-action-button icon-action-button--primary" onClick={() => onPlay(item)} title="播放" aria-label="播放本地文件">
                <Play size={16} fill="currentColor" />
              </button>
              <button type="button" className="icon-action-button" onClick={() => onReveal(item.path)} title="在文件夹中显示" aria-label="定位文件">
                <FolderOpen size={16} />
              </button>
              <button type="button" className="icon-action-button" onClick={() => onCopy(item)} title="复制文件名" aria-label="复制文件名">
                <Copy size={16} />
              </button>
              <button type="button" className="icon-action-button icon-action-button--danger" onClick={() => onDelete(item)} title="删除文件" aria-label="删除文件">
                <Trash2 size={16} />
              </button>
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}
