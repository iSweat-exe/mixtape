import { useListening } from "../state/listening";
import { type Route, useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { IconButton } from "../ui/Button";
import { Icon, type IconName } from "../ui/Icon";

interface Link {
  page: "home" | "search" | "library" | "queue" | "friends" | "listen" | "settings";
  label?: "listenTogether";
  icon: IconName;
  route: Route;
}

const PAGES: Link[] = [
  { page: "home", icon: "home", route: { page: "home" } },
  { page: "search", icon: "search", route: { page: "search" } },
  { page: "library", icon: "library", route: { page: "library", tab: "playlists" } },
  { page: "queue", icon: "queue", route: { page: "queue" } },
];

/** The sidebar also leads to the friends; a phone has them in its header. */
const SIDE: Link[] = [
  ...PAGES,
  { page: "friends", icon: "people", route: { page: "friends" } },
  { page: "listen", label: "listenTogether", icon: "headphones", route: { page: "listen" } },
];

/** The sidebar keeps the settings beside the profile; a phone has no sidebar. */
const TABS: Link[] = [
  ...PAGES,
  { page: "settings", icon: "settings", route: { page: "settings", tab: "appearance" } },
];

/** The main pages: a column on wide windows, a bottom bar on phones. */
export function NavLinks({ tabs = false }: { tabs?: boolean }) {
  const { t } = useServices();
  const { route, go, open } = useNavigation();
  const { session, invites } = useListening();
  const live = session !== null || invites.length > 0;
  return (
    <ul className="nav-links">
      {(tabs ? TABS : SIDE).map((link) => (
        <li key={link.page}>
          <button
            type="button"
            className="nav-item"
            aria-current={route.page === link.page ? "page" : undefined}
            onClick={() => go(link.route)}
          >
            <Icon name={link.icon} filled={route.page === link.page} />
            <span className="nav-label">
              {t(link.label ?? (link.page as Exclude<Link["page"], "listen">))}
            </span>
            {link.page === "listen" && live && <span className="live" aria-hidden="true" />}
          </button>
          {link.page === "friends" && (
            <IconButton
              icon="userPlus"
              label={t("addFriends")}
              onClick={() => open({ kind: "add-friend" })}
            />
          )}
        </li>
      ))}
    </ul>
  );
}
