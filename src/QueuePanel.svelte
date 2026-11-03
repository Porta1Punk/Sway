<script lang="ts">
  import { art, artist, type Item } from "./lib";
  export let items: Item[] = [];
  export let busy = false;
  export let readonly = false;
  export let more = false;
  export let loadMore: () => void = () => {};
  export let refresh: () => void;
  export let add: (s: string) => Promise<void>;
  export let open: (s: string) => void;
  let uri = "";
</script>

<div class="paneltools">
  <small>{readonly ? "СОДЕРЖИМОЕ ПЛЕЙЛИСТА" : "ДАЛЕЕ ПО ПОРЯДКУ"}</small><button
    disabled={busy}
    onclick={refresh}
    aria-label="Обновить очередь">↻</button
  >
</div>
{#if !readonly}<form
    class="inline"
    onsubmit={async (e) => {
      e.preventDefault();
      try {
        await add(uri);
        uri = "";
      } catch {
        /* App displays the actionable error. */
      }
    }}
  >
    <input
      aria-label="Ссылка на трек"
      bind:value={uri}
      placeholder="Ссылка или Spotify track URI"
    /><button disabled={busy || !uri} title="Добавить в конец очереди"
      >＋</button
    >
  </form>{/if}
<div class="list">
  {#each items as item, index}<div class="row">
      <span class="index">{index + 1}</span>{#if art(item)}<img
          src={art(item)}
          alt=""
        />{/if}
      <div>
        <strong title={item.name}>{item.name}</strong><small
          >{artist(item)}</small
        >
      </div>
      <button
        aria-label="Открыть трек в Spotify"
        onclick={() => open(item.external_urls?.spotify ?? "spotify:")}
        >↗</button
      >
    </div>{:else}<p class="empty">Очередь пуста или ещё не загружена.</p>{/each}
</div>

{#if readonly && more}<button disabled={busy} onclick={loadMore}
    >Загрузить ещё</button
  >{/if}
