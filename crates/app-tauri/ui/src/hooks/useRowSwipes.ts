import { type RefObject, useEffect, useEffectEvent } from "react";

import { MOBILE } from "../lib/platform";
import { follow, glide, onSwipe } from "../lib/swipe";

/** How far a row goes to do something, and how much further it can be pulled. */
const REACH = 84;
const GIVE = 0.25;

interface RowAction {
  /** Shown beside the row as it moves away. */
  label: string;
  run: (index: number) => void;
}

/** Sweeps the rows of a list: to the right, or to the left for what takes them away. */
export function useRowSwipes(
  list: RefObject<HTMLUListElement | null>,
  { right, left }: { right?: RowAction; left?: RowAction },
) {
  const action = useEffectEvent((way: string) => (way === "right" ? right : left));
  useEffect(() => {
    const element = list.current;
    if (!MOBILE || !element) return;
    let row: HTMLElement | null = null;
    return onSwipe(element, {
      ways: ["left", "right"],
      reach: REACH,
      allows: (way, start) => {
        row = start.target.closest("li");
        return row !== null && action(way) !== undefined;
      },
      move: (distance, way) => {
        const wanted = action(way);
        if (!row || !wanted) return;
        const far = Math.min(distance, REACH) + Math.max(0, distance - REACH) * GIVE;
        row.dataset.swipe = way;
        row.dataset.label = wanted.label;
        row.toggleAttribute("data-ready", distance >= REACH);
        follow(row, way === "right" ? far : -far, 0);
      },
      end: (done, way) => {
        const swept = row;
        row = null;
        if (!swept) return;
        // Its place is read now: the list may change while the row goes back.
        const index = [...element.children].indexOf(swept);
        if (done) action(way)?.run(index);
        void glide(swept).then(() => {
          delete swept.dataset.swipe;
          delete swept.dataset.label;
          swept.removeAttribute("data-ready");
        });
      },
    });
  }, [list]);
}
