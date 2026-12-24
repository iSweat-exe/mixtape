import { LIBRARY_TABS, type LibraryTab, useNavigation } from "../../state/navigation";
import { useServices } from "../../state/services";
import { Button } from "../../ui/Button";
import { Tabs } from "../../ui/choices";
import { PageHeader } from "../../ui/layout";
import { CollectionsTab } from "./CollectionsTab";
import { HistoryTab } from "./HistoryTab";
import { LikedTab } from "./LikedTab";
import { PlaylistsTab } from "./PlaylistsTab";

const LABELS = {
  playlists: "playlists",
  liked: "likedSongs",
  albums: "albums",
  artists: "artists",
  history: "history",
} as const;

const CONTENT: Record<LibraryTab, () => React.ReactNode> = {
  playlists: () => <PlaylistsTab />,
  liked: () => <LikedTab />,
  albums: () => <CollectionsTab kind="album" />,
  artists: () => <CollectionsTab kind="artist" />,
  history: () => <HistoryTab />,
};

export function LibraryPage({ tab }: { tab: LibraryTab }) {
  const { t } = useServices();
  const { go, open } = useNavigation();
  return (
    <>
      <PageHeader title={t("library")}>
        {/* The sidebar has these; a phone does not show it. */}
        <div className="narrow-only">
          <Button icon="people" onClick={() => go({ page: "friends" })}>
            {t("friends")}
          </Button>
          <Button icon="link" onClick={() => open({ kind: "join" })}>
            {t("joinByLink")}
          </Button>
        </div>
        <Button variant="primary" icon="plus" onClick={() => open({ kind: "new-playlist" })}>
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
