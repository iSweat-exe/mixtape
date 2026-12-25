// The elastic end of what scrolls, under a finger: past its end the content follows a little and
// springs back, and a swipe that runs into the end bounces off it. For Android only: a computer
// keeps its plain end, and iOS does this by itself.

import { isSwiping } from "./swipe";

/** The furthest the content can be pulled, in pixels. */
const REACH = 96;
/** How much of the finger's move is followed, before the pull gets harder. */
const PULL = 0.5;
/** The stiffness of the spring that brings it back (critically damped), per millisecond. */
const SPRING = 0.016;
/** The fastest a swipe can throw the content into the end, in pixels per millisecond. */
const THROW = 3;
/** A finger moves this much before it is known which way it goes. */
const SLOP = 6;

type Axis = "x" | "y";
type Band = { axis: Axis; pieces: HTMLElement[]; offset: number; speed: number; held: boolean };
type Finger = { target: Element; x: number; y: number; time: number; axis: Axis | null };
type Seen = { x: number; y: number; vx: number; vy: number; time: number };

export function installRubberBand(): () => void {
  const bands = new Map<HTMLElement, Band>();
  const seen = new WeakMap<HTMLElement, Seen>();
  let finger: Finger | null = null;
  // What the last swipe was on: a scroll the application makes by itself does not bounce.
  let swiped: { target: Element; time: number } | null = null;
  let frame = 0;
  let last = 0;

  const spring = (now: number) => {
    const elapsed = Math.min(Math.max(now - last, 0), 48);
    last = now;
    let moving = false;
    for (const [scroller, band] of bands) {
      if (band.held) continue;
      const pull = band.speed + SPRING * band.offset;
      const left = Math.exp(-SPRING * elapsed);
      band.offset = within((band.offset + pull * elapsed) * left, REACH);
      band.speed = (band.speed - SPRING * pull * elapsed) * left;
      if (Math.abs(band.offset) < 0.4 && Math.abs(band.speed) < 0.03) {
        drop(scroller, band);
      } else {
        shift(band);
        moving = true;
      }
    }
    frame = moving ? requestAnimationFrame(spring) : 0;
  };
  const run = () => {
    if (frame) return;
    last = performance.now();
    frame = requestAnimationFrame(spring);
  };

  const raise = (scroller: HTMLElement, axis: Axis): Band => {
    let band = bands.get(scroller);
    if (!band) {
      band = { axis, pieces: piecesOf(scroller), offset: 0, speed: 0, held: false };
      bands.set(scroller, band);
    }
    return band;
  };
  const drop = (scroller: HTMLElement, band: Band) => {
    for (const piece of band.pieces) {
      piece.style.translate = "";
      piece.style.transition = "";
      piece.style.willChange = "";
    }
    bands.delete(scroller);
  };

  const start = (event: TouchEvent) => {
    const touch = event.touches[0];
    const target = event.target;
    swiped = null;
    finger = null;
    // A second finger, a slider or a handle: this is not a swipe.
    if (!touch || event.touches.length > 1 || still()) return;
    if (!(target instanceof Element) || target.closest('input[type="range"], .grip')) return;
    finger = { target, x: touch.clientX, y: touch.clientY, time: event.timeStamp, axis: null };
    silence(target);
    // A content still springing back is caught where it is.
    for (const [scroller, band] of bands) {
      if (scroller.contains(target)) band.held = true;
    }
  };

  const move = (event: TouchEvent) => {
    const touch = event.touches[0];
    if (!finger || !touch) return;
    if (isSwiping()) {
      // This finger is moving something else: what was pulled goes back.
      finger = null;
      for (const band of bands.values()) band.held = false;
      if (bands.size) run();
      return;
    }
    const dx = touch.clientX - finger.x;
    const dy = touch.clientY - finger.y;
    if (!finger.axis) {
      if (Math.hypot(dx, dy) < SLOP) return;
      finger.axis = Math.abs(dx) > Math.abs(dy) ? "x" : "y";
    }
    const { axis, target } = finger;
    const step = axis === "x" ? dx : dy;
    const elapsed = Math.max(event.timeStamp - finger.time, 8);
    finger.x = touch.clientX;
    finger.y = touch.clientY;
    finger.time = event.timeStamp;
    if (!step) return;

    // Back the other way: what was pulled is given back first.
    for (const [scroller, band] of bands) {
      if (band.axis !== axis || !scroller.contains(target)) continue;
      if (band.offset && Math.sign(step) !== Math.sign(band.offset)) {
        const next = band.offset + step;
        band.offset = Math.sign(next) === Math.sign(band.offset) ? next : 0;
        band.speed = 0;
        band.held = true;
        shift(band);
        return;
      }
    }
    // A finger going down asks for what is above.
    const scroller = atItsEnd(target, axis, -step);
    if (!scroller) return;
    const band = raise(scroller, axis);
    const before = band.offset;
    const give = 1 - Math.abs(before) / REACH;
    band.offset = within(before + step * PULL * give, REACH);
    band.speed = within((band.offset - before) / elapsed, THROW);
    band.held = true;
    shift(band);
  };

  const end = (event: TouchEvent) => {
    if (event.touches.length) return;
    if (finger) swiped = { target: finger.target, time: event.timeStamp };
    for (const band of bands.values()) {
      // A finger that stopped before lifting throws nothing.
      if (!finger || event.timeStamp - finger.time > 60) band.speed = 0;
      band.held = false;
    }
    finger = null;
    if (bands.size) run();
  };

  // A swipe carries on after the finger has left: its speed is what bounces off the end.
  const scrolled = (event: Event) => {
    const scroller = event.target;
    if (!(scroller instanceof HTMLElement)) return;
    const before = seen.get(scroller);
    const now: Seen = {
      x: scroller.scrollLeft,
      y: scroller.scrollTop,
      vx: 0,
      vy: 0,
      time: event.timeStamp,
    };
    seen.set(scroller, now);
    if (!before || now.time - before.time > 100) return;
    const elapsed = Math.max(now.time - before.time, 8);
    now.vx = (now.x - before.x) / elapsed;
    now.vy = (now.y - before.y) / elapsed;
    if (finger || !swiped || now.time - swiped.time > 2500) return;
    if (!scroller.contains(swiped.target) || still()) return;
    for (const axis of ["x", "y"] as const) {
      const moved = now[axis] - before[axis];
      const at = now[axis];
      if (!moved || (moved < 0 ? at > 0.5 : at < roomOf(scroller, axis) - 1)) continue;
      // The last step is cut short by the end: the one before tells the speed better.
      const key = axis === "x" ? "vx" : "vy";
      const speed = Math.abs(before[key]) > Math.abs(now[key]) ? before[key] : now[key];
      if (Math.abs(speed) < 0.25) continue;
      raise(scroller, axis).speed = within(-speed, THROW);
      swiped = null;
      run();
      return;
    }
  };

  const passive = { capture: true, passive: true } as const;
  window.addEventListener("touchstart", start, passive);
  window.addEventListener("touchmove", move, passive);
  window.addEventListener("touchend", end, passive);
  window.addEventListener("touchcancel", end, passive);
  window.addEventListener("scroll", scrolled, passive);
  return () => {
    window.removeEventListener("touchstart", start, passive);
    window.removeEventListener("touchmove", move, passive);
    window.removeEventListener("touchend", end, passive);
    window.removeEventListener("touchcancel", end, passive);
    window.removeEventListener("scroll", scrolled, passive);
    cancelAnimationFrame(frame);
    for (const [scroller, band] of bands) drop(scroller, band);
  };
}

/** What scrolls along this axis under the finger, from the nearest outwards. */
function scrollers(target: Element, axis: Axis): HTMLElement[] {
  const found: HTMLElement[] = [];
  for (let element: Element | null = target; element; element = element.parentElement) {
    if (!(element instanceof HTMLElement)) continue;
    const style = getComputedStyle(element);
    const overflow = axis === "x" ? style.overflowX : style.overflowY;
    if ((overflow === "auto" || overflow === "scroll") && roomOf(element, axis) > 1) {
      found.push(element);
    }
    // A dialog or a menu lies over the page: what is behind it is not scrolled through it.
    if (element instanceof HTMLDialogElement || element.hasAttribute("popover")) break;
  }
  return found;
}

/**
 * What is pulled when the finger asks for `delta` and nothing under it can go further that way:
 * the nearest of what scrolls. As long as one of them can move, it does.
 */
function atItsEnd(target: Element, axis: Axis, delta: number): HTMLElement | null {
  const found = scrollers(target, axis);
  const moves = found.some((element) => {
    const at = axis === "x" ? element.scrollLeft : element.scrollTop;
    return delta < 0 ? at > 0.5 : at < roomOf(element, axis) - 1;
  });
  return moves ? null : (found[0] ?? null);
}

/**
 * Android has a stretch of its own on some versions, which would be added to this one. It is
 * turned off on the outermost scroller of each axis: further in, turning it off would also keep
 * a swipe from passing on to what is around.
 */
function silence(target: Element) {
  const x = scrollers(target, "x").at(-1);
  const y = scrollers(target, "y").at(-1);
  if (x) x.style.overscrollBehaviorX = "none";
  if (y) y.style.overscrollBehaviorY = "none";
}

function roomOf(element: HTMLElement, axis: Axis): number {
  return axis === "x"
    ? element.scrollWidth - element.clientWidth
    : element.scrollHeight - element.clientHeight;
}

/**
 * What a scroller shows and can be moved: its content, not itself, so its edges stay where they
 * are. What is pinned to an edge stays on it.
 */
function piecesOf(scroller: HTMLElement): HTMLElement[] {
  const view = scroller.getBoundingClientRect();
  const pieces: HTMLElement[] = [];
  for (const child of scroller.children) {
    if (!(child instanceof HTMLElement)) continue;
    const box = child.getBoundingClientRect();
    // Only what can be seen while pulled: a long list is not moved as a whole.
    if (box.bottom < view.top - REACH || box.top > view.bottom + REACH) continue;
    if (box.right < view.left - REACH || box.left > view.right + REACH) continue;
    const style = getComputedStyle(child);
    if (style.position === "sticky" || style.position === "fixed") continue;
    // A translation of its own would be overwritten.
    if (style.translate && style.translate !== "none") continue;
    child.style.transition = "none";
    child.style.willChange = "translate";
    pieces.push(child);
  }
  return pieces;
}

function shift({ axis, offset, pieces }: Band) {
  const translate = axis === "x" ? `${offset}px 0px` : `0px ${offset}px`;
  for (const piece of pieces) piece.style.translate = translate;
}

function within(value: number, limit: number): number {
  return Math.max(-limit, Math.min(limit, value));
}

/** Someone who asked for less motion keeps a plain end. */
function still(): boolean {
  return (
    document.documentElement.dataset.reduceMotion === "true" ||
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}
