import { it, expect } from "vitest";
import { CommandQueue, Tickets } from "./requests";
it("retains repeated commands and continues after failure", async () => {
  const q = new CommandQueue();
  const seen: number[] = [];
  let release!: () => void;
  const wait = new Promise<void>((r) => (release = r));
  const one = q.enqueue(async () => {
    await wait;
    seen.push(1);
    throw new Error("offline");
  });
  const failed = expect(one).rejects.toThrow("offline");
  const two = q.enqueue(async () => {
    seen.push(2);
    return 2;
  });
  const three = q.enqueue(async () => {
    seen.push(3);
    return 3;
  });
  release();
  await failed;
  expect(await two).toBe(2);
  expect(await three).toBe(3);
  expect(seen).toEqual([1, 2, 3]);
});
it("rejects stale answers without invalidating independent requests", () => {
  const t = new Tickets();
  const old = t.begin("playback"),
    queue = t.begin("queue");
  const latest = t.begin("playback");
  expect(old()).toBe(false);
  expect(queue()).toBe(true);
  expect(latest()).toBe(true);
  t.invalidate("queue");
  expect(queue()).toBe(false);
  t.reset();
  expect(latest()).toBe(false);
});
