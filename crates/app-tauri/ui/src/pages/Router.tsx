import { useNavigation } from "../state/navigation";
import { CataloguePage } from "./CataloguePage";
import { FriendsPage } from "./FriendsPage";
import { HomePage } from "./HomePage";
import { LibraryPage } from "./library/LibraryPage";
import { PlaylistPage } from "./PlaylistPage";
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
    case "playlist":
      return <PlaylistPage id={route.id} />;
    case "artist":
    case "album":
      return <CataloguePage kind={route.page} id={route.id} />;
  }
}
