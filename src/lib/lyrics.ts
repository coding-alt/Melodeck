import type { LyricLine, LyricWord } from "../types";

const TIME_TAG = /^\[(\d{1,3}):(\d{2})(?:[.:](\d{1,3}))?\]/;
const ALL_LEADING_TIME_TAGS = /^(?:\[\d{1,3}:\d{2}(?:[.:]\d{1,3})?\])+/g;
const WORD_TAG = /<([^>]+)>/g;
const META_TAG = /^\[(ti|ar|al|by|offset|re|ve|length|kuwo):/i;

export function parseTimestamp(raw: string): number | null {
  const match = TIME_TAG.exec(raw.trim());
  if (!match) return null;
  const minutes = Number(match[1]);
  const seconds = Number(match[2]);
  const fractionRaw = match[3] ?? "0";
  const fraction = Number(fractionRaw.padEnd(3, "0").slice(0, 3)) / 1000;
  return minutes * 60 + seconds + fraction;
}

function parseClockWord(raw: string): number | null {
  const match = /^(\d{1,3}):(\d{2})(?:\.(\d{1,3}))?$/.exec(raw.trim());
  if (!match) return null;
  return Number(match[1]) * 60 + Number(match[2]) + Number((match[3] ?? "0").padEnd(3, "0").slice(0, 3)) / 1000;
}

function parseWordScale(raw: string): { a: number; b: number } {
  for (const line of raw.split(/\r?\n/)) {
    const match = /^\[kuwo:(\d+)\]$/i.exec(line.trim());
    if (!match) continue;
    const value = parseInt(match[1], 8);
    const a = Math.floor(value / 10);
    const b = value % 10;
    if (a > 0 && b > 0) return { a, b };
  }
  return { a: 1, b: 1 };
}

function parseWords(content: string, scale: { a: number; b: number }): { text: string; words: LyricWord[]; translation: boolean } {
  let translation = false;
  if (content.startsWith("<0,0>")) translation = true;
  const matches = [...content.matchAll(WORD_TAG)];
  const words: LyricWord[] = [];
  for (let i = 0; i < matches.length; i += 1) {
    const match = matches[i];
    const start = (match.index ?? 0) + match[0].length;
    const end = i + 1 < matches.length ? (matches[i + 1].index ?? content.length) : content.length;
    const text = content.slice(start, end);
    if (!text) continue;
    const raw = match[1];
    const clock = parseClockWord(raw);
    let time = 0;
    let duration = 0;
    if (clock !== null) {
      time = clock;
    } else {
      const pair = raw.split(",").map((v) => Number(v.trim()));
      if (pair.length === 2 && pair.every(Number.isFinite)) {
        time = Math.abs(pair[0] + pair[1]) / (scale.a * 2) / 1000;
        duration = Math.abs(pair[0] - pair[1]) / (scale.b * 2) / 1000;
      }
    }
    words.push({ time, duration, text });
  }
  const text = content.replace(WORD_TAG, "").trim();
  return { text: text || words.map((word) => word.text).join(""), words, translation };
}

export function parseLrc(raw: string): LyricLine[] {
  const text = raw.replace(/^\uFEFF/, "").replace(/\r\n/g, "\n");
  if (!text.trim()) return [];
  const scale = parseWordScale(text);
  const timed: LyricLine[] = [];
  const plain: string[] = [];
  for (const sourceLine of text.split("\n")) {
    const line = sourceLine.trim();
    if (!line || META_TAG.test(line)) continue;
    const leading = line.match(ALL_LEADING_TIME_TAGS)?.[0];
    if (!leading) {
      plain.push(line);
      continue;
    }
    const tags = [...leading.matchAll(/\[(\d{1,3}:\d{2}(?:[.:]\d{1,3})?)\]/g)];
    const content = line.slice(leading.length).trim();
    const parsed = parseWords(content, scale);
    for (const tag of tags) {
      const time = parseTimestamp(`[${tag[1]}]`);
      if (time === null) continue;
      const existing = timed.find((item) => Math.abs(item.time - time) < 0.015);
      if (parsed.translation && existing) {
        if (!existing.translation) existing.translation = parsed.text;
        continue;
      }
      if (existing && existing.text === parsed.text) continue;
      timed.push({
        time,
        text: parsed.text,
        translation: parsed.translation && existing ? "" : parsed.translation ? parsed.text : "",
        words: parsed.translation
          ? []
          : parsed.words.map((word) => ({ ...word, time: time + word.time })),
      });
    }
  }
  if (timed.length === 0) {
    return plain.map((line, index) => ({
      time: index,
      text: line.replace(WORD_TAG, "").trim(),
      translation: "",
      words: [],
    }));
  }
  const byTime = new Map<number, LyricLine>();
  for (const line of timed) {
    const key = Math.round(line.time * 100) / 100;
    const existing = byTime.get(key);
    if (!existing) {
      byTime.set(key, line);
    } else if (!existing.translation && line.translation) {
      existing.translation = line.translation;
    } else if (!existing.translation && line.text !== existing.text) {
      existing.translation = line.text;
    }
  }
  return [...byTime.values()].sort((a, b) => a.time - b.time);
}

export function activeLyricIndex(lines: LyricLine[], position: number): number {
  if (lines.length === 0) return -1;
  let low = 0;
  let high = lines.length - 1;
  let result = -1;
  while (low <= high) {
    const mid = Math.floor((low + high) / 2);
    if (lines[mid].time <= position + 0.05) {
      result = mid;
      low = mid + 1;
    } else {
      high = mid - 1;
    }
  }
  return result;
}

export function wordProgress(word: LyricWord, position: number): number {
  if (word.duration <= 0) return position >= word.time ? 1 : 0;
  return Math.max(0, Math.min(1, (position - word.time) / word.duration));
}
