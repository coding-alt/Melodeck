import { describe, expect, it } from "vitest";
import { activeLyricIndex, parseLrc, wordProgress } from "./lyrics";

describe("lrc parser", () => {
  it("merges translated lines by timestamp", () => {
    const lines = parseLrc("[00:01.00]Hello\n[00:01.00]你好\n[00:02.50]World\n");
    expect(lines).toHaveLength(2);
    expect(lines[0]).toMatchObject({ time: 1, text: "Hello", translation: "你好" });
  });

  it("parses word-level tags", () => {
    const lines = parseLrc("[00:01.00]<100,-100>你<200,-100>好<300,-100>\n");
    expect(lines[0].text).toBe("你好");
    expect(lines[0].words).toHaveLength(2);
    expect(lines[0].words[0].duration).toBeCloseTo(0.1);
    expect(wordProgress(lines[0].words[0], 1.05)).toBeCloseTo(0.5);
  });

  it("handles plain text and active index", () => {
    const lines = parseLrc("第一句\n第二句");
    expect(lines[1]).toMatchObject({ time: 1, text: "第二句" });
    expect(activeLyricIndex(lines, 1.2)).toBe(1);
    expect(activeLyricIndex([], 2)).toBe(-1);
  });
});
