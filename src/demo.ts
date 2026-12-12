import type { Item, Playback, Playlist } from "./lib";
import { intent } from "./playback-sync";

const tracks: Item[] = [
  ["Evening, somewhere quiet", "Lena Vale", "#37355d", "#ef9588", "#303055"],
  ["Tidal Memory", "Harbor Lights", "#235465", "#8ed9c1", "#134059"],
  ["Orbits", "Nika Ray", "#512b6b", "#dd98e8", "#311942"],
  ["The Last Train", "Lena Vale", "#642d42", "#ffc285", "#392431"],
  ["First Light", "North Bay", "#3c628c", "#e7cbd7", "#234465"],
].map(([name, artist, sky, horizon, land], i) => {
  const x = 172 - ((i * 43) % 120);
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256">
    <defs><linearGradient id="sky" x2="0" y2="1"><stop stop-color="${sky}"/><stop offset=".7" stop-color="${horizon}"/></linearGradient></defs>
    <rect width="256" height="256" fill="url(#sky)"/>
    <circle cx="${x}" cy="${99 - i * 7}" r="49" fill="#ffefcb"/>
    <path d="M0 128 Q58 ${42 + i * 16} 160 147 T270 115 V256 H0" fill="${land}" opacity=".56"/>
    <path d="M0 170 Q140 ${187 - i * 19} 256 106 V256 H0" fill="${land}"/>
    <path d="M0 190 Q99 128 256 192 V256 H0" fill="#0b122c" opacity=".55"/>
    <text x="20" y="228" font-family="sans-serif" font-size="15" letter-spacing="4" fill="white">${name.split(/[, ]/)[0].toUpperCase()}</text></svg>`;
  return {
    name,
    artists: [{ name: artist }],
    uri: "spotify:track:" + String(i).padStart(22, "0"),
    duration_ms: 224000 + i * 13000,
    album: {
      images: [{ url: "data:image/svg+xml," + encodeURIComponent(svg) }],
    },
  };
});

export const demoPlayback: Playback = {
  item: tracks[0],
  progress_ms: 54000,
  is_playing: true,
  shuffle_state: false,
  repeat_state: "off",
  device: {
    name: "Demo Mode",
    is_restricted: false,
    supports_volume: true,
    volume_percent: 45,
  },
};

export const demoLists: Playlist[] = [
  "Вечер у моря",
  "Ночной город",
  "Раннее утро",
].map((name, i) => ({
  name,
  id: String(i),
  uri: "spotify:playlist:" + i,
  images: tracks[i].album!.images,
  external_urls: { spotify: "https://open.spotify.com" },
}));
export function demoContents(id: string) {
  return [0, 1, 2].map((n) => tracks[(Number(id) + n) % tracks.length]);
}

export class DemoPlayer {
  queue = tracks.slice(1);
  private previous: Item[] = [];
  private context = tracks;
  update(
    p: Playback,
    position: number,
    action: string,
    arg?: unknown,
    desired?: Item,
  ): Playback {
    const next = intent(p, action, arg, position)!;
    const uri = (arg as { uri?: string })?.uri ?? "";
    if (action === "enqueue") {
      const id =
        /^(?:spotify:track:|https:\/\/open\.spotify\.com\/(?:intl-[a-z]{2}\/)?track\/)([a-zA-Z0-9]{22})\/?(?:\?.*)?$/.exec(
          uri.trim(),
        )?.[1];
      if (!id) throw new Error("Вставьте ссылку на трек Spotify");
      this.queue = [
        ...this.queue,
        tracks.find((t) => t.uri.endsWith(id)) ?? {
          name: "Трек " + id.slice(0, 6),
          uri: "spotify:track:" + id,
          duration_ms: 180000,
          artists: [{ name: "Деморежим" }],
        },
      ];
    }
    if (action === "shuffle") {
      const order = [...this.queue];
      if (next.shuffle_state) {
        for (let i = order.length - 1; i > 0; i--) {
          const j = Math.floor(Math.random() * (i + 1));
          [order[i], order[j]] = [order[j], order[i]];
        }
      } else
        order.sort(
          (a, b) =>
            this.context.findIndex((t) => t.uri === a.uri) -
            this.context.findIndex((t) => t.uri === b.uri),
        );
      this.queue = order;
    }
    if (action === "playlist_play") {
      this.context = demoContents(uri.split(":").at(-1)!);
      const start = (arg as { position?: number }).position ?? 0;
      this.queue = this.context.slice(start + 1);
      desired = this.context[start];
    }
    if (action === "queue_jump" && desired) {
      const index = (arg as { index: number }).index;
      this.previous = [
        ...this.previous,
        ...(p.item ? [p.item] : []),
        ...this.queue.slice(0, index),
      ].slice(-50);
      this.queue = this.queue.slice(index + 1);
    }
    if (action === "previous") {
      desired = this.previous.pop();
      if (desired && p.item) this.queue = [p.item, ...this.queue];
      next.progress_ms = 0;
    }
    if (action === "end" && p.repeat_state === "track") next.progress_ms = 0;
    else if (action === "next" || action === "end") {
      if (
        !this.queue.length &&
        (p.repeat_state === "context" || action === "next")
      )
        this.queue = [...this.context];
      desired = this.queue[0];
      this.queue = this.queue.slice(1);
      if (!desired) next.is_playing = false;
    }
    if (desired) {
      if (p.item && action !== "previous" && action !== "queue_jump")
        this.previous = [...this.previous.slice(-49), p.item];
      next.item = desired;
      next.progress_ms = 0;
      next.is_playing = true;
    }
    if (action === "play" && position >= (p.item?.duration_ms ?? 0))
      next.progress_ms = 0;
    return next;
  }
}
