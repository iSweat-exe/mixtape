// What leaves the window while the application runs: system notifications and Discord.
import {
  createContext,
  type ReactNode,
  use,
  useEffect,
  useEffectEvent,
  useRef,
  useState,
} from "react";

import type { Listening, Notice, PresenceTexts, Track } from "../api/types";
import type { Translate } from "../i18n";
import { serviceName } from "../lib/format";
import { useCurrentTrack, usePlayer, useServices } from "./services";
import { useSettings } from "./settings";

export interface Sent {
  id: number;
  title: string;
  body: string;
}

const Context = createContext<Sent[]>([]);
const RECENT = 5;
/** Waits for a burst of changes (a skip, a seek) to end before telling Discord. */
const PRESENCE_AFTER_MS = 400;

export function IntegrationsProvider({ children }: { children: ReactNode }) {
  usePresence();
  return <Context value={useNotifications()}>{children}</Context>;
}

/** The last notifications, newest first. */
export function useRecentNotices(): Sent[] {
  return use(Context);
}

function wording(notice: Notice, t: Translate): [title: string, body: string] {
  switch (notice.kind) {
    case "joined":
      return [
        t("noticeJoined", { name: notice.name, playlist: notice.playlist }),
        t("noticeJoinedBody"),
      ];
    case "added": {
      const [a = "", b = ""] = notice.titles;
      const list =
        notice.count === 1
          ? a
          : notice.count === 2
            ? t("noticeTwo", { a, b })
            : t("noticeMany", { a, b, count: notice.count - 2 });
      const title = notice.count === 1 ? "noticeAddedOne" : "noticeAdded";
      return [
        t(title, { name: notice.name, count: notice.count }),
        t("noticeAddedBody", { list, playlist: notice.playlist }),
      ];
    }
    case "offline":
      return [t("noticeOffline"), t("noticeOfflineBody", { count: notice.unsent })];
  }
}

function useNotifications(): Sent[] {
  const { api, player, t, run } = useServices();
  const { notifications } = useSettings().settings;
  const [recent, setRecent] = useState<Sent[]>([]);
  const next = useRef(0);

  const receive = useEffectEvent((notice: Notice) => {
    const [title, body] = wording(notice, t);
    next.current += 1;
    const sent = { id: next.current, title, body };
    setRecent((before) => [sent, ...before].slice(0, RECENT));
    if (notifications.quiet_while_playing && player.get().playing) return;
    run(() => api.integrations.notify(title, body));
  });

  useEffect(() => {
    const stop = api.integrations.onNotice((notice) => receive(notice));
    return () => void stop.then((unsubscribe) => unsubscribe());
  }, [api]);

  return recent;
}

/** What Discord is given to show for `track`. */
export function listening(
  track: Track,
  state: { playing: boolean; positionMs: number; durationMs: number | null },
): Listening {
  return {
    track,
    service: serviceName(track.provider),
    playing: state.playing,
    positionMs: state.positionMs,
    durationMs: state.durationMs ?? track.durationMs ?? 0,
  };
}

export function presenceTexts(t: Translate, track: Track | null): PresenceTexts {
  return {
    hiddenTitle: t("presenceHiddenTitle"),
    paused: t("presencePaused"),
    button: t("presenceButton", { service: serviceName(track?.provider ?? "ytmusic") }),
  };
}

function usePresence() {
  const { api, player, t, language } = useServices();
  const { discord } = useSettings().settings;
  const track = useCurrentTrack();
  const playing = usePlayer((s) => s.playing);
  // Moves every few seconds, and at once on a seek: enough to keep the progress bar right.
  const moment = usePlayer((s) => Math.floor(s.positionMs / 5000));
  // A track resumed at launch, while paused, is not a listen yet.
  const armed = useRef(false);

  const send = useEffectEvent(() => {
    const shown = discord.enabled && armed.current && track;
    const state = player.get();
    // Without Discord there is nothing to do, and nothing to complain about.
    void api.integrations
      .discordPresence(
        shown ? listening(track, state) : null,
        presenceTexts(t, track),
        discord,
        false,
      )
      .catch(() => {});
  });

  useEffect(() => {
    if (playing) armed.current = true;
    const timer = setTimeout(send, PRESENCE_AFTER_MS);
    return () => clearTimeout(timer);
  }, [track?.provider, track?.id, playing, moment, discord, language]);
}
