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
  export let problem = "";
  export let reconnect: () => void = () => {};
  let link = "";
  $: playlistId =
    /^(?:spotify:playlist:|https:\/\/open\.spotify\.com\/(?:intl-[a-z]{2}\/)?playlist\/)([a-zA-Z0-9]{22})\/?(?:[?#].*)?$/.exec(
      link.trim(),
    )?.[1];
  export let search = "";
  export let more = false;
  export let load: () => void;
  export let play: (uri: string) => void;
  export let open: (s: string) => void;
  export let inspect: (id: string) => void = () => {};
</script>

{#if items.length || !failure}<div class="search">
    <Icon name="search" size={16} />
    <input
      type="text"
      aria-label="Поиск плейлистов"
      bind:value={search}
      placeholder="Найти в загруженных плейлистах"
    />
    {#if search}<button
        aria-label="Очистить поиск"
        onclick={() => (search = "")}><Icon name="close" size={16} /></button
      >{/if}
  </div>{/if}
<div class="list" aria-busy={loading}>
  {#if failure}
    <div class="playlist-error">
      <p>{failure}</p>
      {#if problem === "region"}
        <button
          class="link"
          onclick={() =>
            open(
              "https://support.spotify.com/article/country-region-settings/",
            )}>Проверить регион <Icon name="external" size={13} /></button
        >
      {:else if problem === "playlist_access"}
        <button class="link" disabled={busy} onclick={reconnect}
          >Войти снова</button
        >
      {/if}
      <button class="link" disabled={busy} onclick={load}
        >{loading ? "Загрузка…" : "Обновить список"}</button
      >
      {#if !demo}
        <form
          class="inline"
          onsubmit={(e) => {
            e.preventDefault();
            if (playlistId && !busy && !blocked)
              play("spotify:playlist:" + playlistId);
          }}
        >
          <input
            bind:value={link}
            aria-label="Ссылка на плейлист"
            placeholder="Включить плейлист по ссылке"
          />
          <button
            title="Включить плейлист по ссылке"
            disabled={busy || blocked || !playlistId}
            ><Icon name="play" size={16} /></button
          >
        </form>
        {#if link.trim() && !playlistId}<p class="hint">
            Вставьте ссылку open.spotify.com/playlist/… или Spotify URI
            плейлиста.
          </p>{/if}
      {/if}
    </div>
  {/if}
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
    {#if !failure}<p class="empty">
        {loading ? "Загружаем плейлисты…" : "Плейлисты не найдены."}
      </p>{/if}
  {/each}
  {#if more && !failure}<button disabled={busy} onclick={load}
      >Загрузить ещё</button
    >{/if}
</div>
