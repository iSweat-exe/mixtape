import { useEffect, useEffectEvent } from "react";

import { closeTop, useOverlays } from "../lib/overlays";
import { MOBILE } from "../lib/platform";
import { follow, glide, onSwipe } from "../lib/swipe";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { STACKED } from "./useMediaQuery";

/**
 * Back, as phones ask for it: Android's gesture or button, or a finger coming from the left edge.
 * Closes what is on top, then the player, then returns to the page before.
 */
export function useBack() {
  const { api } = useServices();
  const { back, player, showPlayer } = useNavigation();
  const overlays = useOverlays();
  // With nothing to go back to, Android does as usual: it leaves the application.
  const possible = overlays > 0 || player !== null || back !== null;

  const goBack = useEffectEvent(() => {
    if (closeTop()) return;
    if (player === null) return back?.();
    // On a phone, the lyrics and the queue are a step further than the track.
    showPlayer(player !== "now" && window.matchMedia(STACKED).matches ? "now" : null);
  });
  const canGoBack = useEffectEvent(() => possible);

  useEffect(() => {
    if (!MOBILE || !possible) return;
    let stop: (() => void) | undefined;
    let gone = false;
    void api.window.onBack(goBack).then((unsubscribe) => {
      if (gone) unsubscribe();
      else stop = unsubscribe;
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, [api, possible]);

  useEffect(() => {
    if (!MOBILE) return;
    let moved: HTMLElement | null = null;
    return onSwipe(window, {
      ways: ["right"],
      edge: true,
      reach: 80,
      allows: canGoBack,
      move: (distance) => {
        moved ??=
          document.querySelector<HTMLElement>("dialog[open], .menu:popover-open") ??
          document.querySelector<HTMLElement>(".full-player:not([data-closing])") ??
          document.querySelector<HTMLElement>("main");
        if (moved) follow(moved, distance * 0.4, 0);
      },
      end: (done) => {
        if (moved) void glide(moved);
        moved = null;
        if (done) goBack();
      },
    });
  }, []);
}
