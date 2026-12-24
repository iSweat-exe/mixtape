// Likes, shared playlists and the account library, read once and shared by the screens.
import { createContext, type ReactNode, use, useState } from "react";

import type { AccountLibrary, PlaylistList, Track } from "../api/types";
import { type Async, useAsync } from "../hooks/useAsync";
import { useSubscription } from "../hooks/useSubscription";
import { trackKey } from "../lib/tracks";
import { useServices } from "./services";

interface Library {
  likes: Track[];
  isLiked: (track: Track) => boolean;
  toggleLike: (track: Track) => void;
  playlists: PlaylistList;
  /** Changes each time a playlist or a peer does. */
  revision: number;
  account: Async<AccountLibrary>;
}

const Context = createContext<Library | null>(null);
const NOTHING: AccountLibrary = { playlists: [], liked: [] };
const STARTING: PlaylistList = { state: "starting", items: [] };

export function LibraryProvider({ children }: { children: ReactNode }) {
  const { api, run } = useServices();
  const [revision, setRevision] = useState(0);
  const likes = useAsync("likes", () => api.library.likes());
  const playlists = useAsync("playlists", () => api.playlists.list(), { revision });
  const account = useAsync("account", () => api.catalog.accountLibrary());
  useSubscription(api.playlists.subscribe, () => setRevision((r) => r + 1));

  const liked = new Set((likes.data ?? []).map(trackKey));
  const library: Library = {
    likes: likes.data ?? [],
    isLiked: (track) => liked.has(trackKey(track)),
    toggleLike: (track) =>
      run(async () => {
        await api.library.toggleLike(track);
        likes.reload();
      }),
    playlists: playlists.data ?? STARTING,
    revision,
    account: { ...account, data: account.data ?? NOTHING },
  };
  return <Context value={library}>{children}</Context>;
}

export function useLibrary(): Library {
  const library = use(Context);
  if (!library) throw new Error("LibraryProvider is missing");
  return library;
}
