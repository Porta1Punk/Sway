export interface Size {
  width: number;
  height: number;
}
export const limits = {
  cover: {
    min: { width: 128, height: 128 },
    initial: { width: 180, height: 180 },
    max: { width: 400, height: 400 },
  },
  compact: {
    min: { width: 420, height: 220 },
    initial: { width: 420, height: 220 },
    max: { width: 700, height: 320 },
  },
  expanded: {
    min: { width: 448, height: 510 },
    initial: { width: 448, height: 600 },
    max: { width: 1100, height: 1000 },
  },
};
export type WindowMode = keyof typeof limits;

export function bounded(mode: WindowMode, size: Size): Size {
  const { min, max, initial } = limits[mode];
  const clamp = (axis: keyof Size) =>
    Math.max(
      min[axis],
      Math.min(
        max[axis],
        Number.isFinite(size[axis]) ? size[axis] : initial[axis],
      ),
    );
  const width = clamp("width");
  return { width, height: mode === "cover" ? width : clamp("height") };
}

// A drag on just one edge should resize both axes of the artwork.
export function squareSize(size: Size, lastSide: number): Size {
  const side =
    Math.abs(size.width - lastSide) >= Math.abs(size.height - lastSide)
      ? size.width
      : size.height;
  return bounded("cover", {
    width: Math.round(side),
    height: Math.round(side),
  });
}
export function loadSize(mode: WindowMode, storage?: Storage): Size {
  try {
    const saved = JSON.parse(
      (storage ?? localStorage).getItem(`sway-size-${mode}`) ?? "null",
    );
    return bounded(mode, saved ?? limits[mode].initial);
  } catch {
    return { ...limits[mode].initial };
  }
}
export function saveSize(
  mode: WindowMode,
  size: Size,
  storage: Storage = localStorage,
) {
  storage.setItem(`sway-size-${mode}`, JSON.stringify(bounded(mode, size)));
}
