import { useEffect, useState } from "react";
import * as api from "./lib/api";
import { useAppStore } from "./store/appStore";
import { Sidebar } from "./components/Sidebar";
import { TopBar } from "./components/TopBar";
import { PlayerBar } from "./components/PlayerBar";
import { QueueDrawer, LyricsDrawer } from "./components/Drawers";
import { ConfirmDialog, Snackbar } from "./components/Feedback";
import { SearchPage } from "./pages/SearchPage";
import { DownloadsPage } from "./pages/DownloadsPage";
import { SettingsDialog } from "./pages/SettingsDialog";

export default function App() {
  const ready = useAppStore((state) => state.ready);
  const bootError = useAppStore((state) => state.bootError);
  const page = useAppStore((state) => state.page);
  const settings = useAppStore((state) => state.settings);
  const initialize = useAppStore((state) => state.initialize);
  const [resolvedTheme, setResolvedTheme] = useState<"light" | "dark">("light");

  useEffect(() => {
    void initialize();
  }, [initialize]);

  useEffect(() => {
    let mounted = true;
    const unlisteners: Array<() => void> = [];
    const setup = async () => {
      const registered = await Promise.all([
        api.onSearchSource((event) => useAppStore.getState().handleSearchSource(event)),
        api.onSearchComplete((queryId) => useAppStore.getState().handleSearchComplete(queryId)),
        api.onDownloadEvent((event) => useAppStore.getState().handleDownloadEvent(event)),
        api.onPlayerState((snapshot) => useAppStore.getState().handlePlayerState(snapshot)),
      ]);
      if (!mounted) {
        registered.forEach((unlisten) => unlisten());
      } else {
        unlisteners.push(...registered);
      }
    };
    void setup();
    return () => {
      mounted = false;
      unlisteners.forEach((unlisten) => unlisten());
    };
  }, []);

  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const next = settings.theme === "system" ? (media.matches ? "dark" : "light") : settings.theme;
      setResolvedTheme(next);
      document.documentElement.dataset.theme = next;
      document.documentElement.style.colorScheme = next;
    };
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [settings.theme]);

  useEffect(() => {
    document.documentElement.style.fontSize = `${16 * (settings.fontScale / 100)}px`;
    document.documentElement.style.setProperty("--accent-hue", settings.theme === "dark" ? "154" : "150");
  }, [settings.fontScale, settings.theme]);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      const typing =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        target?.tagName === "SELECT" ||
        target?.isContentEditable;
      if (event.key === " " && !typing && !event.repeat) {
        event.preventDefault();
        void useAppStore.getState().togglePlay();
      }
      if (event.key === "Escape") {
        const current = useAppStore.getState();
        if (!current.confirm && !current.settingsOpen && (current.queueOpen || current.lyricOpen)) {
          current.setQueueOpen(false);
          current.setLyricOpen(false);
        }
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, []);

  if (!ready) {
    return (
      <div className="boot-screen">
        <div className="boot-screen__mark">
          <img src="/melodeck.svg" alt="" />
          <span className="boot-ring" />
        </div>
        <h1>音栈 Melodeck</h1>
        <p>正在展开你的本地音乐工作台…</p>
      </div>
    );
  }

  return (
    <div className="app-shell" data-resolved-theme={resolvedTheme}>
      <Sidebar />
      <div className="workspace">
        <TopBar />
        <main className="workspace__main" id="main-content">
          {bootError ? (
            <div className="boot-error surface-card">
              <h2>应用启动时遇到问题</h2>
              <p>{bootError}</p>
            </div>
          ) : page === "search" ? (
            <SearchPage />
          ) : (
            <DownloadsPage />
          )}
        </main>
      </div>
      <PlayerBar />
      <LyricsDrawer />
      <QueueDrawer />
      <SettingsDialog />
      <ConfirmDialog />
      <Snackbar />
    </div>
  );
}
