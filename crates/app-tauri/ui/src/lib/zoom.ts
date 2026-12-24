/** iOS zooms on a pinch whatever the viewport says in some cases: its gesture is refused. */
export function lockZoom() {
  for (const gesture of ["gesturestart", "gesturechange"]) {
    document.addEventListener(gesture, (event) => event.preventDefault(), { passive: false });
  }
}
