const fallback = "190, 176, 236";
const cache = new Map<string, string>();
/** One small sample per new cover; original rendered Spotify image is never modified. */
export async function coverAccent(url?: string): Promise<string> {
  if (!url) return fallback;
  if (cache.has(url)) return cache.get(url)!;
  try {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.src = url;
    await img.decode();
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 12;
    const ctx = canvas.getContext("2d");
    if (!ctx) return fallback;
    ctx.drawImage(img, 0, 0, 12, 12);
    const data = ctx.getImageData(0, 0, 12, 12).data;
    let r = 0,
      g = 0,
      b = 0,
      n = 0;
    for (let i = 0; i < data.length; i += 4) {
      const light = (data[i] + data[i + 1] + data[i + 2]) / 3;
      if (light < 28 || light > 235) continue;
      r += data[i];
      g += data[i + 1];
      b += data[i + 2];
      n++;
    }
    if (!n) return fallback;
    const mean = (r + g + b) / (3 * n);
    // Keep dark artwork from making active controls look disabled.
    const color = [r / n, g / n, b / n]
      .map((v) =>
        Math.round(Math.max(156, Math.min(250, 199 + (v - mean) * 1.1))),
      )
      .join(", ");
    if (cache.size >= 24) cache.delete(cache.keys().next().value!);
    cache.set(url, color);
    return color;
  } catch {
    return fallback;
  }
}
