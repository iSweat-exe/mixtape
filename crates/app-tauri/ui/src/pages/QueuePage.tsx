import { ServiceBadge } from "../components/ServiceBadge";
import { TrackList } from "../components/TrackList";
import { Timeline } from "../layout/Timeline";
import { orderItems } from "../lib/menu";
import { useCurrentTrack, usePlayer, useServices } from "../state/services";
import { Button } from "../ui/Button";
import { Cover } from "../ui/Cover";
import { Card, EmptyState, PageHeader, Section } from "../ui/layout";

export function QueuePage() {
  const { api, t, run } = useServices();
  const queue = usePlayer((s) => s.queue);
  const current = usePlayer((s) => s.current);
  const via = usePlayer((s) => s.via);
  const track = useCurrentTrack();
  const offset = current === null ? 0 : current + 1;
  const upcoming = queue.slice(offset);
  return (
    <>
      <PageHeader title={t("queue")}>
        <Button
          icon="trash"
          disabled={upcoming.length === 0}
          onClick={() => run(() => api.player.clearUpcoming())}
        >
          {t("clearQueue")}
        </Button>
      </PageHeader>
      {!track && <EmptyState icon="queue" title={t("queueEmpty")} />}
      {track && (
        <div className="card now-card">
          <Cover url={track.artworkUrl} large />
          <div>
            <span className="eyebrow">{t("nowPlaying")}</span>
            <h3>{track.title}</h3>
            <p className="muted ell">{track.artist}</p>
            <Timeline />
          </div>
          <ServiceBadge provider={via ?? track.provider} />
        </div>
      )}
      {track && upcoming.length === 0 && (
        <Card title={t("nothingAfter")}>
          <p className="muted">{t("stopsAfter", { title: track.title })}</p>
          <div className="actions">
            <Button
              variant="primary"
              icon="shuffle"
              onClick={() => run(() => api.player.toggleShuffle())}
            >
              {t("shuffle")}
            </Button>
            <Button icon="repeat" onClick={() => run(() => api.player.cycleRepeat())}>
              {t("replayQueue")}
            </Button>
          </div>
        </Card>
      )}
      {upcoming.length > 0 && (
        <Section title={t("upNext")}>
          <TrackList
            tracks={upcoming}
            onPlay={(index) => run(() => api.player.jump(offset + index))}
            onReorder={(from, to) => run(() => api.player.move(offset + from, offset + to))}
            onRemove={(index) => run(() => api.player.remove(offset + index))}
            extra={(index) =>
              orderItems(
                t,
                index,
                upcoming.length,
                (from, to) => run(() => api.player.move(offset + from, offset + to)),
                {
                  label: t("removeFromQueue"),
                  icon: "trash",
                  run: () => run(() => api.player.remove(offset + index)),
                },
              )
            }
          />
        </Section>
      )}
    </>
  );
}
