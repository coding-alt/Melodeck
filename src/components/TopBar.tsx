import { HardDrive, Monitor, Moon, Settings, Sun } from "lucide-react";
import { useAppStore } from "../store/appStore";
import type { ThemeMode } from "../types";

const themeOrder: ThemeMode[] = ["system", "light", "dark"];
const themeLabels: Record<ThemeMode, string> = {
  system: "跟随系统",
  light: "浅色主题",
  dark: "深色主题",
};

export function TopBar() {
  const page = useAppStore((state) => state.page);
  const settings = useAppStore((state) => state.settings);
  const patchSettings = useAppStore((state) => state.patchSettings);
  const setSettingsOpen = useAppStore((state) => state.setSettingsOpen);
  const setPage = useAppStore((state) => state.setPage);
  const tasks = useAppStore((state) => state.tasks);
  const activeTaskCount = Object.values(tasks).filter(
    (task) => task.mode !== "stream" && ["queued", "resolving", "downloading"].includes(task.status),
  ).length;
  const ThemeIcon = settings.theme === "dark" ? Moon : settings.theme === "light" ? Sun : Monitor;

  const cycleTheme = () => {
    const next = themeOrder[(themeOrder.indexOf(settings.theme) + 1) % themeOrder.length];
    patchSettings({ theme: next }, true);
  };

  return (
    <header className="top-bar">
      <div className="top-bar__title">
        <span className="top-bar__eyebrow">{page === "search" ? "DISCOVER" : "DOWNLOAD CENTER"}</span>
        <div>
          <h1>{page === "search" ? "发现音乐" : "下载与音乐库"}</h1>
          <p>{page === "search" ? "聚合搜索、在线试听与边下边播" : "任务、历史与本地文件统一管理"}</p>
        </div>
      </div>

      <div className="top-bar__actions">
        {activeTaskCount > 0 && (
          <button type="button" className="status-pill status-pill--active status-pill--button" onClick={() => setPage("downloads")}>
            <span className="pulse-dot" />
            正在下载 {activeTaskCount} 首
          </button>
        )}
        <span className="status-pill status-pill--quiet" title="设置、历史与缓存只保存在本机">
          <HardDrive size={14} />
          本地存储
        </span>
        <button type="button" className="top-icon-button" onClick={cycleTheme} title={`主题：${themeLabels[settings.theme]}`} aria-label="切换主题">
          <ThemeIcon size={19} />
        </button>
        <button type="button" className="top-icon-button" onClick={() => setSettingsOpen(true)} title="设置" aria-label="打开设置">
          <Settings size={19} />
        </button>
      </div>
    </header>
  );
}
