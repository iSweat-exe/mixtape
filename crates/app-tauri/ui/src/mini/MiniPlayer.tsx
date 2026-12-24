import { useEffect, useState } from "react";

import type { ListenState } from "../api/types";
import { Timeline } from "../layout/Timeline";
import { Transport } from "../layout/Transport";
import { duration } from "../lib/format";
import { useCurrentTrack, usePlayer, useServices } from "../state/services";
import { Button, IconButton } from "../ui/Button";
import { Cover } from "../ui/Cover";

/** Tracks shown under the player when it is extended. */
const NEXT = 3;

/** Who else listens, without the notices the main window already gives. */
function useListeners(): string[] {
  const { api } = useServices();
  const [state, setState] = useState<ListenState>();
  useEffect(() => {
    let alive = true;
    const keep = (next: ListenState) => {
      if (alive) setState(next);
    };
    // Sharing may still be starting: the events bring the state then.
    void api.listen.state().then(keep, () => {});
    const stop = api.listen.subscribe(keep);
    return () => {
      alive = false;
      void stop.then((unsubscribe) => unsubscribe());
    };
  }, [api]);
  return state?.session?.participants.filter((p) => !p.me).map((p) => p.name) ?? [];
}

export function MiniPlayer() {
  const { api, t, run } = useServices();
  const track = useCurrentTrack();
  const queue = usePlayer((s) => s.queue);
  const current = usePlayer((s) => s.current);
  const names = useListeners();
  const [extended, setExtended] = useState(false);
  const next = current === null ? [] : queue.slice(current + 1, current + 1 + NEXT);
  const artist = track?.artist ?? "";

  return (
    <div className="mini" data-tauri-drag-region>
      <div className="mini-top" data-tauri-drag-region>
        <Cover url={track?.artworkUrl ?? null} />
        <span className="names" data-tauri-drag-region>
          <span data-tauri-drag-region>{track?.title ?? t("nothingPlaying")}</span>
          <span className="muted" data-tauri-drag-region>
            {names.length ? t("miniWith", { artist, names: names.join(", ") }) : artist}
          </span>
        </span>
        <IconButton
          icon={extended ? "up" : "down"}
          label={t(extended ? "miniCollapse" : "miniExpand")}
          onClick={() =>
            run(async () => {
              await api.mini.resize(!extended);
              setExtended(!extended);
            })
          }
        />
        <IconButton icon="close" label={t("close")} onClick={() => run(() => api.mini.toggle())} />
      </div>
      <Transport />
      <Timeline />
      {extended && (
        <>
          <h2 data-tauri-drag-region>{t("miniNext")}</h2>
          <ul>
            {next.map((coming, index) => (
              // The queue may hold the same track twice.
              <li key={`${coming.id}:${index}`} data-tauri-drag-region>
                <Cover url={coming.artworkUrl} />
                <span className="names">
                  <span>{coming.title}</span>
                  <span className="muted">{coming.artist}</span>
                </span>
                <span className="muted">{duration(coming.durationMs)}</span>
              </li>
            ))}
          </ul>
          <Button variant="ghost" onClick={() => run(() => api.mini.showMain())}>
            {t("miniOpen")}
          </Button>
        </>
      )}
    </div>
  );
}
