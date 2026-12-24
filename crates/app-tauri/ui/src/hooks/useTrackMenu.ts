import type { Track } from "../api/types";
import { trackKey } from "../lib/tracks";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { useCurrentTrack, useServices } from "../state/services";
import type { MenuHeading, MenuItem } from "../ui/Menu";

interface Origin {
  /** Plays the track as the place it is shown in would. Absent for the track being played. */
  play?: () => void;
  /** The playlist it is shown in, which there is no point adding it to. */
  within?: string;
  /** What only this place offers, such as removing the track from it. */
  extra?: MenuItem[];
}

/** The menu of a track, which depends on where it was opened. */
export function useTrackMenu(
  track: Track,
  { play, within, extra = [] }: Origin,
): { heading: MenuHeading; items: MenuItem[] } {
  const { api, t, run, notify } = useServices();
  const { go, open } = useNavigation();
  const { playlists, isLiked, toggleLike } = useLibrary();
  const current = useCurrentTrack();
  const playing = current !== null && trackKey(current) === trackKey(track);
  const others = playlists.items.filter((playlist) => playlist.id !== within);
  const items: MenuItem[] = [];
  if (play && !playing) items.push({ label: t("play"), icon: "play", run: play });
  items.push(
    { label: t("playNext"), icon: "next", run: () => run(() => api.player.playNext(track)) },
    { label: t("addToQueue"), icon: "queue", run: () => run(() => api.player.enqueue(track)) },
    {
      separated: true,
      label: t(isLiked(track) ? "removeLike" : "addLike"),
      icon: "heart",
      run: () => toggleLike(track),
    },
  );
  if (others.length > 0) {
    items.push({
      label: t("addToPlaylist"),
      icon: "plus",
      items: others.map((playlist) => ({
        label: playlist.title,
        run: () => run(() => api.playlists.add(playlist.id, track)),
      })),
    });
  }
  items.push(
    {
      separated: true,
      label: t("viewArtist"),
      icon: "user",
      run: () =>
        run(async () => {
          // A track only has the name of its artist: their page is looked up.
          const found = await api.catalog.artistPhoto(track.artist);
          if (found) go({ page: "artist", id: found.id });
          else notify(t("artistNotFound", { name: track.artist }));
        }),
    },
    { label: t("credits"), icon: "info", run: () => open({ kind: "credits", track }) },
  );
  items.push(...extra.map((item, index) => ({ ...item, separated: index === 0 })));
  const heading = { title: track.title, subtitle: track.artist, picture: track.artworkUrl };
  return { heading, items };
}
