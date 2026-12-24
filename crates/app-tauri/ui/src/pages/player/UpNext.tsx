import { duration } from "../../lib/format";
import { trackKey } from "../../lib/tracks";
import { usePlayer, useServices } from "../../state/services";
import { Cover } from "../../ui/Cover";

/** Enough to see what comes; the queue page has the rest. */
const SHOWN = 30;

export function UpNext() {
  const { api, t, run } = useServices();
  const queue = usePlayer((s) => s.queue);
  const current = usePlayer((s) => s.current);
  const first = (current ?? -1) + 1;
  const upcoming = queue.slice(first, first + SHOWN);
  const playing = current === null ? undefined : queue[current];
  return (
    <section className="up-next">
      {playing && (
        <div className="up-next-now">
          <h2>{t("nowPlaying")}</h2>
          <div>
            <Cover url={playing.artworkUrl} />
            <span className="names">
              <span>{playing.title}</span>
              <span className="muted">{playing.artist}</span>
            </span>
          </div>
        </div>
      )}
      <h2>{t("upNext")}</h2>
      {upcoming.length === 0 && <p className="muted">{t("queueEmpty")}</p>}
      <ol>
        {upcoming.map((track, index) => (
          <li key={`${trackKey(track)}:${index}`}>
            <button type="button" onClick={() => run(() => api.player.jump(first + index))}>
              <Cover url={track.artworkUrl} />
              <span className="names">
                <span>{track.title}</span>
                <span className="muted">{track.artist}</span>
              </span>
              <span className="muted time">{duration(track.durationMs)}</span>
            </button>
          </li>
        ))}
      </ol>
    </section>
  );
}
