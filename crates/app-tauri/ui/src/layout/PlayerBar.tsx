// The bar under every page. Each part reads only what it shows.
import { type TouchEvent, useRef } from "react";

import type { Track } from "../api/types";
import { LikeButton } from "../components/TrackList";
import { ServiceBadge } from "../components/ServiceBadge";
import { useContextMenu } from "../hooks/useContextMenu";
import { MOBILE } from "../lib/platform";
import { useTrackMenu } from "../hooks/useTrackMenu";
import { trackKey } from "../lib/tracks";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { useCurrentTrack, usePlayer, useServices } from "../state/services";
import { Button, IconButton } from "../ui/Button";
import { Cover } from "../ui/Cover";
import { Menu } from "../ui/Menu";
import { Timeline } from "./Timeline";
import { Transport } from "./Transport";
import { Volume } from "./Volume";

export function PlayerBar({ hidden }: { hidden: boolean }) {
  return (
    <footer className="player-bar" inert={hidden}>
      <NowPlaying />
      <div className="centre">
        <Transport />
        <Timeline />
      </div>
      <Extras />
    </footer>
  );
}

function NowPlaying() {
  const track = useCurrentTrack();
  const via = usePlayer((s) => s.via);
  const { t } = useServices();
  if (!track) return <div className="now muted">{t("nothingPlaying")}</div>;
  return <Playing key={trackKey(track)} track={track} via={via} />;
}

function Playing({ track, via }: { track: Track; via: string | null }) {
  const { t } = useServices();
  const { showPlayer } = useNavigation();
  const { heading, items } = useTrackMenu(track, {
    extra: [{ label: t("openPlayer"), icon: "lyrics", run: () => showPlayer("now") }],
  });
  const { menu, onContextMenu } = useContextMenu();
  const swipe = useSwipe();
  return (
    <div className="now" onContextMenu={onContextMenu} {...swipe}>
      <button
        type="button"
        className="now-cover"
        aria-label={t("openPlayer")}
        title={t("openPlayer")}
        onClick={() => showPlayer("now")}
      >
        <Cover url={track.artworkUrl} />
      </button>
      <span className="names">
        <span>{track.title}</span>
        <span className="muted">{track.artist}</span>
        <ServiceBadge provider={via ?? track.provider} />
      </span>
      <LikeButton track={track} />
      <Menu bare ref={menu} label={track.title} heading={heading} items={items} />
    </div>
  );
}

/** How far a finger goes along the small player to change track, in pixels. */
const SWIPE = 60;

/** Swept to the left, the next track; to the right, the one before. */
function useSwipe() {
  const { api, run } = useServices();
  const from = useRef<{ x: number; y: number }>(null);
  return {
    onTouchStart: (event: TouchEvent) => {
      const touch = event.touches[0];
      from.current = touch ? { x: touch.clientX, y: touch.clientY } : null;
    },
    onTouchEnd: (event: TouchEvent) => {
      const start = from.current;
      const end = event.changedTouches[0];
      from.current = null;
      if (!start || !end) return;
      const along = end.clientX - start.x;
      if (Math.abs(along) < SWIPE || Math.abs(along) < 2 * Math.abs(end.clientY - start.y)) return;
      run(() => (along < 0 ? api.player.next() : api.player.previous()));
    },
  };
}

function Extras() {
  const { api, t, run } = useServices();
  const { route, go, player, showPlayer } = useNavigation();
  const { playlists } = useLibrary();
  const friends = playlists.items.reduce((count, p) => count + Math.max(0, p.members - 1), 0);
  return (
    <div className="extras">
      <Button variant="ghost" icon="people" onClick={() => go({ page: "friends" })}>
        {t("friendsCount", { count: friends })}
      </Button>
      <IconButton
        icon="lyrics"
        label={t("lyrics")}
        active={player === "lyrics"}
        onClick={() => showPlayer("lyrics")}
      />
      <IconButton
        icon="queue"
        label={t("queue")}
        active={route.page === "queue"}
        onClick={() => go({ page: "queue" })}
      />
      {!MOBILE && (
        <IconButton
          icon="monitor"
          label={t("miniPlayer")}
          onClick={() => run(() => api.mini.toggle())}
        />
      )}
      <Volume />
    </div>
  );
}
