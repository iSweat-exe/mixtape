// Shuffle, previous, play, next and repeat: in the bar and in the full screen player.
import { usePlayer, useServices } from "../state/services";
import { IconButton } from "../ui/Button";

const REPEAT = { off: "repeatOff", all: "repeatAll", one: "repeatOne" } as const;

export function Transport() {
  const { api, t, run } = useServices();
  const playing = usePlayer((s) => s.playing);
  const loading = usePlayer((s) => s.loading);
  const shuffle = usePlayer((s) => s.shuffle);
  const repeat = usePlayer((s) => s.repeat);
  const empty = usePlayer((s) => s.queue.length === 0);
  const { player } = api;
  return (
    <div className="transport">
      <IconButton
        icon="shuffle"
        className="secondary"
        label={t("shuffle")}
        active={shuffle}
        onClick={() => run(() => player.toggleShuffle())}
      />
      <IconButton
        icon="previous"
        className="previous"
        label={t("previous")}
        disabled={empty}
        onClick={() => run(() => player.previous())}
      />
      <IconButton
        icon={playing ? "pause" : "play"}
        filled={!playing}
        className="play"
        label={t(loading ? "loading" : playing ? "pause" : "play")}
        aria-busy={loading}
        disabled={empty}
        onClick={() => run(() => player.toggle())}
      />
      <IconButton
        icon="next"
        label={t("next")}
        disabled={empty}
        onClick={() => run(() => player.next())}
      />
      <IconButton
        icon="repeat"
        className="secondary"
        label={t(REPEAT[repeat])}
        active={repeat !== "off"}
        data-one={repeat === "one" || undefined}
        onClick={() => run(() => player.cycleRepeat())}
      />
    </div>
  );
}
