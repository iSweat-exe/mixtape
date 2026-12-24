// The few things a narrow window shows differently; the rest is left to the style sheets.
import { useCallback, useSyncExternalStore } from "react";

/** A phone: the same width as in narrow.css. */
export const PHONE = "(max-width: 760px)";
/** The full screen player has no room for two columns: the same width as in player.css. */
export const STACKED = "(max-width: 860px)";

export function useMediaQuery(query: string): boolean {
  const subscribe = useCallback(
    (changed: () => void) => {
      const media = window.matchMedia(query);
      media.addEventListener("change", changed);
      return () => media.removeEventListener("change", changed);
    },
    [query],
  );
  return useSyncExternalStore(subscribe, () => window.matchMedia(query).matches);
}
