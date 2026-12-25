// Which page is shown, with a history to go back.
import { createContext, type ReactNode, use, useState } from "react";

import type { Track } from "../api/types";

export const LIBRARY_TABS = [
  "playlists",
  "liked",
  "albums",
  "artists",
  "podcasts",
  "history",
] as const;
export type LibraryTab = (typeof LIBRARY_TABS)[number];

export const SETTINGS_TABS = [
  "appearance",
  "language",
  "playback",
  "system",
  "accounts",
  "profile",
  "network",
  "notifications",
  "discord",
  "about",
] as const;
export type SettingsTab = (typeof SETTINGS_TABS)[number];

export type Route =
  | { page: "home" }
  | { page: "search" }
  | { page: "library"; tab: LibraryTab }
  | { page: "queue" }
  | { page: "friends" }
  | { page: "import" }
  | { page: "listen" }
  | { page: "settings"; tab: SettingsTab }
  | { page: "playlist"; id: string }
  | { page: "artist" | "album" | "podcast" | "spotify"; id: string };

/** "now" is the cover and the controls: a tab of its own only where they do not fit beside. */
export const PLAYER_TABS = ["now", "lyrics", "queue", "credits"] as const;
export type PlayerTab = (typeof PLAYER_TABS)[number];

export type Dialog =
  | { kind: "new-playlist" }
  | { kind: "join" }
  | { kind: "add-friend" }
  | { kind: "credits"; track: Track }
  | { kind: "invite"; playlist: string };

interface Navigation {
  route: Route;
  go: (route: Route) => void;
  back: (() => void) | null;
  dialog: Dialog | null;
  open: (dialog: Dialog | null) => void;
  /** The tab of the full screen player, or null when it is closed. */
  player: PlayerTab | null;
  showPlayer: (tab: PlayerTab | null) => void;
}

const Context = createContext<Navigation | null>(null);
const HISTORY = 50;

export function NavigationProvider({ children }: { children: ReactNode }) {
  const [stack, setStack] = useState<Route[]>([{ page: "home" }]);
  const [dialog, open] = useState<Dialog | null>(null);
  const [player, showPlayer] = useState<PlayerTab | null>(null);
  const navigation: Navigation = {
    route: stack.at(-1) as Route,
    go: (route) => {
      showPlayer(null);
      setStack((s) => [...s, route].slice(-HISTORY));
    },
    back: stack.length > 1 ? () => setStack((s) => s.slice(0, -1)) : null,
    dialog,
    open,
    player,
    showPlayer,
  };
  return <Context value={navigation}>{children}</Context>;
}

export function useNavigation(): Navigation {
  const navigation = use(Context);
  if (!navigation) throw new Error("NavigationProvider is missing");
  return navigation;
}
