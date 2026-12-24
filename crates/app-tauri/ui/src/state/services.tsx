// What every screen needs: the application, the translations and error reporting.
import { createContext, type ReactNode, use, useState, useSyncExternalStore } from "react";

import type { Api } from "../api/api";
import type { Snapshot } from "../api/types";
import { type Language, type Translate, translator } from "../i18n";
import { load, save } from "../lib/storage";
import { createPlayerStore, type PlayerStore } from "./playerStore";

interface Services {
  api: Api;
  player: PlayerStore;
  t: Translate;
  language: Language;
  setLanguage: (language: Language) => void;
  /** Runs an action and shows why it failed, if it does. */
  run: (action: () => Promise<unknown>) => void;
  notify: (message: string) => void;
  message: string | null;
  /** What `useAsync` loaded, by key. */
  cache: Map<string, unknown>;
  /** Goes up when the profile photo changes, so that every avatar loads it again. */
  photoRevision: number;
  photoChanged: () => void;
}

const Context = createContext<Services | null>(null);

export function ServicesProvider({ api, children }: { api: Api; children: ReactNode }) {
  const [player] = useState(() => createPlayerStore(api.player));
  const [cache] = useState(() => new Map<string, unknown>());
  const [language, setChoice] = useState<Language>(
    () => (load("language") as Language) || "system",
  );
  const [photoRevision, setPhotoRevision] = useState(0);
  const [message, setMessage] = useState<string | null>(null);

  const notify = (text: string) => {
    setMessage(text);
    setTimeout(() => setMessage((current) => (current === text ? null : current)), 6000);
  };
  const services: Services = {
    api,
    player,
    t: translator(language === "system" ? navigator.language : language),
    language,
    setLanguage: (next) => {
      save("language", next);
      setChoice(next);
    },
    run: (action) => void action().catch((error: unknown) => notify(String(error))),
    notify,
    message,
    cache,
    photoRevision,
    photoChanged: () => setPhotoRevision((n) => n + 1),
  };
  return <Context value={services}>{children}</Context>;
}

export function useServices(): Services {
  const services = use(Context);
  if (!services) throw new Error("ServicesProvider is missing");
  return services;
}

/** One value of the playback state. `select` must return a value already held by the state. */
export function usePlayer<T>(select: (state: Snapshot) => T): T {
  const { player } = useServices();
  return useSyncExternalStore(player.subscribe, () => select(player.get()));
}

export function useCurrentTrack() {
  return usePlayer((s) => (s.current === null ? null : (s.queue[s.current] ?? null)));
}
