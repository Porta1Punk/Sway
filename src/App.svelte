<script lang="ts">
  import { onMount } from "svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { LogicalSize } from "@tauri-apps/api/dpi";
  import Onboarding from "./Onboarding.svelte";
  import MiniPlayer from "./MiniPlayer.svelte";
  import QueuePanel from "./QueuePanel.svelte";
  import PlaylistPanel from "./PlaylistPanel.svelte";
  import SettingsPanel from "./Settings.svelte";
  import {
    progress,
    type Settings,
    type Playback,
    type Item,
    type Playlist,
  } from "./lib";
  import { demoPlayback } from "./demo";
  let demo = new URLSearchParams(location.search).get("demo") === "1";
  let settings: Settings = {
    client_id: "",
    pinned: false,
    effect: "acrylic",
    opacity: 0.88,
    start_hidden: false,
  };
  let p: Playback | null = demo ? structuredClone(demoPlayback) : null;
  let expanded = localStorage.getItem("sway-expanded") !== "false";
  let tab = "queue";
  let busy = false;
  let error = "";
  let ready = false;
  let received = performance.now();
  let now = received;
  let items: Item[] = [];
  let playlists: Playlist[] = [];
  let more = false;
  let retryAt = 0;
  let lastPoll = 0;
  let volume = 45;
  $: connected = demo || !!settings.client_id;
  $: position = progress(p, received, now);
  async function run<T>(f: () => Promise<T>): Promise<T | undefined> {
    if (busy) return;
    busy = true;
    error = "";
    try {
      return await f();
    } catch (e) {
      const err = e as { message?: string; retry_after?: number };
      error = err.message ?? String(e);
      if (err.retry_after) retryAt = performance.now() + err.retry_after * 1000;
    } finally {
      busy = false;
    }
  }
  async function open(url: string) {
    if (isTauri()) await run(() => invoke("open_link", { url }));
    else if (url.startsWith("https://")) window.open(url, "_blank", "noopener");
  }
  async function resize() {
    if (isTauri())
      await getCurrentWindow().setSize(
        new LogicalSize(
          expanded || !connected ? 420 : 378,
          expanded || !connected ? 500 : 132,
        ),
      );
  }
  async function poll() {
    if (demo || !connected || performance.now() < retryAt) return;
    lastPoll = performance.now();
    await run(async () => {
      p = await invoke<Playback | null>("spotify", { action: "playback" });
      received = performance.now();
      if (p?.device) volume = p.device.volume_percent;
      lastPoll = received;
    });
  }
  async function loadQueue() {
    if (demo) {
      items = p?.item ? [p.item] : [];
      return;
    }
    await run(async () => {
      const q = await invoke<{ queue: Item[] }>("spotify", { action: "queue" });
      items = q?.queue ?? [];
    });
  }
  async function loadPlaylists() {
    if (demo) return;
    await run(async () => {
      const page = await invoke<{ items: Playlist[]; next: string | null }>(
        "spotify",
        { action: "playlists", arg: { offset: playlists.length } },
      );
      playlists = [...playlists, ...page.items];
      more = !!page.next;
    });
  }
  async function command(action: string, arg?: unknown) {
    if (demo) {
      if (p) {
        p.progress_ms = position;
        received = performance.now();
        if (action === "play" || action === "pause")
          p.is_playing = action === "play";
        if (action === "seek") p.progress_ms = (arg as { value: number }).value;
        if (action === "shuffle") p.shuffle_state = !p.shuffle_state;
        if (action === "repeat")
          p.repeat_state = (arg as { value: string }).value;
        p = { ...p };
      }
      return;
    }
    await run(() => invoke("spotify", { action, arg }));
    if (!error) {
      await new Promise((r) => setTimeout(r, 600));
      await poll();
    }
  }
  async function save() {
    await run(() => invoke("save_settings", { value: settings }));
  }
  async function switchTab(t: string) {
    tab = t;
    if (t === "queue") await loadQueue();
    if (t === "playlists" && !playlists.length) await loadPlaylists();
  }
  onMount(() => {
    let disposed = false;
    void (async () => {
      if (isTauri()) {
        await run(async () => {
          settings = await invoke("get_settings");
        });
      }
      ready = true;
      await resize();
      if (!disposed) {
        await poll();
        if (connected && expanded && tab === "queue" && !error)
          await loadQueue();
      }
    })();
    const timer = setInterval(async () => {
      now = performance.now();
      if (!connected || demo || busy) return;
      const visible = isTauri()
        ? await getCurrentWindow().isVisible()
        : !document.hidden;
      if (visible && now - lastPoll >= 12000) {
        await poll();
        if (expanded && tab === "queue" && !error) await loadQueue();
      }
    }, 500);
    return () => {
      disposed = true;
      clearInterval(timer);
    };
  });
</script>

<main
  style={`--opacity:${settings.opacity}`}
  class:compact={!expanded && connected}
>
  <header>
    <span
      role="presentation"
      data-tauri-drag-region
      onpointerdown={(e) => {
        if (e.button === 0 && isTauri())
          void getCurrentWindow().startDragging();
      }}>SWAY <span class="muted">{demo ? "DEMO MODE" : "·"}</span></span
    >
    <nav>
      <button
        class:active={settings.pinned}
        title="Поверх всех окон"
        onclick={async () => {
          settings.pinned = !settings.pinned;
          if (!demo) await save();
        }}>♧</button
      ><button
        title={expanded ? "Свернуть до мини" : "Развернуть"}
        onclick={async () => {
          expanded = !expanded;
          localStorage.setItem("sway-expanded", String(expanded));
          await resize();
          if (expanded) await switchTab(tab);
        }}>{expanded ? "−" : "＋"}</button
      ><button
        title="Скрыть в tray"
        onclick={() => {
          if (isTauri()) void getCurrentWindow().hide();
        }}>×</button
      >
    </nav>
  </header>
  {#if error}<div class="error" role="alert">{error}</div>{/if}
  {#if ready && !connected}<Onboarding
      {busy}
      connect={async (id) => {
        await run(() => invoke("login", { clientId: id }));
        if (!error) {
          settings = await invoke("get_settings");
          await poll();
        }
      }}
      demo={async () => {
        demo = true;
        p = structuredClone(demoPlayback);
        received = performance.now();
        await resize();
      }}
      {open}
    />{:else if connected}
    <MiniPlayer {p} {position} {busy} {command} {open} />
    {#if expanded}<div class="extras">
        <button
          class:active={p?.shuffle_state}
          disabled={busy ||
            !p?.device ||
            p.device.is_restricted ||
            p?.actions?.disallows?.toggling_shuffle}
          onclick={() => command("shuffle", { value: !p?.shuffle_state })}
          >⤨ Shuffle</button
        ><button
          disabled={busy ||
            !p?.device ||
            p.device.is_restricted ||
            p?.actions?.disallows?.toggling_repeat_context ||
            p?.actions?.disallows?.toggling_repeat_track}
          onclick={() =>
            command("repeat", {
              value:
                p?.repeat_state === "off"
                  ? "context"
                  : p?.repeat_state === "context"
                    ? "track"
                    : "off",
            })}>↻ {p?.repeat_state ?? "off"}</button
        ><input
          aria-label="Громкость"
          title="Громкость устройства"
          type="range"
          min="0"
          max="100"
          bind:value={volume}
          disabled={busy ||
            !p?.device?.supports_volume ||
            p.device.is_restricted}
          onchange={() => command("volume", { value: +volume })}
        />
      </div>
      <div class="tabs">
        <button
          class:active={tab === "queue"}
          onclick={() => switchTab("queue")}>Очередь</button
        ><button
          class:active={tab === "playlists"}
          onclick={() => switchTab("playlists")}>Плейлисты</button
        ><button
          class:active={tab === "settings"}
          onclick={() => (tab = "settings")}
          aria-label="Настройки">⚙</button
        >
      </div>
      <div class="content">
        {#if tab === "queue"}<QueuePanel
            {items}
            {busy}
            refresh={loadQueue}
            add={async (uri) => {
              await command("enqueue", { uri });
              if (error) throw new Error(error);
              await loadQueue();
            }}
            {open}
          />{:else if tab === "playlists"}<PlaylistPanel
            items={playlists}
            inspect={async (id) => {
              await run(async () => {
                const page = await invoke<{
                  items: { item?: Item; track?: Item }[];
                }>("spotify", { action: "playlist_items", arg: { id } });
                items = page.items
                  .map((x) => x.item ?? x.track)
                  .filter((x): x is Item => !!x);
                tab = "contents";
              });
            }}
            {busy}
            {more}
            load={loadPlaylists}
            play={(uri) => command("playlist_play", { uri })}
            {open}
          />{:else if tab === "contents"}<QueuePanel
            readonly
            {items}
            {busy}
            refresh={() => switchTab("playlists")}
            add={async () => {
              throw new Error("Откройте вкладку Очередь");
            }}
            {open}
          />{:else}<SettingsPanel
            bind:value={settings}
            save={() => {
              if (!demo) void save();
            }}
            disconnect={async () => {
              if (!demo) await run(() => invoke("disconnect"));
              if (!error) {
                demo = false;
                settings.client_id = "";
                p = null;
                items = [];
                playlists = [];
                await resize();
              }
            }}
          />{/if}
      </div>
      <footer>
        <span class:online={!!p?.device}
          >{busy
            ? "Соединение…"
            : demo
              ? "Demo Mode · вымышленные данные"
              : (p?.device?.name ?? "Нет активного устройства")}</span
        ><button
          class="link"
          onclick={() =>
            open(p?.item?.album?.external_urls?.spotify ?? "spotify:")}
          >{p?.item?.album ? "Альбом ↗" : "Открыть Spotify ↗"}</button
        >
      </footer>{/if}
  {/if}
</main>
