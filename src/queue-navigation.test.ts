import { it, expect, vi } from "vitest";
import { advanceQueue } from "./queue-navigation";
import { demoPlayback } from "./demo";

const track = (uri: string) => ({ ...demoPlayback.item!, uri });
const state = (uri: string, ...queue: string[]) => ({
  currently_playing: track(uri),
  queue: queue.map(track),
});
function fixture() {
  return {
    next: vi.fn(async () => {}),
    read: vi.fn(async () => state("a", "b", "c")),
    wait: async () => {},
    progress: vi.fn(),
    signal: new AbortController().signal,
  };
}
it("stops before skipping a reordered queue", async () => {
  const nav = fixture();
  await expect(advanceQueue("a", ["c", "b"], 1, nav)).rejects.toThrow(
    "изменилась",
  );
  expect(nav.next).not.toHaveBeenCalled();
});
it("never repeats a skip when Spotify keeps returning stale data", async () => {
  const nav = fixture();
  await expect(advanceQueue("a", ["b", "c"], 1, nav)).rejects.toThrow(
    "не подтвердил",
  );
  expect(nav.next).toHaveBeenCalledTimes(1);
});
it("waits for the correct occurrence of a repeated track", async () => {
  const nav = fixture();
  nav.read
    .mockResolvedValueOnce(state("a", "b", "b", "c"))
    .mockResolvedValueOnce(state("b", "b", "c"))
    .mockResolvedValueOnce(state("b", "b", "c"))
    .mockResolvedValueOnce(state("b", "c"));
  const result = await advanceQueue("a", ["b", "b", "c"], 1, nav);
  expect(result.queue.map((i) => i.uri)).toEqual(["c"]);
  expect(nav.next).toHaveBeenCalledTimes(2);
});
it("never advances after cancellation", async () => {
  const nav = fixture();
  const controller = new AbortController();
  nav.signal = controller.signal;
  nav.next.mockImplementation(async () => controller.abort());
  await expect(advanceQueue("a", ["b", "c"], 1, nav)).rejects.toThrow();
  expect(nav.next).toHaveBeenCalledTimes(1);
});
