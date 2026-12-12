export interface Size {
  width: number;
  height: number;
}
export const limits = {
  compact: {
    min: { width: 420, height: 220 },
    max: { width: 700, height: 320 },
  },
  expanded: {
    min: { width: 448, height: 510 },
    max: { width: 1100, height: 1000 },
  },
};
export function bounded(mode: "compact" | "expanded", size: Size): Size {
  const l = limits[mode];
  return {
    width: Math.max(
      l.min.width,
      Math.min(
        l.max.width,
        Number.isFinite(size.width) ? size.width : l.min.width,
      ),
    ),
    height: Math.max(
      l.min.height,
      Math.min(
        l.max.height,
        Number.isFinite(size.height) ? size.height : l.min.height,
      ),
    ),
  };
}
export function loadSize(
  mode: "compact" | "expanded",
  storage?: Storage,
): Size {
  try {
    const saved = JSON.parse(
      (storage ?? localStorage).getItem(`sway-size-${mode}`) ?? "null",
    );
    return bounded(
      mode,
      saved ??
        (mode === "compact"
          ? { width: 420, height: 220 }
          : { width: 448, height: 600 }),
    );
  } catch {
    return mode === "compact"
      ? { width: 420, height: 220 }
      : { width: 448, height: 600 };
  }
}
export function saveSize(
  mode: "compact" | "expanded",
  size: Size,
  storage: Storage = localStorage,
) {
  storage.setItem(`sway-size-${mode}`, JSON.stringify(bounded(mode, size)));
}
