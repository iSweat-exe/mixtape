// What happened in a playlist, filtered, each change undoable by who may edit it.
import { useState } from "react";

import type { Change } from "../api/types";
import { useAsync } from "../hooks/useAsync";
import { useLibrary } from "../state/library";
import { useServices } from "../state/services";
import { Button } from "../ui/Button";
import { Pills } from "../ui/choices";
import { SettingRow } from "../ui/fields";
import { Section } from "../ui/layout";

/** How many changes show before "Show more". */
const LATEST = 5;

type Filter = "all" | "adds" | "removes" | "listens" | "members";

const KINDS: Record<Filter, (kind: Change["kind"]) => boolean> = {
  all: () => true,
  adds: (kind) => kind === "added",
  removes: (kind) => kind === "removed",
  listens: (kind) => kind === "listened",
  members: (kind) =>
    ["joined", "role", "revoked", "created", "owner", "linksRevoked"].includes(kind),
};

export function PlaylistActivity({ id, onUndone }: { id: string; onUndone: () => void }) {
  const { api, t, run, language } = useServices();
  const { revision } = useLibrary();
  const changes = useAsync(`activity:${id}`, () => api.playlists.activity(id), {
    revision,
    fresh: true,
  });
  const [filter, setFilter] = useState<Filter>("all");
  const [all, setAll] = useState(false);
  const matching = (changes.data ?? []).filter((change) => KINDS[filter](change.kind));
  // Beside the tracks: the latest ones, the rest on demand.
  const shown = all ? matching : matching.slice(0, LATEST);
  const when = new Intl.DateTimeFormat(language === "system" ? undefined : language, {
    dateStyle: "medium",
    timeStyle: "short",
  });

  const sentence = (change: Change) =>
    t(`activity_${change.kind}`, {
      count: change.tracks.length,
      position: change.position ?? 0,
      old: change.old ?? "",
      target: change.target ?? "",
      role: change.role ? t(`role_${change.role}`) : "",
      title: change.title ?? "",
      minutes: change.minutes ?? 0,
    });
  const detail = (change: Change) =>
    [
      change.mine ? t("activityYou") : change.name,
      when.format(change.at),
      change.tracks
        .slice(0, 3)
        .map((track) => track.title)
        .join(", "),
    ]
      .filter(Boolean)
      .join(" · ");

  return (
    <Section title={t("activityTitle")}>
      <Pills
        label={t("filter")}
        value={filter}
        onChange={setFilter}
        options={[
          { value: "all", label: t("all") },
          { value: "adds", label: t("activityAdds") },
          { value: "removes", label: t("activityRemoves") },
          { value: "listens", label: t("activityListens") },
          { value: "members", label: t("members") },
        ]}
      />
      {shown.length === 0 && <p className="muted">{t("activityEmpty")}</p>}
      {shown.map((change) => (
        <SettingRow key={change.id} title={sentence(change)} hint={detail(change)}>
          {change.undoable && (
            <Button
              variant="ghost"
              onClick={() =>
                run(async () => {
                  await api.playlists.undo(id, change.id);
                  changes.reload();
                  onUndone();
                })
              }
            >
              {t("undo")}
            </Button>
          )}
        </SettingRow>
      ))}
      {matching.length > shown.length && (
        <Button variant="ghost" className="more" onClick={() => setAll(true)}>
          {t("showMore")}
        </Button>
      )}
    </Section>
  );
}
