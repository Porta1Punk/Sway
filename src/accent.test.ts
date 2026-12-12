import { it, expect, vi } from "vitest";
import { coverPalette, samplePalette } from "./accent";
import { themes } from "./themes";
import { invoke, isTauri } from "@tauri-apps/api/core";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: vi.fn(() => false),
}));

it("uses native cover bytes after a blocked image and releases the bitmap", async () => {
  const url = "https://i.scdn.co/image/test";
  const bytes = new ArrayBuffer(16);
  const bitmap = { close: vi.fn() };
  vi.mocked(isTauri).mockReturnValueOnce(true);
  vi.mocked(invoke).mockResolvedValueOnce(bytes);
  vi.stubGlobal(
    "Image",
    class {
      async decode() {
        throw new Error("blocked");
      }
    },
  );
  vi.stubGlobal("createImageBitmap", vi.fn().mockResolvedValue(bitmap));
  const context = vi
    .spyOn(HTMLCanvasElement.prototype, "getContext")
    .mockReturnValue({
      drawImage: vi.fn(),
      getImageData: () => ({ data: new Uint8ClampedArray([0, 0, 250, 255]) }),
    } as unknown as CanvasRenderingContext2D);
  try {
    expect((await coverPalette(url)).surface).toBe("15, 15, 59");
    expect(invoke).toHaveBeenCalledWith("cover_bytes", { url });
    expect(bitmap.close).toHaveBeenCalledOnce();
  } finally {
    context.mockRestore();
    vi.unstubAllGlobals();
  }
});
it("returns static fallback without artwork or failed CORS", async () => {
  expect(await coverPalette()).toBe(themes[0]);
  expect(await coverPalette("invalid-cover")).toBe(themes[0]);
});
it("samples a new cover once and reuses the bounded cache", async () => {
  const original = globalThis.Image;
  const draw = vi.fn();
  const context = vi
    .spyOn(HTMLCanvasElement.prototype, "getContext")
    .mockReturnValue({
      drawImage: draw,
      getImageData: () => ({
        data: new Uint8ClampedArray([80, 100, 160, 255]),
      }),
    } as unknown as CanvasRenderingContext2D);
  globalThis.Image = class {
    crossOrigin = "";
    src = "";
    async decode() {}
  } as unknown as typeof Image;
  try {
    const a = await coverPalette("fixture-new-cover");
    expect(a.accent).toMatch(/^\d+, \d+, \d+$/);
    expect(await coverPalette("fixture-new-cover")).toBe(a);
    expect(draw).toHaveBeenCalledTimes(1);
  } finally {
    globalThis.Image = original;
    context.mockRestore();
  }
});
it("follows the dominant cover hue for both background and controls", () => {
  const red = samplePalette(
    new Uint8ClampedArray([
      250, 30, 30, 255, 255, 0, 0, 255, 0, 255, 255, 255, 255, 255, 255, 255,
    ]),
  );
  const blue = samplePalette(
    new Uint8ClampedArray([15, 20, 180, 255, 0, 0, 0, 255]),
  );
  expect(red.surface).toBe("59, 15, 15");
  expect(red.accent).toBe("253, 152, 152");
  expect(blue.surface).not.toBe(red.surface);
  expect(blue.muted).not.toBe(red.muted);
  expect(samplePalette(new Uint8ClampedArray([0, 0, 0, 255])).surface).toBe(
    "26, 27, 30",
  );
});
