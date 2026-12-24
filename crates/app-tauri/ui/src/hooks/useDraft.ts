import { useRef, useState } from "react";

/** How long a released slider keeps its value, the time for the new state to arrive. */
const SETTLE_MS = 600;

/**
 * The value of a slider the user is moving: it wins over the actual one until shortly after
 * the release, so the thumb does not jump back and forth.
 */
export function useDraft(actual: number) {
  const [draft, setDraft] = useState<number | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  return {
    value: draft ?? actual,
    change(value: number) {
      clearTimeout(timer.current);
      setDraft(value);
    },
    /** Returns the value released, if the slider was moved. */
    release(): number | null {
      clearTimeout(timer.current);
      timer.current = setTimeout(() => setDraft(null), SETTLE_MS);
      return draft;
    },
  };
}
