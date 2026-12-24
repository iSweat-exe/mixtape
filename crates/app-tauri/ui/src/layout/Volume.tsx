import { useDraft } from "../hooks/useDraft";
import { usePlayer, useServices } from "../state/services";
import { Icon } from "../ui/Icon";
import { Range } from "../ui/Range";

export function Volume() {
  const { api, t, run } = useServices();
  const draft = useDraft(usePlayer((s) => s.volume));
  return (
    <label className="volume">
      <Icon name="volume" />
      <Range
        max={1}
        step={0.01}
        value={draft.value}
        aria-label={t("volume")}
        onChange={(event) => {
          const volume = Number(event.target.value);
          draft.change(volume);
          run(() => api.player.setVolume(volume));
        }}
        onPointerUp={draft.release}
        onKeyUp={draft.release}
      />
    </label>
  );
}
