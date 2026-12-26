// Likes, shared playlists and the account library, read once and shared by the screens.
import { createContext, type ReactNode, use, useState } from "react";

import type {
  AccountLibrary,
  Episode,
  PlaylistList,
  Show,
  SpotifyLibrary,
  SpotifyStatus,
  Tile,
  Track,
} from "../api/types";
import { type Async, useAsync } from "../hooks/useAsync";
import { useSubscription } from "../hooks/useSubscription";
import { trackKey } from "../lib/tracks";
import { useEpisodes } from "./episodes";
import { useServices } from "./services";

interface Library {
  likes: Track[];
  isLiked: (track: Track) => boolean;
  toggleLike: (track: Track) => void;
  /** Followed podcasts. */
  podcasts: Tile[];
  togglePodcast: (show: Show) => void;
  /** Where episodes were left, by track. */
  episodes: Map<string, Episode>;
  /** Changes each time another device of this person sends something. */
  received: number;
  playlists: PlaylistList;
  /** The photos of the members and friends, by user. */
  photos: Record<string, string>;
  /** Changes each time a playlist or a peer does. */
  revision: number;
  account: Async<AccountLibrary>;
  spotify: Async<SpotifyStatus>;
  spotifyLibrary: Async<SpotifyLibrary>;
}

const Context = createContext<Library | null>(null);
const NOTHING: AccountLibrary = { playlists: [], liked: [] };
const STARTING: PlaylistList = { state: "starting", items: [] };
const NO_SPOTIFY: SpotifyLibrary = { playlists: [], liked: [] };

export function LibraryProvider({ children }: { children: ReactNode }) {
  const { api, run, photoRevision } = useServices();
  const [revision, setRevision] = useState(0);
  const [received, setReceived] = useState(0);
  const episodes = useEpisodes(received);
  const likes = useAsync("likes", () => api.library.likes(), { revision: received });
  const podcasts = useAsync("podcasts", () => api.library.podcasts(), {
    revision: received,
  });
  const playlists = useAsync("playlists", () => api.playlists.list(), { revision });
  const photos = useAsync("member-photos", () => api.profile.memberPhotos(), {
    // Both only go up: the sum changes with either.
    revision: revision + photoRevision,
  });
  const account = useAsync("account", () => api.catalog.accountLibrary());
  const spotify = useAsync("spotify", () => api.spotify.status());
  const spotifyLibrary = useAsync("spotify-library", () => api.spotify.library());
  useSubscription(api.playlists.subscribe, () => setRevision((r) => r + 1));
  useSubscription(api.library.onReceived, () => setReceived((r) => r + 1));

  const liked = new Set((likes.data ?? []).map(trackKey));
  const library: Library = {
    likes: likes.data ?? [],
    isLiked: (track) => liked.has(trackKey(track)),
    toggleLike: (track) =>
      run(async () => {
        await api.library.toggleLike(track);
        likes.reload();
      }),
    podcasts: podcasts.data ?? [],
    togglePodcast: (show) =>
      run(async () => {
        await api.library.togglePodcast(show);
        podcasts.reload();
      }),
    episodes,
    received,
    playlists: playlists.data ?? STARTING,
    photos: photos.data ?? {},
    revision,
    account: { ...account, data: account.data ?? NOTHING },
    spotify,
    spotifyLibrary: { ...spotifyLibrary, data: spotifyLibrary.data ?? NO_SPOTIFY },
  };
  return <Context value={library}>{children}</Context>;
}

export function useLibrary(): Library {
  const library = use(Context);
  if (!library) throw new Error("LibraryProvider is missing");
  return library;
}
