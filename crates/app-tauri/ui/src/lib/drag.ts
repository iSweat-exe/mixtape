// Dragging a track onto a playlist, with pointer events: the webview's own drag and drop is
// taken by the files dropped on the window.

/** Movement from which a press is a drag and no longer a click, in pixels. */
const THRESHOLD = 6;

function swallow(event: Event) {
  event.stopPropagation();
  event.preventDefault();
}

export function startDrag(
  press: { pointerType: string; button: number; clientX: number; clientY: number },
  label: string,
  onDrop: (playlist: string) => void,
): void {
  // A finger dragged over a list scrolls it.
  if (press.pointerType !== "mouse" || press.button !== 0) return;
  let ghost: HTMLElement | null = null;
  let target: HTMLElement | null = null;
  const over = (next: HTMLElement | null) => {
    target?.removeAttribute("data-over");
    next?.setAttribute("data-over", "");
    target = next;
  };
  const move = (event: PointerEvent) => {
    if (!ghost) {
      const moved = Math.hypot(event.clientX - press.clientX, event.clientY - press.clientY);
      if (moved < THRESHOLD) return;
      ghost = document.body.appendChild(document.createElement("div"));
      ghost.className = "drag-ghost";
      ghost.textContent = label;
    }
    ghost.style.transform = `translate(${event.clientX + 12}px, ${event.clientY + 12}px)`;
    const found = document.elementFromPoint(event.clientX, event.clientY);
    over(found?.closest<HTMLElement>("[data-drop-playlist]") ?? null);
  };
  const end = (event: PointerEvent) => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", end);
    window.removeEventListener("pointercancel", end);
    if (!ghost) return;
    ghost.remove();
    const playlist = event.type === "pointerup" ? target?.dataset.dropPlaylist : undefined;
    over(null);
    // The click that follows a drag must not play the track.
    window.addEventListener("click", swallow, { capture: true });
    setTimeout(() => window.removeEventListener("click", swallow, { capture: true }));
    if (playlist) onDrop(playlist);
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", end);
  window.addEventListener("pointercancel", end);
}
