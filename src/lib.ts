export interface Item {
  is_local?: boolean;
  playlistPosition?: number;
  is_playable?: boolean;
  name: string;
  uri: string;
  duration_ms: number;
  artists?: { name: string }[];
  show?: { name: string };
  album?: { images: { url: string }[]; external_urls?: { spotify: string } };
  images?: { url: string }[];
  external_urls?: { spotify: string };
}
export interface Playback {
  item: Item | null;
  progress_ms: number;
  is_playing: boolean;
  shuffle_state: boolean;
  repeat_state: string;
  device?: {
    id?: string;
    name: string;
    is_restricted: boolean;
    supports_volume: boolean;
    volume_percent: number;
  };
  actions?: { disallows?: Record<string, boolean> };
}
export interface Settings {
  revision?: number;
  theme?: string;
  client_id: string;
  pinned: boolean;
  effect: string;
  opacity: number;
  start_hidden: boolean;
}
export interface Playlist {
  id?: string;
  name: string;
  uri: string;
  images: { url: string }[];
  external_urls: { spotify: string };
}
export const art = (i: Item) => i.album?.images?.[0]?.url ?? i.images?.[0]?.url;
export const artist = (i: Item) =>
  i.artists?.map((x) => x.name).join(", ") ?? i.show?.name ?? "";
export function progress(p: Playback | null, received: number, now: number) {
  return Math.min(
    p?.item?.duration_ms ?? 0,
    Math.max(0, (p?.progress_ms ?? 0) + (p?.is_playing ? now - received : 0)),
  );
}
export const time = (ms: number) =>
  `${Math.floor(ms / 60000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, "0")}`;
