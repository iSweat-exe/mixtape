import type { LyricLine, Track } from "../../api/types";
import { useAsync } from "../../hooks/useAsync";
import { trackKey } from "../../lib/tracks";
import { useNavigation } from "../../state/navigation";
import { usePlayer, useServices } from "../../state/services";

const SHOWN = 4;

/** A card with the lines being sung. Nothing while there are none to show. */
export function LyricsPreview({ track }: { track: Track }) {
  const { api } = useServices();
  const found = useAsync(`lyrics:${trackKey(track)}`, () => api.catalog.lyrics(track)).data;
  return found && found.lines.length > 0 ? <Card lines={found.lines} /> : null;
}

function Card({ lines }: { lines: LyricLine[] }) {
  const { t } = useServices();
  const { showPlayer } = useNavigation();
  const active = usePlayer((s) =>
    lines.findLastIndex((line) => line.startMs !== null && line.startMs <= s.positionMs),
  );
  const first = Math.max(0, active);
  return (
    <button type="button" className="lyrics-preview" onClick={() => showPlayer("lyrics")}>
      <strong>{t("lyricsPreview")}</strong>
      {lines.slice(first, first + SHOWN).map((line, index) => (
        <span key={first + index} data-sung={first + index === active || undefined}>
          {line.text || "♪"}
        </span>
      ))}
    </button>
  );
}
