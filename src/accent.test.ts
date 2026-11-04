import { it, expect, vi } from "vitest";
import { coverAccent } from "./accent";
it("returns static fallback without artwork or failed CORS", async () => {
  expect(await coverAccent()).toBe("190, 176, 236");
  expect(await coverAccent("invalid-cover")).toBe("190, 176, 236");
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
    const a = await coverAccent("fixture-new-cover");
    expect(a).toMatch(/^\d+, \d+, \d+$/);
    expect(await coverAccent("fixture-new-cover")).toBe(a);
    expect(draw).toHaveBeenCalledTimes(1);
  } finally {
    globalThis.Image = original;
    context.mockRestore();
  }
});
