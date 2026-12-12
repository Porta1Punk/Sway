<script lang="ts">
  import {
    Pin,
    PinOff,
    ChevronUp,
    ChevronDown,
    X,
    SkipBack,
    Play,
    Pause,
    SkipForward,
    ExternalLink,
    Shuffle,
    Repeat,
    Repeat1,
    Volume2,
    ListMusic,
    Library,
    Settings,
    RefreshCw,
    Plus,
    Music2,
    Info,
    Copy,
    Check,
    ArrowLeft,
    Search,
    VolumeX,
    AudioLines,
    MonitorSpeaker,
    Square,
  } from "@lucide/svelte";
  export let name = "music";
  export let size = 18;
  const icons: Record<string, typeof Play> = {
    pin: Pin,
    pinOff: PinOff,
    collapse: ChevronUp,
    expand: ChevronDown,
    close: X,
    previous: SkipBack,
    play: Play,
    pause: Pause,
    next: SkipForward,
    external: ExternalLink,
    shuffle: Shuffle,
    repeat: Repeat,
    repeat1: Repeat1,
    volume: Volume2,
    queue: ListMusic,
    playlists: Library,
    settings: Settings,
    refresh: RefreshCw,
    plus: Plus,
    music: Music2,
    info: Info,
    copy: Copy,
    check: Check,
    back: ArrowLeft,
    search: Search,
    mute: VolumeX,
    wave: AudioLines,
    device: MonitorSpeaker,
    square: Square,
  };
</script>

<svelte:component
  this={icons[name] ?? Music2}
  {size}
  strokeWidth={1.7}
  aria-hidden="true"
/>
