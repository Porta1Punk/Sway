import { it, expect, vi } from "vitest";
import { Notices } from "./notifications";
import { loadSize, saveSize, bounded, squareSize } from "./window-layout";
import { intent, matches, pollInterval } from "./playback-sync";
import { demoPlayback } from "./demo";
it("coalesces notifications and disposes every dismissal timer", () => {
  vi.useFakeTimers();
  try {
    const changed = vi.fn();
    const n = new Notices(changed);
    n.push("pause", "403");
    n.push("pause", "403");
    expect(n.current?.count).toBe(2);
    expect(vi.getTimerCount()).toBe(1);
    vi.advanceTimersByTime(4500);
    expect(n.current).toBeNull();
    n.push("pause", "403");
    expect(n.current).toBeNull();
    n.clear("pause");
    n.push("pause", "403");
    n.dismiss();
    expect(vi.getTimerCount()).toBe(0);
    n.dispose();
  } finally {
    vi.useRealTimers();
  }
});
it("keeps cover mode square when either edge moves", () => {
  const horizontal = squareSize({ width: 140, height: 180 }, 180);
  expect(horizontal).toEqual({ width: 140, height: 140 });
  expect(squareSize({ width: 140, height: 110 }, 140)).toEqual({
    width: 128,
    height: 128,
  });
  expect(squareSize({ width: 200, height: 450 }, 140)).toEqual({
    width: 400,
    height: 400,
  });
  saveSize("cover", horizontal);
  expect(loadSize("cover")).toEqual(horizontal);
});
it("persists independent mode sizes and bounds corrupt input", () => {
  localStorage.clear();
  saveSize("compact", { width: 550, height: 260 });
  saveSize("expanded", { width: 800, height: 900 });
  expect(loadSize("compact")).toEqual({ width: 550, height: 260 });
  expect(loadSize("expanded")).toEqual({ width: 800, height: 900 });
  expect(bounded("compact", { width: 12, height: 99999 })).toEqual({
    width: 280,
    height: 320,
  });
  localStorage.setItem("sway-size-expanded", "not-json");
  expect(loadSize("expanded")).toEqual({ width: 448, height: 600 });
});
it("keeps rectangular modes independently resizable down to their new minimums", () => {
  localStorage.clear();
  for (const [mode, width, height] of [
    ["compact", 280, 148],
    ["expanded", 300, 340],
  ] as const) {
    expect(bounded(mode, { width: 0, height: 0 })).toEqual({ width, height });
    expect(bounded(mode, { width, height: height + 80 })).toEqual({
      width,
      height: height + 80,
    });
    saveSize(mode, { width: width + 60, height });
  }
  expect(loadSize("compact")).toEqual({ width: 340, height: 148 });
  expect(loadSize("expanded")).toEqual({ width: 360, height: 340 });
});
it("keeps deterministic optimistic intents and rejects stale playback", () => {
  const old = structuredClone(demoPlayback);
  const paused = intent(old, "pause", undefined, 56000)!;
  expect(paused.is_playing).toBe(false);
  expect(old.is_playing).toBe(true);
  expect(matches(old, "pause", undefined, paused)).toBe(false);
  const playing = intent(paused, "play", undefined, 56000)!;
  expect(playing.is_playing).toBe(true);
  expect(matches(playing, "play", undefined, playing)).toBe(true);
});
it("uses adaptive bounded polling and no hidden playback polling", () => {
  expect(pollInterval(false, true, true, true, true)).toBe(Infinity);
  expect(pollInterval(true, true, true, true, false)).toBe(2500);
  expect(pollInterval(true, false, true, false, false)).toBe(5000);
  expect(pollInterval(true, false, false, false, false)).toBe(10000);
  expect(pollInterval(true, true, true, true, true)).toBe(1500);
});
