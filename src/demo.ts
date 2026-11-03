import type { Playback } from "./lib";
export const demoPlayback: Playback = {
  item: {
    name: "Evening, somewhere quiet",
    uri: "",
    duration_ms: 224000,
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
