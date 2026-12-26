import { useEffect, useRef, useState } from "react";
import {
  ListMusic,
  LoaderCircle,
  Captions,
  Pause,
  Play,
  Repeat,
  Repeat1,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
} from "lucide-react";
import { formatDuration } from "../lib/format";
import { useAppStore } from "../store/appStore";
import { TrackArtwork } from "./TrackArtwork";

export function PlayerBar() {
  const player = useAppStore((state) => state.player);
  const settings = useAppStore((state) => state.settings);
  const togglePlay = useAppStore((state) => state.togglePlay);
  const playNext = useAppStore((state) => state.playNext);
  const playPrevious = useAppStore((state) => state.playPrevious);
  const seekTo = useAppStore((state) => state.seekTo);
  const setVolumePercent = useAppStore((state) => state.setVolumePercent);
  const cycleLoopMode = useAppStore((state) => state.cycleLoopMode);
  const setLyricOpen = useAppStore((state) => state.setLyricOpen);
  const setQueueOpen = useAppStore((state) => state.setQueueOpen);
  const lyricOpen = useAppStore((state) => state.lyricOpen);
  const queueOpen = useAppStore((state) => state.queueOpen);

  const [scrub, setScrub] = useState<number | null>(null);
  const [muted, setMuted] = useState(false);
  const previousVolume = useRef(settings.volume || 80);
  const currentTrack = player.currentIndex >= 0 ? player.queue[player.currentIndex] : null;
  const duration = player.duration || currentTrack?.durationSec || 0;
  const displayedPosition = scrub ?? player.position;
  const progress = duration > 0 ? Math.max(0, Math.min(100, (displayedPosition / duration) * 100)) : 0;

  useEffect(() => {
    if (settings.volume > 0) {
      previousVolume.current = settings.volume;
      if (!muted) return;
    }
  }, [settings.volume, muted]);

  const toggleMute = () => {
    if (settings.volume > 0) {
      previousVolume.current = settings.volume;
      setMuted(true);
      void setVolumePercent(0);
    } else {
      setMuted(false);
      void setVolumePercent(previousVolume.current || 80);
    }
  };

  const loopLabel = settings.loopMode === 0 ? "不循环" : settings.loopMode === 1 ? "列表循环" : "单曲循环";

  return (
    <footer className={`player-bar ${currentTrack ? "has-track" : ""}`} aria-label="播放器">
      <div className="player-bar__track">
        <TrackArtwork
          coverUrl={currentTrack?.coverUrl}
          title={currentTrack?.title ?? "Melodeck"}
          source={currentTrack?.source}
          className="player-bar__art"
          rounded="lg"
        />
        <div className="player-bar__meta">
          <div className="player-bar__title-line">
            <strong title={currentTrack?.title}>{currentTrack?.title ?? "还没有播放中的歌曲"}</strong>
            {currentTrack && (
              <span className={`mini-badge ${player.streaming ? "mini-badge--stream" : "mini-badge--local"}`}>
                {player.streaming ? "边下边播" : "本地"}
              </span>
            )}
          </div>
          <span title={currentTrack?.artist}>{currentTrack?.artist ?? "从搜索结果或已下载音乐开始播放"}</span>
          {player.waitingBuffer && (
            <span className="player-bar__buffer">
              <LoaderCircle size={12} className="spin" />
              正在等待下一段数据
            </span>
          )}
        </div>
      </div>

      <div className="player-bar__center">
        <div className="transport">
          <button type="button" onClick={playPrevious} disabled={!currentTrack} aria-label="上一首" title="上一首">
            <SkipBack size={20} fill="currentColor" />
          </button>
          <button type="button" className="transport__play" onClick={() => void togglePlay()} disabled={!currentTrack} aria-label={player.playing ? "暂停" : "播放"} title={player.playing ? "暂停" : "播放"}>
            {player.playing ? <Pause size={21} fill="currentColor" /> : <Play size={21} fill="currentColor" />}
          </button>
          <button type="button" onClick={playNext} disabled={!currentTrack} aria-label="下一首" title="下一首">
            <SkipForward size={20} fill="currentColor" />
          </button>
        </div>

        <div className="playback-progress">
          <span>{formatDuration(displayedPosition)}</span>
          <div className="range-wrap" style={{ "--range-progress": `${progress}%` } as React.CSSProperties}>
            <input
              className="m3-range m3-range--progress"
              type="range"
              min={0}
              max={Math.max(duration, 1)}
              step={0.05}
              value={Math.min(displayedPosition, Math.max(duration, 1))}
              disabled={!currentTrack || duration <= 0}
              aria-label="播放进度"
              onPointerDown={() => setScrub(player.position)}
              onChange={(event) => setScrub(Number(event.target.value))}
              onPointerUp={(event) => {
                const target = Number((event.target as HTMLInputElement).value);
                setScrub(null);
                void seekTo(target);
              }}
              onKeyUp={(event) => {
                const target = Number((event.target as HTMLInputElement).value);
                if (["ArrowLeft", "ArrowRight", "Home", "End", "PageUp", "PageDown"].includes(event.key)) {
                  setScrub(null);
                  void seekTo(target);
                }
              }}
            />
          </div>
          <span>{formatDuration(duration)}</span>
        </div>
      </div>

      <div className="player-bar__tools">
        <button
          type="button"
          className={`player-tool ${settings.loopMode !== 0 ? "is-active" : ""}`}
          onClick={cycleLoopMode}
          title={`循环模式：${loopLabel}`}
          aria-label={`循环模式：${loopLabel}`}
        >
          {settings.loopMode === 2 ? <Repeat1 size={18} /> : <Repeat size={18} />}
          <span className="player-tool__label">{loopLabel}</span>
        </button>
        <button
          type="button"
          className={`player-tool ${lyricOpen ? "is-active" : ""}`}
          onClick={() => setLyricOpen(!lyricOpen)}
          title="歌词"
          aria-label="打开歌词"
        >
          <Captions size={19} />
        </button>
        <button
          type="button"
          className={`player-tool ${queueOpen ? "is-active" : ""}`}
          onClick={() => setQueueOpen(!queueOpen)}
          title="播放队列"
          aria-label="打开播放队列"
        >
          <ListMusic size={19} />
          {player.queue.length > 0 && <span className="queue-count">{player.queue.length}</span>}
        </button>
        <div className="volume-control">
          <button type="button" onClick={toggleMute} aria-label={muted ? "取消静音" : "静音"} title={muted ? "取消静音" : "静音"}>
            {muted || settings.volume === 0 ? <VolumeX size={18} /> : <Volume2 size={18} />}
          </button>
          <div className="range-wrap range-wrap--volume" style={{ "--range-progress": `${muted ? 0 : settings.volume}%` } as React.CSSProperties}>
            <input
              className="m3-range m3-range--volume"
              type="range"
              min={0}
              max={100}
              value={muted ? 0 : settings.volume}
              aria-label="音量"
              onChange={(event) => {
                const value = Number(event.target.value);
                setMuted(value === 0);
                if (value > 0) previousVolume.current = value;
                void setVolumePercent(value);
              }}
            />
          </div>
          <span>{muted ? 0 : settings.volume}%</span>
        </div>
      </div>
    </footer>
  );
}
