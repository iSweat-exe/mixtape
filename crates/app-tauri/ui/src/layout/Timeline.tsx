import { useDraft } from "../hooks/useDraft";
import { duration } from "../lib/format";
import { usePlayer, useServices } from "../state/services";
import { Range } from "../ui/Range";

/** Position in the track; dragging seeks once, on release. */
/** `remaining` counts down on the right, as phones do, instead of giving the length. */
export function Timeline({ remaining = false }: { remaining?: boolean }) {
  const { api, t, run } = useServices();
  const position = usePlayer((s) => s.positionMs);
  const total = usePlayer((s) => s.durationMs);
  const draft = useDraft(position);
  const shown = Math.min(draft.value, total ?? 0);

  function release() {
    const target = draft.release();
    if (target !== null) run(() => api.player.seek(target));
  }

  return (
    <div className="timeline">
      <span className="muted">{duration(shown)}</span>
      <Range
        max={total ?? 0}
        value={shown}
        disabled={total === null}
        aria-label={t("position")}
        aria-valuetext={duration(shown)}
        onChange={(event) => draft.change(Number(event.target.value))}
        onPointerUp={release}
        onKeyUp={release}
      />
      <span className="muted">
        {remaining && total !== null ? `-${duration(total - shown)}` : duration(total)}
      </span>
    </div>
  );
}
