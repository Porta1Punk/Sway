import type { Playback } from "./lib";
export function intent(
  p: Playback | null,
  action: string,
  arg: unknown,
  position: number,
): Playback | null {
  if (!p) return p;
  const next = structuredClone(p);
  next.progress_ms = position;
  const a = arg as { value?: number | string | boolean } | undefined;
  if (action === "play" || action === "pause")
    next.is_playing = action === "play";
  if (action === "pause" || action === "play")
    next.actions = {
      disallows: {
        ...next.actions?.disallows,
        [action === "pause" ? "resuming" : "pausing"]: false,
      },
    };
  if (action === "seek") next.progress_ms = Number(a?.value);
  if (action === "volume" && next.device)
    next.device.volume_percent = Number(a?.value);
  if (action === "shuffle") next.shuffle_state = Boolean(a?.value);
  if (action === "repeat") next.repeat_state = String(a?.value);
  return next;
}
export function matches(
  p: Playback | null,
  action: string,
  arg: unknown,
  wanted: Playback | null,
): boolean {
  if (action === "queue_jump") return p?.item?.uri === wanted?.item?.uri;
  if (
    action === "playlist_play" &&
    (arg as { position?: number })?.position !== undefined
  )
    return p?.item?.uri === wanted?.item?.uri && !!p?.is_playing;
  if (!p || !wanted) return p === wanted;
  if (action === "next" || action === "previous")
    return (
      p.item?.uri !== wanted.item?.uri ||
      p.progress_ms + 1500 < wanted.progress_ms
    );
  if (action === "play" || action === "pause")
    return p.is_playing === wanted.is_playing;
  if (action === "seek")
    return Math.abs(p.progress_ms - wanted.progress_ms) < 1500;
  if (action === "volume")
    return p.device?.volume_percent === wanted.device?.volume_percent;
  if (action === "shuffle") return p.shuffle_state === wanted.shuffle_state;
  if (action === "repeat") return p.repeat_state === wanted.repeat_state;
  return true;
}
export function pollInterval(
  visible: boolean,
  focused: boolean,
  playing: boolean,
  recent: boolean,
  settling: boolean,
): number {
  if (!visible) return Infinity;
  if (settling) return 1500;
  if (focused && recent) return 2500;
  return playing ? 5000 : 10000;
}
