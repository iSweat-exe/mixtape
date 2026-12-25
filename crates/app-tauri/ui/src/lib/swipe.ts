// Swipes that do something: closing a sheet, changing track, going back. What is swept follows
// the finger, and the innermost element that wants the swipe has it.

export type Way = "left" | "right" | "up" | "down";

export interface Start {
  x: number;
  y: number;
  target: Element;
}

export interface Swipe {
  ways: readonly Way[];
  /** Whether the swipe is wanted, asked once its way is known. */
  allows?: (way: Way, start: Start) => boolean;
  /** How far the finger is along the way, in pixels: never negative. */
  move: (distance: number, way: Way) => void;
  /** The finger left: `done` when it went far or fast enough. */
  end: (done: boolean, way: Way) => void;
  /** The distance that is far enough, in pixels. */
  reach?: number;
  /** Starts from the left edge of the screen, which the other swipes leave alone. */
  edge?: boolean;
}

/** A finger moves this much before it is known which way it goes: less than what scrolls. */
const SLOP = 6;
/** Fast enough to count however short, in pixels per millisecond, past a small distance. */
const FLICK = 0.5;
const FLICK_REACH = 24;
/** The width of the left edge, in pixels. */
const EDGE = 24;

/** The swipe that has the finger: there is one at most. */
let holder: Swipe | null = null;

export function isSwiping(): boolean {
  return holder !== null;
}

function wayOf(dx: number, dy: number): Way {
  if (Math.abs(dx) > Math.abs(dy)) return dx < 0 ? "left" : "right";
  return dy < 0 ? "up" : "down";
}

export function onSwipe(element: HTMLElement | Window, swipe: Swipe): () => void {
  let start: Start | null = null;
  let way: Way | null = null;
  let last = { distance: 0, time: 0, speed: 0 };

  const drop = (done: boolean) => {
    start = null;
    if (holder !== swipe || !way) return;
    holder = null;
    swipe.end(done, way);
    way = null;
  };
  const began = (event: TouchEvent) => {
    drop(false);
    const touch = event.touches[0];
    const target = event.target;
    // A second finger, a slider, a handle or a text: this is not a swipe.
    if (!touch || event.touches.length > 1 || !(target instanceof Element)) return;
    if (target.closest("input, textarea, select, .grip")) return;
    start = { x: touch.clientX, y: touch.clientY, target };
    last = { distance: 0, time: event.timeStamp, speed: 0 };
  };
  const track = (event: TouchEvent, touch: Touch | undefined) => {
    if (!start || !touch) return;
    const dx = touch.clientX - start.x;
    const dy = touch.clientY - start.y;
    if (holder !== swipe) {
      if (holder) return void (start = null);
      if (Math.hypot(dx, dy) < SLOP) return;
      const found = wayOf(dx, dy);
      const fromEdge = found === "right" && start.x < EDGE;
      // `cancelable`: the page already scrolls under this finger otherwise.
      const wanted =
        swipe.ways.includes(found) &&
        fromEdge === Boolean(swipe.edge) &&
        event.cancelable &&
        (swipe.allows?.(found, start) ?? true);
      if (!wanted) return void (start = null);
      holder = swipe;
      way = found;
    }
    if (event.cancelable) event.preventDefault();
    const along = { left: -dx, right: dx, up: -dy, down: dy }[way as Way];
    const distance = Math.max(0, along);
    const elapsed = event.timeStamp - last.time;
    if (elapsed > 0) {
      last = { distance, time: event.timeStamp, speed: (distance - last.distance) / elapsed };
    }
    swipe.move(distance, way as Way);
  };
  const moved = (event: TouchEvent) => {
    if (event.touches.length > 1) return drop(false);
    track(event, event.touches[0]);
  };
  const ended = (event: TouchEvent) => {
    // Lifted where it had stopped, the finger is no longer fast.
    const stopped = event.timeStamp - last.time > 80;
    const touch = event.changedTouches[0];
    if (touch && !(holder === swipe && last.distance > 0)) track(event, touch);
    if (holder !== swipe) return void (start = null);
    // Not a tap on what lies under the finger.
    if (event.cancelable) event.preventDefault();
    const { distance, speed } = last;
    const far = distance >= (swipe.reach ?? 60) && speed > -FLICK;
    drop(far || (!stopped && distance >= FLICK_REACH && speed >= FLICK));
  };
  const cancelled = () => drop(false);

  // Listened to from the start: iOS does not let a listener added under a finger hold the page.
  const target = element as HTMLElement;
  target.addEventListener("touchstart", began, { passive: true });
  target.addEventListener("touchmove", moved, { passive: false });
  target.addEventListener("touchend", ended, { passive: false });
  target.addEventListener("touchcancel", cancelled);
  return () => {
    drop(false);
    target.removeEventListener("touchstart", began);
    target.removeEventListener("touchmove", moved);
    target.removeEventListener("touchend", ended);
    target.removeEventListener("touchcancel", cancelled);
  };
}

/** Whether something under the finger is scrolled down: a finger going down scrolls it back. */
export function isScrolled(target: Element, within: Element): boolean {
  for (let element: Element | null = target; element; element = element.parentElement) {
    if (element.scrollTop > 0) return true;
    if (element === within) return false;
  }
  return false;
}

function still(): boolean {
  return document.documentElement.dataset.reduceMotion === "true";
}

/** Holds an element where the finger took it. */
export function follow(element: HTMLElement, x: number, y: number): void {
  element.style.transition = "none";
  element.style.translate = `${x}px ${y}px`;
}

/** Brings an element from where the finger left it to `to`, or back to its place. */
export async function glide(element: HTMLElement, to?: string): Promise<void> {
  const from = element.style.translate;
  if (from && !still() && typeof element.animate === "function") {
    element.style.translate = to ?? "";
    const frames = [{ translate: from }, { translate: to ?? "0px 0px" }];
    // Cancelled when the element goes away: it is where it should be all the same.
    await element
      .animate(frames, { duration: 200, easing: "cubic-bezier(0.22, 1, 0.36, 1)" })
      .finished.catch(() => undefined);
  }
  if (to === undefined) release(element);
}

export function release(element: HTMLElement): void {
  element.style.transition = "";
  element.style.translate = "";
}

/** A sheet that a finger pulls down to close. */
export function sheetSwipe(element: HTMLElement, close: () => void): () => void {
  return onSwipe(element, {
    ways: ["down"],
    reach: 90,
    allows: (_, start) =>
      window.matchMedia("(max-width: 760px)").matches && !isScrolled(start.target, element),
    move: (distance) => follow(element, 0, distance),
    end: (done) => {
      if (done) void glide(element, "0px 100%").then(close);
      else void glide(element);
    },
  });
}
