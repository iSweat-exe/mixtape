// `settings.toml`, and the look of the window that follows from it.
import {
  createContext,
  type ReactNode,
  use,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";

import type { Settings } from "../api/types";
import { useArtworkAccent } from "../hooks/useArtworkAccent";
import { useAsync } from "../hooks/useAsync";
import { useSubscription } from "../hooks/useSubscription";
import { inkOn } from "../lib/color";
import { load, save } from "../lib/storage";
import { useCurrentTrack, useServices } from "./services";

export const THEMES = ["aurora", "bobine-dark", "bobine-light"] as const;
export type Theme = (typeof THEMES)[number];

interface SettingsStore {
  settings: Settings;
  signedIn: boolean;
  update: (change: (draft: Settings) => void) => void;
  reload: () => void;
  theme: Theme;
  setTheme: (theme: Theme) => void;
  followSystem: boolean;
  setFollowSystem: (follow: boolean) => void;
}

const Context = createContext<SettingsStore | null>(null);
/** Dragging a slider changes a setting many times: it is written once it settles. */
const SAVE_AFTER_MS = 250;
const LIGHT = "(prefers-color-scheme: light)";

function useSystemIsLight(): boolean {
  return useSyncExternalStore(
    (listener) => {
      const query = window.matchMedia(LIGHT);
      query.addEventListener("change", listener);
      return () => query.removeEventListener("change", listener);
    },
    () => window.matchMedia(LIGHT).matches,
  );
}

export function SettingsProvider({ children }: { children: ReactNode }) {
  const { api, run } = useServices();
  const loaded = useAsync("settings", () => api.app.settings());
  // Shown at once, while the change is being saved.
  const [edited, setEdited] = useState<Settings>();
  const saving = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [theme, setTheme] = useState<Theme>(() => (load("theme") as Theme) || "bobine-dark");
  const [followSystem, setFollow] = useState(() => load("follow-system") === "true");
  const systemIsLight = useSystemIsLight();
  const artwork = useCurrentTrack()?.artworkUrl ?? null;
  const settings = edited ?? loaded.data?.settings;
  const accent = useArtworkAccent(settings?.appearance.accent_from_artwork ? artwork : null);

  const shown: Theme = followSystem ? (systemIsLight ? "bobine-light" : "bobine-dark") : theme;
  const reduceMotion = settings?.appearance.reduce_motion ?? false;

  useEffect(() => {
    const root = document.documentElement;
    root.dataset.theme = shown;
    root.dataset.reduceMotion = String(reduceMotion);
    // The cover's colour replaces the accent and tints every surface.
    root.toggleAttribute("data-tinted", accent !== null);
    if (accent) {
      root.style.setProperty("--accent", accent);
      root.style.setProperty("--on-accent", inkOn(accent));
    } else {
      root.style.removeProperty("--accent");
      root.style.removeProperty("--on-accent");
    }
  }, [shown, reduceMotion, accent]);

  // Another device changed a setting. A change being made here is saved first: it is the last.
  useSubscription(api.library.onReceived, () => {
    if (saving.current !== undefined) return;
    run(async () => {
      const fresh = await api.app.settings();
      if (saving.current === undefined) setEdited(fresh.settings);
    });
  });

  if (!settings) return loaded.error ? <p role="alert">{loaded.error}</p> : null;

  const store: SettingsStore = {
    settings,
    signedIn: loaded.data?.signed_in ?? false,
    update: (change) => {
      const next = structuredClone(settings);
      change(next);
      setEdited(next);
      clearTimeout(saving.current);
      saving.current = setTimeout(() => {
        saving.current = undefined;
        run(() => api.app.setSettings(next));
      }, SAVE_AFTER_MS);
    },
    reload: () => {
      setEdited(undefined);
      loaded.reload();
    },
    theme: shown,
    setTheme: (next) => {
      save("theme", next);
      save("follow-system", "false");
      setTheme(next);
      setFollow(false);
    },
    followSystem,
    setFollowSystem: (follow) => {
      save("follow-system", String(follow));
      setFollow(follow);
    },
  };
  return <Context value={store}>{children}</Context>;
}

export function useSettings(): SettingsStore {
  const store = use(Context);
  if (!store) throw new Error("SettingsProvider is missing");
  return store;
}
