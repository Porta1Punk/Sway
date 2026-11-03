import { describe, it, expect } from "vitest";
import { progress, time } from "./lib";
import { demoPlayback } from "./demo";
describe("confirmed playback clock", () => {
  it("interpolates and clamps", () => {
    expect(progress(demoPlayback, 100, 1100)).toBe(55000);
    expect(progress(demoPlayback, 0, 999999)).toBe(224000);
  });
  it("freezes paused position", () => {
    expect(progress({ ...demoPlayback, is_playing: false }, 0, 9999)).toBe(
      54000,
    );
  });
  it("handles empty playback and time", () => {
    expect(progress(null, 0, 500)).toBe(0);
    expect(time(65000)).toBe("1:05");
  });
});
