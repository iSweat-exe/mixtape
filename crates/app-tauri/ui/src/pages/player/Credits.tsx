import type { Track } from "../../api/types";
import { duration, serviceName } from "../../lib/format";
import { useServices } from "../../state/services";
import { Cover } from "../../ui/Cover";

export function Credits({ track }: { track: Track }) {
  const { t } = useServices();
  const rows = [
    [t("creditsTitle"), track.title],
    [t("creditsArtist"), track.artist],
    [t("creditsSource"), serviceName(track.provider)],
    [t("creditsDuration"), duration(track.durationMs)],
  ];
  return (
    <div className="credits">
      <Cover url={track.artworkUrl} large />
      <dl>
        {rows.map(([label, value]) => (
          <div key={label}>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}
