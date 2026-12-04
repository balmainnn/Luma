import { describe, expect, it } from "vitest";
import { findActiveLineIndex, formatTime } from "./lrc";

describe("lrc utilities", () => {
  const lines = [
    { timeMs: 1000, text: "Line 1" },
    { timeMs: 5000, text: "Line 2" },
    { timeMs: 12000, text: "Line 3" },
  ];

  it("binary searches active lyric line accurately", () => {
    expect(findActiveLineIndex(lines, 500)).toBe(-1);
    expect(findActiveLineIndex(lines, 1000)).toBe(0);
    expect(findActiveLineIndex(lines, 4999)).toBe(0);
    expect(findActiveLineIndex(lines, 5000)).toBe(1);
    expect(findActiveLineIndex(lines, 15000)).toBe(2);
  });

  it("formats milliseconds into m:ss", () => {
    expect(formatTime(0)).toBe("0:00");
    expect(formatTime(65000)).toBe("1:05");
    expect(formatTime(185000)).toBe("3:05");
  });
});
