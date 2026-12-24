import type { Track } from "../../api/types";
import { duration, serviceName } from "../../lib/format";
import { useServices } from "../../state/services";

export function Credits({ track }: { track: Track }) {
  const { t } = useServices();
  const rows = [
    [t("creditsTitle"), track.title],
    [t("creditsArtist"), track.artist],
    [t("creditsSource"), serviceName(track.provider)],
    [t("creditsDuration"), duration(track.durationMs)],
  ];
  return (
    <dl className="credits">
      {rows.map(([label, value]) => (
        <div key={label}>
          <dt>{label}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
