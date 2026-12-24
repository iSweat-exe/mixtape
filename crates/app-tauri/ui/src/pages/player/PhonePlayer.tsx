// The player on a phone: the cover up to the edges, the track and its controls at the bottom,
// and the lyrics under them, a finger's swipe away.
import type { Track } from "../../api/types";
import { ServiceBadge } from "../../components/ServiceBadge";
import { LikeButton } from "../../components/TrackList";
import { useTrackMenu } from "../../hooks/useTrackMenu";
import { Timeline } from "../../layout/Timeline";
import { Transport } from "../../layout/Transport";
import { trackKey } from "../../lib/tracks";
import { type PlayerTab, useNavigation } from "../../state/navigation";
import { useCurrentTrack, usePlayer, useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { IconButton } from "../../ui/Button";
import { Cover } from "../../ui/Cover";
import { EmptyState } from "../../ui/layout";
import { Marquee } from "../../ui/Marquee";
import { Menu } from "../../ui/Menu";
import { Backdrop } from "./Backdrop";
import { LABELS } from "./labels";
import { LyricsPreview } from "./LyricsPreview";
import { Panel } from "./Panel";

export function PhonePlayer({ tab }: { tab: PlayerTab }) {
  const { t } = useServices();
  const { showPlayer } = useNavigation();
  const track = useCurrentTrack();
  const visualizer = useSettings().settings.appearance.background === "visualizer";
  const now = tab === "now";
  return (
    <>
      <Backdrop url={track?.artworkUrl ?? null} />
      {now && !visualizer && track?.artworkUrl && (
        <Stage key={trackKey(track)} url={track.artworkUrl} />
      )}
      <header>
        {/* From the lyrics or the queue, back to the track; from the track, out. */}
        <IconButton
          icon={now ? "down" : "back"}
          label={t(now ? "closePlayer" : "back")}
          autoFocus
          onClick={() => showPlayer(now ? null : "now")}
        />
        <h2>{t(LABELS[tab])}</h2>
        {track ? <Actions track={track} /> : <span />}
      </header>
      {!track && <EmptyState icon="music" title={t("nothingPlaying")} />}
      {track && tab === "now" && (
        <div className="phone-scroll">
          <Deck track={track} visualizer={visualizer} />
          <LyricsPreview key={trackKey(track)} track={track} />
        </div>
      )}
      {track && tab !== "now" && (
        <>
          <div className="full-columns">
            <Panel tab={tab} track={track} />
          </div>
          <div className="phone-controls">
            <Timeline remaining />
            <Transport />
          </div>
        </>
      )}
    </>
  );
}

/** The cover behind everything, fading into the controls. */
function Stage({ url }: { url: string }) {
  return (
    <div className="stage" aria-hidden="true">
      <Cover url={url} large />
    </div>
  );
}

function Actions({ track }: { track: Track }) {
  const { t } = useServices();
  const { heading, items } = useTrackMenu(track, {});
  return <Menu label={t("moreActions")} heading={heading} items={items} />;
}

function Deck({ track, visualizer }: { track: Track; visualizer: boolean }) {
  const { t } = useServices();
  const { showPlayer } = useNavigation();
  const via = usePlayer((s) => s.via);
  return (
    <div className="phone-deck">
      {/* Without the cover behind, it is shown in the middle. */}
      {(visualizer || !track.artworkUrl) && (
        <div className="phone-art">
          <Cover url={track.artworkUrl} large />
        </div>
      )}
      <div className="phone-title" key={trackKey(track)}>
        <Cover url={track.artworkUrl} />
        <span className="names">
          <Marquee>
            <h1>{track.title}</h1>
          </Marquee>
          <span>{track.artist}</span>
          <ServiceBadge provider={via ?? track.provider} />
        </span>
        <LikeButton track={track} />
      </div>
      <Timeline remaining />
      <Transport />
      <div className="phone-more">
        <IconButton icon="lyrics" label={t("lyrics")} onClick={() => showPlayer("lyrics")} />
        <IconButton icon="info" label={t("credits")} onClick={() => showPlayer("credits")} />
        <IconButton icon="queue" label={t("queue")} onClick={() => showPlayer("queue")} />
      </div>
    </div>
  );
}
