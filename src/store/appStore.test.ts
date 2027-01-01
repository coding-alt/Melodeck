import { beforeEach, describe, expect, it } from "vitest";
import { trackKey, useAppStore } from "./appStore";
import type { DownloadTask, Track } from "../types";

const track = (overrides: Partial<Track> = {}): Track => ({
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
  ...overrides,
});

describe("app store contracts", () => {
  beforeEach(() => {
    useAppStore.setState({
      searchId: "query-1",
      tracks: [],
      selected: {},
      sourceStates: {},
      tasks: {},
      taskOrder: [],
      searching: true,
    });
  });

  it("merges one source progressively without duplicating stale rows", () => {
    useAppStore.getState().handleSearchSource({
      queryId: "query-1",
      source: "kuwo",
      sourceName: "酷我",
      tracks: [track(), track({ id: "2", availability: "no_link", sizeBytes: 0 })],
      error: "",
      elapsedMs: 120,
    });
    expect(useAppStore.getState().tracks).toHaveLength(1);
    expect(useAppStore.getState().sourceStates.kuwo).toMatchObject({
      count: 1,
      loading: false,
    });

    useAppStore.getState().handleSearchSource({
      queryId: "query-1",
      source: "kuwo",
      sourceName: "酷我",
      tracks: [track({ id: "3", title: "新结果" })],
      error: "",
      elapsedMs: 80,
    });
    expect(useAppStore.getState().tracks.map((item) => item.id)).toEqual(["3"]);
  });

  it("ignores source events from an older search", () => {
    useAppStore.getState().handleSearchSource({
      queryId: "old-query",
      source: "qq",
      sourceName: "QQ 音乐",
      tracks: [track({ source: "qq" })],
      error: "",
      elapsedMs: 10,
    });
    expect(useAppStore.getState().tracks).toEqual([]);
  });

  it("keeps selected keys stable and updates progress", () => {
    const item = track();
    const key = trackKey(item);
    useAppStore.getState().toggleSelected(key);
    expect(useAppStore.getState().selected[key]).toBe(true);

    const task: DownloadTask = {
      taskId: "t1",
      track: item,
      mode: "download",
      withLyric: true,
      withCover: true,
      embed: false,
      status: "queued",
      receivedBytes: 0,
      totalBytes: item.sizeBytes,
      speedBps: 0,
      path: "",
      error: "",
      createdAt: 1,
    };
    useAppStore.setState({ tasks: { t1: task }, taskOrder: ["t1"] });
    useAppStore.getState().handleDownloadEvent({
      taskId: "t1",
      mode: "download",
      status: "downloading",
      receivedBytes: 1024,
      totalBytes: 4096,
      speedBps: 512,
      path: "/tmp/partial.part",
      error: "",
    });
    expect(useAppStore.getState().tasks.t1).toMatchObject({
      status: "downloading",
      receivedBytes: 1024,
      speedBps: 512,
    });
  });


  it("finishes the fast search phase without clearing a slow source spinner", () => {
    useAppStore.setState({
      searchId: "query-fast",
      tracks: [],
      searching: true,
      sourceStates: {
        yinyueku: { loading: true, count: 0, error: "", elapsedMs: 0 },
      },
    });
    useAppStore.getState().handleSearchComplete("query-fast");
    expect(useAppStore.getState().searching).toBe(false);
    expect(useAppStore.getState().sourceStates.yinyueku.loading).toBe(true);
  });

  it("stores only concise friendly download errors", () => {
    const item = track();
    const task: DownloadTask = {
      taskId: "t2",
      track: item,
      mode: "download",
      withLyric: false,
      withCover: false,
      embed: false,
      status: "downloading",
      receivedBytes: 10,
      totalBytes: 100,
      speedBps: 0,
      path: "/tmp/part",
      error: "",
      createdAt: 1,
    };
    useAppStore.setState({ tasks: { t2: task }, taskOrder: ["t2"] });
    useAppStore.getState().handleDownloadEvent({
      taskId: "t2",
      mode: "download",
      status: "failed",
      receivedBytes: 10,
      totalBytes: 100,
      speedBps: 0,
      path: "",
      error:
        "error sending request for url (https://very-long.example.com/a.flac?token=secret&trace=abcdefghijklmnopqrstuvwxyz)",
    });
    expect(useAppStore.getState().tasks.t2.error).toBe(
      "网络连接失败，请检查网络后重试",
    );
    expect(useAppStore.getState().tasks.t2.error).not.toContain("https://");
  });

  it("clears only terminal download tasks", () => {
    const base = track();
    const make = (taskId: string, status: DownloadTask["status"]): DownloadTask => ({
      taskId,
      track: base,
      mode: "download",
      withLyric: false,
      withCover: false,
      embed: false,
      status,
      receivedBytes: 0,
      totalBytes: 0,
      speedBps: 0,
      path: "",
      error: "",
      createdAt: 1,
    });
    useAppStore.setState({
      tasks: { a: make("a", "done"), b: make("b", "downloading"), c: make("c", "failed") },
      taskOrder: ["a", "b", "c"],
    });
    useAppStore.getState().clearFinishedTasks();
    expect(useAppStore.getState().taskOrder).toEqual(["b"]);
    expect(Object.keys(useAppStore.getState().tasks)).toEqual(["b"]);
  });
});
