<script lang="ts">
  import { advanceQueue, type QueueState } from "./queue-navigation";
  import { themeById } from "./themes";
  import Icon from "./Icon.svelte";
  import { coverPalette } from "./accent";
  import { Notices, type Notice } from "./notifications";
  import { intent, matches, pollInterval } from "./playback-sync";
  import {
    loadSize,
    saveSize,
    limits,
    squareSize,
    type WindowMode,
  } from "./window-layout";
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
  import { demoPlayback, DemoPlayer, demoLists, demoContents } from "./demo";

  const corners = ["SouthEast", "SouthWest", "NorthEast", "NorthWest"] as const;
  let simulation = new DemoPlayer();
  let originalSettings: Settings | undefined;
  let search = "";
  let queueDraft = "";
  let lastAudible = 45;
  let volumeDraft: number | null = null;
  let authExpired = false;
  let actualEffect = "plain";
  let sampled = themeById("auto");
  $: selectedTheme = themeById(settings.theme);
  $: palette = selectedTheme.id === "auto" ? sampled : selectedTheme;
  let coverUrl: string | undefined;
  let coverEpoch = 0;
  $: {
    const url =
      selectedTheme.id === "auto" && p?.item ? art(p.item) : undefined;
    if (url !== coverUrl) {
      coverUrl = url;
      const epoch = ++coverEpoch;
      void coverPalette(url).then((colors) => {
        if (epoch === coverEpoch && alive)
          sampled = { ...themeById("auto"), ...colors };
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
  function preference(key: string) {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  }
  function remember(key: string, value: string) {
    try {
      localStorage.setItem(key, value);
    } catch {
      report("Не удалось сохранить выбор на этом устройстве", "storage");
    }
  }
  let previousMode: "expanded" | "compact" =
    preference("sway-expanded") === "false" ? "compact" : "expanded";
  let mode: WindowMode =
    preference("sway-cover") === "true" ? "cover" : previousMode;
  $: expanded = mode === "expanded";
  $: coverOnly = mode === "cover" && connected;
  let tab = "queue",
    ready = false,
    authBusy = false,
    commandCount = 0,
    saveCount = 0;
  let errors: Record<string, string> = {};
  let diagnostics: unknown[] = [];
  let showDiagnostics = false;
  let notice: Notice | null = null;
  let persistent: Record<string, string> = {};
  $: warning = Object.values(persistent).filter(Boolean).at(-1) ?? "";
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
  let windowMode: WindowMode = "expanded";
  let lastSide = limits.cover.initial.width;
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
    if (demo || !isTauri()) diagnostics = [...localHistory, ...metrics];
    if (showDiagnostics && isTauri() && !demo)
      try {
        diagnostics = [
          ...(await invoke<unknown[]>("get_diagnostics")),
          ...localHistory,
          ...metrics,
          { local_signal: await invoke("get_media_status") },
        ];
      } catch (e) {
        diagnostics = localHistory;
        report(e, "diagnostics");
      }
  }
  let sessionEpoch = 0;
  let clientDraft = "";
  function resetErrors() {
    errors = {};
    notices.dispose();
    persistent = {};
    retryAt = 0;
  }
  $: saving = saveCount > 0;
  function clearError(key: string) {
    errors = { ...errors, [key]: "" };
    notices.clear(key);
    persistent = { ...persistent, [key]: "" };
  }
  let loading: Record<string, boolean> = {};
  let received = performance.now(),
    now = received,
    lastPoll = 0,
    lastQueue = 0,
    retryAt = 0;
  let navigation: AbortController | null = null;
  let step = 0,
    steps = 0;
  let playlistProblem = "";
  async function playQueueItem(item: Item) {
    const index = items.indexOf(item);
    if (index < 0 || navigation || busy || commandCount) return;
    if (demo) {
      await command("queue_jump", { index }, item);
      return;
    }
    if (!p?.item || !p.device || p.actions?.disallows?.skipping_next) {
      report(
        "Откройте активное устройство Spotify с доступным переключением треков.",
        "jump",
      );
      return;
    }
    const controller = new AbortController();
    navigation = controller;
    steps = index + 1;
    step = 0;
    const current = p.item.uri;
    const device = p.device.id;
    const arg = device ? { device_id: device } : undefined;
    const upcoming = items.map((x) => x.uri);
    const wasPaused = !p.is_playing;
    expected = null;
    tickets.invalidate("queue");
    tickets.invalidate("playback");
    loading = { ...loading, queue: false, playback: false };
    commandCount++;
    try {
      const result = await commands.enqueue(() =>
        advanceQueue(current, upcoming, index, {
          signal: controller.signal,
          read: () => invoke<QueueState | null>("spotify", { action: "queue" }),
          next: () => invoke<void>("spotify", { action: "next", arg }),
          wait: (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
          progress: (n) => (step = n),
        }),
      );
      if (controller.signal.aborted || !alive) return;
      if (result.currently_playing && p) {
        p = { ...p, item: result.currently_playing, progress_ms: 0 };
        confirmed = p;
        received = now = performance.now();
        expected = {
          action: "queue_jump",
          arg: undefined,
          wanted: p,
          until: now + 3000,
          issued: now,
        };
      }
      items = result.queue;
      lastQueue = performance.now();
      clearError("queue");
      if (wasPaused) {
        const state = await invoke<Playback | null>("spotify", {
          action: "playback",
        });
        if (
          !controller.signal.aborted &&
          state?.item?.uri === item.uri &&
          !state.is_playing &&
          state.device?.id === device &&
          !state.actions?.disallows?.resuming
        )
          await invoke("spotify", { action: "play", arg });
      }
    } catch (e) {
      if (!controller.signal.aborted && alive) report(e, "jump");
    } finally {
      commandCount--;
      navigation = null;
      if (alive) {
        await poll();
        if (
          alive &&
          tab === "queue" &&
          expanded &&
          (controller.signal.aborted || p?.item?.uri !== item.uri)
        )
          await loadQueue();
      }
    }
  }
  let items: Item[] = [],
    contentItems: Item[] = [],
    playlists: Playlist[] = [];
  let more = false,
    contentMore = false,
    contentOffset = 0,
    selectedPlaylist = "";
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
  $: busy = !!navigation || authBusy || cooldown > 0 || authExpired;
  $: restricted = !!p?.device?.is_restricted;
  $: repeatModes = [
    "off",
    ...(!p?.actions?.disallows?.toggling_repeat_context ? ["context"] : []),
    ...(!p?.actions?.disallows?.toggling_repeat_track ? ["track"] : []),
  ];
  $: repeatNext =
    repeatModes[
      (repeatModes.indexOf(p?.repeat_state ?? "off") + 1) % repeatModes.length
    ];
  $: volume = p?.device?.volume_percent ?? 0;
  $: if (volume > 0) lastAudible = volume;
  $: shownVolume = volumeDraft ?? volume;
  $: if (!expanded || busy || restricted || !p?.device?.supports_volume)
    volumeDraft = null;
  function shortcut(e: KeyboardEvent) {
    if (e.key === "Escape" && coverOnly) {
      e.preventDefault();
      void changeMode(previousMode);
      return;
    }
    if (e.key === "Escape" && showDiagnostics) {
      showDiagnostics = false;
      return;
    }
    if (
      e.defaultPrevented ||
      e.ctrlKey ||
      e.metaKey ||
      e.altKey ||
      !connected ||
      busy ||
      showDiagnostics ||
      (e.target instanceof HTMLElement &&
        !e.target.matches(".cover-handle") &&
        e.target.closest(
          "input,select,textarea,button,dialog,[contenteditable]",
        ))
    )
      return;
    if (!p?.device || restricted) return;
    const denies = p.actions?.disallows ?? {};
    if (
      e.code === "Space" &&
      !(p.is_playing ? denies.pausing : denies.resuming)
    ) {
      e.preventDefault();
      if (!e.repeat) void command(p.is_playing ? "pause" : "play");
    } else if (
      e.shiftKey &&
      !e.repeat &&
      (e.key === "ArrowLeft" || e.key === "ArrowRight")
    ) {
      const next = e.key === "ArrowRight";
      if (!(next ? denies.skipping_next : denies.skipping_prev)) {
        e.preventDefault();
        void command(next ? "next" : "previous");
      }
    }
  }
  function report(e: unknown, key = "local") {
    const err = (e ?? {}) as {
      message?: string;
      retry_after?: number;
      kind?: string;
    };
    const message = err.message ?? String(e);
    errors = { ...errors, [key]: message };
    localHistory = [
      ...localHistory.slice(-31),
      { operation: key, message, at: new Date().toISOString() },
    ];
    if (err.retry_after) {
      notices.dismiss();
      retryAt = Math.max(retryAt, performance.now() + err.retry_after * 1000);
      now = performance.now();
      return;
    }
    if (err.kind === "auth") {
      notices.dismiss();
      authExpired = true;
      return;
    }
    if (
      key === "playlists" &&
      ["region", "playlist_access"].includes(err.kind ?? "")
    )
      return;
    if (key === "playback" && ["network", "timeout"].includes(err.kind ?? ""))
      persistent = { ...persistent, [key]: message };
    else {
      persistent = { ...persistent, [key]: "" };
      if (key !== "playback" && notices.current?.key !== key)
        notices.clear(key);
      notices.push(key, message);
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
    if (performance.now() < retryAt || authExpired || !alive || !connected)
      return;
    const epoch = sessionEpoch;
    const current = tickets.begin(key);
    loading = { ...loading, [key]: true };
    try {
      const value = await work();
      if (alive && current()) {
        if (key === "playlists") playlistProblem = "";
        commit(value);
        clearError(key);

        if (performance.now() >= retryAt) clearError("rate");
      }
    } catch (e) {
      if (alive && current()) {
        if (key === "playback") {
          stale = true;
          if (p) {
            p = { ...p, progress_ms: position };
            received = now = performance.now();
          }
        }
        if (key === "playlists")
          playlistProblem = (e as { kind?: string })?.kind ?? "";
        report(e, key);
      } else if (
        alive &&
        epoch === sessionEpoch &&
        connected &&
        !demo &&
        (e as { retry_after?: number })?.retry_after
      ) {
        report(e, "rate");
      }
    } finally {
      if (current()) loading = { ...loading, [key]: false };
    }
  }
  async function open(url: string) {
    if (isTauri()) await attempt(() => invoke("open_link", { url }));
    else if (url === "spotify:")
      window.open("https://open.spotify.com", "_blank", "noopener");
    else if (url.startsWith("https://")) window.open(url, "_blank", "noopener");
  }
  async function changeMode(next: WindowMode) {
    if (applyingSize || next === mode) return;
    const before = mode;
    mode = next;
    showDiagnostics = false;
    if (!(await resize())) {
      mode = before;
      await resize();
      return;
    }
    if (next !== "cover") {
      previousMode = next;
      remember("sway-expanded", String(next === "expanded"));
    }
    remember("sway-cover", String(next === "cover"));
    if (next === "expanded") await switchTab(tab);
  }
  async function resize() {
    if (!isTauri()) return true;
    const target = demo || settings.client_id ? mode : "expanded";
    const previous = windowMode;
    windowMode = target;
    clearTimeout(resizedTimer);
    applyingSize = true;
    try {
      const w = getCurrentWindow();
      if (w.isFocused) focused = await w.isFocused();
      visible = await w.isVisible();
      const { min, max } = limits[target];
      const minimum = () =>
        w.setMinSize(new LogicalSize(min.width, min.height));
      const maximum = () =>
        w.setMaxSize(new LogicalSize(max.width, max.height));
      // Widen the limits before crossing disjoint size ranges.
      if (
        min.width > limits[previous].max.width ||
        min.height > limits[previous].max.height
      ) {
        await maximum();
        await minimum();
      } else {
        await minimum();
        await maximum();
      }
      const size = loadSize(target);
      if (target === "cover") lastSide = size.width;
      await w.setSize(new LogicalSize(size.width, size.height));
      return true;
    } catch (e) {
      report(e, "window");
      return false;
    } finally {
      applyingSize = false;
    }
  }
  async function poll() {
    if (
      demo ||
      !connected ||
      authExpired ||
      loading.playback ||
      commandCount ||
      !visible
    )
      return;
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
            metric.action === expected.action &&
            matches(value, expected.action, expected.arg, expected.wanted)
          )
            metric.confirm_ms = performance.now() - expected.issued;
          expected = null;
        }
        const changed = p?.item?.uri !== value?.item?.uri;
        if (p?.device?.id !== value?.device?.id) volumeDraft = null;
        confirmed = value;
        p = value;
        received = now = performance.now();
        stale = false;
        if (
          changed &&
          expanded &&
          tab === "queue" &&
          lastQueue &&
          !loading.queue &&
          performance.now() - lastQueue > 1500
        )
          void loadQueue();
      },
    );
  }
  async function loadQueue() {
    if (demo) {
      items = simulation.queue;
      return;
    }
    if (navigation || !visible || performance.now() < retryAt || !connected)
      return;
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
    if (demo) {
      playlists = demoLists;
      more = false;
      return;
    }
    if (loading.playlists) return;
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
          more = !!page.next && page.items.length > 0;
        } else more = false;
      },
    );
  }
  async function loadContents(id = selectedPlaylist, append = true) {
    if (loading.contents) return;
    if (!append) {
      selectedPlaylist = id;
      contentItems = [];
      contentOffset = 0;
      contentMore = false;
      tab = "contents";
    }
    if (demo) {
      contentItems = demoContents(id);
      return;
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
            ...page.items.flatMap((x, i) => {
              const track = x.item ?? x.track;
              return track ? [{ ...track, playlistPosition: offset + i }] : [];
            }),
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
    if (demo && p) {
      try {
        p = simulation.update(
          p,
          progress(p, received, performance.now()),
          action,
          arg,
          desiredItem,
        );
        items = simulation.queue;
        received = now = performance.now();
        confirmed = structuredClone(p);
        clearError("command:" + action);
        return true;
      } catch (e) {
        report(e, "command:" + action);
        return false;
      }
    }
    const clickPosition = stale
      ? position
      : progress(p, received, performance.now());
    const deviceId = p?.device?.id;
    p = intent(p, action, arg, clickPosition);
    if (p && desiredItem)
      p = {
        ...p,
        item: structuredClone(desiredItem),
        progress_ms: 0,
        is_playing: true,
      };
    received = now = performance.now();

    void tick().then(() => (metric.ui_ms = performance.now() - issued));
    commandCount++;
    tickets.invalidate("playback");
    loading = { ...loading, playback: false };
    try {
      await commands.enqueue(async () => {
        if (!alive || !connected) throw new Error("Аккаунт отключён");
        await invoke("spotify", {
          action,
          arg: deviceId
            ? { ...((arg as object) ?? {}), device_id: deviceId }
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
          received = now = performance.now();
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
      if (
        ["enqueue", "next", "previous", "playlist_play"].includes(action) &&
        expanded &&
        tab === "queue"
      )
        void loadQueue();
      return true;
    } catch (e) {
      if (serial === actionSerial) {
        p = structuredClone(confirmed);
        received = now = performance.now();
        expected = null;
      }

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
        actualEffect =
          (await attempt(() =>
            invoke<string>("preview_effect", { effect: patch.effect }),
          )) ?? "plain";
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
  async function connect(id: string, reopenPlaylists = false) {
    if (authBusy) return;
    if (!isTauri()) {
      report("Для входа откройте приложение Sway для Windows");
      return;
    }
    authBusy = true;
    resetErrors();
    try {
      await invoke("login", { clientId: id });
      acceptSettings(await invoke("get_settings"));
      authExpired = false;
      clientDraft = "";
      resetPlayback();
      await tick();
      if (connected) {
        await resize();
        await poll();
        if (reopenPlaylists) await switchTab("playlists");
        else if (expanded && tab === "queue" && !stale && !loading.queue)
          await loadQueue();
      }
    } catch (e) {
      report(e);
    } finally {
      authBusy = false;
    }
  }
  function resetPlayback() {
    sessionEpoch++;
    tickets.reset();
    loading = {};
    stale = false;
    playlistProblem = "";
    expected = null;
    confirmed = p = null;
    lastAudible = 45;
    volumeDraft = null;
    tab = "queue";
    more = contentMore = false;
    contentOffset = lastQueue = 0;
    search = queueDraft = selectedPlaylist = "";
    items = [];
    contentItems = [];
    playlists = [];
    diagnostics = [];
    localHistory = [];
    metrics = [];
    showDiagnostics = false;
  }
  async function disconnect() {
    if (authBusy) return;
    authBusy = true;
    try {
      await commands.enqueue(async () => {
        if (!demo) await invoke("disconnect");
      });
      resetPlayback();
      if (demo && originalSettings) {
        settings = originalSettings;
        if (isTauri())
          actualEffect =
            (await attempt(() =>
              invoke<string>("preview_effect", { effect: settings.effect }),
            )) ?? "plain";
      } else settings = { ...settings, client_id: "" };
      demo = false;
      authExpired = false;
      resetErrors();
      clientDraft = "";
      await resize();
      if (settings.client_id) {
        await tick();
        await poll();
        if (expanded && !stale) await loadQueue();
      }
    } catch (e) {
      report(e);
    } finally {
      authBusy = false;
    }
  }
  async function switchTab(t: string) {
    if (t === "contents" && tab === "contents") return;
    tickets.invalidate("contents");
    loading = { ...loading, contents: false };
    tab = t;
    if (t === "queue" && !loading.queue) await loadQueue();
    if (t === "playlists" && !playlists.length && !playlistProblem)
      await loadPlaylists();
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
          const off = await attempt(() =>
            listen(event, (e) => {
              if (alive) (handler as (v: unknown) => void)(e.payload);
            }),
          );
          if (!off) continue;
          if (alive) unlisten.push(off);
          else off();
        }
        actualEffect =
          (await attempt(() => invoke<string>("get_effect_status"))) ?? "plain";
        const value = await attempt(() => invoke<Settings>("get_settings"));
        if (value && alive) {
          if (demo) originalSettings = value;
          acceptSettings(value);
        }
      }
      if (!alive) return;
      ready = true;
      await tick();
      await resize();
      await poll();
      if (
        alive &&
        visible &&
        connected &&
        expanded &&
        tab === "queue" &&
        !stale
      )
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
          w.onResized(({ payload }) => {
            clearTimeout(resizedTimer);
            if (applyingSize || !payload.width || !payload.height) return;
            const mode = windowMode;
            // A quick mode change must not discard the last drag.
            if (mode !== "cover") {
              try {
                saveSize(mode, payload.toLogical(window.devicePixelRatio));
              } catch (e) {
                report(e, "storage");
              }
              return;
            }
            resizedTimer = setTimeout(async () => {
              if (!alive || applyingSize) return;
              try {
                const size = (await w.innerSize()).toLogical(
                  await w.scaleFactor(),
                );
                if (!alive || applyingSize || mode !== windowMode) return;
                const square = squareSize(size, lastSide);
                lastSide = square.width;
                if (Math.abs(size.width - size.height) > 0.75)
                  await w.setSize(new LogicalSize(square.width, square.height));
                saveSize(mode, square);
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
              visible = true;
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
    let checking = false;
    const timer = setInterval(async () => {
      now = performance.now();
      if (
        demo &&
        p?.is_playing &&
        p.item &&
        progress(p, received, now) >= p.item.duration_ms
      )
        void command("end");
      if (
        !connected ||
        demo ||
        authBusy ||
        commandCount ||
        authExpired ||
        cooldown ||
        checking
      )
        return;
      checking = true;
      const previousVisibility = visible;
      visible = isTauri()
        ? ((await attempt(() => getCurrentWindow().isVisible())) ?? visible)
        : !document.hidden;
      checking = false;
      if (!alive || !visible || !connected || demo || authBusy) {
        notices.dismiss();
        return;
      }
      if (
        !previousVisibility ||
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
        alive &&
        connected &&
        !demo &&
        visible &&
        expanded &&
        tab === "queue" &&
        !loading.queue &&
        (!lastQueue || now - lastQueue >= 30000) &&
        !stale
      )
        await loadQueue();
    }, 500);
    return () => {
      alive = false;
      navigation?.abort();
      tickets.reset();
      clearInterval(timer);
      clearTimeout(resizedTimer);
      clearTimeout(focusTimer);
      notices.dispose();
      unlisten.forEach((off) => off());
    };
  });
</script>

<svelte:window onkeydown={shortcut} />
<main
  style={`--opacity:${settings.opacity};--accent:${palette.accent};--cover-color:rgb(${palette.accent});--surface:${palette.surface};--muted:${palette.muted}`}
  class:plain={actualEffect === "plain"}
  class:preview={!isTauri()}
  class:compact={mode === "compact" && connected}
  class:cover-only={coverOnly}
>
  {#if !coverOnly}<header data-tauri-drag-region>
      <span class="brand" data-tauri-drag-region
        ><Icon name="wave" size={18} />SWAY {#if demo}<span
            class="muted"
            data-tauri-drag-region>DEMO MODE</span
          >{/if}</span
      >
      <nav>
        <button
          aria-expanded={showDiagnostics}
          class:active={showDiagnostics}
          title="Диагностика Spotify"
          onclick={diagnosticDetails}><Icon name="info" size={15} /></button
        >
        {#if isTauri() && !demo}<button
            aria-pressed={settings.pinned}
            class:active={settings.pinned}
            title="Поверх всех окон"
            disabled={saving || authBusy}
            onclick={async () => {
              await save({ pinned: !settings.pinned });
            }}
            ><Icon
              name={settings.pinned ? "pin" : "pinOff"}
              size={16}
            /></button
          >{/if}{#if connected}<button
            disabled={applyingSize || authBusy || !!navigation}
            title="Только обложка (двойной щелчок или Esc для возврата)"
            aria-label="Только обложка"
            onclick={() => changeMode("cover")}
            ><Icon name="square" size={16} /></button
          >
          <button
            disabled={applyingSize}
            title={expanded ? "Свернуть до мини" : "Развернуть"}
            onclick={() => changeMode(expanded ? "compact" : "expanded")}
            ><Icon name={expanded ? "collapse" : "expand"} size={17} /></button
          >{/if}{#if isTauri()}<button
            title="Скрыть в трей"
            onclick={() => {
              notices.dismiss();
              if (isTauri()) void attempt(() => getCurrentWindow().hide());
            }}><Icon name="close" size={16} /></button
          >
        {/if}
      </nav>
    </header>{/if}
  <div class="notice-lane" role="status" aria-live="polite">
    {#if navigation}<span class="reconnect"
        >Переход по очереди · {step} из {steps}</span
      ><button class="link" onclick={() => navigation?.abort()}
        >Остановить</button
      >
    {:else if authBusy && connected && !authExpired}<span class="reconnect"
        >Подключение Spotify…</span
      ><button
        class="link"
        onclick={() => attempt(() => invoke("cancel_login"))}
        >Отменить вход</button
      >
    {:else if notice}<div class="toast" role="alert" title={notice.message}>
        <span
          >{notice.message}{notice.count > 1 ? ` ×${notice.count}` : ""}</span
        ><button
          aria-label="Закрыть уведомление"
          onclick={() => notices.dismiss()}
          ><Icon name="close" size={13} /></button
        >
      </div>{:else if authExpired && authBusy}
      <span class="reconnect">Ожидание входа в браузере…</span>
      <button class="link" onclick={() => attempt(() => invoke("cancel_login"))}
        >Отменить вход</button
      >
    {:else if authExpired}<span class="reconnect">Нужен повторный вход</span
      ><button
        class="link"
        disabled={authBusy}
        onclick={() => connect(settings.client_id)}>Войти снова</button
      >{:else if cooldown || warning}<small title={warning}
        >{cooldown ? `Spotify · повтор через ${cooldown} с` : warning}</small
      >{/if}
  </div>
  {#if showDiagnostics}<section class="diagnostics">
      <div class="paneltools">
        <strong>Диагностика Spotify</strong><button
          aria-label="Закрыть диагностику"
          onclick={() => (showDiagnostics = false)}
          ><Icon name="close" /></button
        >
      </div>
      <pre>{diagnostics.length
          ? JSON.stringify(diagnostics, null, 2)
          : "Пока нет событий"}</pre>
    </section>{/if}
  {#if showDiagnostics}{:else if ready && !connected}<Onboarding
      busy={authBusy}
      bind:id={clientDraft}
      {connect}
      cancel={() => attempt(() => invoke("cancel_login"))}
      demo={async () => {
        originalSettings = settings;
        simulation = new DemoPlayer();
        items = simulation.queue;
        resetErrors();
        demo = true;
        p = structuredClone(demoPlayback);
        confirmed = structuredClone(p);
        received = now = performance.now();
        await resize();
      }}
      {open}
    />{:else if connected}
    <MiniPlayer
      {p}
      {position}
      {busy}
      {command}
      {open}
      {coverOnly}
      restore={() => changeMode(previousMode)}
      drag={() => {
        if (isTauri()) void attempt(() => getCurrentWindow().startDragging());
      }}
    />
    {#if expanded}<div class="extras">
        <button
          title="Перемешать"
          aria-label="Перемешать"
          aria-pressed={!!p?.shuffle_state}
          class:active={p?.shuffle_state}
          disabled={busy ||
            !p?.device ||
            restricted ||
            p?.actions?.disallows?.toggling_shuffle}
          onclick={() => command("shuffle", { value: !p?.shuffle_state })}
          ><Icon name="shuffle" size={16} /><span>Вперемешку</span></button
        >
        <button
          disabled={busy || !p?.device || restricted || repeatModes.length < 2}
          class:active={!!p && p.repeat_state !== "off"}
          title={p?.repeat_state === "track"
            ? "Повтор трека"
            : p?.repeat_state === "context"
              ? "Повтор списка"
              : "Повтор выключен"}
          onclick={() => command("repeat", { value: repeatNext })}
        >
          {#key p?.repeat_state}<Icon
              name={p?.repeat_state === "track" ? "repeat1" : "repeat"}
              size={16}
            />{/key}
          <span
            >{p?.repeat_state === "track"
              ? "Трек"
              : p?.repeat_state === "context"
                ? "Список"
                : "Повтор"}</span
          ></button
        >
        <div class="volume">
          <button
            title={volume ? "Выключить звук" : "Включить звук"}
            disabled={busy || !p?.device?.supports_volume || restricted}
            onclick={() =>
              command("volume", { value: volume ? 0 : lastAudible })}
            ><Icon name={shownVolume ? "volume" : "mute"} size={16} /></button
          >
          <input
            aria-label="Громкость"
            title={"Громкость " + shownVolume + "%"}
            type="range"
            min="0"
            max="100"
            value={shownVolume}
            style:--progress={shownVolume + "%"}
            disabled={busy || !p?.device?.supports_volume || restricted}
            oninput={(e) => (volumeDraft = +e.currentTarget.value)}
            onpointercancel={() => (volumeDraft = null)}
            onblur={() => (volumeDraft = null)}
            onchange={(e) => {
              volumeDraft = null;
              void command("volume", { value: +e.currentTarget.value });
            }}
          />
          <span>{p?.device?.supports_volume ? shownVolume + "%" : "—"}</span>
        </div>
      </div>
      <div
        class="tabs"
        class:library={tab === "playlists" || tab === "contents"}
        class:config={tab === "settings"}
      >
        <button
          aria-pressed={tab === "queue"}
          class:active={tab === "queue"}
          onclick={() => switchTab("queue")}
          ><Icon name="queue" size={16} /> Очередь</button
        ><button
          aria-pressed={tab === "playlists" || tab === "contents"}
          class:active={tab === "playlists" || tab === "contents"}
          onclick={() => switchTab("playlists")}
          ><Icon name="playlists" size={16} /> Плейлисты</button
        ><button
          title="Настройки"
          aria-pressed={tab === "settings"}
          class:active={tab === "settings"}
          onclick={() => switchTab("settings")}
          aria-label="Настройки"><Icon name="settings" size={17} /></button
        >
      </div>
      {#key tab}<div class="content">
          {#if tab === "queue"}<QueuePanel
              {items}
              bind:uri={queueDraft}
              {demo}
              failure={errors.queue}
              blocked={restricted}
              playingUri={p?.item?.uri ?? ""}
              playNow={playQueueItem}
              skipBlocked={!demo &&
                (!p?.device ||
                  !!p.actions?.disallows?.skipping_next ||
                  commandCount > 0)}
              loading={!!loading.queue}
              {busy}
              refresh={loadQueue}
              add={async (uri) => {
                if (!(await command("enqueue", { uri })))
                  throw new Error("enqueue");
              }}
              {open}
            />{:else if tab === "playlists"}<PlaylistPanel
              items={playlists}
              bind:search
              {demo}
              blocked={restricted}
              loading={!!loading.playlists}
              failure={errors.playlists}
              problem={playlistProblem}
              reconnect={() => connect(settings.client_id, true)}
              inspect={(id) => loadContents(id, false)}
              busy={!!loading.playlists || busy}
              {more}
              load={loadPlaylists}
              play={(uri) => command("playlist_play", { uri })}
              {open}
            />{:else if tab === "contents"}<QueuePanel
              readonly
              {demo}
              playNow={(item) =>
                command(
                  "playlist_play",
                  {
                    uri: "spotify:playlist:" + selectedPlaylist,
                    position:
                      item.playlistPosition ?? contentItems.indexOf(item),
                  },
                  item,
                )}
              blocked={restricted}
              failure={errors.contents}
              title={playlists.find((x) => x.id === selectedPlaylist)?.name ??
                "Плейлист"}
              back={() => switchTab("playlists")}
              playingUri={p?.item?.uri ?? ""}
              items={contentItems}
              loading={!!loading.contents}
              {busy}
              more={contentMore}
              loadMore={() => loadContents()}
              refresh={() => loadContents(selectedPlaylist, false)}
              add={async () => {
                throw new Error("Откройте вкладку Очередь");
              }}
              {open}
            />{:else}<SettingsPanel
              value={settings}
              automatic={sampled}
              {demo}
              {actualEffect}
              {save}
              busy={saving || authBusy || !!navigation}
              {disconnect}
            />{/if}
        </div>
      {/key}
      <footer>
        <span class:online={!!p?.device && !stale} title={p?.device?.name}
          ><Icon name="device" size={14} />{demo
            ? "Деморежим без звука"
            : stale
              ? "Нет связи со Spotify"
              : restricted
                ? "Управление недоступно"
                : (p?.device?.name ??
                  (loading.playback
                    ? "Подключение…"
                    : "Нет активного устройства"))}</span
        >
        {#if loading.playback || commandCount}<span
            class="sync loading"
            aria-label="Обновление"><Icon name="refresh" size={12} /></span
          >{/if}
        <button
          class="link"
          onclick={() =>
            open(p?.item?.album?.external_urls?.spotify ?? "spotify:")}
          >{p?.item?.album?.external_urls?.spotify
            ? "Альбом ↗"
            : "Открыть Spotify ↗"}</button
        >
      </footer>{/if}
  {/if}

  {#if isTauri()}
    {#each coverOnly ? corners.slice(0, 1) : corners as corner}
      <button
        class="resize-grip"
        data-corner={corner}
        tabindex="-1"
        title="Изменить размер"
        aria-label="Изменить размер"
        onpointerdown={(e) => {
          if (e.button === 0 && isTauri()) {
            e.preventDefault();
            void attempt(() => getCurrentWindow().startResizeDragging(corner));
          }
        }}
        >{#if corner === "SouthEast"}<svg
            width="12"
            height="12"
            viewBox="0 0 12 12"
            aria-hidden="true"
            ><path
              d="M3 10L10 3M7 10L10 7"
              fill="none"
              stroke="currentColor"
            /></svg
          >{/if}</button
      >
    {/each}
  {/if}
</main>
