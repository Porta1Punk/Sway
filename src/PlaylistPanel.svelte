<script lang="ts">
  import Icon from "./Icon.svelte";
  import Artwork from "./Artwork.svelte";
  import type { Playlist } from "./lib";
  export let items: Playlist[] = [];
  export let busy = false;
  export let loading = false;
  export let blocked = false;
  export let demo = false;
  export let failure = "";
  export let search = "";
  export let more = false;
  export let load: () => void;
  export let play: (uri: string) => void;
  export let open: (s: string) => void;
  export let inspect: (id: string) => void = () => {};
</script>

<div class="search">
  <Icon name="search" size={16} />
  <input
    type="text"
    aria-label="Поиск плейлистов"
    bind:value={search}
    placeholder="Найти в загруженных плейлистах"
  />
  {#if search}<button aria-label="Очистить поиск" onclick={() => (search = "")}
      ><Icon name="close" size={16} /></button
    >{/if}
</div>
<div class="list" aria-busy={loading}>
  {#each items.filter((p) => p.name
      .toLowerCase()
      .includes(search.trim().toLowerCase())) as p}
    <div class="row">
      <button
        class="playlist"
        disabled={busy || !p.id}
        title="Содержимое плейлиста"
        onclick={() => inspect(p.id!)}
      >
        <Artwork src={p.images?.[0]?.url} />
        <strong title={p.name}>{p.name}</strong><Icon name="queue" size={16} />
      </button>
      <button
        class="row-play"
        title="Включить плейлист"
        disabled={busy || blocked}
        aria-label={"Включить " + p.name}
        onclick={() => play(p.uri)}><Icon name="play" size={17} /></button
      >
      {#if !demo}<button
          aria-label="Открыть плейлист"
          title="Открыть в Spotify"
          onclick={() => open(p.external_urls.spotify)}
          ><Icon name="external" size={15} /></button
        >{/if}
    </div>
  {:else}
    <p class="empty">
      {loading ? "Загружаем плейлисты…" : failure || "Плейлисты не найдены."}
    </p>
  {/each}
  {#if more || failure}<button disabled={busy} onclick={load}
      >{failure ? "Повторить" : "Загрузить ещё"}</button
    >{/if}
</div>
