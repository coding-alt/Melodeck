import { Download, Search, Settings } from "lucide-react";
import { useAppStore } from "../store/appStore";

export function Sidebar() {
  const page = useAppStore((state) => state.page);
  const setPage = useAppStore((state) => state.setPage);
  const setSettingsOpen = useAppStore((state) => state.setSettingsOpen);
  const settingsOpen = useAppStore((state) => state.settingsOpen);
  const activeTasks = useAppStore(
    (state) =>
      Object.values(state.tasks).filter((task) => task.mode !== "stream" && ["queued", "resolving", "downloading"].includes(task.status)).length,
  );

  return (
    <aside className="nav-rail" aria-label="主导航">
      <div className="brand-mark" aria-label="音栈 Melodeck">
        <img src="/melodeck.svg" alt="" />
      </div>

      <nav className="nav-rail__items">
        <button
          type="button"
          className={`nav-item ${page === "search" ? "is-active" : ""}`}
          onClick={() => setPage("search")}
          aria-current={page === "search" ? "page" : undefined}
        >
          <span className="nav-item__indicator">
            <Search size={21} strokeWidth={2.2} />
          </span>
          <span>搜索</span>
        </button>
        <button
          type="button"
          className={`nav-item ${page === "downloads" ? "is-active" : ""}`}
          onClick={() => setPage("downloads")}
          aria-current={page === "downloads" ? "page" : undefined}
        >
          <span className="nav-item__indicator">
            <Download size={21} strokeWidth={2.2} />
            {activeTasks > 0 && <span className="nav-badge">{activeTasks > 9 ? "9+" : activeTasks}</span>}
          </span>
          <span>下载</span>
        </button>
      </nav>

      <div className="nav-rail__footer">
        <button
          type="button"
          className={`nav-icon-button ${settingsOpen ? "is-active" : ""}`}
          onClick={() => setSettingsOpen(!settingsOpen)}
          aria-label="设置"
          title="设置"
        >
          <Settings size={21} />
        </button>
        <span className="version-rail">v{useAppStore.getState().appVersion}</span>
      </div>
    </aside>
  );
}
