import { render, fireEvent, screen } from "@testing-library/svelte";
import { it, expect, vi } from "vitest";
import MiniPlayer from "./MiniPlayer.svelte";
import QueuePanel from "./QueuePanel.svelte";
import Settings from "./Settings.svelte";
import PlaylistPanel from "./PlaylistPanel.svelte";
import { demoPlayback } from "./demo";
it("sends pause and committed seek, keeps drag value during polling", async () => {
  const command = vi.fn();
  const view = render(MiniPlayer, {
    p: demoPlayback,
    position: 54000,
    command,
    open: vi.fn(),
  });
  await fireEvent.click(screen.getByRole("button", { name: "Пауза" }));
  expect(command).toHaveBeenCalledWith("pause");
  const seek = screen.getByRole("slider");
  await fireEvent.input(seek, { target: { value: "90000" } });
  await view.rerender({ position: 55000 });
  expect(seek).toHaveValue("90000");
  await fireEvent.change(seek);
  expect(command).toHaveBeenCalledWith("seek", { value: 90000 });
});
it("shows empty playback and disables transport", () => {
  render(MiniPlayer, { p: null, command: vi.fn(), open: vi.fn() });
  expect(screen.getByText("Тишина — тоже пауза")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Воспроизвести" })).toBeDisabled();
});
it("honors action restrictions and long titles", () => {
  const title = "Длинное название ".repeat(30);
  render(MiniPlayer, {
    p: {
      ...demoPlayback,
      item: { ...demoPlayback.item!, name: title },
      actions: { disallows: { pausing: true, seeking: true } },
    },
    command: vi.fn(),
    open: vi.fn(),
  });
  expect(screen.getByTitle(title.trim())).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Пауза" })).toBeDisabled();
  expect(screen.getByRole("slider")).toBeDisabled();
});
it("shows honest empty queue", () => {
  render(QueuePanel, {
    items: [],
    refresh: vi.fn(),
    add: vi.fn(),
    open: vi.fn(),
  });
  expect(screen.getByText(/Очередь пуста/)).toBeInTheDocument();
});
it("filters loaded playlists", async () => {
  render(PlaylistPanel, {
    items: [
      {
        name: "Evening",
        uri: "x",
        images: [],
        external_urls: { spotify: "https://open.spotify.com" },
      },
    ],
    load: vi.fn(),
    play: vi.fn(),
    open: vi.fn(),
  });
  await fireEvent.input(screen.getByRole("textbox"), {
    target: { value: "absent" },
  });
  expect(screen.queryByText("Evening")).not.toBeInTheDocument();
  expect(screen.getByText("Плейлисты не найдены.")).toBeInTheDocument();
});
it("persists setting changes through callback", async () => {
  const save = vi.fn();
  render(Settings, {
    value: {
      client_id: "",
      effect: "plain",
      opacity: 0.8,
      pinned: false,
      start_hidden: false,
    },
    save,
    disconnect: vi.fn(),
  });
  await fireEvent.click(screen.getByLabelText("Поверх всех окон"));
  expect(save).toHaveBeenCalledTimes(1);
});

it("keeps queue Play Now available during an independent read, and disables unsupported items", async () => {
  const playNow = vi.fn();
  const item = demoPlayback.item!;
  render(QueuePanel, {
    items: [
      item,
      { ...item, name: "Unavailable", is_playable: false },
      { ...item, name: "Local", is_local: true },
    ],
    loading: true,
    playNow,
    refresh: vi.fn(),
    add: vi.fn(),
    open: vi.fn(),
  });
  const play = screen.getByRole("button", {
    name: "Воспроизвести сейчас: " + item.name,
  });
  expect(play).toBeEnabled();
  await fireEvent.click(play);
  expect(playNow).toHaveBeenCalledWith(item);
  expect(
    screen.getByRole("button", { name: "Воспроизвести сейчас: Unavailable" }),
  ).toBeDisabled();
  expect(
    screen.getByRole("button", { name: "Воспроизвести сейчас: Local" }),
  ).toBeDisabled();
});
