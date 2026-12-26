import type { Track } from "../types";

export function formatDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return "0:00";
  const total = Math.floor(seconds);
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
  if (bytes >= 1024 ** 2) return `${(bytes / 1024 ** 2).toFixed(2)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
}

export function formatClock(unixSeconds: number): string {
  if (!unixSeconds) return "—";
  return new Intl.DateTimeFormat("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  }).format(new Date(unixSeconds * 1000));
}

export function formatSpeed(bytesPerSecond: number): string {
  if (!bytesPerSecond) return "";
  return `${formatBytes(bytesPerSecond)}/s`;
}

export function fileNameWithoutExtension(name: string): string {
  const index = name.lastIndexOf(".");
  return index > 0 ? name.slice(0, index) : name;
}

export function formatMatches(track: Track, format: string): boolean {
  return !format || track.format.toLowerCase() === format.toLowerCase();
}

export function trackMatchesFilter(track: Track, query: string): boolean {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return true;
  return words.every((word) => {
    const index = word.search(/[:：]/);
    const field = index > 0 ? word.slice(0, index) : "";
    const value = index > 0 ? word.slice(index + 1) : word;
    if (!value) return true;
    const haystack =
      field === "歌手" || field === "artist"
        ? track.artist
        : field === "专辑" || field === "album"
          ? track.album
          : field === "歌名" || field === "name" || field === "title"
            ? track.title
            : `${track.title} ${track.artist} ${track.album}`;
    return haystack.toLowerCase().includes(value);
  });
}

export function friendlyError(raw: unknown, fallback = "操作失败，请稍后重试"): string {
  const text = String(raw ?? "").toLowerCase();
  if (!text) return fallback;
  if (/timeout|timed out|超时/.test(text)) return "网络请求超时，请检查网络后重试";
  if (
    /error sending request|connection|connect|dns|network|refused|unreachable|网络|无法连接|请求失败/.test(
      text,
    )
  ) {
    return "网络连接失败，请检查网络后重试";
  }
  if (/http\s*429|too many requests/.test(text)) return "请求过于频繁，请稍后重试";
  if (/http\s*40[134]|not found|forbidden|unauthorized/.test(text)) {
    return "资源暂时不可用，请稍后重试";
  }
  if (/http\s*5\d\d|service unavailable|bad gateway/.test(text)) {
    return "音乐服务暂时不可用，请稍后重试";
  }
  if (/取直链失败|直链/.test(text)) return "暂时无法获取这首歌的播放地址";
  if (/没有找到歌词|歌词/.test(text)) return "这首歌暂时没有歌词";
  if (/写入|磁盘|空间|目录|权限/.test(text)) {
    return "无法写入本地文件，请检查磁盘空间和目录权限";
  }
  if (/解码|音频|格式|损坏|不完整/.test(text)) return "音频文件无法解码或已损坏";
  if (/取消/.test(text)) return "任务已取消";
  return fallback;
}
