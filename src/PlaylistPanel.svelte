<script lang="ts">
  import type { Playlist } from "./lib";
  export let items: Playlist[] = [];
  export let busy = false;
  export let more = false;
  export let load: () => void;
  export let play: (uri: string) => void;
  export let open: (s: string) => void;
  export let inspect: (id: string) => void = () => {};
  let search = "";
</script>

<input
  aria-label="Поиск плейлистов"
  bind:value={search}
  placeholder="Найти в загруженных плейлистах"
/>
<div class="list">
  {#each items.filter((p) => p.name
      .toLowerCase()
      .includes(search.toLowerCase())) as p}<div class="row">
      {#if p.images?.[0]}<img src={p.images[0].url} alt="" />{/if}
      <div>
        <strong title={p.name}>{p.name}</strong><small>Контекст Spotify</small>
      </div>
      <button
        disabled={busy || !p.id}
        title="Содержимое плейлиста"
        onclick={() => inspect(p.id!)}>≡</button
      ><button
        disabled={busy}
        aria-label={"Включить " + p.name}
        onclick={() => play(p.uri)}>▶</button
      ><button
        aria-label="Открыть плейлист"
        onclick={() => open(p.external_urls.spotify)}>↗</button
      >
    </div>{:else}<p class="empty">
      Плейлисты не найдены.
    </p>{/each}{#if more}<button disabled={busy} onclick={load}
      >Загрузить ещё</button
    >{/if}
  <p class="hint">
    Содержимое чужих плейлистов может быть недоступно в Dev Mode. Открывайте его
    в Spotify.
  </p>
</div>
