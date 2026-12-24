// Every playlist with its members: who the friends are, and what they share with us.
import type { Playlist } from "../api/types";
import { useLibrary } from "../state/library";
import { useServices } from "../state/services";
import { type Async, useAsync } from "./useAsync";

export function useMemberships(): Async<Playlist[]> {
  const { api } = useServices();
  const { playlists, revision } = useLibrary();
  const ids = playlists.items.map((playlist) => playlist.id);
  return useAsync(
    `memberships:${ids.join()}`,
    () => Promise.all(ids.map((id) => api.playlists.get(id))),
    { revision, fresh: true },
  );
}
