import type { Track } from "../api/types";
import { usePlayer, useServices } from "../state/services";
import { Button } from "../ui/Button";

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
      <Button variant="primary" icon="play" disabled={!tracks.length} onClick={() => play(false)}>
        {t("play")}
      </Button>
      <Button icon="shuffle" disabled={!tracks.length} onClick={() => play(true)}>
        {t("shuffleAll")}
      </Button>
    </>
  );
}
