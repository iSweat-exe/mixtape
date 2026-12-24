import { type PointerEvent, useState } from "react";

import { useDraft } from "../hooks/useDraft";
import { duration } from "../lib/format";
import { usePlayer, useServices } from "../state/services";
import { Range, THUMB } from "../ui/Range";

/** Position in the track; dragging seeks once, on release. The time under the pointer is said
 * before the click. */
/** `remaining` counts down on the right, as phones do, instead of giving the length. */
export function Timeline({ remaining = false }: { remaining?: boolean }) {
  const { api, t, run } = useServices();
  const position = usePlayer((s) => s.positionMs);
  const total = usePlayer((s) => s.durationMs);
  const draft = useDraft(position);
  const shown = Math.min(draft.value, total ?? 0);
  const [hover, setHover] = useState<number | null>(null);

  function release() {
    const target = draft.release();
    if (target !== null) run(() => api.player.seek(target));
  }

  function point(event: PointerEvent<HTMLElement>) {
    const box = event.currentTarget.getBoundingClientRect();
    const part = (event.clientX - box.left - THUMB / 2) / (box.width - THUMB);
    setHover(Math.min(1, Math.max(0, part)));
  }

  return (
    <div className="timeline">
      <span className="muted">{duration(shown)}</span>
      <span
        className="seek"
        onPointerMove={point}
        onPointerLeave={() => setHover(null)}
        onPointerUp={(event) => event.pointerType === "touch" && setHover(null)}
      >
        <Range
          max={total ?? 0}
          value={shown}
          disabled={total === null}
          aria-label={t("position")}
          aria-valuetext={duration(shown)}
          onChange={(event) => draft.change(Number(event.target.value))}
          onPointerUp={release}
          onKeyUp={release}
          bubble={
            hover === null || total === null ? null : { part: hover, text: duration(hover * total) }
          }
        />
      </span>
      <span className="muted">
        {remaining && total !== null ? `-${duration(total - shown)}` : duration(total)}
      </span>
    </div>
  );
}
