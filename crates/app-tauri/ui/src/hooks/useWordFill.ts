import { type RefObject, useEffect } from "react";

import type { LyricWord } from "../api/types";
import { useServices } from "../state/services";

/** The playback position is sent a few times a second: at most this much is guessed. */
const GUESS_MS = 1000;

/**
 * Sets `--sung`, from 0 to 1, on each word of the line, at every frame. The style is written
 * straight to the elements: React has nothing to render while a line is sung.
 */
export function useWordFill(
  line: RefObject<HTMLElement | null>,
  words: LyricWord[],
  active: boolean,
): void {
  const { player } = useServices();
  useEffect(() => {
    if (!active) return;
    let position = player.get().positionMs;
    let since = performance.now();
    let frame = 0;
    const paint = () => {
      const state = player.get();
      if (state.positionMs !== position) {
        position = state.positionMs;
        since = performance.now();
      }
      const now = position + (state.playing ? Math.min(performance.now() - since, GUESS_MS) : 0);
      words.forEach((word, index) => {
        const sung = (now - word.startMs) / Math.max(1, word.endMs - word.startMs);
        const element = line.current?.children[index] as HTMLElement | undefined;
        element?.style.setProperty("--sung", String(Math.min(1, Math.max(0, sung))));
      });
      frame = requestAnimationFrame(paint);
    };
    paint();
    return () => cancelAnimationFrame(frame);
  }, [active, line, player, words]);
}
