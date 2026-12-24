import { useRef, useState } from "react";

import { useDraft } from "../hooks/useDraft";
import { usePlayer, useServices } from "../state/services";
import { IconButton } from "../ui/Button";
import { Range } from "../ui/Range";

export function Volume() {
  const { api, t, run } = useServices();
  const draft = useDraft(usePlayer((s) => s.volume));
  // What muting takes away, to give it back.
  const before = useRef(0.7);
  const [over, setOver] = useState(false);
  const volume = draft.value;
  const set = (next: number) => {
    draft.change(next);
    run(() => api.player.setVolume(next));
  };
  return (
    <div
      className="volume"
      onPointerEnter={(event) => event.pointerType !== "touch" && setOver(true)}
      onPointerLeave={() => setOver(false)}
    >
      <IconButton
        icon={volume === 0 ? "mute" : volume < 0.5 ? "volumeLow" : "volume"}
        label={t(volume === 0 ? "unmute" : "mute")}
        onClick={() => {
          if (volume > 0) before.current = volume;
          set(volume > 0 ? 0 : before.current);
          draft.release();
        }}
      />
      <Range
        max={1}
        step={0.01}
        value={volume}
        aria-label={t("volume")}
        aria-valuetext={`${Math.round(volume * 100)} %`}
        onChange={(event) => set(Number(event.target.value))}
        onPointerUp={draft.release}
        onKeyUp={draft.release}
        bubble={over ? { part: volume, text: `${Math.round(volume * 100)} %` } : null}
      />
    </div>
  );
}
