import { useState } from "react";

import type { Track } from "../../api/types";

import { PlaylistOffers } from "../../components/PlaylistOffers";
import { ServiceBadge } from "../../components/ServiceBadge";
import { ArtCard } from "../../components/Tiles";
import { usePlaylistMenu } from "../../hooks/usePlaylistMenu";
import { useLibrary } from "../../state/library";
import { useNavigation } from "../../state/navigation";
import { useServices } from "../../state/services";
import { Button, IconButton } from "../../ui/Button";
import { Pills } from "../../ui/choices";
import { Select } from "../../ui/fields";
import type { MenuItem } from "../../ui/Menu";
import { useLiked } from "./useLiked";

type Filter = "all" | "shared" | "local" | "ytmusic" | "spotify";

interface Entry {
  key: string;
  kind: Exclude<Filter, "all">;
  title: string;
  subtitle: string;
  image: string | null;
  open: () => void;
  tracks: () => Promise<Track[]>;
  menu?: MenuItem[];
}

function useEntries(): Entry[] {
  const { api, t } = useServices();
  const { go } = useNavigation();
  const { playlists, account, spotifyLibrary } = useLibrary();
  const spotify = spotifyLibrary.data ?? { playlists: [], liked: [] };
  const playlistMenu = usePlaylistMenu();
  return [
    ...playlists.items.map((p) => ({
      key: p.id,
      kind: p.members > 1 ? ("shared" as const) : ("local" as const),
      title: p.title,
      subtitle: t("trackCount", { count: p.trackCount }),
      image: p.image,
      open: () => go({ page: "playlist", id: p.id }),
      tracks: async () => (await api.playlists.get(p.id)).tracks,
      menu: playlistMenu(p),
    })),
    ...(account.data?.playlists ?? []).map((tile) => ({
      key: tile.id,
      kind: "ytmusic" as const,
      title: tile.title,
      subtitle: tile.subtitle,
      image: tile.image,
      open: () => go({ page: "album", id: tile.id }),
      tracks: async () => (await api.catalog.album(tile.id)).tracks,
    })),
    ...(spotify.liked.length > 0
      ? [
          {
            key: "spotify:liked",
            kind: "spotify" as const,
            title: t("spotifyLiked"),
            subtitle: t("trackCount", { count: spotify.liked.length }),
            image: null,
            open: () => go({ page: "spotify", id: "liked" }),
            tracks: async () => spotify.liked,
          },
        ]
      : []),
    ...spotify.playlists.map((p) => ({
      key: `spotify:${p.id}`,
      kind: "spotify" as const,
      title: p.title,
      subtitle: p.trackCount === null ? p.owner : t("trackCount", { count: p.trackCount }),
      image: p.image,
      open: () => go({ page: "spotify", id: p.id }),
      tracks: async () => (await api.spotify.playlist(p.id)).tracks,
    })),
  ];
}

export function PlaylistsTab() {
  const { api, t, run } = useServices();
  const { go } = useNavigation();
  const { account, playlists } = useLibrary();
  const [filter, setFilter] = useState<Filter>("all");
  const [sort, setSort] = useState("default");
  const [list, setList] = useState(false);
  const liked = useLiked().tracks;
  const entries = useEntries();

  const shown = entries.filter((e) => filter === "all" || e.kind === filter);
  if (sort === "name") shown.sort((a, b) => a.title.localeCompare(b.title));
  const play = (tracks: () => Promise<Track[]>) =>
    run(async () => {
      const found = await tracks();
      if (found.length) await api.player.playList(found, 0);
    });
  const count = (kind: Filter) => entries.filter((e) => kind === "all" || e.kind === kind).length;

  return (
    <>
      <PlaylistOffers />
      <div className="toolbar">
        <Pills
          label={t("filter")}
          value={filter}
          onChange={setFilter}
          options={[
            { value: "all", label: t("all"), count: count("all") },
            { value: "shared", label: t("shared"), count: count("shared") },
            { value: "local", label: t("local"), count: count("local") },
            {
              value: "ytmusic",
              label: <ServiceBadge provider="ytmusic" />,
              count: count("ytmusic"),
            },
            {
              value: "spotify",
              label: <ServiceBadge provider="spotify" />,
              count: count("spotify"),
            },
          ]}
        />
        <Button icon="plus" onClick={() => go({ page: "import" })}>
          {t("importTitle")}
        </Button>
        <div className="desktop-only">
          <Button
            icon="file"
            onClick={() =>
              run(async () => {
                const tracks = await api.library.pickAudioFiles();
                if (tracks.length) await api.player.playList(tracks, 0);
              })
            }
          >
            {t("openFiles")}
          </Button>
          <Select
            label={t("sort")}
            value={sort}
            onChange={setSort}
            options={[
              { value: "default", label: t("sortDefault") },
              { value: "name", label: t("sortName") },
            ]}
          />
        </div>
        <div className="view-switch">
          <IconButton
            icon="grid"
            label={t("gridView")}
            active={!list}
            onClick={() => setList(false)}
          />
          <IconButton
            icon="list"
            label={t("listView")}
            active={list}
            onClick={() => setList(true)}
          />
        </div>
      </div>
      {account.error && <p className="error">{account.error}</p>}
      {playlists.state !== "ready" && playlists.state !== "starting" && (
        <p className="error">{playlists.state}</p>
      )}
      <div className={list ? "art-grid as-list" : "art-grid"}>
        {filter === "all" && (
          <ArtCard
            title={t("likedSongs")}
            subtitle={t("trackCount", { count: liked.length })}
            image={null}
            fallback="heartFill"
            pinned={t("pinned")}
            onOpen={() => go({ page: "library", tab: "liked" })}
            onPlay={() => play(async () => liked)}
          />
        )}
        {shown.map((entry) => (
          <ArtCard
            key={entry.key}
            title={entry.title}
            subtitle={entry.subtitle}
            image={entry.image}
            service={entry.kind === "ytmusic" || entry.kind === "spotify" ? entry.kind : undefined}
            onOpen={entry.open}
            onPlay={() => play(entry.tracks)}
            menu={entry.menu}
          />
        ))}
      </div>
    </>
  );
}
