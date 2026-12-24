// The playback state lives outside React so that each component re-renders only for the
// part it reads: the position changes four times a second, the queue rarely.
import type { Api } from "../api/api";
import type { Snapshot } from "../api/types";
import { sameTracks } from "../lib/tracks";

export const IDLE: Snapshot = {
  queue: [],
  current: null,
  loading: false,
  playing: false,
  positionMs: 0,
  durationMs: null,
  volume: 1,
  shuffle: false,
  repeat: "off",
  via: null,
  error: null,
  choices: [],
};

export interface PlayerStore {
  subscribe(listener: () => void): () => void;
  get(): Snapshot;
}

export function createPlayerStore(api: Api["player"]): PlayerStore {
  let state = IDLE;
  let received = false;
  const listeners = new Set<() => void>();
  let stop: (() => void) | undefined;

  function set(next: Snapshot) {
    const queue = sameTracks(state.queue, next.queue) ? state.queue : next.queue;
    state = { ...next, queue };
    for (const listener of listeners) listener();
  }

  async function connect() {
    const unsubscribe = await api.subscribe((next) => {
      received = true;
      set(next);
    });
    if (listeners.size === 0) return unsubscribe();
    stop = unsubscribe;
    const first = await api.snapshot();
    // An event received meanwhile is more recent than this answer.
    if (!received) set(first);
  }

  return {
    get: () => state,
    subscribe(listener) {
      listeners.add(listener);
      if (listeners.size === 1) void connect();
      return () => {
        listeners.delete(listener);
        if (listeners.size === 0) {
          stop?.();
          stop = undefined;
        }
      };
    },
  };
}
