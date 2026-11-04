<script lang="ts">
  import Icon from "./Icon.svelte";
  import { coverAccent } from "./accent";
  import { onMount } from "svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { LogicalSize } from "@tauri-apps/api/dpi";
  import { CommandQueue, Tickets } from "./requests";
  import Onboarding from "./Onboarding.svelte";
  import MiniPlayer from "./MiniPlayer.svelte";
  import QueuePanel from "./QueuePanel.svelte";
  import PlaylistPanel from "./PlaylistPanel.svelte";
  import SettingsPanel from "./Settings.svelte";
  import {
    art,
    progress,
    type Settings,
    type Playback,
    type Item,
    type Playlist,
  } from "./lib";
  import { demoPlayback } from "./demo";

  let actualEffect = "plain";
  let accent = "190, 176, 236";
  let coverUrl: string | undefined;
  let coverEpoch = 0;
  $: {
    const url = p?.item ? art(p.item) : undefined;
    if (url !== coverUrl) {
      coverUrl = url;
      const epoch = ++coverEpoch;
      void coverAccent(url).then((c) => {
        if (epoch === coverEpoch) accent = c;
      });
    }
  }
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
  let tab = "queue",
    error = "",
    ready = false,
    authBusy = false,
    commandCount = 0,
    saveCount = 0;
  let errors: Record<string, string> = {};
  let diagnostics: unknown[] = [];
  let showDiagnostics = false;
  async function diagnosticDetails() {
    showDiagnostics = !showDiagnostics;
    if (showDiagnostics && isTauri())
      diagnostics = await invoke("get_diagnostics");
  }
  $: error = Object.values(errors).filter(Boolean).join(" · ");
  $: saving = saveCount > 0;
  function clearError(key: string) {
    errors = { ...errors, [key]: "" };
  }
  let loading: Record<string, boolean> = {};
  let received = performance.now(),
    now = received,
    lastPoll = 0,
    lastQueue = 0,
    retryAt = 0;
  let items: Item[] = [],
    contentItems: Item[] = [],
    playlists: Playlist[] = [];
  let more = false,
    contentMore = false,
    contentOffset = 0,
    selectedPlaylist = "",
    volume = 45;
  let alive = true,
    refreshTimer: ReturnType<typeof setTimeout> | undefined;
  let stale = false;
  const tickets = new Tickets(),
    commands = new CommandQueue(),
    settingsQueue = new CommandQueue();
  $: connected = demo || !!settings.client_id;
  $: position = progress(p, received, now);
  $: cooldown = Math.max(0, Math.ceil((retryAt - now) / 1000));
  $: busy = authBusy || commandCount > 0 || cooldown > 0;
  function report(e: unknown, key = "local") {
    const err = e as { message?: string; retry_after?: number };
    errors = { ...errors, [key]: err.message ?? String(e) };
    if (err.retry_after) {
      retryAt = performance.now() + err.retry_after * 1000;
      now = performance.now();
    }
  }
  async function attempt<T>(work: () => Promise<T>): Promise<T | undefined> {
    try {
      return await work();
    } catch (e) {
      if (alive) report(e);
      return undefined;
    }
  }
  async function read<T>(
    key: string,
    work: () => Promise<T>,
    commit: (v: T) => void,
  ) {
    if (performance.now() < retryAt) return;
    const current = tickets.begin(key);
    loading = { ...loading, [key]: true };
    try {
      const value = await work();
      if (alive && current()) {
        commit(value);
        clearError(key);
        if (performance.now() >= retryAt) clearError("rate");
      }
    } catch (e) {
      if (alive && current()) {
        if (key === "playback") {
          stale = true;
          if (p) {
            p = { ...p, progress_ms: position, is_playing: false };
            received = performance.now();
          }
        }
        report(e, key);
      } else if (alive && (e as { retry_after?: number }).retry_after) {
        report(e, "rate");
      }
    } finally {
      if (current()) loading = { ...loading, [key]: false };
    }
  }
  async function open(url: string) {
    if (isTauri()) await attempt(() => invoke("open_link", { url }));
    else if (url.startsWith("https://")) window.open(url, "_blank", "noopener");
  }
  async function resize() {
    if (isTauri())
      await attempt(() =>
        getCurrentWindow().setSize(
          new LogicalSize(
            expanded || !(demo || settings.client_id) ? 448 : 420,
            expanded || !(demo || settings.client_id) ? 600 : 188,
          ),
        ),
      );
  }
  async function poll() {
    if (demo || !connected || loading.playback || commandCount) return;
    lastPoll = performance.now();
    await read(
      "playback",
      () => invoke<Playback | null>("spotify", { action: "playback" }),
      (value) => {
        p = value;
        received = performance.now();
        stale = false;
        if (p?.device) volume = p.device.volume_percent;
      },
    );
  }
  async function loadQueue() {
    if (demo) {
      items = p?.item ? [p.item] : [];
      return;
    }
    lastQueue = performance.now();
    await read(
      "queue",
      () => invoke<{ queue: Item[] } | null>("spotify", { action: "queue" }),
      (q) => {
        items = q?.queue ?? [];
      },
    );
  }
  async function loadPlaylists() {
    if (demo || loading.playlists) return;
    await read(
      "playlists",
      () =>
        invoke<{ items: Playlist[]; next: string | null } | null>("spotify", {
          action: "playlists",
          arg: { offset: playlists.length },
        }),
      (page) => {
        if (page) {
          playlists = [...playlists, ...page.items];
          more = !!page.next;
        } else more = false;
      },
    );
  }
  async function loadContents(id = selectedPlaylist, append = true) {
    if (demo || loading.contents) return;
    if (!append) {
      selectedPlaylist = id;
      contentItems = [];
      contentOffset = 0;
      contentMore = false;
      tab = "contents";
    }
    const offset = contentOffset;
    await read(
      "contents",
      () =>
        invoke<{
          items: { item?: Item; track?: Item }[];
          next: string | null;
        } | null>("spotify", { action: "playlist_items", arg: { id, offset } }),
      (page) => {
        if (page) {
          contentItems = [
            ...contentItems,
            ...page.items
              .map((x) => x.item ?? x.track)
              .filter((x): x is Item => !!x),
          ];
          contentOffset = offset + page.items.length;
          contentMore = !!page.next && page.items.length > 0;
        } else contentMore = false;
      },
    );
  }
  async function command(action: string, arg?: unknown): Promise<boolean> {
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
      return true;
    }
    commandCount++;
    tickets.invalidate("playback");
    loading = { ...loading, playback: false };
    try {
      await commands.enqueue(async () => {
        if (!alive || !connected) throw new Error("Аккаунт отключён");
        await invoke("spotify", {
          action,
          arg: p?.device?.id
            ? { ...((arg as object) ?? {}), device_id: p.device.id }
            : arg,
        });
      });
      clearError("command");
      return true;
    } catch (e) {
      if (p?.device) volume = p.device.volume_percent;
      report(e, "command");
      return false;
    } finally {
      commandCount--;
      if (!commandCount && alive) {
        clearTimeout(refreshTimer);
        refreshTimer = setTimeout(() => {
          void poll();
        }, 800);
      }
    }
  }
  function acceptSettings(value: Settings) {
    if ((value.revision ?? 0) >= (settings.revision ?? 0)) settings = value;
  }
  async function save(patch: Partial<Settings>) {
    if (demo) {
      settings = { ...settings, ...patch };
      if (patch.effect && isTauri())
        actualEffect = await invoke<string>("preview_effect", {
          effect: patch.effect,
        });
      return;
    }
    saveCount++;
    try {
      await settingsQueue.enqueue(async () => {
        acceptSettings(
          await invoke<Settings>("save_settings", { value: patch }),
        );
        actualEffect = await invoke<string>("get_effect_status");
      });
      clearError("settings");
    } catch (e) {
      report(e, "settings");
    } finally {
      saveCount--;
    }
  }
  async function connect(id: string) {
    if (authBusy) return;
    authBusy = true;
    errors = {};
    try {
      await invoke("login", { clientId: id });
      acceptSettings(await invoke("get_settings"));
      await poll();
    } catch (e) {
      report(e);
    } finally {
      authBusy = false;
    }
  }
  async function disconnect() {
    if (authBusy) return;
    authBusy = true;
    try {
      await commands.enqueue(async () => {
        if (!demo) await invoke("disconnect");
      });
      tickets.reset();
      loading = {};
      demo = false;
      settings = { ...settings, client_id: "" };
      p = null;
      items = [];
      contentItems = [];
      playlists = [];
      selectedPlaylist = "";
      retryAt = 0;
      errors = {};
      await resize();
    } catch (e) {
      report(e);
    } finally {
      authBusy = false;
    }
  }
  async function switchTab(t: string) {
    tickets.invalidate("contents");
    loading = { ...loading, contents: false };
    tab = t;
    if (t === "queue" && !loading.queue) await loadQueue();
    if (t === "playlists" && !playlists.length) await loadPlaylists();
  }
  onMount(() => {
    alive = true;
    const unlisten: UnlistenFn[] = [];
    void (async () => {
      if (isTauri()) {
        for (const [event, handler] of [
          [
            "settings-changed",
            (v: Settings) => {
              if (!demo) acceptSettings(v);
            },
          ],
          ["settings-error", (v: string) => report(v)],
        ] as const) {
          const off = await listen(event, (e) => {
            if (alive) (handler as (v: unknown) => void)(e.payload);
          });
          if (alive) unlisten.push(off);
          else off();
        }
        actualEffect = await invoke<string>("get_effect_status");
        const value = await attempt(() => invoke<Settings>("get_settings"));
        if (value && alive) acceptSettings(value);
      }
      if (!alive) return;
      ready = true;
      await resize();
      await poll();
      if (alive && connected && expanded && tab === "queue" && !error)
        await loadQueue();
    })().catch((e) => report(e));
    const timer = setInterval(async () => {
      now = performance.now();
      if (!connected || demo || authBusy || commandCount || cooldown) return;
      const visible = isTauri()
        ? await getCurrentWindow().isVisible()
        : !document.hidden;
      if (!alive || !visible) return;
      if (now - lastPoll >= 12000) await poll();
      if (
        expanded &&
        tab === "queue" &&
        !loading.queue &&
        now - lastQueue >= 30000
      )
        await loadQueue();
    }, 500);
    return () => {
      alive = false;
      tickets.reset();
      clearInterval(timer);
      clearTimeout(refreshTimer);
      unlisten.forEach((off) => off());
    };
  });
</script>

<main
  style={`--opacity:${settings.opacity};--accent:${accent};--cover-color:rgb(${accent})`}
  class:plain={actualEffect === "plain"}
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
      <button title="Диагностика Spotify" onclick={diagnosticDetails}
        ><Icon name="info" size={15} /></button
      >
      <button
        class:active={settings.pinned}
        title="Поверх всех окон"
        disabled={saving || authBusy}
        onclick={async () => {
          await save({ pinned: !settings.pinned });
        }}><Icon name={settings.pinned ? "pin" : "pinOff"} size={16} /></button
      ><button
        title={expanded ? "Свернуть до мини" : "Развернуть"}
        onclick={async () => {
          expanded = !expanded;
          localStorage.setItem("sway-expanded", String(expanded));
          await resize();
          if (expanded) await switchTab(tab);
        }}><Icon name={expanded ? "collapse" : "expand"} size={17} /></button
      ><button
        title="Скрыть в tray"
        onclick={() => {
          if (isTauri()) void getCurrentWindow().hide();
        }}><Icon name="close" size={16} /></button
      >
    </nav>
  </header>
  {#if error}<div class="error" role="alert">
      {error}{cooldown ? ` · Повтор через ${cooldown} с` : ""}
    </div>{/if}
  {#if showDiagnostics}<section class="diagnostics">
      <strong>Безопасная диагностика</strong>
      <pre>{JSON.stringify(diagnostics, null, 2)}</pre>
    </section>{/if}
  {#if ready && !connected}<Onboarding
      busy={authBusy}
      {connect}
      cancel={() => attempt(() => invoke("cancel_login"))}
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
          ><Icon name="shuffle" size={16} /> Shuffle</button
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
            })}
          ><Icon
            name={p?.repeat_state === "track" ? "repeat1" : "repeat"}
            size={16}
          />
          {p?.repeat_state ?? "off"}</button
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
          onchange={async (e) => {
            const slider = e.currentTarget;
            const ok = await command("volume", { value: +slider.value });
            if (!ok) slider.value = String(p?.device?.volume_percent ?? volume);
          }}
        />
      </div>
      <div class="tabs">
        <button
          class:active={tab === "queue"}
          onclick={() => switchTab("queue")}
          ><Icon name="queue" size={16} /> Очередь</button
        ><button
          class:active={tab === "playlists"}
          onclick={() => switchTab("playlists")}
          ><Icon name="playlists" size={16} /> Плейлисты</button
        ><button
          class:active={tab === "settings"}
          onclick={() => switchTab("settings")}
          aria-label="Настройки"><Icon name="settings" size={17} /></button
        >
      </div>
      <div class="content">
        {#if tab === "queue"}<QueuePanel
            {items}
            busy={!!loading.queue || busy}
            refresh={loadQueue}
            add={async (uri) => {
              if (!(await command("enqueue", { uri }))) throw new Error(error);
              await loadQueue();
            }}
            {open}
          />{:else if tab === "playlists"}<PlaylistPanel
            items={playlists}
            inspect={(id) => loadContents(id, false)}
            busy={!!loading.playlists || busy}
            {more}
            load={loadPlaylists}
            play={(uri) => command("playlist_play", { uri })}
            {open}
          />{:else if tab === "contents"}<QueuePanel
            readonly
            items={contentItems}
            busy={!!loading.contents}
            more={contentMore}
            loadMore={() => loadContents()}
            refresh={() => loadContents(selectedPlaylist, false)}
            add={async () => {
              throw new Error("Откройте вкладку Очередь");
            }}
            {open}
          />{:else}<SettingsPanel
            value={settings}
            {actualEffect}
            {save}
            busy={saving || authBusy}
            {disconnect}
          />{/if}
      </div>
      <footer>
        <span class:online={!!p?.device}
          >{busy || loading.playback
            ? "Обновление…"
            : demo
              ? "Demo Mode · вымышленные данные"
              : stale
                ? "Нет связи · последние данные"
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
