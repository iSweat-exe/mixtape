import { useState } from "react";

import type { Period, Ranked } from "../../api/types";
import { TrackList } from "../../components/TrackList";
import { useAsync } from "../../hooks/useAsync";
import { useLibrary } from "../../state/library";
import { useServices } from "../../state/services";
import { Button } from "../../ui/Button";
import { Pills } from "../../ui/choices";
import { Card, EmptyState, Loaded, Section } from "../../ui/layout";
import { useConfirm } from "../../ui/Confirm";

export function HistoryTab() {
  const { api, t, run } = useServices();
  const { received } = useLibrary();
  const confirm = useConfirm();
  const [period, setPeriod] = useState<Period>("month");
  const history = useAsync(`history:${period}`, () => api.library.history(period), {
    fresh: true,
    revision: received,
    keepPrevious: true,
  });
  return (
    <>
      <div className="toolbar">
        <Pills
          label={t("period")}
          value={period}
          onChange={setPeriod}
          options={[
            { value: "week", label: t("period_week") },
            { value: "month", label: t("period_month") },
            { value: "all", label: t("period_all") },
          ]}
        />
        <Button
          variant="ghost"
          icon="trash"
          disabled={!history.data?.recent.length}
          onClick={() => {
            run(async () => {
              if (!(await confirm(t("clearHistoryConfirm"), t("clearHistory")))) return;
              await api.library.clearHistory();
              history.reload();
            });
          }}
        >
          {t("clearHistory")}
        </Button>
      </div>
      <Loaded from={history}>
        {(data) =>
          data.recent.length === 0 ? (
            <EmptyState icon="music" title={t("noHistory")} />
          ) : (
            <>
              <div className="stats">
                <Stat value={data.listens} label={t("listens")} />
                <Stat value={data.minutes} label={t("minutes")} />
                <Stat value={data.distinctTracks} label={t("distinctTracks")} />
              </div>
              <div className="two-columns">
                <Ranking title={t("topArtists")} items={data.topArtists} />
                <Ranking title={t("topTracks")} items={data.topTracks} />
              </div>
              <Section title={t("recentlyPlayed")}>
                <TrackList tracks={data.recent.map((entry) => entry.track)} />
              </Section>
            </>
          )
        }
      </Loaded>
    </>
  );
}

function Stat({ value, label }: { value: number; label: string }) {
  return (
    <Card>
      <strong>{value}</strong>
      <span className="muted">{label}</span>
    </Card>
  );
}

function Ranking({ title, items }: { title: string; items: Ranked[] }) {
  return (
    <Card title={title}>
      <ol className="ranking">
        {items.map((item) => (
          <li key={`${item.name}:${item.detail}`}>
            <span>{item.name}</span>
            <span className="muted">{item.detail}</span>
            <small>{item.listens}</small>
          </li>
        ))}
      </ol>
    </Card>
  );
}
