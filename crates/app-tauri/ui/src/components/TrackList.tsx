// The one way tracks are listed, with the same menu everywhere.
import { useLayoutEffect, useRef, useState } from "react";

import type { Author, Episode, Track } from "../api/types";
import { startDrag } from "../lib/drag";
import { duration } from "../lib/format";
import { useContextMenu } from "../hooks/useContextMenu";
import { useRowSwipes } from "../hooks/useRowSwipes";
import { useTrackMenu } from "../hooks/useTrackMenu";
import { settle } from "../lib/reorder";
import { rowKeys, trackKey } from "../lib/tracks";
import { useLibrary } from "../state/library";
import { useCurrentTrack, usePlayer, useServices } from "../state/services";
import { IconButton } from "../ui/Button";
import { Cover } from "../ui/Cover";
import { Menu, type MenuItem } from "../ui/Menu";
import { Grip } from "./Grip";
import { PersonAvatar } from "./PersonAvatar";

interface Props {
  tracks: Track[];
  /** Plays the list from this position; by default the list replaces the queue. */
  onPlay?: (index: number) => void;
  /** Entries added to each track's menu. */
  extra?: (index: number) => MenuItem[];
  /** The playlist these tracks are in. */
  within?: string;
  /** Who added each track, shown on its line. */
  author?: (index: number) => Author | null | undefined;
  /** The list can be reordered: a phone shows a handle on each line. */
  onReorder?: (from: number, to: number) => void;
  /** Takes a track away: on a phone, a swipe to the left. */
  onRemove?: (index: number) => void;
}

export function TrackList({ tracks, onPlay, extra, within, author, onReorder, onRemove }: Props) {
  const { api, t, run, notify } = useServices();
  const play = onPlay ?? ((index: number) => run(() => api.player.playList(tracks, index)));
  const list = useRef<HTMLUListElement>(null);
  const keys = rowKeys(tracks);
  const order = keys.join();
  useLayoutEffect(() => {
    if (list.current) settle(list.current);
  }, [order]);
  useRowSwipes(list, {
    right: {
      label: t("addToQueue"),
      run: (index) =>
        run(async () => {
          const track = tracks[index];
          if (!track) return;
          await api.player.enqueue(track);
          notify(t("queued", { title: track.title }));
        }),
    },
    left: onRemove && { label: t("removeFromQueue"), run: onRemove },
  });
  return (
    <ul ref={list} className="tracks" data-reorder={onReorder ? true : undefined}>
      {tracks.map((track, index) => (
        <TrackRow
          key={keys[index]}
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
  author?: Author | null;
  order?: { index: number; count: number; onMove: (from: number, to: number) => void };
}) {
  const { t } = useServices();
  const current = useCurrentTrack();
  const { heading, items } = useTrackMenu(track, { play: onPlay, within, extra });
  const { menu, onContextMenu } = useContextMenu();
  const playing = current !== null && trackKey(current) === trackKey(track);
  const drop = useDropOnPlaylist(track);
  const episode = useLibrary().episodes.get(trackKey(track));
  const left = ({ done, positionMs, durationMs }: Episode) => {
    if (done) return t("episodePlayed");
    if (durationMs === null) return t("episodeAt", { time: duration(positionMs) });
    return t("episodeLeft", { minutes: Math.ceil((durationMs - positionMs) / 60_000) });
  };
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
            {episode && <> · {left(episode)}</>}
            {author && <span className="narrow-by"> · {author.me ? t("you") : author.name}</span>}
          </span>
        </span>
      </button>
      {author && (
        <span className="author" title={t("addedBy", { name: author.name })}>
          <PersonAvatar person={author} size="s" />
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
