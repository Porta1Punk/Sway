<script lang="ts">
  import Icon from "./Icon.svelte";
  import { coverAccent } from "./accent";
  import { Notices, type Notice } from "./notifications";
  import { intent, matches, pollInterval } from "./playback-sync";
  import { loadSize, saveSize, limits } from "./window-layout";
  import { onMount, tick } from "svelte";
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
  let notice: Notice | null = null;
  let persistent = "";
  let localHistory: unknown[] = [];
  const notices = new Notices((v) => (notice = v));
  let confirmed: Playback | null = p;
  let actionSerial = 0;
  let expected: {
    action: string;
    arg: unknown;
    wanted: Playback | null;
    until: number;
    issued: number;
  } | null = null;
  let lastInteraction = 0;
  let focused = true;
  let visible = true;
  let windowMode: "compact" | "expanded" = "expanded";
  let applyingSize = false;
  let resizedTimer: ReturnType<typeof setTimeout> | undefined;
  let focusTimer: ReturnType<typeof setTimeout> | undefined;
  let metrics: {
    action: string;
    ui_ms?: number;
    ack_ms?: number;
    confirm_ms?: number;
  }[] = [];
  async function diagnosticDetails() {
    showDiagnostics = !showDiagnostics;
    if (showDiagnostics && isTauri())
      diagnostics = [
        ...(await invoke<unknown[]>("get_diagnostics")),
        ...localHistory,
        ...metrics,
        { local_signal: await invoke("get_media_status") },
      ];
  }
  $: error = Object.values(errors).filter(Boolean).join(" · ");
  $: saving = saveCount > 0;
  function clearError(key: string) {
    errors = { ...errors, [key]: "" };
    notices.clear(key);
    if (!Object.values(errors).some(Boolean)) persistent = "";
  }
  let loading: Record<string, boolean> = {};
  let received = performance.now(),
    now = received,
    lastPoll = 0,
    lastQueue = 0,
    retryAt = 0;
  function modal(node: HTMLDialogElement) {
    try {
      node.showModal();
    } catch {
      node.open = true;
    }
    node.querySelector<HTMLButtonElement>("button")?.focus();
  }
  let pendingNow: Item | null = null;
  async function playNow(item: Item) {
    if (
      item.is_local ||
      item.is_playable === false ||
      !/^spotify:track:[A-Za-z0-9]{22}$/.test(item.uri)
    ) {
      report(new Error("Неподдерживаемый трек"), "play_now");
      return;
    }
    if (localStorage.getItem("sway-play-now-explained") !== "true") {
      pendingNow = item;
      return;
    }
    await startNow(item);
  }
  async function startNow(item: Item) {
    if (demo) {
      p = { ...demoPlayback, item, is_playing: true };
      confirmed = structuredClone(p);
      received = performance.now();
      return;
    }
    if (await command("play_now", { uri: item.uri }, item)) {
      await loadQueue();
    }
  }
  let items: Item[] = [],
    contentItems: Item[] = [],
    playlists: Playlist[] = [];
  let more = false,
    contentMore = false,
    contentOffset = 0,
    selectedPlaylist = "",
    volume = 45;
  let alive = true;
  let stale = false;
  const tickets = new Tickets(),
    commands = new CommandQueue(),
    settingsQueue = new CommandQueue();
  $: connected = demo || !!settings.client_id;
  $: position = progress(
    stale && p ? { ...p, is_playing: false } : p,
    received,
    now,
  );
  $: cooldown = Math.max(0, Math.ceil((retryAt - now) / 1000));
  $: busy = authBusy || cooldown > 0;
  function report(e: unknown, key = "local") {
    const err = e as { message?: string; retry_after?: number };
    const message = `${key}: ${err.message ?? String(e)}`;
    errors = { ...errors, [key]: message };
    localHistory = [
      ...localHistory.slice(-31),
      { operation: key, message, at: new Date().toISOString() },
    ];
    if (
      ["network", "timeout", "rate", "quota"].includes(
        (e as { kind?: string }).kind ?? "",
      )
    )
      persistent = message;
    else notices.push(key, message);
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
        persistent = "";
        if (performance.now() >= retryAt) clearError("rate");
      }
    } catch (e) {
      if (alive && current()) {
        if (key === "playback") {
          stale = true;
          if (p) {
            p = { ...p, progress_ms: position };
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
    if (!isTauri()) return;
    const mode =
      expanded || !(demo || settings.client_id) ? "expanded" : "compact";
    windowMode = mode;
    applyingSize = true;
    try {
      const w = getCurrentWindow();
      if (w.isFocused) focused = await w.isFocused();
      await w.setMinSize(
        new LogicalSize(limits[mode].min.width, limits[mode].min.height),
      );
      await w.setMaxSize(
        new LogicalSize(limits[mode].max.width, limits[mode].max.height),
      );
      const size = loadSize(mode);
      await w.setSize(new LogicalSize(size.width, size.height));
    } catch (e) {
      report(e, "window");
    } finally {
      applyingSize = false;
    }
  }
  async function poll() {
    if (demo || !connected || loading.playback || commandCount) return;
    lastPoll = performance.now();
    await read(
      "playback",
      () => invoke<Playback | null>("spotify", { action: "playback" }),
      (value) => {
        if (
          expected &&
          performance.now() < expected.until &&
          !matches(value, expected.action, expected.arg, expected.wanted)
        )
          return;
        if (expected) {
          const metric = metrics.at(-1);
          if (
            metric &&
            matches(value, expected.action, expected.arg, expected.wanted)
          )
            metric.confirm_ms = performance.now() - expected.issued;
          expected = null;
        }
        confirmed = value;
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
  async function command(
    action: string,
    arg?: unknown,
    desiredItem?: Item,
  ): Promise<boolean> {
    lastInteraction = performance.now();
    const issued = performance.now();
    const serial = ++actionSerial;
    const metric: (typeof metrics)[number] = { action };
    metrics = [...metrics.slice(-15), metric];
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
      void tick().then(() => (metric.ui_ms = performance.now() - issued));
      return true;
    }
    const clickPosition = position;
    p = intent(p, action, arg, clickPosition);
    if (p && desiredItem)
      p = {
        ...p,
        item: structuredClone(desiredItem),
        progress_ms: 0,
        is_playing: true,
      };
    received = performance.now();
    if (p?.device) volume = p.device.volume_percent;
    void tick().then(() => (metric.ui_ms = performance.now() - issued));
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
        confirmed = intent(confirmed, action, arg, clickPosition);
        if (confirmed && desiredItem)
          confirmed = {
            ...confirmed,
            item: structuredClone(desiredItem),
            progress_ms: 0,
            is_playing: true,
          };
        metric.ack_ms = performance.now() - issued;
        if (serial === actionSerial) {
          p = structuredClone(confirmed);
          received = performance.now();
          expected = {
            action,
            arg,
            wanted: structuredClone(confirmed),
            until: performance.now() + 4500,
            issued,
          };
        }
      });
      clearError(`command:${action}`);
      return true;
    } catch (e) {
      if (serial === actionSerial) {
        p = structuredClone(confirmed);
        received = performance.now();
        expected = null;
      }
      if (p?.device) volume = p.device.volume_percent;
      report(e, `command:${action}`);
      return false;
    } finally {
      commandCount--;
      if (!commandCount && alive) {
        void poll();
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
      confirmed = null;
      expected = null;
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
          [
            "spotify-local-signal",
            () => {
              if (!demo && visible) {
                lastInteraction = performance.now();
                clearTimeout(focusTimer);
                focusTimer = setTimeout(
                  () => {
                    if (alive && !commandCount) void poll();
                  },
                  Math.max(120, 1000 - (performance.now() - lastPoll)),
                );
              }
            },
          ],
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
    if (isTauri()) {
      const w = getCurrentWindow();
      const keep = (promise: Promise<UnlistenFn>) =>
        void promise
          .then((off) => {
            if (alive) unlisten.push(off);
            else off();
          })
          .catch((e) => report(e, "window"));
      if (w.onResized)
        keep(
          w.onResized(() => {
            clearTimeout(resizedTimer);
            if (applyingSize) return;
            const mode = windowMode;
            resizedTimer = setTimeout(async () => {
              if (!alive || applyingSize) return;
              try {
                const size = (await w.innerSize()).toLogical(
                  await w.scaleFactor(),
                );
                if (alive && !applyingSize && mode === windowMode)
                  saveSize(mode, size);
              } catch (e) {
                if (alive) report(e, "window");
              }
            }, 200);
          }),
        );
      if (w.onFocusChanged)
        keep(
          w.onFocusChanged(({ payload }) => {
            focused = payload;
            if (payload) {
              clearTimeout(focusTimer);
              focusTimer = setTimeout(
                () => {
                  if (alive) void poll();
                },
                Math.max(180, 1000 - (performance.now() - lastPoll)),
              );
            }
          }),
        );
    }
    const timer = setInterval(async () => {
      now = performance.now();
      if (!connected || demo || authBusy || commandCount || cooldown) return;
      visible = isTauri()
        ? await getCurrentWindow().isVisible()
        : !document.hidden;
      if (!alive || !visible) {
        notices.dismiss();
        return;
      }
      if (
        now - lastPoll >=
        pollInterval(
          visible,
          focused,
          !!p?.is_playing,
          now - lastInteraction < 10000,
          !!expected,
        )
      )
        await poll();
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
      clearTimeout(resizedTimer);
      clearTimeout(focusTimer);
      notices.dispose();
      unlisten.forEach((off) => off());
    };
  });
</script>

<main
  style={`--opacity:${settings.opacity};--accent:${accent};--cover-color:rgb(${accent})`}
  class:plain={actualEffect === "plain"}
  class:compact={!expanded && connected}
>
  <header data-tauri-drag-region>
    <span class="brand" data-tauri-drag-region
      >SWAY <span class="muted" data-tauri-drag-region
        >{demo ? "DEMO MODE" : "·"}</span
      ></span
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
          notices.dismiss();
          if (isTauri()) void getCurrentWindow().hide();
        }}><Icon name="close" size={16} /></button
      >
    </nav>
  </header>
  <div class="notice-lane" role="status" aria-live="polite">
    {#if notice}<div class="toast" role="alert" title={notice.message}>
        <span
          >{notice.message}{notice.count > 1 ? ` ×${notice.count}` : ""}</span
        ><button
          aria-label="Закрыть уведомление"
          onclick={() => notices.dismiss()}
          ><Icon name="close" size={13} /></button
        >
      </div>{:else if cooldown || persistent}<small title={persistent}
        >{cooldown ? `Spotify · повтор через ${cooldown} с` : persistent}</small
      >{/if}
  </div>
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
        confirmed = structuredClone(p);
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
            playingUri={p?.item?.uri ?? ""}
            {playNow}
            loading={!!loading.queue}
            {busy}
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
          >{busy || loading.playback || commandCount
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
  {#if pendingNow}<dialog
      class="play-now-confirm"
      use:modal
      oncancel={() => (pendingNow = null)}
      aria-modal="true"
      aria-label="Воспроизвести сейчас"
    >
      <strong>Воспроизвести сейчас?</strong>
      <p>
        Spotify запустит один трек. Текущий контекст и последующая очередь могут
        измениться; их сохранение не гарантируется.
      </p>
      <div>
        <button onclick={() => (pendingNow = null)}>Отмена</button><button
          class="primary"
          onclick={async () => {
            const item = pendingNow;
            pendingNow = null;
            localStorage.setItem("sway-play-now-explained", "true");
            if (item) await startNow(item);
          }}>Воспроизвести</button
        >
      </div>
    </dialog>{/if}
  <button
    class="resize-grip"
    title="Изменить размер"
    aria-label="Изменить размер"
    onpointerdown={(e) => {
      if (e.button === 0 && isTauri()) {
        e.preventDefault();
        void getCurrentWindow().startResizeDragging("SouthEast");
      }
    }}
    ><svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"
      ><path d="M3 10L10 3M7 10L10 7" fill="none" stroke="currentColor" /></svg
    ></button
  >
</main>
