import { describe, expect, it } from "vitest";
import { formatDuration, trackMatchesFilter } from "./format";
import type { Track } from "../types";

const track: Track = {
  id: "1",
  title: "晴天",
  artist: "周杰伦",
  album: "叶惠美",
  durationSec: 269,
  format: "flac",
  sizeText: "52.83 MB",
  sizeBytes: 55_396_270,
  source: "kuwo",
  sourceName: "酷我",
  url: "",
  coverUrl: "",
  availability: "playable",
};

describe("format helpers", () => {
  it("formats durations", () => {
    expect(formatDuration(269)).toBe("4:29");
    expect(formatDuration(0)).toBe("0:00");
  });

  it("supports chinese field filters", () => {
    expect(trackMatchesFilter(track, "歌手:周杰伦 专辑:叶惠美")).toBe(true);
    expect(trackMatchesFilter(track, "歌名:雨天")).toBe(false);
    expect(trackMatchesFilter(track, "晴天")).toBe(true);
  });
});

import { friendlyError } from "./format";

describe("friendlyError", () => {
  it("compresses raw network errors into concise copy", () => {
    const raw = "error sending request for url (https://very-long.example.com/a.mp3?token=secret)";
    expect(friendlyError(raw, "下载失败")).toBe("网络连接失败，请检查网络后重试");
    expect(friendlyError("HTTP 503 service unavailable", "下载失败")).toBe(
      "音乐服务暂时不可用，请稍后重试",
    );
    expect(friendlyError("some internal raw message", "下载失败，请稍后重试")).toBe(
      "下载失败，请稍后重试",
    );
  });
});
