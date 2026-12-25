import { LIBRARY_TABS, type LibraryTab, useNavigation } from "../../state/navigation";
import { useServices } from "../../state/services";
import { Button } from "../../ui/Button";
import { Tabs } from "../../ui/choices";
import { PageHeader } from "../../ui/layout";
import { CollectionsTab } from "./CollectionsTab";
import { HistoryTab } from "./HistoryTab";
import { LikedTab } from "./LikedTab";
import { PlaylistsTab } from "./PlaylistsTab";
import { PodcastsTab } from "./PodcastsTab";

const LABELS = {
  playlists: "playlists",
  liked: "likedSongs",
  albums: "albums",
  artists: "artists",
  podcasts: "podcasts",
  history: "history",
} as const;

const CONTENT: Record<LibraryTab, () => React.ReactNode> = {
  playlists: () => <PlaylistsTab />,
  liked: () => <LikedTab />,
  albums: () => <CollectionsTab kind="album" />,
  artists: () => <CollectionsTab kind="artist" />,
  podcasts: () => <PodcastsTab />,
  history: () => <HistoryTab />,
};

export function LibraryPage({ tab }: { tab: LibraryTab }) {
  const { api, t, run } = useServices();
  const { go, open } = useNavigation();
  return (
    <>
      <PageHeader title={t("library")}>
        <Button icon="file" className="compact" onClick={() => go({ page: "import" })}>
          {t("importTitle")}
        </Button>
        <div className="desktop-only">
          <Button
            icon="music"
            onClick={() =>
              run(async () => {
                const tracks = await api.library.pickAudioFiles();
                if (tracks.length) await api.player.playList(tracks, 0);
              })
            }
          >
            {t("openFiles")}
          </Button>
          <Button icon="link" onClick={() => open({ kind: "join" })}>
            {t("joinByLink")}
          </Button>
        </div>
        <Button
          variant="primary"
          icon="plus"
          className="compact"
          onClick={() => open({ kind: "new-playlist" })}
        >
          {t("newPlaylist")}
        </Button>
      </PageHeader>
      <Tabs
        label={t("library")}
        value={tab}
        options={LIBRARY_TABS.map((value) => ({ value, label: t(LABELS[value]) }))}
        onChange={(next) => go({ page: "library", tab: next })}
      />
      {CONTENT[tab]()}
    </>
  );
}
