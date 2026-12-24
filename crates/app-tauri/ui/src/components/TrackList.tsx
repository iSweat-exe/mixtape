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
import { Avatar, Cover } from "../ui/Cover";
import { Menu, type MenuItem } from "../ui/Menu";
import { Grip } from "./Grip";

interface Props {
  tracks: Track[];
  /** Plays the list from this position; by default the list replaces the queue. */
  onPlay?: (index: number) => void;
  /** Entries added to each track's menu. */
  extra?: (index: number) => MenuItem[];
  /** The playlist these tracks are in. */
  within?: string;
  /** Who added each track, shown on its line. */
  author?: (index: number) => { name: string; me: boolean } | null | undefined;
  /** The list can be reordered: a phone shows a handle on each line. */
  onReorder?: (from: number, to: number) => void;
}

export function TrackList({ tracks, onPlay, extra, within, author, onReorder }: Props) {
  const { api, run } = useServices();
  const play = onPlay ?? ((index: number) => run(() => api.player.playList(tracks, index)));
  return (
    <ul className="tracks" data-reorder={onReorder ? true : undefined}>
      {tracks.map((track, index) => (
        <TrackRow
          // A queue or a playlist may hold the same track twice.
          key={`${trackKey(track)}:${index}`}
          track={track}
          onPlay={() => play(index)}
          extra={extra?.(index)}
          within={within}
          author={author?.(index)}
          order={onReorder && { index, count: tracks.length, onMove: onReorder }}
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
  author,
  order,
}: {
  track: Track;
  onPlay: () => void;
  extra?: MenuItem[];
  within?: string;
  author?: { name: string; me: boolean } | null;
  order?: { index: number; count: number; onMove: (from: number, to: number) => void };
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
          <span className="muted">
            {track.artist}
            {/* A phone has no room for their picture: their name follows the artist's. */}
            {author && <span className="narrow-by"> · {author.me ? t("you") : author.name}</span>}
          </span>
        </span>
      </button>
      {author && (
        <span className="author" title={t("addedBy", { name: author.name })}>
          <Avatar name={author.name} size="s" />
        </span>
      )}
      <span className="muted time">{duration(track.durationMs)}</span>
      <LikeButton track={track} />
      <Menu
        ref={menu}
        label={t("moreFor", { title: track.title })}
        heading={heading}
        items={items}
      />
      {order && <Grip {...order} label={t("dragToMove", { title: track.title })} />}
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
