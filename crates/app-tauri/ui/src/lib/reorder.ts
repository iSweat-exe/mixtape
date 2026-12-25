// A row of a list dragged by its handle. The row follows the finger, the others make room, and
// the list scrolls near its ends. Only what moves is touched, once a frame: nothing is rendered
// until the row is let go.

/** From this far of an end of what is seen, the list scrolls. */
const NEAR = 70;
/** The fastest it scrolls, in pixels a frame. */
const FASTEST = 14;
/** How long a moved row stays in its new place while the application answers. */
const ANSWER_MS = 1500;

interface Drag {
  /** Puts every row back, without moving any that the new order already placed. */
  clear: () => void;
}

const drags = new WeakMap<Element, Drag>();

/** To call when the rows of `list` are in their new order, before it is painted. */
export function settle(list: Element): void {
  drags.get(list)?.clear();
}

function scrollerOf(list: Element): HTMLElement | null {
  for (let element = list.parentElement; element; element = element.parentElement) {
    if (/auto|scroll/.test(getComputedStyle(element).overflowY)) return element;
  }
  return null;
}

/** Starts from a press on the handle `grip`; `onDrop` receives the new place, if it changed. */
export function startReorder(
  grip: HTMLElement,
  press: { pointerId: number; clientY: number },
  onDrop: (from: number, to: number) => void,
): void {
  const row = grip.closest("li");
  const list = row?.parentElement;
  if (!row || !list) return;
  settle(list);
  const rows = [...list.children] as HTMLElement[];
  const from = rows.indexOf(row);
  const step = row.offsetHeight;
  if (step === 0) return;
  const scroller = scrollerOf(list);
  // What floats over the ends of the page is as high as the room kept for it.
  const style = scroller && getComputedStyle(scroller);
  const box = scroller?.getBoundingClientRect();
  const top = (box?.top ?? 0) + (parseFloat(style?.paddingTop ?? "") || 0) + NEAR;
  const bottom =
    (box?.bottom ?? window.innerHeight) - (parseFloat(style?.paddingBottom ?? "") || 0) - NEAR;
  const scrolledFrom = scroller?.scrollTop ?? 0;

  let pointer = press.clientY;
  let to = from;
  let offset = 0;
  let frame = 0;
  let answer: ReturnType<typeof setTimeout> | undefined;

  const draw = () => {
    frame = 0;
    let scrolled = scroller?.scrollTop ?? 0;
    if (scroller) {
      const over = pointer < top ? pointer - top : pointer > bottom ? pointer - bottom : 0;
      const speed = Math.max(-1, Math.min(1, over / NEAR)) * FASTEST;
      // Not beyond the list itself, which would drag the row through what follows it.
      const wanted = speed < 0 ? to > 0 : to < rows.length - 1;
      if (speed && wanted) {
        scroller.scrollTop = scrolled + speed;
        if (scroller.scrollTop !== scrolled) frame = requestAnimationFrame(draw);
        scrolled = scroller.scrollTop;
      }
    }
    const moved = pointer - press.clientY + scrolled - scrolledFrom;
    offset = Math.max(-from * step, Math.min((rows.length - 1 - from) * step, moved));
    row.style.translate = `0px ${offset}px`;
    const next = from + Math.round(offset / step);
    // Only the rows between the two places have to move.
    for (let i = Math.min(to, next); i <= Math.max(to, next); i++) {
      if (i === from) continue;
      const shift = i > from && i <= next ? -step : i < from && i >= next ? step : 0;
      (rows[i] as HTMLElement).style.translate = shift ? `0px ${shift}px` : "";
    }
    to = next;
  };
  const move = (event: PointerEvent) => {
    if (event.pointerId !== press.pointerId) return;
    pointer = event.clientY;
    frame ||= requestAnimationFrame(draw);
  };
  const stop = () => {
    cancelAnimationFrame(frame);
    grip.removeEventListener("pointermove", move);
    grip.removeEventListener("pointerup", drop);
    grip.removeEventListener("pointercancel", cancel);
  };
  const clear = () => {
    stop();
    clearTimeout(answer);
    drags.delete(list);
    // The rows are where they have to be: they must not glide there a second time.
    const before = row.getBoundingClientRect().top;
    list.dataset.settling = "";
    for (const other of rows) other.style.translate = "";
    delete row.dataset.dragged;
    delete list.dataset.dragging;
    const left = before - row.getBoundingClientRect().top;
    delete list.dataset.settling;
    if (scroller) {
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          if (!drags.has(list)) scroller.style.overflowAnchor = "";
        }),
      );
    }
    if (Math.abs(left) > 1 && document.documentElement.dataset.reduceMotion !== "true") {
      row.animate?.([{ translate: `0px ${left}px` }, { translate: "0px 0px" }], {
        duration: 160,
        easing: "ease-out",
      });
    }
  };
  const drop = (event: PointerEvent) => {
    if (event.pointerId !== press.pointerId) return;
    pointer = event.clientY;
    cancelAnimationFrame(frame);
    draw();
    stop();
    if (to === from) return clear();
    // Kept in its new place until the list says so, or for a while when it never does.
    row.style.translate = `0px ${(to - from) * step}px`;
    answer = setTimeout(clear, ANSWER_MS);
    onDrop(from, to);
  };
  const cancel = () => clear();

  grip.setPointerCapture(press.pointerId);
  row.dataset.dragged = "";
  // The page would scroll by itself to make up for the row that leaves its place above.
  if (scroller) scroller.style.overflowAnchor = "none";
  list.dataset.dragging = "";
  drags.set(list, { clear });
  grip.addEventListener("pointermove", move);
  grip.addEventListener("pointerup", drop);
  grip.addEventListener("pointercancel", cancel);
}
