import type { Item } from "./lib";

export interface QueueState {
  currently_playing?: Item | null;
  queue: Item[];
}

interface Navigation {
  read: () => Promise<QueueState | null>;
  next: () => Promise<void>;
  wait: (ms: number) => Promise<void>;
  signal: AbortSignal;
  progress: (step: number) => void;
}

const changed = "Очередь изменилась. Выберите трек ещё раз.";

// Spotify has no seek-by-queue-index endpoint. Only advance after observing
// the previous transition. Repeating an unconfirmed POST could overshoot.
export async function advanceQueue(
  current: string,
  upcoming: string[],
  index: number,
  navigation: Navigation,
) {
  const { signal, read, next, wait, progress } = navigation;
  const path = [current, ...upcoming];
  if (index < 0 || index >= upcoming.length || !current)
    throw new Error(changed);
  const agrees = (state: QueueState | null, step: number) => {
    if (!state || state.currently_playing?.uri !== path[step]) return false;
    return path
      .slice(step + 1, index + 2)
      .every((uri, i) => uri && state.queue[i]?.uri === uri);
  };
  signal.throwIfAborted();
  let state = await read();
  for (let step = 0; step <= index; step++) {
    signal.throwIfAborted();
    if (!state || !agrees(state, step)) throw new Error(changed);
    const previous = state;
    progress(step + 1);
    await next();
    for (let attempt = 0; ; attempt++) {
      signal.throwIfAborted();
      await wait(attempt === 0 ? 350 : 650);
      signal.throwIfAborted();
      state = await read();
      const differentTrack =
        state?.currently_playing?.uri !== previous.currently_playing?.uri;
      // When two copies are adjacent, only a shifted queue confirms a skip.
      const shifted =
        state &&
        (state.queue.length < previous.queue.length ||
          previous.queue.some(
            (entry, i) =>
              i > 0 &&
              entry.uri !== previous.queue[i - 1].uri &&
              state?.queue[i - 1]?.uri === entry.uri,
          ));
      if ((differentTrack || shifted) && agrees(state, step + 1)) break;
      if (!agrees(state, step)) throw new Error(changed);
      if (attempt >= 5)
        throw new Error("Spotify не подтвердил переход. Проверьте очередь.");
    }
  }
  return state!;
}
