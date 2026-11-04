import { render, screen, fireEvent, waitFor } from "@testing-library/svelte";
import { it, expect, vi } from "vitest";
const ipc = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({
  isTauri: () => true,
  invoke: ipc.invoke,
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    setMinSize: vi.fn(),
    setMaxSize: vi.fn(),
    setSize: vi.fn(),
    isVisible: async () => true,
    hide: vi.fn(),
  }),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));
import App from "./App.svelte";
it("shows network errors and switches tabs without inventing playback", async () => {
  ipc.invoke.mockImplementation(
    async (command: string, args?: { action?: string }) => {
      if (command === "get_settings")
        return {
          client_id: "a".repeat(32),
          pinned: false,
          effect: "plain",
          opacity: 0.9,
          start_hidden: false,
        };
      if (args?.action === "playback")
        throw { kind: "network", message: "Нет связи с Spotify" };
      if (args?.action === "playlists") return { items: [], next: null };
      return { queue: [] };
    },
  );
  render(App);
  await waitFor(() =>
    expect(screen.getByRole("status")).toHaveTextContent("Нет связи с Spotify"),
  );
  expect(screen.getByText("Тишина — тоже пауза")).toBeInTheDocument();
  await fireEvent.click(screen.getByRole("button", { name: "Плейлисты" }));
  await waitFor(() =>
    expect(screen.getByText("Плейлисты не найдены.")).toBeInTheDocument(),
  );
  await fireEvent.click(screen.getByRole("button", { name: "Настройки" }));
  expect(screen.getByText("Под вас")).toBeInTheDocument();
  await fireEvent.click(screen.getByRole("button", { name: "Очередь" }));
  await waitFor(() =>
    expect(screen.getByText(/Очередь пуста/)).toBeInTheDocument(),
  );
});
