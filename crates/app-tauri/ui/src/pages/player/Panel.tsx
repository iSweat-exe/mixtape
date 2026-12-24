import type { Track } from "../../api/types";
import { trackKey } from "../../lib/tracks";
import type { PlayerTab } from "../../state/navigation";
import { Credits } from "./Credits";
import { LyricsPanel } from "./LyricsPanel";
import { UpNext } from "./UpNext";

export function Panel({ tab, track }: { tab: Exclude<PlayerTab, "now">; track: Track }) {
  return (
    <div className="full-panel" key={tab}>
      {tab === "lyrics" && <LyricsPanel key={trackKey(track)} track={track} />}
      {tab === "queue" && <UpNext />}
      {tab === "credits" && <Credits track={track} />}
    </div>
  );
}
