import { useEffect, useRef } from "react";
import { Captions, ListMusic, Pause, Play, RotateCcw, Trash2, X } from "lucide-react";
import { activeLyricIndex, wordProgress } from "../lib/lyrics";
import { formatDuration } from "../lib/format";
import { useAppStore } from "../store/appStore";
import { TrackArtwork } from "./TrackArtwork";

export function LyricsDrawer() {
  const open = useAppStore((state) => state.lyricOpen);
  const setOpen = useAppStore((state) => state.setLyricOpen);
  const lyrics = useAppStore((state) => state.lyrics);
  const player = useAppStore((state) => state.player);
  const settings = useAppStore((state) => state.settings);
  const patchSettings = useAppStore((state) => state.patchSettings);
  const loadLyrics = useAppStore((state) => state.loadLyricsForCurrent);
  const seekTo = useAppStore((state) => state.seekTo);
  const track = player.currentIndex >= 0 ? player.queue[player.currentIndex] : null;
  const active = activeLyricIndex(lyrics.lines, player.position);
  const bodyRef = useRef<HTMLDivElement>(null);
  const activeRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open || active < 0) return;
    activeRef.current?.scrollIntoView({ block: "center", behavior: "smooth" });
  }, [open, active]);

  if (!open) return null;

  const changeMode = (mode: typeof settings.lyricMode) => {
    patchSettings({ lyricMode: mode }, true);
    void loadLyrics();
  };

  return (
    <aside className="side-drawer lyrics-drawer" aria-label="歌词">
      <header className="side-drawer__header">
        <div>
          <span className="section-kicker">
            <Captions size={14} />
            LYRICS
          </span>
          <h2>{track?.title ?? "歌词"}</h2>
          <p>{track ? `${track.artist}${track.album ? ` · ${track.album}` : ""}` : "播放一首歌后查看歌词"}</p>
        </div>
        <button type="button" className="drawer-close" onClick={() => setOpen(false)} aria-label="关闭歌词">
          <X size={19} />
        </button>
      </header>

      <div className="lyric-modes" role="group" aria-label="歌词模式">
        {(
          [
            ["both", "双语"],
            ["orig", "原文"],
            ["trans", "译文"],
          ] as const
        ).map(([mode, label]) => (
          <button
            key={mode}
            type="button"
            className={settings.lyricMode === mode ? "is-active" : ""}
            onClick={() => changeMode(mode)}
          >
            {label}
          </button>
        ))}
        <button type="button" className="lyric-modes__refresh" onClick={() => void loadLyrics()} title="重新获取歌词">
          <RotateCcw size={14} className={lyrics.loading ? "spin" : ""} />
        </button>
      </div>

      <div className="lyrics-body" ref={bodyRef}>
        {lyrics.loading && <div className="drawer-empty">正在寻找歌词…</div>}
        {!lyrics.loading && lyrics.error && (
          <div className="drawer-empty">
            <Captions size={30} />
            <strong>{lyrics.error}</strong>
            <span>可以尝试切换音源或稍后重新获取</span>
          </div>
        )}
        {!lyrics.loading && !lyrics.error && lyrics.lines.length === 0 && (
          <div className="drawer-empty">这首歌暂时没有可显示的歌词</div>
        )}
        {!lyrics.loading &&
          lyrics.lines.map((line, index) => {
            const isActive = index === active;
            const showTranslation = settings.lyricMode !== "orig" && line.translation;
            const primaryText = settings.lyricMode === "trans" && line.translation ? line.translation : line.text;
            return (
              <button
                key={`${line.time}-${index}`}
                ref={isActive ? activeRef : undefined}
                type="button"
                className={`lyric-line ${isActive ? "is-active" : ""} ${index < active ? "is-past" : ""}`}
                onClick={() => void seekTo(line.time)}
              >
                <span className="lyric-line__time">{formatDuration(line.time)}</span>
                <span className="lyric-line__text">
                  {isActive && line.words.length > 0 && settings.lyricMode !== "trans" ? (
                    <span className="lyric-words">
                      {line.words.map((word, wordIndex) => (
                        <span
                          key={`${word.time}-${wordIndex}`}
                          style={{ "--word-progress": `${wordProgress(word, player.position) * 100}%` } as React.CSSProperties}
                        >
                          {word.text}
                        </span>
                      ))}
                    </span>
                  ) : (
                    primaryText || "♪"
                  )}
                  {showTranslation && settings.lyricMode === "both" && (
                    <span className="lyric-line__translation">{line.translation}</span>
                  )}
                </span>
              </button>
            );
          })}
      </div>
    </aside>
  );
}

export function QueueDrawer() {
  const open = useAppStore((state) => state.queueOpen);
  const setOpen = useAppStore((state) => state.setQueueOpen);
  const player = useAppStore((state) => state.player);
  const playTracks = useAppStore((state) => state.playTracks);
  const togglePlay = useAppStore((state) => state.togglePlay);
  const clearQueue = useAppStore((state) => state.clearPlaybackQueue);

  if (!open) return null;

  return (
    <aside className="side-drawer queue-drawer" aria-label="播放队列">
      <header className="side-drawer__header">
        <div>
          <span className="section-kicker">
            <ListMusic size={14} />
            QUEUE
          </span>
          <h2>播放队列</h2>
          <p>{player.queue.length ? `共 ${player.queue.length} 首 · 当前第 ${player.currentIndex + 1} 首` : "队列还是空的"}</p>
        </div>
        <div className="queue-header-actions">
          <button type="button" onClick={() => void clearQueue()} disabled={!player.queue.length} title="清空队列">
            <Trash2 size={17} />
          </button>
          <button type="button" className="drawer-close" onClick={() => setOpen(false)} aria-label="关闭播放队列">
            <X size={19} />
          </button>
        </div>
      </header>

      <div className="queue-list">
        {player.queue.length === 0 && (
          <div className="drawer-empty">
            <ListMusic size={30} />
            <strong>播放队列为空</strong>
            <span>双击搜索结果，会把当前列表加入队列</span>
          </div>
        )}
        {player.queue.map((track, index) => {
          const isCurrent = index === player.currentIndex;
          return (
            <button
              key={`${track.source}-${track.id}-${index}`}
              type="button"
              className={`queue-row ${isCurrent ? "is-current" : ""}`}
              onClick={() => (isCurrent ? void togglePlay() : playTracks(player.queue, index))}
            >
              <span className="queue-row__index">{isCurrent ? player.playing ? <Pause size={15} /> : <Play size={15} /> : String(index + 1).padStart(2, "0")}</span>
              <TrackArtwork coverUrl={track.coverUrl} title={track.title} source={track.source} className="queue-row__art" />
              <span className="queue-row__meta">
                <strong>{track.title}</strong>
                <span>
                  {track.artist} · {track.format || "音频"}
                </span>
              </span>
              <span className="queue-row__duration">{formatDuration(track.durationSec)}</span>
            </button>
          );
        })}
      </div>
    </aside>
  );
}
