import type { Playback } from "./lib";
export const demoPlayback: Playback = {
  item: {
    name: "Evening, somewhere quiet",
    uri: "spotify:track:0000000000000000000000",
    duration_ms: 224000,
    album: {
      images: [
        {
          url:
            "data:image/svg+xml," +
            encodeURIComponent(
              '<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256"><defs><linearGradient id="g" x2="1" y2="1"><stop stop-color="#20263e"/><stop offset="1" stop-color="#a08c9b"/></linearGradient></defs><rect width="256" height="256" fill="url(#g)"/><circle cx="175" cy="90" r="50" fill="#ecd7c2" opacity=".8"/><path d="M0 200Q90 80 256 180V256H0" fill="#222f46"/><text x="22" y="225" fill="#f3e6dc" font-family="sans-serif" font-size="18" letter-spacing="5">EVENING</text></svg>',
            ),
        },
      ],
    },
    artists: [{ name: "Sway · вымышленные данные" }],
  },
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
