import { type Route, useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { Icon, type IconName } from "../ui/Icon";

const LINKS: { page: "home" | "search" | "library" | "queue"; icon: IconName; route: Route }[] = [
  { page: "home", icon: "home", route: { page: "home" } },
  { page: "search", icon: "search", route: { page: "search" } },
  { page: "library", icon: "library", route: { page: "library", tab: "playlists" } },
  { page: "queue", icon: "queue", route: { page: "queue" } },
];

/** The sidebar keeps the settings beside the profile; a phone has no sidebar. */
const SETTINGS = {
  page: "settings",
  icon: "settings",
  route: { page: "settings", tab: "appearance" },
} as const;

/** The main pages: a column on wide windows, a bottom bar on phones. */
export function NavLinks({ withSettings = false }: { withSettings?: boolean }) {
  const { t } = useServices();
  const { route, go } = useNavigation();
  return (
    <ul className="nav-links">
      {(withSettings ? [...LINKS, SETTINGS] : LINKS).map((link) => (
        <li key={link.page}>
          <button
            type="button"
            className="nav-item"
            aria-current={route.page === link.page ? "page" : undefined}
            onClick={() => go(link.route)}
          >
            <Icon name={link.icon} filled={route.page === link.page} />
            {t(link.page)}
          </button>
        </li>
      ))}
    </ul>
  );
}
