import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  ArrowDownUp,
  Check,
  ChevronDown,
  CircleSlash2,
  Copy,
  Disc3,
  Download,
  FileMusic,
  Filter,
  FolderOpen,
  ListPlus,
  LoaderCircle,
  MoreHorizontal,
  Music2,
  Search,
  SquareCheckBig as SelectAll,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import * as api from "../lib/api";
import { formatDuration, formatMatches, trackMatchesFilter } from "../lib/format";
import { placeContextMenu, type MenuAnchor, type MenuPosition } from "../lib/menuPosition";
import { trackKey, useAppStore } from "../store/appStore";
import type { Track } from "../types";
import { TrackArtwork } from "../components/TrackArtwork";

const SUGGESTIONS = ["周杰伦", "晴天", "林俊杰", "陈奕迅", "邓紫棋"];

interface ContextMenuState {
  anchor: MenuAnchor;
  track: Track;
  rowIndex: number;
}

export function SearchPage() {
  const settings = useAppStore((state) => state.settings);
  const paths = useAppStore((state) => state.paths);
  const sources = useAppStore((state) => state.sources);
  const tracks = useAppStore((state) => state.tracks);
  const keyword = useAppStore((state) => state.searchKeyword);
  const submittedKeyword = useAppStore((state) => state.submittedKeyword);
  const searching = useAppStore((state) => state.searching);
  const sourceStates = useAppStore((state) => state.sourceStates);
  const selected = useAppStore((state) => state.selected);
  const formatFilter = useAppStore((state) => state.formatFilter);
  const filterText = useAppStore((state) => state.filterText);
  const sortKey = useAppStore((state) => state.sortKey);
  const sortDir = useAppStore((state) => state.sortDir);

  const setSearchKeyword = useAppStore((state) => state.setSearchKeyword);
  const setFormatFilter = useAppStore((state) => state.setFormatFilter);
  const setFilterText = useAppStore((state) => state.setFilterText);
  const changeSort = useAppStore((state) => state.changeSort);
  const startSearch = useAppStore((state) => state.startSearch);
  const toggleSelected = useAppStore((state) => state.toggleSelected);
  const setSelectedKeys = useAppStore((state) => state.setSelectedKeys);
  const clearSelection = useAppStore((state) => state.clearSelection);
  const toggleSearchSource = useAppStore((state) => state.toggleSearchSource);
  const patchSettings = useAppStore((state) => state.patchSettings);
  const enqueueTracks = useAppStore((state) => state.enqueueTracks);
  const playTracks = useAppStore((state) => state.playTracks);
  const showSnackbar = useAppStore((state) => state.showSnackbar);
  const askConfirm = useAppStore((state) => state.askConfirm);
  const setPage = useAppStore((state) => state.setPage);

  const [rowSelection, setRowSelection] = useState<Set<string>>(new Set());
  const [lastRowIndex, setLastRowIndex] = useState(-1);
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);
  const [menuPosition, setMenuPosition] = useState<MenuPosition | null>(null);
  const [filterOpen, setFilterOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);
  const filterTriggerRef = useRef<HTMLButtonElement>(null);
  const filterPopoverRef = useRef<HTMLDivElement>(null);
  const filterInputRef = useRef<HTMLInputElement>(null);

  const closeContextMenu = () => {
    setContextMenu(null);
    setMenuPosition(null);
  };

  useEffect(() => {
    if (!contextMenu) return;
    const closeOutside = (event: MouseEvent) => {
      if (!menuRef.current?.contains(event.target as Node)) closeContextMenu();
    };
    const closeForViewportChange = () => closeContextMenu();
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") closeContextMenu();
    };
    window.addEventListener("mousedown", closeOutside);
    window.addEventListener("keydown", escape);
    window.addEventListener("resize", closeForViewportChange);
    window.addEventListener("scroll", closeForViewportChange, true);
    return () => {
      window.removeEventListener("mousedown", closeOutside);
      window.removeEventListener("keydown", escape);
      window.removeEventListener("resize", closeForViewportChange);
      window.removeEventListener("scroll", closeForViewportChange, true);
    };
  }, [contextMenu]);

  useEffect(() => {
    if (!filterOpen) return;
    const closeOutside = (event: MouseEvent) => {
      const target = event.target as Node;
      if (
        filterPopoverRef.current?.contains(target) ||
        filterTriggerRef.current?.contains(target)
      ) {
        return;
      }
      setFilterOpen(false);
    };
    const closeEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") setFilterOpen(false);
    };
    const focusFrame = requestAnimationFrame(() => filterInputRef.current?.focus());
    window.addEventListener("mousedown", closeOutside);
    window.addEventListener("keydown", closeEscape);
    return () => {
      cancelAnimationFrame(focusFrame);
      window.removeEventListener("mousedown", closeOutside);
      window.removeEventListener("keydown", closeEscape);
    };
  }, [filterOpen]);

  useLayoutEffect(() => {
    if (!contextMenu || !menuRef.current) {
      setMenuPosition(null);
      return;
    }
    setMenuPosition(
      placeContextMenu(
        contextMenu.anchor,
        {
          width: menuRef.current.offsetWidth,
          height: menuRef.current.offsetHeight,
        },
        { width: window.innerWidth, height: window.innerHeight },
      ),
    );
  }, [contextMenu]);

  useEffect(() => {
    setRowSelection((current) => {
      const valid = new Set([...current].filter((key) => tracks.some((track) => trackKey(track) === key)));
      return valid.size === current.size ? current : valid;
    });
  }, [tracks]);

  const formatOptions = useMemo(() => {
    const formats = new Set<string>();
    if (formatFilter) formats.add(formatFilter);
    for (const track of tracks) if (track.format) formats.add(track.format.toLowerCase());
    return [...formats].sort((a, b) => {
      const priority = ["flac", "mp3", "m4a", "ogg", "wav", "ape", "aac", "opus"];
      return (priority.indexOf(a) + 100) - (priority.indexOf(b) + 100);
    });
  }, [tracks, formatFilter]);

  const visibleTracks = useMemo(() => {
    const filtered = tracks.filter(
      (track) =>
        formatMatches(track, formatFilter) &&
        trackMatchesFilter(track, filterText) &&
        track.availability === "playable",
    );
    return filtered.sort((a, b) => {
      let left: string | number = a[sortKey] as string | number;
      let right: string | number = b[sortKey] as string | number;
      if (typeof left === "string") left = left.toLowerCase();
      if (typeof right === "string") right = right.toLowerCase();
      if (left === right) return a.title.localeCompare(b.title, "zh-CN");
      const order = left < right ? -1 : 1;
      return sortDir === "asc" ? order : -order;
    });
  }, [tracks, formatFilter, filterText, sortKey, sortDir]);

  const visibleKeys = visibleTracks.map(trackKey);
  const selectedVisible = visibleTracks.filter((track) => selected[trackKey(track)]);
  const selectedRowTracks = visibleTracks.filter((track) => rowSelection.has(trackKey(track)));
  const allVisibleChecked = visibleKeys.length > 0 && visibleKeys.every((key) => selected[key]);
  const someVisibleChecked = visibleKeys.some((key) => selected[key]);
  const activeSources = settings.sources.filter((id) => sources.some((source) => source.id === id && source.available));
  const anySourceError = activeSources.some((source) => sourceStates[source]?.error);

  const submitSearch = (value = keyword) => {
    setSearchKeyword(value);
    void startSearch(value);
  };

  const changeLimit = (delta: number) => {
    const next = Math.max(5, Math.min(50, settings.limit + delta));
    patchSettings({ limit: next }, true);
  };

  const handleSelectAll = () => setSelectedKeys(visibleKeys, !allVisibleChecked);
  const handleClearSelection = () => clearSelection();
  const handleClearFilters = () => {
    setFilterText("");
    setFormatFilter("");
    setFilterOpen(false);
  };

  const handleRowClick = (event: React.MouseEvent, track: Track, index: number) => {
    const key = trackKey(track);
    setRowSelection((current) => {
      if (event.shiftKey && lastRowIndex >= 0) {
        const start = Math.min(lastRowIndex, index);
        const end = Math.max(lastRowIndex, index);
        const next = new Set(event.ctrlKey || event.metaKey ? current : []);
        for (let i = start; i <= end; i += 1) next.add(trackKey(visibleTracks[i]));
        return next;
      }
      if (event.ctrlKey || event.metaKey) {
        const next = new Set(current);
        if (next.has(key)) next.delete(key);
        else next.add(key);
        return next;
      }
      return new Set([key]);
    });
    setLastRowIndex(index);
  };

  const openContextForButton = (
    button: HTMLButtonElement,
    track: Track,
    rowIndex: number,
  ) => {
    const rect = button.getBoundingClientRect();
    setMenuPosition(null);
    setContextMenu({
      anchor: {
        type: "element",
        rect: {
          left: rect.left,
          right: rect.right,
          top: rect.top,
          bottom: rect.bottom,
        },
      },
      track,
      rowIndex,
    });
  };

  const openContextForRow = (event: React.MouseEvent, track: Track, rowIndex: number) => {
    event.preventDefault();
    if (rowIndex >= 0 && !rowSelection.has(trackKey(track))) setRowSelection(new Set([trackKey(track)]));
    setMenuPosition(null);
    setContextMenu({
      anchor: { type: "point", x: event.clientX, y: event.clientY },
      track,
      rowIndex,
    });
  };

  const locateOrDeleteLocal = async (track: Track, remove: boolean) => {
    const path = await api.findLocalMedia(track).catch(() => null);
    if (!path) {
      showSnackbar("本地还没有这首歌");
      return;
    }
    if (remove) {
      if (!paths.outDir || !path.startsWith(paths.outDir)) {
        showSnackbar("当前只找到试听缓存；请到下载中心删除缓存");
        return;
      }
      askConfirm({
        title: "删除本地文件",
        body: `将删除“${track.title} - ${track.artist}”的音频、歌词与封面，此操作不可撤销。`,
        confirmLabel: "删除文件",
        danger: true,
        onConfirm: async () => {
          await api.deleteDownload(path);
          await useAppStore.getState().refreshDownloads();
          showSnackbar(`已删除：${track.title} - ${track.artist}`);
        },
      });
    } else {
      await api.revealFile(path).catch(() => showSnackbar("无法在文件管理器中定位文件"));
    }
  };

  const contextAction = async (action: string) => {
    if (!contextMenu) return;
    const { track, rowIndex } = contextMenu;
    closeContextMenu();
    if (action === "play") playTracks(visibleTracks, rowIndex);
    if (action === "download") void enqueueTracks([track], "download");
    if (action === "lyric") void enqueueTracks([track], "lyric_only");
    if (action === "copy") {
      await api.writeClipboard(`${track.title} - ${track.artist}`);
      showSnackbar(`已复制：${track.title} - ${track.artist}`);
    }
    if (action === "select-all") setSelectedKeys(visibleKeys, true);
    if (action === "select-none") clearSelection();
    if (action === "locate") void locateOrDeleteLocal(track, false);
    if (action === "delete") void locateOrDeleteLocal(track, true);
    if (action === "open-folder") void api.openFolder(paths.outDir).catch(() => showSnackbar("无法打开下载目录"));
  };

  return (
    <div className="page-page search-page">
      <section className="search-hero search-hero--compact">
        <div className="search-hero__copy">
          <div className="search-hero__heading">
            <div>
              <div className="hero-eyebrow">
                <Sparkles size={13} />
                五音源聚合 · 本地优先
              </div>
              <h2>
                搜到一首，
                <span>落进你的音栈。</span>
              </h2>
            </div>
            <p>聚合酷我、网易云、酷狗、QQ 音乐与音乐库，双击结果即可播放。</p>
          </div>

          <form
            className="search-command"
            onSubmit={(event) => {
              event.preventDefault();
              submitSearch();
            }}
          >
            <Search size={19} />
            <input
              value={keyword}
              onChange={(event) => setSearchKeyword(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && event.nativeEvent.isComposing) event.preventDefault();
              }}
              placeholder="输入歌名、歌手或专辑…"
              aria-label="搜索音乐"
              spellCheck={false}
            />
            {keyword && (
              <button type="button" className="search-command__clear" onClick={() => setSearchKeyword("")} aria-label="清空关键词">
                <X size={16} />
              </button>
            )}
            <button
              type="button"
              className="m3-button m3-button--filled search-command__submit"
              disabled={searching}
              onPointerDown={(event) => {
                if (event.button !== 0 || searching) return;
                event.preventDefault();
                event.stopPropagation();
                submitSearch();
              }}
              onClick={(event) => {
                if (event.detail === 0) submitSearch();
              }}
            >
              {searching ? <LoaderCircle size={17} className="spin" /> : <Search size={17} />}
              {searching ? "搜索中" : "搜索"}
            </button>
          </form>
        </div>
      </section>

      <section className="search-controls surface-card">
        <div className="search-controls__top">
          <div className="source-chips" role="group" aria-label="选择音源">
            {sources.map((source) => {
              const checked = settings.sources.includes(source.id);
              const status = sourceStates[source.id];
              return (
                <button
                  key={source.id}
                  type="button"
                  className={`source-chip ${checked ? "is-checked" : ""} ${status?.error ? "has-error" : ""}`}
                  onClick={() => source.available && toggleSearchSource(source.id)}
                  disabled={!source.available}
                  title={source.available ? source.description : `${source.description}（暂不可用）`}
                >
                  <span className="source-chip__check">{checked ? <Check size={13} strokeWidth={3} /> : null}</span>
                  {source.name}
                  {status?.loading && <LoaderCircle size={13} className="spin" />}
                  {!status?.loading && status && !status.error && (
                    <span className="source-chip__count">{status.count}</span>
                  )}
                </button>
              );
            })}
          </div>

          <label className="compact-field">
            <span>格式</span>
            <span className="select-wrap">
              <select value={formatFilter} onChange={(event) => setFormatFilter(event.target.value)}>
                <option value="">全部格式</option>
                {formatOptions.map((format) => (
                  <option key={format} value={format}>
                    {format.toUpperCase()}
                  </option>
                ))}
              </select>
              <ChevronDown size={15} />
            </span>
          </label>

          <div className="compact-field">
            <span>每源</span>
            <div className="stepper">
              <button type="button" onClick={() => changeLimit(-5)} disabled={settings.limit <= 5} aria-label="减少条数">
                −
              </button>
              <strong>{settings.limit}</strong>
              <button type="button" onClick={() => changeLimit(5)} disabled={settings.limit >= 50} aria-label="增加条数">
                +
              </button>
            </div>
          </div>
        </div>

        <div className="control-line control-line--actions">
          <div className="action-group action-group--primary">
            <button
              type="button"
              className="m3-button m3-button--filled"
              disabled={selectedVisible.length === 0}
              onClick={() => void enqueueTracks(selectedVisible, "download")}
            >
              <Download size={17} />
              下载勾选
              {selectedVisible.length > 0 && <span className="button-count">{selectedVisible.length}</span>}
            </button>
            <button
              type="button"
              className="m3-button m3-button--tonal"
              disabled={selectedVisible.length === 0}
              onClick={() => void enqueueTracks(selectedVisible, "lyric_only")}
            >
              <FileMusic size={17} />
              仅下歌词
            </button>
          </div>

          <div className="action-group">
            <button type="button" className="text-icon-button" onClick={handleSelectAll} disabled={visibleTracks.length === 0}>
              <SelectAll size={16} />
              {allVisibleChecked ? "取消全选" : "全选"}
            </button>
            <button type="button" className="text-icon-button" onClick={handleClearSelection} disabled={!someVisibleChecked}>
              清空勾选
            </button>
            {selectedRowTracks.length > 0 && (
              <button type="button" className="text-icon-button text-icon-button--accent" onClick={() => void enqueueTracks(selectedRowTracks, "download")}>
                <ListPlus size={16} />
                下载选中行 {selectedRowTracks.length}
              </button>
            )}
          </div>

          <div className="selection-summary">
            <span>
              已勾选 <strong>{selectedVisible.length}</strong> / {visibleTracks.length}
            </span>
            <span className="selection-summary__dot" />
            <span>约 {selectedVisible.reduce((sum, track) => sum + track.sizeBytes, 0) > 0 ? formatBytesCompact(selectedVisible.reduce((sum, track) => sum + track.sizeBytes, 0)) : "0 MB"}</span>
          </div>
        </div>
      </section>

      <section className="results-toolbar">
        <div className="results-toolbar__left">
          {searching && (
            <span className="search-live">
              <span className="pulse-dot" />
              正在汇总各音源结果
            </span>
          )}
          {!searching && submittedKeyword && (
            <span className="result-count">
              “{submittedKeyword}” · {visibleTracks.length} 首
            </span>
          )}
          {anySourceError && !searching && (
            <span className="source-warning">
              <CircleSlash2 size={14} />
              部分音源暂不可用
            </span>
          )}
        </div>

        <div className="results-toolbar__right">
          <button
            ref={filterTriggerRef}
            type="button"
            className={`result-filter-trigger ${filterText ? "is-active" : ""} ${filterOpen ? "is-open" : ""}`}
            onClick={() => setFilterOpen((open) => !open)}
            title="仅在当前搜索结果中筛选，不会重新联网搜索"
            aria-expanded={filterOpen}
          >
            <Filter size={14} />
            {filterText ? "筛选中" : "筛选"}
            {filterText && <span>{visibleTracks.length}</span>}
          </button>
        </div>

        {filterOpen && (
          <div ref={filterPopoverRef} className="filter-popover" role="dialog" aria-label="筛选当前结果">
            <div className="filter-popover__heading">
              <strong>筛选当前结果</strong>
              <span>不会重新联网搜索</span>
            </div>
            <div className="filter-box filter-box--popover">
              <Filter size={15} />
              <input
                ref={filterInputRef}
                value={filterText}
                onChange={(event) => setFilterText(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === "Escape" || event.key === "Enter") setFilterOpen(false);
                }}
                placeholder="歌名 / 歌手 / 专辑，支持 歌手:周杰伦"
                aria-label="筛选当前搜索结果"
              />
              {filterText && (
                <button type="button" onClick={() => setFilterText("")} aria-label="清除结果筛选">
                  <X size={15} />
                </button>
              )}
            </div>
          </div>
        )}
      </section>

      {tracks.length === 0 && !searching ? (
        <SearchEmpty onPick={submitSearch} />
      ) : visibleTracks.length === 0 && searching ? (
        <SearchSkeleton />
      ) : visibleTracks.length === 0 ? (
        <div className="empty-state surface-card">
          <div className="empty-state__icon">
            <Filter size={29} />
          </div>
          <h3>没有符合当前筛选条件的歌曲</h3>
          <p>完全不可用的歌曲不会进入结果列表；可以调整关键词、格式或筛选条件再试。</p>
          <div className="empty-state__actions">
            <button type="button" className="m3-button m3-button--text" onClick={handleClearFilters}>
              清除筛选
            </button>
          </div>
        </div>
      ) : (
        <div className="track-table surface-card" role="table" aria-label="搜索结果">
          <div className="track-table__header" role="row">
            <div className="track-col track-col--check">
              <input
                type="checkbox"
                className="m3-checkbox"
                checked={allVisibleChecked}
                ref={(node) => {
                  if (node) node.indeterminate = someVisibleChecked && !allVisibleChecked;
                }}
                onChange={handleSelectAll}
                aria-label="全选当前结果"
              />
            </div>
            <SortHeader label="歌曲" column="title" active={sortKey} direction={sortDir} onSort={changeSort} />
            <SortHeader label="歌手" column="artist" active={sortKey} direction={sortDir} onSort={changeSort} className="track-col--artist" />
            <SortHeader label="专辑" column="album" active={sortKey} direction={sortDir} onSort={changeSort} className="track-col--album" />
            <SortHeader label="时长" column="durationSec" active={sortKey} direction={sortDir} onSort={changeSort} className="track-col--duration" />
            <SortHeader label="格式" column="format" active={sortKey} direction={sortDir} onSort={changeSort} className="track-col--format" />
            <SortHeader label="大小" column="sizeBytes" active={sortKey} direction={sortDir} onSort={changeSort} className="track-col--size" />
            <SortHeader label="来源" column="source" active={sortKey} direction={sortDir} onSort={changeSort} className="track-col--source" />
            <div className="track-col track-col--more" role="columnheader" />
          </div>

          <div className="track-table__body">
            {visibleTracks.map((track, index) => {
              const key = trackKey(track);
              const checked = Boolean(selected[key]);
              const rowSelected = rowSelection.has(key);
              const contextSelected = contextMenu?.track && trackKey(contextMenu.track) === key;
              return (
                <div
                  key={key}
                  className={`track-row ${checked ? "is-checked" : ""} ${rowSelected ? "is-row-selected" : ""} ${contextSelected ? "has-menu" : ""} ${index === 0 ? "is-current" : ""}`}
                  role="row"
                  tabIndex={0}
                  onClick={(event) => handleRowClick(event, track, index)}
                  onDoubleClick={() => playTracks(visibleTracks, index)}
                  onContextMenu={(event) => openContextForRow(event, track, index)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") playTracks(visibleTracks, index);
                    if (event.key === " ") {
                      event.preventDefault();
                      toggleSelected(key);
                    }
                  }}
                  aria-selected={rowSelected}
                >
                  <div className="track-col track-col--check">
                    <input
                      type="checkbox"
                      className="m3-checkbox"
                      checked={checked}
                      onClick={(event) => event.stopPropagation()}
                      onChange={() => toggleSelected(key)}
                      aria-label={`勾选 ${track.title}`}
                    />
                  </div>
                  <div className="track-col track-col--song">
                    <TrackArtwork coverUrl={track.coverUrl} title={track.title} source={track.source} className="track-art" />
                    <div className="track-song-copy">
                      <strong title={track.title}>{track.title}</strong>
                      <span className="track-song-mobile">
                        {track.artist} · {track.format || "—"} · {track.sizeText || "大小未知"}
                      </span>
                    </div>
                  </div>
                  <div className="track-col track-col--artist" title={track.artist}>
                    {track.artist || "—"}
                  </div>
                  <div className="track-col track-col--album" title={track.album}>
                    {track.album || "—"}
                  </div>
                  <div className="track-col track-col--duration">{track.durationSec > 0 ? formatDuration(track.durationSec) : "—"}</div>
                  <div className="track-col track-col--format">
                    {track.format ? <span className={`format-badge format-badge--${track.format.toLowerCase()}`}>{track.format.toUpperCase()}</span> : <span className="muted">—</span>}
                  </div>
                  <div className="track-col track-col--size">{track.sizeText || "—"}</div>
                  <div className="track-col track-col--source">
                    <span className={`source-badge source-badge--${track.source}`}>{track.sourceName}</span>
                  </div>
                  <div className="track-col track-col--more">
                    <button
                      type="button"
                      className="row-more"
                      // Open before focus changes so the first click is never swallowed.
                      onPointerDown={(event) => {
                        if (event.button !== 0) return;
                        event.preventDefault();
                        event.stopPropagation();
                        openContextForButton(event.currentTarget, track, index);
                      }}
                      onClick={(event) => {
                        event.stopPropagation();
                        if (event.detail === 0) {
                          openContextForButton(event.currentTarget, track, index);
                        }
                      }}
                      aria-label={`${track.title} 更多操作`}
                    >
                      <MoreHorizontal size={19} />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
          <footer className="track-table__footer">
            <span>双击播放 · 右键或 ⋯ 查看更多操作</span>
            <span>
              <ArrowDownUp size={13} />
              点击表头可排序
            </span>
          </footer>
        </div>
      )}

      {contextMenu &&
        createPortal(
          <div
            ref={menuRef}
            className="context-menu"
            style={{
              left: menuPosition?.left ?? -9999,
              top: menuPosition?.top ?? -9999,
              visibility: menuPosition ? "visible" : "hidden",
            }}
            role="menu"
            onContextMenu={(event) => event.preventDefault()}
          >
            <button type="button" role="menuitem" onClick={() => void contextAction("play")}>
              <Music2 size={16} />
              从此处开始播放
            </button>
            <button type="button" role="menuitem" onClick={() => void contextAction("download")}>
              <Download size={16} />
              下载这首歌
            </button>
            <button type="button" role="menuitem" onClick={() => void contextAction("lyric")}>
              <FileMusic size={16} />
              仅下载歌词
            </button>
            <button type="button" role="menuitem" onClick={() => void contextAction("copy")}>
              <Copy size={16} />
              复制“歌名 - 歌手”
            </button>
            <div className="context-menu__separator" />
            <button type="button" role="menuitem" onClick={() => void contextAction("select-all")}>
              <SelectAll size={16} />
              全选当前结果
            </button>
            <button type="button" role="menuitem" onClick={() => void contextAction("select-none")}>
              全不选
            </button>
            <div className="context-menu__separator" />
            <button type="button" role="menuitem" onClick={() => void contextAction("locate")}>
              <FolderOpen size={16} />
              在文件夹中定位
            </button>
            <button type="button" role="menuitem" className="is-danger" onClick={() => void contextAction("delete")}>
              <Trash2 size={16} />
              删除本地文件…
            </button>
            <button type="button" role="menuitem" onClick={() => void contextAction("open-folder")}>
              <FolderOpen size={16} />
              打开下载目录
            </button>
          </div>,
          document.body,
        )}
    </div>
  );
}

function SortHeader({
  label,
  column,
  active,
  direction,
  onSort,
  className = "",
}: {
  label: string;
  column: keyof Track;
  active: keyof Track;
  direction: "asc" | "desc";
  onSort: (column: keyof Track) => void;
  className?: string;
}) {
  const selected = active === column;
  return (
    <div className={`track-col ${className}`} role="columnheader" aria-sort={selected ? (direction === "asc" ? "ascending" : "descending") : "none"}>
      <button type="button" className={`sort-button ${selected ? "is-active" : ""}`} onClick={() => onSort(column)}>
        {label}
        <ArrowDownUp size={12} style={{ transform: selected && direction === "desc" ? "rotate(180deg)" : undefined }} />
      </button>
    </div>
  );
}

function SearchEmpty({ onPick }: { onPick: (keyword: string) => void }) {
  return (
    <div className="search-empty surface-card">
      <div className="search-empty__art">
        <div className="shelf-card shelf-card--one" />
        <div className="shelf-card shelf-card--two" />
        <div className="shelf-disc">
          <Disc3 size={42} />
        </div>
      </div>
      <div className="search-empty__copy">
        <span className="section-kicker">YOUR MUSIC STACK</span>
        <h3>从一个关键词开始</h3>
        <p>搜索结果会随着音源返回逐步出现。双击任意一行即可播放整张结果列表，未下载的歌曲会自动边下边播。</p>
        <div className="empty-tags">
          {SUGGESTIONS.map((item) => (
            <button key={item} type="button" onClick={() => onPick(item)}>
              <Search size={14} />
              {item}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}

function SearchSkeleton() {
  return (
    <div className="track-table surface-card track-table--skeleton" aria-label="正在搜索">
      {Array.from({ length: 7 }).map((_, index) => (
        <div className="skeleton-row" key={index} style={{ animationDelay: `${index * 60}ms` }}>
          <span className="skeleton skeleton--square" />
          <span className="skeleton skeleton--title" />
          <span className="skeleton skeleton--short" />
          <span className="skeleton skeleton--short" />
          <span className="skeleton skeleton--pill" />
          <span className="skeleton skeleton--short" />
        </div>
      ))}
    </div>
  );
}

function formatBytesCompact(bytes: number): string {
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
  return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
}
