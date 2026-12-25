// A podcast: its latest episodes, then the older ones on request.
import { useState } from "react";

import type { Episodes } from "../api/types";
import { Hero } from "../components/Hero";
import { PlayButtons } from "../components/PlayButtons";
import { TrackList } from "../components/TrackList";
import { useAsync } from "../hooks/useAsync";
import { useLibrary } from "../state/library";
import { useServices } from "../state/services";
import { Button } from "../ui/Button";
import { Loaded } from "../ui/layout";

export function PodcastPage({ id }: { id: string }) {
  const { api, t, run } = useServices();
  const { podcasts, togglePodcast } = useLibrary();
  // Read again on each visit: an episode may have come out.
  const page = useAsync(`podcast:${id}`, () => api.catalog.podcast(id), { fresh: true });
  // Older episodes, as long as they follow the latest ones shown.
  const [older, setOlder] = useState<Episodes & { after: string | null }>();
  const [busy, setBusy] = useState(false);
  const followed = podcasts.some((show) => show.id === id);
  return (
    <Loaded from={page}>
      {(data) => {
        const more = older?.after === data.next ? older : undefined;
        const tracks = [...data.tracks, ...(more?.tracks ?? [])];
        const next = more ? more.next : data.next;
        const { title, author, image } = data;
        return (
          <>
            <Hero title={title} subtitle={author} image={image}>
              <PlayButtons tracks={tracks} />
              <Button
                icon={followed ? "check" : "plus"}
                aria-pressed={followed}
                onClick={() => togglePodcast({ id, title, author, image })}
              >
                {t(followed ? "followed" : "follow")}
              </Button>
            </Hero>
            <TrackList tracks={tracks} />
            {next && (
              <Button
                variant="ghost"
                className="more"
                disabled={busy}
                onClick={() => {
                  setBusy(true);
                  run(async () => {
                    try {
                      const found = await api.catalog.podcastMore(title, next);
                      setOlder({
                        after: data.next,
                        tracks: [...(more?.tracks ?? []), ...found.tracks],
                        next: found.next,
                      });
                    } finally {
                      setBusy(false);
                    }
                  });
                }}
              >
                {t(busy ? "loading" : "showMore")}
              </Button>
            )}
          </>
        );
      }}
    </Loaded>
  );
}
