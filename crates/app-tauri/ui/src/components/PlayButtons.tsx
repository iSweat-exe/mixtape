import type { Track } from "../api/types";
import { usePlayer, useServices } from "../state/services";
import { IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";

/** "Play" and "Shuffle" for a whole list. */
export function PlayButtons({ tracks }: { tracks: Track[] }) {
  const { api, t, run } = useServices();
  const shuffling = usePlayer((s) => s.shuffle);
  const play = (shuffle: boolean) =>
    run(async () => {
      if (shuffle !== shuffling) await api.player.toggleShuffle();
      const start = shuffle ? Math.floor(Math.random() * tracks.length) : 0;
      await api.player.playList(tracks, start);
    });
  return (
    <>
      <button
        type="button"
        className="play-big"
        aria-label={t("play")}
        title={t("play")}
        disabled={!tracks.length}
        onClick={() => play(false)}
      >
        <Icon name="play" />
      </button>
      <IconButton
        icon="shuffle"
        className="round"
        label={t("shuffleAll")}
        disabled={!tracks.length}
        onClick={() => play(true)}
      />
    </>
  );
}
