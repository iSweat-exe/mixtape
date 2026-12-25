import { useNavigation } from "../state/navigation";
import { CataloguePage } from "./CataloguePage";
import { FriendsPage } from "./FriendsPage";
import { HomePage } from "./HomePage";
import { ImportPage } from "./ImportPage";
import { ListenPage } from "./ListenPage";
import { LibraryPage } from "./library/LibraryPage";
import { PlaylistPage } from "./PlaylistPage";
import { PodcastPage } from "./PodcastPage";
import { QueuePage } from "./QueuePage";
import { SearchPage } from "./SearchPage";
import { SettingsPage } from "./settings/SettingsPage";

export function Router({ name }: { name: string }) {
  const { route } = useNavigation();
  switch (route.page) {
    case "home":
      return <HomePage name={name} />;
    case "search":
      return <SearchPage />;
    case "library":
      return <LibraryPage tab={route.tab} />;
    case "queue":
      return <QueuePage />;
    case "friends":
      return <FriendsPage />;
    case "settings":
      return <SettingsPage tab={route.tab} name={name} />;
    case "import":
      return <ImportPage />;
    case "listen":
      return <ListenPage />;
    case "playlist":
      return <PlaylistPage id={route.id} />;
    case "podcast":
      return <PodcastPage key={route.id} id={route.id} />;
    case "artist":
    case "album":
    case "spotify":
      return <CataloguePage kind={route.page} id={route.id} />;
  }
}
