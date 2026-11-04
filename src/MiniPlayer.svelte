<script lang="ts">
  import Icon from "./Icon.svelte";
  import { art, artist, time, type Playback } from "./lib";
  export let p: Playback | null = null;
  export let position = 0;
  export let busy = false;
  export let command: (s: string, a?: unknown) => void;
  export let open: (s: string) => void;
  let seeking = false;
  let draft = 0;
  $: denied = p?.actions?.disallows ?? {};
  $: unavailable = busy || !p?.device || p.device.is_restricted;
</script>

<div class="mini">
  <div class="art">
    {#if p?.item && art(p.item)}<img
        src={art(p.item)}
        alt="Обложка"
      />{:else}<span><Icon name="music" size={36} /></span>{/if}
  </div>
  <div class="track">
    <strong title={p?.item?.name}
      >{p?.item?.name ?? "Тишина — тоже пауза"}</strong
    ><small title={p?.item ? artist(p.item) : ""}
      >{p?.item ? artist(p.item) : "Откройте Spotify и включите музыку"}</small
    >
    <div class="transport">
      <button
        aria-label="Предыдущий"
        disabled={unavailable || denied.skipping_prev}
        onclick={() => command("previous")}><Icon name="previous" /></button
      ><button
        class="play"
        aria-label={p?.is_playing ? "Пауза" : "Воспроизвести"}
        disabled={unavailable ||
          (p?.is_playing ? denied.pausing : denied.resuming)}
        onclick={() => command(p?.is_playing ? "pause" : "play")}
        ><Icon name={p?.is_playing ? "pause" : "play"} size={22} /></button
      ><button
        aria-label="Следующий"
        disabled={unavailable || denied.skipping_next}
        onclick={() => command("next")}><Icon name="next" /></button
      ><button
        class="source"
        onclick={() => open(p?.item?.external_urls?.spotify ?? "spotify:")}
        >Spotify <Icon name="external" size={11} /></button
      >
    </div>
    <input
      style={`--progress:${(position / (p?.item?.duration_ms || 1)) * 100}%`}
      class="seek"
      aria-label="Позиция"
      type="range"
      min="0"
      max={p?.item?.duration_ms || 1}
      value={seeking ? draft : position}
      disabled={unavailable || !p?.item || denied.seeking}
      oninput={(e) => {
        seeking = true;
        draft = +e.currentTarget.value;
      }}
      onchange={() => {
        command("seek", { value: Math.round(draft) });
        seeking = false;
      }}
    />
    <div class="times">
      <span>{time(seeking ? draft : position)}</span><span
        >{time(p?.item?.duration_ms ?? 0)}</span
      >
    </div>
  </div>
</div>
