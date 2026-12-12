import { render, screen, fireEvent, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, it, expect, vi } from "vitest";
import { demoPlayback } from "./demo";
import { PhysicalSize } from "@tauri-apps/api/dpi";
const ipc = vi.hoisted(() => ({
  invoke: vi.fn(),
  resize: vi.fn(),
  minimum: vi.fn(),
  drag: vi.fn(),
  onResized: vi.fn(),
  handlers: new Map<string, (event: { payload: unknown }) => void>(),
}));
vi.mock("@tauri-apps/api/core", () => ({
  isTauri: () => true,
  invoke: ipc.invoke,
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    setMinSize: ipc.minimum,
    startResizeDragging: ipc.drag,
    onResized: ipc.onResized,
    setMaxSize: vi.fn(),
    setSize: ipc.resize,
    isVisible: async () => true,
    hide: vi.fn(),
  }),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (
    name: string,
    handler: (event: { payload: unknown }) => void,
  ) => {
    ipc.handlers.set(name, handler);
    return () => ipc.handlers.delete(name);
  },
}));
import App from "./App.svelte";
import { tick } from "svelte";
it("measures UI intent separately from delayed ACK and immediate authoritative confirmation", async () => {
  let reads = 0;
  ipc.invoke.mockImplementation(async (c, a) => {
    if (c === "get_diagnostics") return [];
    if (a?.action === "playback")
      return { ...structuredClone(demoPlayback), is_playing: ++reads === 1 };
    if (a?.action === "pause") {
      await new Promise((r) => setTimeout(r, 120));
      return null;
    }
    return standard(c, a);
  });
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  await fireEvent.click(screen.getByRole("button", { name: "Пауза" }));
  expect(screen.getByRole("button", { name: "Воспроизвести" })).toBeEnabled();
  await waitFor(() => expect(reads).toBe(2));
  await fireEvent.click(screen.getByTitle("Диагностика Spotify"));
  await waitFor(() =>
    expect(document.querySelector("pre")?.textContent).toContain("confirm_ms"),
  );
  const m = JSON.parse(document.querySelector("pre")!.textContent!)[0];
  expect(m.ui_ms).toBeLessThan(m.ack_ms);
  expect(m.ack_ms).toBeGreaterThanOrEqual(115);
  expect(m.confirm_ms - m.ack_ms).toBeLessThan(500);
  console.log("measured mock sync", JSON.stringify(m));
});
const settings = {
  client_id: "a".repeat(32),
  pinned: false,
  effect: "plain",
  opacity: 0.9,
  start_hidden: false,
  revision: 1,
};
function deferred<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}
beforeEach(() => {
  ipc.invoke.mockReset();
  ipc.resize.mockClear();
  ipc.minimum.mockClear();
  ipc.drag.mockClear();
  ipc.onResized.mockResolvedValue(() => {});
  ipc.handlers.clear();
  localStorage.clear();
});
it("restores compact native size immediately after loading account settings", async () => {
  localStorage.setItem("sway-expanded", "false");
  ipc.invoke.mockImplementation(async (c, a) => standard(c, a));
  render(App);
  await waitFor(() =>
    expect(ipc.resize).toHaveBeenCalledWith(
      expect.objectContaining({ width: 420, height: 220 }),
    ),
  );
});
it("resizes from each corner and preserves a quick drag across mode changes", async () => {
  ipc.invoke.mockImplementation(async (c, a) => standard(c, a));
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  expect(ipc.minimum).toHaveBeenLastCalledWith(
    expect.objectContaining({ width: 300, height: 340 }),
  );
  const [resized] = ipc.onResized.mock.lastCall!;
  resized({ payload: new PhysicalSize(300, 340) });
  resized({ payload: new PhysicalSize(0, 0) });
  await fireEvent.click(screen.getByTitle("Свернуть до мини"));
  await waitFor(() =>
    expect(ipc.minimum).toHaveBeenLastCalledWith(
      expect.objectContaining({ width: 280, height: 148 }),
    ),
  );
  for (const corner of ["NorthWest", "NorthEast", "SouthWest", "SouthEast"]) {
    const handle = document.querySelector(`[data-corner="${corner}"]`)!;
    await fireEvent.pointerDown(handle, { button: 0 });
    expect(ipc.drag).toHaveBeenLastCalledWith(corner);
  }
  resized({ payload: new PhysicalSize(280, 148) });
  await fireEvent.click(screen.getByTitle("Развернуть"));
  await waitFor(() =>
    expect(ipc.resize).toHaveBeenLastCalledWith(
      expect.objectContaining({ width: 300, height: 340 }),
    ),
  );
  await fireEvent.click(screen.getByTitle("Свернуть до мини"));
  await waitFor(() =>
    expect(ipc.resize).toHaveBeenLastCalledWith(
      expect.objectContaining({ width: 280, height: 148 }),
    ),
  );
});
it("shows only transport on the cover and restores the previous window with Escape", async () => {
  localStorage.setItem("sway-expanded", "false");
  ipc.invoke.mockImplementation(async (c, a) => standard(c, a));
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  await fireEvent.click(screen.getByLabelText("Только обложка"));
  await waitFor(() =>
    expect(ipc.resize).toHaveBeenLastCalledWith(
      expect.objectContaining({ width: 180, height: 180 }),
    ),
  );
  expect(localStorage.getItem("sway-cover")).toBe("true");
  expect(screen.queryByText(demoPlayback.item!.name)).toBeNull();
  expect(screen.queryByRole("slider")).toBeNull();
  for (const name of ["Предыдущий", "Пауза", "Следующий"])
    expect(screen.getByRole("button", { name })).toBeEnabled();
  await fireEvent.keyDown(window, { key: "Escape" });
  await waitFor(() =>
    expect(ipc.resize).toHaveBeenLastCalledWith(
      expect.objectContaining({ width: 420, height: 220 }),
    ),
  );
  expect(localStorage.getItem("sway-cover")).toBe("false");
  expect(screen.getByText(demoPlayback.item!.name)).toBeVisible();
});
it("keeps acknowledged pause when the first post-command GET is stale", async () => {
  let reads = 0;
  ipc.invoke.mockImplementation(async (c, a) => {
    if (a?.action === "playback")
      return { ...structuredClone(demoPlayback), is_playing: ++reads < 3 };
    return standard(c, a);
  });
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  await fireEvent.click(screen.getByRole("button", { name: "Пауза" }));
  await waitFor(() => expect(reads).toBe(2));
  expect(screen.getByRole("button", { name: "Воспроизвести" })).toBeEnabled();
  ipc.handlers.get("spotify-local-signal")!({ payload: null });
  await waitFor(() => expect(reads).toBeGreaterThanOrEqual(3), {
    timeout: 2500,
  });
  expect(screen.getByRole("button", { name: "Воспроизвести" })).toBeEnabled();
});
it("rolls back a genuine command 403 without hiding it as a JSON error", async () => {
  ipc.invoke.mockImplementation(async (c, a) => {
    if (a?.action === "pause")
      throw { kind: "forbidden", message: "Restriction violated (HTTP 403)" };
    return standard(c, a);
  });
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  await fireEvent.click(screen.getByRole("button", { name: "Пауза" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Restriction violated (HTTP 403)",
  );
  expect(screen.getByRole("button", { name: "Пауза" })).toBeEnabled();
  expect(screen.getByRole("alert")).not.toHaveTextContent("JSON");
});
it("renders intent before ACK and does not convert a follow-up GET error into command failure", async () => {
  const ack = deferred<unknown>();
  let reads = 0;
  ipc.invoke.mockImplementation(async (c, a) => {
    if (a?.action === "playback") {
      if (++reads === 1) return structuredClone(demoPlayback);
      throw { kind: "response", message: "GET schema failed" };
    }
    if (a?.action === "pause") return ack.promise;
    return standard(c, a);
  });
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  const pauseButton = screen.getByRole("button", { name: "Пауза" });
  const start = performance.now();
  await fireEvent.click(pauseButton);
  await tick();
  const ui = performance.now() - start;
  expect(screen.getByRole("button", { name: "Воспроизвести" })).toBeEnabled();
  expect(ui).toBeLessThan(500);
  ack.resolve(null);
  await waitFor(() => expect(reads).toBe(2));
  expect(screen.getByRole("button", { name: "Воспроизвести" })).toBeEnabled();
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "GET schema failed",
  );
  expect(screen.getByRole("alert")).not.toHaveTextContent("command:pause");
  console.log(
    `mock UI intent ${ui.toFixed(1)} ms; follow-up GET starts immediately on ACK`,
  );
});
it("serializes frequent Pause/Play while preserving latest intent against stale GET", async () => {
  const one = deferred<unknown>(),
    two = deferred<unknown>();
  const actions: string[] = [];
  ipc.invoke.mockImplementation(async (c, a) => {
    if (a?.action === "pause") {
      actions.push("pause");
      return one.promise;
    }
    if (a?.action === "play") {
      actions.push("play");
      return two.promise;
    }
    return standard(c, a);
  });
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  await fireEvent.click(screen.getByRole("button", { name: "Пауза" }));
  await fireEvent.click(screen.getByRole("button", { name: "Воспроизвести" }));
  expect(screen.getByRole("button", { name: "Пауза" })).toBeEnabled();
  expect(actions).toEqual(["pause"]);
  one.resolve(null);
  await waitFor(() => expect(actions).toEqual(["pause", "play"]));
  two.resolve(null);
  await tick();
  expect(screen.getByRole("button", { name: "Пауза" })).toBeEnabled();
});
it("advances in the current queue and never replaces the context with a single track", async () => {
  const entries = [
    demoPlayback.item!,
    ...["First", "Second", "Third"].map((name, i) => ({
      ...demoPlayback.item!,
      name,
      uri: "spotify:track:" + String(i + 1).repeat(22),
    })),
  ];
  let current = 0;
  const actions: string[] = [];
  ipc.invoke.mockImplementation(async (c, a) => {
    if (c === "spotify") actions.push(a.action);
    if (a?.action === "queue")
      return {
        currently_playing: entries[current],
        queue: entries.slice(current + 1),
      };
    if (a?.action === "next") {
      current++;
      return null;
    }
    if (a?.action === "playback")
      return { ...demoPlayback, item: entries[current] };
    return standard(c, a);
  });
  render(App);
  await fireEvent.click(
    await screen.findByLabelText("Воспроизвести сейчас: Second"),
  );
  await waitFor(
    () =>
      expect(document.querySelector(".metadata strong")).toHaveTextContent(
        "Second",
      ),
    { timeout: 3000 },
  );
  expect(actions.filter((a) => a === "next")).toHaveLength(2);
  expect(actions).not.toContain("play_now");
  expect(actions).not.toContain("playlist_play");
  expect(screen.getByText("Third")).toBeInTheDocument();
});
it("offers the regional help and sends a direct playlist context after region denial", async () => {
  ipc.invoke.mockImplementation(async (c, a) => {
    if (a?.action === "playlists")
      throw { kind: "region", message: "Ошибка региона (HTTP 403)" };
    return standard(c, a);
  });
  render(App);
  await fireEvent.click(await screen.findByText("Плейлисты"));
  await screen.findByText("Проверить регион");
  const input = screen.getByLabelText("Ссылка на плейлист");
  await fireEvent.input(input, {
    target: {
      value: "https://open.spotify.com/playlist/" + "b".repeat(22) + "?si=test",
    },
  });
  await fireEvent.click(screen.getByTitle("Включить плейлист по ссылке"));
  await waitFor(() =>
    expect(ipc.invoke).toHaveBeenCalledWith("spotify", {
      action: "playlist_play",
      arg: { uri: "spotify:playlist:" + "b".repeat(22) },
    }),
  );
});
it("returns failed volume changes to the confirmed value", async () => {
  ipc.invoke.mockImplementation(async (c, a) => {
    if (a?.action === "volume")
      throw { message: "Spotify отклонил запрос (HTTP 400)" };
    return standard(c, a);
  });
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  const slider = screen.getByRole("slider", { name: "Громкость" });
  await fireEvent.change(slider, { target: { value: "80" } });
  await waitFor(() => expect(slider).toHaveValue("45"));
  expect(screen.getByRole("alert")).toHaveTextContent("HTTP 400");
});
afterEach(() => {
  history.replaceState({}, "", "/");
});
function standard(command: string, args?: { action?: string }) {
  if (command === "get_settings") return settings;
  if (args?.action === "playback") return structuredClone(demoPlayback);
  if (args?.action === "playlists") return { items: [], next: null };
  return { queue: [] };
}
it("does not block playback commands behind a queue read", async () => {
  const queue = deferred<{ queue: [] }>();
  ipc.invoke.mockImplementation(async (c, a) =>
    a?.action === "queue" ? queue.promise : standard(c, a),
  );
  render(App);
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "Пауза" })).toBeEnabled(),
  );
  await fireEvent.click(screen.getByRole("button", { name: "Пауза" }));
  await waitFor(() =>
    expect(ipc.invoke).toHaveBeenCalledWith("spotify", {
      action: "pause",
      arg: undefined,
    }),
  );
  queue.resolve({ queue: [] });
});
it("uses tray revisions and keeps confirmed settings when save fails", async () => {
  ipc.invoke.mockImplementation(async (c, a) => {
    if (c === "save_settings") throw new Error("Disk full");
    return standard(c, a);
  });
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  ipc.handlers.get("settings-changed")!({
    payload: { ...settings, pinned: true, revision: 3 },
  });
  await waitFor(() =>
    expect(screen.getByTitle("Поверх всех окон")).toHaveClass("active"),
  );
  ipc.handlers.get("settings-changed")!({
    payload: { ...settings, pinned: false, revision: 2 },
  });
  await fireEvent.click(screen.getByTitle("Поверх всех окон"));
  await waitFor(() =>
    expect(screen.getByRole("alert")).toHaveTextContent("Disk full"),
  );
  expect(screen.getByTitle("Поверх всех окон")).toHaveClass("active");
  expect(ipc.invoke).toHaveBeenCalledWith("save_settings", {
    value: { pinned: false },
  });
});
const playlist = {
  id: "b".repeat(22),
  name: "List",
  uri: "spotify:playlist:" + "b".repeat(22),
  images: [],
  external_urls: { spotify: "https://open.spotify.com" },
};
it("ignores content responses after navigation", async () => {
  const contents = deferred<unknown>();
  ipc.invoke.mockImplementation(async (c, a) =>
    a?.action === "playlist_items"
      ? contents.promise
      : a?.action === "playlists"
        ? { items: [playlist], next: null }
        : standard(c, a),
  );
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  await fireEvent.click(screen.getByText("Плейлисты"));
  await screen.findByText("List");
  await fireEvent.click(screen.getByTitle("Содержимое плейлиста"));
  await fireEvent.click(screen.getByRole("button", { name: "Настройки" }));
  contents.resolve({
    items: [{ item: { ...demoPlayback.item, name: "Stale content" } }],
    next: null,
  });
  await waitFor(() => expect(screen.getByText("Под вас")).toBeInTheDocument());
  expect(screen.queryByText("Stale content")).not.toBeInTheDocument();
});
it("paginates playlist contents by raw rows including unavailable items", async () => {
  const offsets: number[] = [];
  ipc.invoke.mockImplementation(async (c, a) => {
    if (a?.action === "playlists") return { items: [playlist], next: null };
    if (a?.action === "playlist_items") {
      offsets.push(a.arg.offset);
      return a.arg.offset === 0
        ? { items: [{ item: demoPlayback.item }, { item: null }], next: "next" }
        : {
            items: [{ item: { ...demoPlayback.item, name: "Second page" } }],
            next: null,
          };
    }
    return standard(c, a);
  });
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  await fireEvent.click(screen.getByText("Плейлисты"));
  await screen.findByText("List");
  await fireEvent.click(screen.getByTitle("Содержимое плейлиста"));
  await fireEvent.click(await screen.findByText("Загрузить ещё"));
  await screen.findByText("Second page");
  expect(offsets).toEqual([0, 2]);
  await fireEvent.click(
    screen.getByLabelText("Воспроизвести сейчас: Second page"),
  );
  await waitFor(() =>
    expect(ipc.invoke).toHaveBeenCalledWith("spotify", {
      action: "playlist_play",
      arg: { uri: playlist.uri, position: 2 },
    }),
  );
  expect(screen.queryByText("Загрузить ещё")).not.toBeInTheDocument();
});
it("keeps Demo Mode isolated and pause functional", async () => {
  history.replaceState({}, "", "/?demo=1");
  ipc.invoke.mockImplementation(async (c, a) => standard(c, a));
  render(App);
  await screen.findByText("DEMO MODE");
  await fireEvent.click(screen.getByRole("button", { name: "Пауза" }));
  expect(
    screen.getByRole("button", { name: "Воспроизвести" }),
  ).toBeInTheDocument();
  await fireEvent.click(screen.getByText("Плейлисты"));
  expect(ipc.invoke.mock.calls.some(([c]) => c === "spotify")).toBe(false);
});
it("shows server cooldown and avoids additional reads", async () => {
  ipc.invoke.mockImplementation(async (c, a) => {
    if (a?.action === "playback")
      throw {
        kind: "quota",
        message: "Квота Spotify исчерпана",
        retry_after: 300,
      };
    return standard(c, a);
  });
  render(App);
  await waitFor(() =>
    expect(screen.getByRole("status")).toHaveTextContent(
      "Spotify · повтор через 300 с",
    ),
  );
  await fireEvent.click(screen.getByText("Плейлисты"));
  expect(
    ipc.invoke.mock.calls.filter(([, a]) => a?.action === "playlists"),
  ).toHaveLength(0);
});
it("rejects an old queue response after disconnect", async () => {
  const queue = deferred<unknown>();
  ipc.invoke.mockImplementation(async (c, a) =>
    a?.action === "queue" ? queue.promise : standard(c, a),
  );
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  await fireEvent.click(screen.getByRole("button", { name: "Настройки" }));
  await fireEvent.click(screen.getByText("Отключить аккаунт"));
  await screen.findByLabelText("Client ID");
  queue.resolve({ queue: [{ ...demoPlayback.item, name: "Old session" }] });
  await waitFor(() =>
    expect(screen.queryByText("Old session")).not.toBeInTheDocument(),
  );
});
it("offers cancellation while OAuth is pending", async () => {
  const login = deferred<void>();
  ipc.invoke.mockImplementation(async (c, a) => {
    if (c === "get_settings") return { ...settings, client_id: "" };
    if (c === "login") return login.promise;
    if (c === "cancel_login") {
      login.resolve();
      return;
    }
    return standard(c, a);
  });
  render(App);
  await fireEvent.input(await screen.findByLabelText("Client ID"), {
    target: { value: "a".repeat(32) },
  });
  await fireEvent.click(screen.getByText("Подключить Spotify"));
  await fireEvent.click(await screen.findByText("Отменить вход"));
  await waitFor(() => expect(ipc.invoke).toHaveBeenCalledWith("cancel_login"));
});

it("dismisses coalesced long compact toasts without removing playback controls", async () => {
  localStorage.setItem("sway-expanded", "false");
  ipc.invoke.mockImplementation(async (c, a) => {
    if (a?.action === "pause")
      throw {
        kind: "forbidden",
        message: "HTTP 403 " + "Restriction violated ".repeat(20),
      };
    return standard(c, a);
  });
  render(App);
  await screen.findByRole("button", { name: "Пауза" });
  vi.useFakeTimers();
  try {
    await fireEvent.click(screen.getByRole("button", { name: "Пауза" }));
    await tick();
    await fireEvent.click(screen.getByRole("button", { name: "Пауза" }));
    await tick();
    expect(screen.getAllByRole("alert")).toHaveLength(1);
    expect(screen.getByRole("alert")).toHaveTextContent("×2");
    expect(screen.getByRole("slider", { name: "Позиция" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Пауза" })).toBeEnabled();
    await vi.advanceTimersByTimeAsync(4501);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByRole("slider", { name: "Позиция" })).toBeInTheDocument();
  } finally {
    vi.useRealTimers();
  }
});
it("keeps a volume draft until commit even if a playback read finishes", async () => {
  let reads = 0;
  ipc.invoke.mockImplementation(async (c, a) => {
    if (a?.action === "playback") {
      const v = structuredClone(demoPlayback);
      if (++reads > 1) v.device!.volume_percent = 23;
      return v;
    }
    return standard(c, a);
  });
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  const slider = screen.getByRole("slider", { name: "Громкость" });
  await fireEvent.input(slider, { target: { value: "82" } });
  ipc.handlers.get("spotify-local-signal")!({ payload: null });
  await waitFor(() => expect(reads).toBe(2), { timeout: 2500 });
  expect(slider).toHaveValue("82");
  await fireEvent.change(slider);
  await waitFor(() =>
    expect(ipc.invoke).toHaveBeenCalledWith("spotify", {
      action: "volume",
      arg: { value: 82 },
    }),
  );
});

it("resizes on login and immediately loads the first queue", async () => {
  let loggedIn = false;
  ipc.invoke.mockImplementation(async (c, a) => {
    if (c === "get_settings" && !loggedIn)
      return { ...settings, client_id: "" };
    if (c === "login") {
      loggedIn = true;
      return;
    }
    return standard(c, a);
  });
  render(App);
  const input = await screen.findByLabelText("Client ID");
  await fireEvent.input(input, {
    target: { value: "  " + "b".repeat(32) + "  " },
  });
  await fireEvent.click(screen.getByText("Подключить Spotify"));
  await waitFor(() =>
    expect(ipc.invoke).toHaveBeenCalledWith("spotify", { action: "queue" }),
  );
  expect(ipc.resize).toHaveBeenCalledTimes(2);
  expect(ipc.invoke).toHaveBeenCalledWith("login", {
    clientId: "b".repeat(32),
  });
});

it("recovers an expired session without deleting its credential first", async () => {
  let expired = true;
  ipc.invoke.mockImplementation(async (c, a) => {
    if (a?.action === "playback" && expired)
      throw { kind: "auth", message: "Session expired" };
    if (c === "login") {
      expired = false;
      return;
    }
    return standard(c, a);
  });
  render(App);
  await fireEvent.click(await screen.findByText("Войти снова"));
  await screen.findByText(demoPlayback.item!.name);
  expect(ipc.invoke).not.toHaveBeenCalledWith("disconnect");
  expect(screen.queryByText("Войти снова")).not.toBeInTheDocument();
});

it("keeps errors for another resource after a playlist read succeeds", async () => {
  ipc.invoke.mockImplementation(async (c, a) => {
    if (a?.action === "playback") throw { kind: "network", message: "offline" };
    return standard(c, a);
  });
  render(App);
  await screen.findByText("offline");
  await fireEvent.click(screen.getByText("Плейлисты"));
  await screen.findByText("Плейлисты не найдены.");
  expect(screen.getByRole("status")).toHaveTextContent("offline");
});

it("reports repeated user errors after manual dismissal", async () => {
  ipc.invoke.mockImplementation(async (c, a) => {
    if (a?.action === "enqueue")
      throw { kind: "input", message: "Invalid URL" };
    return standard(c, a);
  });
  render(App);
  await screen.findByText(demoPlayback.item!.name);
  await fireEvent.input(screen.getByLabelText("Ссылка на трек"), {
    target: { value: "bad" },
  });
  for (let i = 0; i < 2; i++) {
    await fireEvent.click(screen.getByTitle("Добавить в конец очереди"));
    expect(await screen.findByRole("alert")).toHaveTextContent("Invalid URL");
    await fireEvent.click(screen.getByLabelText("Закрыть уведомление"));
  }
});

it("keeps playlist search and queue input across navigation in demo", async () => {
  history.replaceState({}, "", "/?demo=1");
  ipc.invoke.mockImplementation(async (c, a) => standard(c, a));
  render(App);
  await screen.findByText("Tidal Memory");
  await fireEvent.input(screen.getByLabelText("Ссылка на трек"), {
    target: { value: "link" },
  });
  await fireEvent.click(screen.getByText("Плейлисты"));
  await fireEvent.input(screen.getByLabelText("Поиск плейлистов"), {
    target: { value: "город" },
  });
  await fireEvent.click(screen.getByTitle("Содержимое плейлиста"));
  await fireEvent.click(screen.getByLabelText("Назад к плейлистам"));
  expect(screen.getByLabelText("Поиск плейлистов")).toHaveValue("город");
  await fireEvent.click(screen.getByText("Очередь"));
  const field = screen.getByLabelText("Ссылка на трек");
  expect(field).toHaveValue("link");
  await fireEvent.keyDown(field, { code: "Space" });
  expect(screen.getByLabelText("Пауза")).toBeEnabled();
  await fireEvent.keyDown(window, { code: "Space" });
  expect(screen.getByLabelText("Воспроизвести")).toBeEnabled();
  expect(ipc.invoke.mock.calls.some(([c]) => c === "spotify")).toBe(false);
});
