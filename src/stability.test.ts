import { render, screen, fireEvent, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, it, expect, vi } from "vitest";
import { demoPlayback } from "./demo";
const ipc = vi.hoisted(() => ({
  invoke: vi.fn(),
  resize: vi.fn(),
  handlers: new Map<string, (event: { payload: unknown }) => void>(),
}));
vi.mock("@tauri-apps/api/core", () => ({
  isTauri: () => true,
  invoke: ipc.invoke,
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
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
  ipc.handlers.clear();
  localStorage.clear();
});
it("restores compact native size immediately after loading account settings", async () => {
  localStorage.setItem("sway-expanded", "false");
  ipc.invoke.mockImplementation(async (c, a) => standard(c, a));
  render(App);
  await waitFor(() =>
    expect(ipc.resize).toHaveBeenCalledWith(
      expect.objectContaining({ width: 420, height: 188 }),
    ),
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
    expect(screen.getByRole("alert")).toHaveTextContent("Повтор через 300 с"),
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
  await fireEvent.click(screen.getByText("Подключить Spotify ↗"));
  await fireEvent.click(await screen.findByText("Отменить вход"));
  await waitFor(() => expect(ipc.invoke).toHaveBeenCalledWith("cancel_login"));
});
