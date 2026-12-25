import type { LikedTrack, Track } from "../api/types";

export function trackKey(track: Track): string {
  return `${track.provider}:${track.id}`;
}

export function sameTracks(a: readonly Track[], b: readonly Track[]): boolean {
  return a.length === b.length && a.every((t, i) => trackKey(t) === trackKey(b[i] as Track));
}

/**
 * One key per row, which follows its track when the list is reordered. A queue or a playlist may
 * hold the same track twice: each time has its own.
 */
export function rowKeys(tracks: readonly Track[]): string[] {
  const times = new Map<string, number>();
  return tracks.map((track) => {
    const key = trackKey(track);
    const time = times.get(key) ?? 0;
    times.set(key, time + 1);
    return `${key}:${time}`;
  });
}

/** Likes of this device first, then those of the account that are not among them. */
export function allLiked(local: readonly Track[], account: readonly LikedTrack[]): Track[] {
  const seen = new Set(local.map(trackKey));
  return [...local, ...account.map((l) => l.track).filter((t) => !seen.has(trackKey(t)))];
}

export interface Collection {
  name: string;
  /** Page of the artist or album, when the service gave it. */
  id: string | null;
  image: string | null;
  /** The artwork of one of its tracks, for an artist who has no photo to be found. */
  cover: string | null;
  count: number;
}

function firstArtist(artist: string): string {
  return artist.split(/[,&]/)[0]?.trim() ?? "";
}

/** Liked tracks grouped by album or by artist, in name order. */
export function collections(
  kind: "album" | "artist",
  liked: readonly Track[],
  account: readonly LikedTrack[],
): Collection[] {
  const details = new Map(account.map((l) => [trackKey(l.track), l]));
  const groups = new Map<string, Collection>();
  for (const track of liked) {
    const detail = details.get(trackKey(track));
    const name = kind === "album" ? (detail?.album ?? "") : firstArtist(track.artist);
    if (!name) continue;
    const id = (kind === "album" ? detail?.albumId : detail?.artistId) ?? null;
    const image = kind === "album" ? track.artworkUrl : null;
    const group = groups.get(name.toLowerCase());
    if (group) {
      group.count += 1;
      group.id ??= id;
      group.image ??= image;
      group.cover ??= track.artworkUrl;
    } else {
      groups.set(name.toLowerCase(), { name, id, image, cover: track.artworkUrl, count: 1 });
    }
  }
  return [...groups.values()].sort((a, b) => a.name.localeCompare(b.name));
}
