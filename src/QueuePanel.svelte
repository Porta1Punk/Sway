<script lang="ts">
  import Icon from "./Icon.svelte";
  import Artwork from "./Artwork.svelte";
  import { art, artist, time, type Item } from "./lib";
  export let items: Item[] = [];
  export let busy = false;
  export let loading = false;
  export let blocked = false;
  export let skipBlocked = false;
  export let demo = false;
  export let failure = "";
  export let title = "";
  export let playingUri = "";
  export let playNow: ((item: Item) => void) | undefined = undefined;
  export let readonly = false;
  export let more = false;
  export let loadMore: () => void = () => {};
  export let back: () => void = () => {};
  export let refresh: () => void;
  export let add: (s: string) => Promise<void>;
  export let open: (s: string) => void;
  export let uri = "";
  const playable = (item: Item) =>
    !item.is_local &&
    item.is_playable !== false &&
    /^spotify:track:[A-Za-z0-9]{22}$/.test(item.uri);
  let submitting = false;
  let added = false;
  let timer: ReturnType<typeof setTimeout>;
  import { onDestroy } from "svelte";
  onDestroy(() => clearTimeout(timer));
</script>

<div class="paneltools">
  {#if readonly}
    <button aria-label="Назад к плейлистам" onclick={back}
      ><Icon name="back" /></button
    >
    <strong {title}>{title}</strong>
  {:else}
    <form
      class="inline"
      onsubmit={async (e) => {
        e.preventDefault();
        if (busy || blocked || submitting || !uri.trim()) return;
        submitting = true;
        const submitted = uri;
        try {
          await add(submitted.trim());
          if (submitted === uri) {
            uri = "";
            added = true;
            clearTimeout(timer);
            timer = setTimeout(() => (added = false), 1800);
          }
        } catch {
          /* App reports the error and keeps the link for retry. */
        } finally {
          submitting = false;
        }
      }}
    >
      <input
        aria-label="Ссылка на трек"
        bind:value={uri}
        oninput={() => (added = false)}
        placeholder={added
          ? "Трек добавлен в очередь"
          : "Ссылка на трек или Spotify URI"}
      />
      <button
        class:success={added}
        class:loading={submitting}
        disabled={busy || blocked || submitting || !uri.trim()}
        title="Добавить в конец очереди"
        ><Icon
          name={submitting ? "refresh" : added ? "check" : "plus"}
        /></button
      >
    </form>
  {/if}
  <button
    class:loading
    disabled={busy || loading}
    onclick={refresh}
    aria-label={readonly ? "Обновить плейлист" : "Обновить очередь"}
    title="Обновить"><Icon name="refresh" size={16} /></button
  >
</div>
<div class="list" aria-busy={loading}>
  {#each items as item, index}
    <div class="row" class:current={readonly && playingUri === item.uri}>
      <span class="index">{index + 1}</span>
      <Artwork src={art(item)} />
      <div>
        <strong title={item.name}>{item.name}</strong><small
          title={artist(item)}>{artist(item)}</small
        >
      </div>
      <span class="duration">{time(item.duration_ms)}</span>
      {#if playNow}<button
          class="row-play"
          aria-label={"Воспроизвести сейчас: " + item.name}
          title={blocked
            ? "Устройство не поддерживает управление"
            : skipBlocked
              ? "Переключение сейчас недоступно"
              : playable(item)
                ? readonly
                  ? "Включить в плейлисте"
                  : index === 0
                    ? "Перейти к следующему треку"
                    : "Перейти по очереди. Предыдущие треки будут пропущены"
                : "Этот трек недоступен"}
          disabled={busy || blocked || skipBlocked || !playable(item)}
          onclick={() => playNow?.(item)}><Icon name="play" size={16} /></button
        >{/if}
      {#if !demo}<button
          aria-label="Открыть трек в Spotify"
          title="Открыть в Spotify"
          onclick={() => open(item.external_urls?.spotify ?? "spotify:")}
          ><Icon name="external" size={15} /></button
        >{/if}
    </div>
  {:else}
    <p class="empty">
      {loading
        ? "Загрузка…"
        : failure
          ? failure
          : readonly
            ? "В плейлисте нет доступных треков."
            : "Очередь пуста. Добавьте трек по ссылке."}
    </p>
  {/each}
  {#if readonly && more}<button disabled={busy || loading} onclick={loadMore}
      >Загрузить ещё</button
    >{/if}
</div>
