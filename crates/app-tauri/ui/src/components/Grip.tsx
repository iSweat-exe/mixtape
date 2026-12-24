// The handle of a row that can be moved: dragged with a finger or a pointer, or moved with the
// arrows of a keyboard.
import { type KeyboardEvent, type PointerEvent, useRef } from "react";

import { IconButton } from "../ui/Button";

export function Grip({
  index,
  count,
  label,
  onMove,
}: {
  index: number;
  /** How many rows there are. */
  count: number;
  label: string;
  onMove: (from: number, to: number) => void;
}) {
  const from = useRef<number | null>(null);

  const move = (places: number) => {
    const to = Math.min(count - 1, Math.max(0, index + places));
    if (to !== index) onMove(index, to);
  };
  /** Puts the row back in its place, and says how far it had been taken. */
  const release = (event: PointerEvent<HTMLButtonElement>): number => {
    const row = event.currentTarget.closest("li");
    const start = from.current;
    from.current = null;
    if (start === null || !row) return 0;
    row.style.translate = "";
    delete row.dataset.dragged;
    return row.offsetHeight > 0 ? Math.round((event.clientY - start) / row.offsetHeight) : 0;
  };

  return (
    <IconButton
      icon="grip"
      className="grip"
      label={label}
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId);
        from.current = event.clientY;
      }}
      onPointerMove={(event) => {
        const row = event.currentTarget.closest("li");
        if (from.current === null || !row) return;
        row.style.translate = `0 ${event.clientY - from.current}px`;
        row.dataset.dragged = "true";
      }}
      onPointerUp={(event) => move(release(event))}
      onPointerCancel={release}
      onKeyDown={(event: KeyboardEvent) => {
        const places = { ArrowUp: -1, ArrowDown: 1 }[event.key];
        if (!places) return;
        event.preventDefault();
        move(places);
      }}
    />
  );
}
