import { type RefObject, useEffect, useEffectEvent } from "react";

import { STACKED } from "../../hooks/useMediaQuery";
import { follow, glide, isScrolled, onSwipe, type Way } from "../../lib/swipe";
import { type PlayerTab, useNavigation } from "../../state/navigation";
import { useServices } from "../../state/services";

/** What goes with the finger when it changes track. */
const TRACK = ".stage, .phone-art, .phone-title, .full-art";

/** Swept down, the player closes; on the cover and the track, to the sides, the track changes. */
export function usePlayerSwipes(player: RefObject<HTMLElement | null>, tab: PlayerTab) {
  const { api, run } = useServices();
  const { showPlayer } = useNavigation();
  const stacked = () => window.matchMedia(STACKED).matches;
  const allows = useEffectEvent((way: Way, target: Element) => {
    if (way !== "down") return tab === "now" && !target.closest(".lyrics-preview");
    return player.current !== null && !isScrolled(target, player.current);
  });
  const finish = useEffectEvent((way: Way) => {
    if (way === "down") showPlayer(tab !== "now" && stacked() ? "now" : null);
    else run(() => (way === "left" ? api.player.next() : api.player.previous()));
  });
  const leaves = useEffectEvent(() => tab === "now" || !stacked());

  useEffect(() => {
    const element = player.current;
    if (!element) return;
    let pieces: HTMLElement[] = [];
    return onSwipe(element, {
      ways: ["down", "left", "right"],
      reach: 90,
      allows: (way, start) => {
        if (!allows(way, start.target)) return false;
        pieces = way === "down" ? [element] : [...element.querySelectorAll<HTMLElement>(TRACK)];
        return true;
      },
      move: (distance, way) => {
        for (const piece of pieces) {
          if (way === "down") follow(piece, 0, distance);
          else follow(piece, (way === "right" ? distance : -distance) * 0.5, 0);
        }
      },
      end: (done, way) => {
        // Closing, it goes on down from where the finger left it.
        if (!(done && way === "down" && leaves())) for (const piece of pieces) void glide(piece);
        if (done) finish(way);
      },
    });
  }, [player]);
}
