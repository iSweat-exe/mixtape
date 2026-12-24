import type { CSSProperties } from "react";

import type { Track } from "../../api/types";
import { ServiceBadge } from "../../components/ServiceBadge";
import { LikeButton } from "../../components/TrackList";
import { Timeline } from "../../layout/Timeline";
import { Transport } from "../../layout/Transport";
import { Volume } from "../../layout/Volume";
import { trackKey } from "../../lib/tracks";
import { PLAYER_TABS, type PlayerTab, useNavigation } from "../../state/navigation";
import { useCurrentTrack, usePlayer, useServices } from "../../state/services";
import { IconButton } from "../../ui/Button";
import { Cover } from "../../ui/Cover";
import { EmptyState } from "../../ui/layout";
import { Backdrop } from "./Backdrop";
import { LABELS } from "./labels";
import { Panel } from "./Panel";

const TABS = PLAYER_TABS.filter((tab) => tab !== "now");

export function WidePlayer({ tab }: { tab: PlayerTab }) {
  const { t } = useServices();
  const { showPlayer } = useNavigation();
  const track = useCurrentTrack();
  // The cover is always shown here: beside it, the lyrics come first.
  const shown = tab === "now" ? "lyrics" : tab;
  return (
    <>
      <Backdrop url={track?.artworkUrl ?? null} />
      <header>
        <IconButton
          icon="down"
          label={t("closePlayer")}
          autoFocus
          onClick={() => showPlayer(null)}
        />
        {/* The highlight behind the chosen tab slides from one to the other. */}
        <div
          className="segmented"
          style={{ "--count": TABS.length, "--index": TABS.indexOf(shown) } as CSSProperties}
        >
          {TABS.map((other) => (
            <button
              type="button"
              key={other}
              aria-pressed={other === shown}
              onClick={() => showPlayer(other)}
            >
              {t(LABELS[other])}
            </button>
          ))}
        </div>
      </header>
      {track ? (
        <div className="full-columns">
          <Deck track={track} />
          <Panel tab={shown} track={track} />
        </div>
      ) : (
        <EmptyState icon="music" title={t("nothingPlaying")} />
      )}
    </>
  );
}

/** The cover, the title and the controls. */
function Deck({ track }: { track: Track }) {
  const via = usePlayer((s) => s.via);
  return (
    <div className="full-left">
      <div className="full-art" key={trackKey(track)}>
        <Cover url={track.artworkUrl} large />
        <div className="full-title">
          <span className="names">
            <h1>{track.title}</h1>
            <span>{track.artist}</span>
            <ServiceBadge provider={via ?? track.provider} />
          </span>
          <LikeButton track={track} />
        </div>
      </div>
      <Timeline />
      <Transport />
      <Volume />
    </div>
  );
}
