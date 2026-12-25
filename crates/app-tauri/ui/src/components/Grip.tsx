// The handle of a row that can be moved: dragged with a finger or a pointer, or moved with the
// arrows of a keyboard.
import type { KeyboardEvent } from "react";

import { startReorder } from "../lib/reorder";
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
  return (
    <IconButton
      icon="grip"
      className="grip"
      label={label}
      onPointerDown={(event) => startReorder(event.currentTarget, event, onMove)}
      onKeyDown={(event: KeyboardEvent) => {
        const places = { ArrowUp: -1, ArrowDown: 1 }[event.key];
        if (!places) return;
        event.preventDefault();
        const to = Math.min(count - 1, Math.max(0, index + places));
        if (to !== index) onMove(index, to);
      }}
    />
  );
}
