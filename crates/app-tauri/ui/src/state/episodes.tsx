// Where each podcast episode was left, read again whenever playback moves on.
import { useEffect } from "react";

import type { Episode } from "../api/types";
import { useAsync } from "../hooks/useAsync";
import { trackKey } from "../lib/tracks";
import { useCurrentTrack, usePlayer, useServices } from "./services";

/** The episodes started or finished, by track. */
export function useEpisodes(revision: number): Map<string, Episode> {
  const { api } = useServices();
  const current = useCurrentTrack();
  const key = current && trackKey(current);
  const playing = usePlayer((s) => s.playing);
  const { data, reload } = useAsync("episodes", () => api.library.episodes(), { revision });
  // A pause or a change of track is when a position has just been kept.
  useEffect(reload, [key, playing]);
  return new Map((data ?? []).map((episode) => [episode.key, episode]));
}
