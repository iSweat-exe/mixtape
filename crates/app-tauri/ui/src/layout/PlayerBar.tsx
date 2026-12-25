// The bar under every page. Each part reads only what it shows.
import { type RefObject, useEffect, useEffectEvent, useRef } from "react";

import type { Track } from "../api/types";
import { LikeButton } from "../components/TrackList";
import { useContextMenu } from "../hooks/useContextMenu";
import { MOBILE } from "../lib/platform";
import { useTrackMenu } from "../hooks/useTrackMenu";
import { follow, glide, onSwipe, type Way } from "../lib/swipe";
import { trackKey } from "../lib/tracks";
import { useListening } from "../state/listening";
import { useNavigation } from "../state/navigation";
import { useCurrentTrack, useServices } from "../state/services";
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
  const { t } = useServices();
  if (!track) return <div className="now muted">{t("nothingPlaying")}</div>;
  return <Playing key={trackKey(track)} track={track} />;
}

function Playing({ track }: { track: Track }) {
  const { t } = useServices();
  const { showPlayer } = useNavigation();
  const { heading, items } = useTrackMenu(track, {
    extra: [{ label: t("openPlayer"), icon: "lyrics", run: () => showPlayer("now") }],
  });
  const { menu, onContextMenu } = useContextMenu();
  const card = useRef<HTMLDivElement>(null);
  useSwipes(card);
  return (
    <div ref={card} className="now" onContextMenu={onContextMenu}>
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
      </span>
      <LikeButton track={track} />
      <span className="now-more">
        <Menu
          ref={menu}
          label={t("moreFor", { title: track.title })}
          heading={heading}
          items={items}
        />
      </span>
    </div>
  );
}

/** Swept to the left, the next track; to the right, the one before; up, the large player. */
function useSwipes(card: RefObject<HTMLElement | null>) {
  const { api, run } = useServices();
  const { showPlayer } = useNavigation();
  const finish = useEffectEvent((way: Way) => {
    if (way === "up") showPlayer("now");
    else run(() => (way === "left" ? api.player.next() : api.player.previous()));
  });
  useEffect(() => {
    const element = card.current;
    if (!element) return;
    return onSwipe(element, {
      ways: ["left", "right", "up"],
      move: (distance, way) => {
        if (way !== "up") follow(element, (way === "right" ? distance : -distance) * 0.5, 0);
      },
      end: (done, way) => {
        void glide(element);
        if (done) finish(way);
      },
    });
  }, [card]);
}

function Extras() {
  const { api, t, run } = useServices();
  const { route, go, player, showPlayer } = useNavigation();
  const friends = useListening().friends.filter((friend) => friend.online).length;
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
