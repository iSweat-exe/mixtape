// Square cards: albums, playlists, artists and tracks of the recommendations.
import type { Tile, Track } from "../api/types";
import { useContextMenu } from "../hooks/useContextMenu";
import { useTrackMenu } from "../hooks/useTrackMenu";
import type { Translate } from "../i18n";
import { trackKey } from "../lib/tracks";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { Cover } from "../ui/Cover";
import { Icon, type IconName } from "../ui/Icon";
import { Menu, type MenuItem } from "../ui/Menu";
import { ServiceBadge } from "./ServiceBadge";

export function Card({
  title,
  subtitle,
  image,
  round = false,
  fallback,
  onOpen,
  onPlay,
  menu: entries,
}: {
  title: string;
  subtitle?: string;
  image: string | null;
  round?: boolean;
  fallback?: IconName;
  onOpen?: () => void;
  /** Shows a play button over the cover, under the pointer. */
  onPlay?: () => void;
  /** The right click menu; by default, playing and opening. */
  menu?: MenuItem[];
}) {
  const { t } = useServices();
  const { menu, onContextMenu } = useContextMenu();
  const items = entries ?? cardMenu(t, onOpen, onPlay);
  return (
    <div className="tile-box" onContextMenu={items.length ? onContextMenu : undefined}>
      <button type="button" className="tile" onClick={onOpen} disabled={!onOpen}>
        <Cover url={image} round={round} fallback={fallback} />
        <strong>{title}</strong>
        {subtitle && <span className="muted">{subtitle}</span>}
      </button>
      {onPlay && <CardPlay title={title} onPlay={onPlay} />}
      {items.length > 0 && (
        <Menu
          bare
          ref={menu}
          label={title}
          heading={{ title, subtitle, picture: image }}
          items={items}
        />
      )}
    </div>
  );
}

function cardMenu(t: Translate, open?: () => void, play?: () => void): MenuItem[] {
  const items: MenuItem[] = [];
  if (play) items.push({ label: t("play"), icon: "play", run: play });
  if (open) items.push({ label: t("open"), icon: "forward", run: open });
  return items;
}

/** Beside the card's own button, never inside it: a button cannot hold another. */
function CardPlay({ title, onPlay }: { title: string; onPlay: () => void }) {
  const { t } = useServices();
  return (
    <button
      type="button"
      className="card-play"
      aria-label={t("playTitle", { title })}
      title={t("play")}
      onClick={onPlay}
    >
      <Icon name="play" filled />
    </button>
  );
}

export function PageCards({ tiles }: { tiles: Tile[] }) {
  const { api, run } = useServices();
  const { go } = useNavigation();
  const play = (tile: Tile) =>
    run(async () => {
      const page = await api.catalog[tile.kind](tile.id);
      if (page.tracks.length) await api.player.playList(page.tracks, 0);
    });
  return tiles.map((tile) => (
    <Card
      key={tile.id}
      title={tile.title}
      subtitle={tile.subtitle}
      image={tile.image}
      round={tile.kind === "artist"}
      onOpen={() => go({ page: tile.kind, id: tile.id })}
      onPlay={() => play(tile)}
    />
  ));
}

export function TrackCards({ tracks }: { tracks: Track[] }) {
  const { api, run } = useServices();
  return tracks.map((track, index) => (
    <TrackCard
      key={trackKey(track)}
      track={track}
      onPlay={() => run(() => api.player.playList(tracks, index))}
    />
  ));
}

function TrackCard({ track, onPlay }: { track: Track; onPlay: () => void }) {
  const { items } = useTrackMenu(track, { play: onPlay });
  return (
    <Card
      title={track.title}
      subtitle={track.artist}
      image={track.artworkUrl}
      onOpen={onPlay}
      onPlay={onPlay}
      menu={items}
    />
  );
}

/** A playlist of the library: its artwork fills the card, the text lies over it. */
export function ArtCard({
  title,
  subtitle,
  image,
  service,
  pinned,
  fallback = "music",
  onOpen,
  onPlay,
  menu: entries,
}: {
  title: string;
  subtitle: string;
  image: string | null;
  service?: string;
  /** Shown above the title of a card that stays first, which is wider. */
  pinned?: string;
  fallback?: IconName;
  onOpen: () => void;
  onPlay: () => void;
  menu?: MenuItem[];
}) {
  const { t } = useServices();
  const { menu, onContextMenu } = useContextMenu();
  return (
    <div className="art-box" data-pinned={pinned ? true : undefined} onContextMenu={onContextMenu}>
      <button type="button" className="art-card" onClick={onOpen}>
        <Cover url={image} fallback={fallback} />
        <span className="art-text">
          {pinned && (
            <small>
              <Icon name="pin" />
              {pinned}
            </small>
          )}
          <strong>{title}</strong>
          <span>{subtitle}</span>
          {service && <ServiceBadge provider={service} />}
        </span>
      </button>
      <CardPlay title={title} onPlay={onPlay} />
      <Menu
        bare
        ref={menu}
        label={title}
        heading={{ title, subtitle, picture: image }}
        items={entries ?? cardMenu(t, onOpen, onPlay)}
      />
    </div>
  );
}
