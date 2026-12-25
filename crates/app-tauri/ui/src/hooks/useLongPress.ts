import { useEffect } from "react";

import { ANDROID, MOBILE } from "../lib/platform";
import { isSwiping } from "../lib/swipe";

const LONG_MS = 450;
const SLOP = 10;

/**
 * A long press opens the menu of what is under it. Android says it by itself, as a right click;
 * iOS says nothing. The menu opens as the finger leaves: opened under it, lifting the finger
 * would close it.
 */
export function useLongPress(): void {
  useEffect(() => {
    if (!MOBILE || ANDROID) return;
    let press: { x: number; y: number; time: number; target: Element } | null = null;
    const start = (event: TouchEvent) => {
      const touch = event.touches[0];
      const target = event.target;
      press = null;
      if (!touch || event.touches.length > 1 || !(target instanceof Element)) return;
      if (target.closest("input, textarea, select, .grip, .menu")) return;
      press = { x: touch.clientX, y: touch.clientY, time: event.timeStamp, target };
    };
    const move = (event: TouchEvent) => {
      const touch = event.touches[0];
      if (!press || !touch) return;
      if (Math.hypot(touch.clientX - press.x, touch.clientY - press.y) > SLOP) press = null;
    };
    const end = (event: TouchEvent) => {
      const held = press;
      press = null;
      if (!held || isSwiping() || event.timeStamp - held.time < LONG_MS) return;
      // The press must not also play the track.
      if (event.cancelable) event.preventDefault();
      held.target.dispatchEvent(
        new MouseEvent("contextmenu", {
          bubbles: true,
          cancelable: true,
          clientX: held.x,
          clientY: held.y,
        }),
      );
    };
    const cancel = () => void (press = null);
    window.addEventListener("touchstart", start, { passive: true });
    window.addEventListener("touchmove", move, { passive: true });
    window.addEventListener("touchend", end, { passive: false });
    window.addEventListener("touchcancel", cancel);
    return () => {
      window.removeEventListener("touchstart", start);
      window.removeEventListener("touchmove", move);
      window.removeEventListener("touchend", end);
      window.removeEventListener("touchcancel", cancel);
    };
  }, []);
}
