// The menus and dialogs lying over the page, the last one opened on top. Going back closes them
// first, one at a time.
import { useSyncExternalStore } from "react";

type Close = () => void;

let stack: readonly Close[] = [];
const listeners = new Set<() => void>();

function set(next: readonly Close[]) {
  stack = next;
  for (const listener of listeners) listener();
}

/** Says that something was opened. Returns what to call once it is closed. */
export function opened(close: Close): () => void {
  const entry = () => close();
  set([...stack, entry]);
  return () => {
    if (stack.includes(entry)) set(stack.filter((other) => other !== entry));
  };
}

/** Closes what is on top; false when there is nothing. */
export function closeTop(): boolean {
  const top = stack.at(-1);
  top?.();
  return top !== undefined;
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

export function useOverlays(): number {
  return useSyncExternalStore(subscribe, () => stack.length);
}
