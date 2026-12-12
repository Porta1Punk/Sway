<script lang="ts">
  import Icon from "./Icon.svelte";
  import Artwork from "./Artwork.svelte";
  import { art, artist, time, type Playback } from "./lib";
  export let p: Playback | null = null;
  export let position = 0;
  export let busy = false;
  export let command: (s: string, a?: unknown) => void;
  export let open: (s: string) => void;
  let draft: number | null = null;
  let seekUri: string | undefined;
  $: denied = p?.actions?.disallows ?? {};
  $: unavailable = busy || !p?.device || p.device.is_restricted;
  $: duration = p?.item?.duration_ms ?? 0;
  $: if (p?.item?.uri !== seekUri || unavailable || denied.seeking)
    draft = null;
  $: shown = draft ?? position;
</script>

<div class="mini">
  <div class="art">
    <Artwork large src={p?.item ? art(p.item) : undefined} />
  </div>
  <div class="track">
    {#key p?.item?.uri}
      <div class="metadata">
        <strong title={p?.item?.name}
          >{p?.item?.name ?? "Тишина — тоже пауза"}</strong
        >
        <small title={p?.item ? artist(p.item) : ""}
          >{p?.item
            ? artist(p.item)
            : "Откройте Spotify и включите музыку"}</small
        >
      </div>
    {/key}
    <div class="transport">
      <button
        title="Предыдущий (Shift + ←)"
        aria-label="Предыдущий"
        disabled={unavailable || denied.skipping_prev}
        onclick={() => command("previous")}><Icon name="previous" /></button
      >
      <button
        class="play"
        title="Воспроизведение / пауза (пробел)"
        aria-label={p?.is_playing ? "Пауза" : "Воспроизвести"}
        disabled={unavailable ||
          (p?.is_playing ? denied.pausing : denied.resuming)}
        onclick={() => command(p?.is_playing ? "pause" : "play")}
      >
        {#key p?.is_playing}<Icon
            name={p?.is_playing ? "pause" : "play"}
            size={20}
          />{/key}
      </button>
      <button
        title="Следующий (Shift + →)"
        aria-label="Следующий"
        disabled={unavailable || denied.skipping_next}
        onclick={() => command("next")}><Icon name="next" /></button
      >
      <button
        class="source"
        onclick={() => open(p?.item?.external_urls?.spotify ?? "spotify:")}
        >Spotify <Icon name="external" size={12} /></button
      >
    </div>
    <input
      style:--progress={Math.min(100, (shown / (duration || 1)) * 100) + "%"}
      class="seek"
      aria-label="Позиция"
      aria-valuetext={time(shown) + " из " + time(duration)}
      type="range"
      min="0"
      max={duration || 1}
      value={shown}
      disabled={unavailable || !duration || denied.seeking}
      oninput={(e) => {
        seekUri = p?.item?.uri;
        draft = +e.currentTarget.value;
      }}
      onpointercancel={() => (draft = null)}
      onblur={() => (draft = null)}
      onchange={() => {
        if (draft !== null && seekUri === p?.item?.uri)
          command("seek", { value: Math.round(draft) });
        draft = null;
      }}
    />
    <div class="times">
      <span>{time(shown)}</span><span>{time(duration)}</span>
    </div>
  </div>
</div>
