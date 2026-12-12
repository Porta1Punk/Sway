import { invoke, isTauri } from "@tauri-apps/api/core";
import { themes } from "./themes";

type Palette = Pick<(typeof themes)[number], "surface" | "accent" | "muted">;
const fallback: Palette = themes[0];
const cache = new Map<string, Palette>();

// Group by hue so complementary colors don't average to grey. Weight
// saturated midtones more than near-black shadows and white lettering.
export function samplePalette(pixels: Uint8ClampedArray): Palette {
  const bins = Array.from({ length: 12 }, () => ({
    weight: 0,
    r: 0,
    g: 0,
    b: 0,
  }));
  let opaque = 0;
  for (let i = 0; i < pixels.length; i += 4) {
    const [r, g, b, a] = pixels.subarray(i, i + 4);
    if (a < 128) continue;
    opaque++;
    const high = Math.max(r, g, b);
    const low = Math.min(r, g, b);
    const chroma = high - low;
    if (chroma < 18) continue;
    const hue =
      high === r
        ? (g - b) / chroma
        : high === g
          ? 2 + (b - r) / chroma
          : 4 + (r - g) / chroma;
    const bin = bins[(Math.round(hue * 2) + 12) % 12];
    const weight = chroma / 255;
    bin.weight += weight;
    bin.r += r * weight;
    bin.g += g * weight;
    bin.b += b * weight;
  }
  if (!opaque) return fallback;
  const best = bins.reduce((a, b) => (a.weight > b.weight ? a : b));
  if (best.weight < opaque * 0.012)
    return { surface: "26, 27, 30", accent: "225, 226, 230", muted: "#bcbec5" };
  const channels = [best.r, best.g, best.b];
  const min = Math.min(...channels);
  const range = Math.max(...channels) - min;
  const tint = (base: number, spread: number) =>
    channels
      .map((v) => Math.round(base + (spread * (v - min)) / range))
      .join(", ");
  return {
    surface: tint(15, 44),
    accent: tint(152, 101),
    muted: "rgb(" + tint(179, 31) + ")",
  };
}

async function loadCover(url: string) {
  try {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.src = url;
    await img.decode();
    return img;
  } catch (error) {
    if (!isTauri() || !url.startsWith("https://")) throw error;
    const bytes = await invoke<ArrayBuffer>("cover_bytes", { url });
    return createImageBitmap(new Blob([bytes]), {
      resizeWidth: 24,
      resizeHeight: 24,
    });
  }
}

export async function coverPalette(url?: string): Promise<Palette> {
  if (!url) return fallback;
  const cached = cache.get(url);
  if (cached) return cached;
  try {
    const source = await loadCover(url);
    try {
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = 24;
      const ctx = canvas.getContext("2d");
      if (!ctx) return fallback;
      ctx.drawImage(source, 0, 0, 24, 24);
      const result = samplePalette(ctx.getImageData(0, 0, 24, 24).data);
      if (cache.size >= 24) cache.delete(cache.keys().next().value!);
      cache.set(url, result);
      return result;
    } finally {
      if ("close" in source) source.close();
    }
  } catch {
    return fallback;
  }
}
