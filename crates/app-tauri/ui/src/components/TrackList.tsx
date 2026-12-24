// The one way tracks are listed, with the same menu everywhere.
import { useState } from "react";

import type { Track } from "../api/types";
import { startDrag } from "../lib/drag";
import { duration } from "../lib/format";
import { useContextMenu } from "../hooks/useContextMenu";
import { useTrackMenu } from "../hooks/useTrackMenu";
import { trackKey } from "../lib/tracks";
import { useLibrary } from "../state/library";
import { useCurrentTrack, usePlayer, useServices } from "../state/services";
import { IconButton } from "../ui/Button";
import { Cover } from "../ui/Cover";
import { Menu, type MenuItem } from "../ui/Menu";
import { ServiceBadge } from "./ServiceBadge";

interface Props {
  tracks: Track[];
  /** Plays the list from this position; by default the list replaces the queue. */
  onPlay?: (index: number) => void;
  /** Entries added to each track's menu. */
  extra?: (index: number) => MenuItem[];
  /** The playlist these tracks are in. */
  within?: string;
}

export function TrackList({ tracks, onPlay, extra, within }: Props) {
  const { api, run } = useServices();
  const play = onPlay ?? ((index: number) => run(() => api.player.playList(tracks, index)));
  return (
    <ul className="tracks">
      {tracks.map((track, index) => (
        <TrackRow
          // A queue or a playlist may hold the same track twice.
          key={`${trackKey(track)}:${index}`}
          track={track}
          onPlay={() => play(index)}
          extra={extra?.(index)}
          within={within}
        />
      ))}
    </ul>
  );
}

export function LikeButton({ track }: { track: Track }) {
  const { t } = useServices();
  const { isLiked, toggleLike } = useLibrary();
  const liked = isLiked(track);
  // Only a press beats: a list opening on liked tracks stays still.
  const [pressed, setPressed] = useState(false);
  return (
    <IconButton
      className={pressed ? "like pressed" : "like"}
      icon="heart"
      filled={liked}
      active={liked}
      label={t(liked ? "unlike" : "like", { title: track.title })}
      onClick={() => {
        setPressed(true);
        toggleLike(track);
      }}
    />
  );
}

function TrackRow({
  track,
  onPlay,
  extra,
  within,
}: {
  track: Track;
  onPlay: () => void;
  extra?: MenuItem[];
  within?: string;
}) {
  const { t } = useServices();
  const current = useCurrentTrack();
  const { heading, items } = useTrackMenu(track, { play: onPlay, within, extra });
  const { menu, onContextMenu } = useContextMenu();
  const playing = current !== null && trackKey(current) === trackKey(track);
  const drop = useDropOnPlaylist(track);
  return (
    <li className="track" aria-current={playing || undefined} onContextMenu={onContextMenu}>
      <button
        type="button"
        className="main"
        onClick={onPlay}
        onPointerDown={(event) => startDrag(event, track.title, drop)}
      >
        <span className="art">
          <Cover url={track.artworkUrl} />
          {playing && <Bars />}
        </span>
        <span className="names">
          <span>{track.title}</span>
          <span className="muted">{track.artist}</span>
        </span>
      </button>
      <ServiceBadge provider={track.provider} />
      <span className="muted time">{duration(track.durationMs)}</span>
      <LikeButton track={track} />
      <Menu
        ref={menu}
        label={t("moreFor", { title: track.title })}
        heading={heading}
        items={items}
      />
    </li>
  );
}

/** Adds the track to the playlist it was dropped on, or says why it cannot. */
function useDropOnPlaylist(track: Track) {
  const { api, t, notify, run } = useServices();
  const { playlists } = useLibrary();
  return (id: string) => {
    const playlist = playlists.items.find((found) => found.id === id);
    if (!playlist) return;
    if (!playlist.canEdit) return notify(t("dropReadOnly", { title: playlist.title }));
    run(async () => {
      await api.playlists.add(id, track);
      notify(t("dropAdded", { title: playlist.title }));
    });
  };
}

/** Moves while the track plays, stands still while it is paused. */
function Bars() {
  const playing = usePlayer((s) => s.playing);
  return (
    <span className="bars" data-paused={!playing || undefined} aria-hidden="true">
      <i />
      <i />
      <i />
    </span>
  );
}
