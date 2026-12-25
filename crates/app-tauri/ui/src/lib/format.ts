/** `3:05`, `1:02:07`; a dash when unknown. */
import type { Settings } from "../api/types";

export function duration(ms: number | null): string {
  if (ms === null) return "-";
  const total = Math.floor(ms / 1000);
  const seconds = String(total % 60).padStart(2, "0");
  const minutes = Math.floor(total / 60) % 60;
  const hours = Math.floor(total / 3600);
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, "0")}:${seconds}`
    : `${minutes}:${seconds}`;
}

/** `5 minutes ago`, in the language of the interface. */
export function ago(at: number, now: number, language: string): string {
  const text = new Intl.RelativeTimeFormat(language === "system" ? undefined : language, {
    numeric: "auto",
  });
  const minutes = Math.min(0, Math.round((at - now) / 60_000));
  if (minutes > -60) return text.format(minutes, "minute");
  if (minutes > -24 * 60) return text.format(Math.round(minutes / 60), "hour");
  return text.format(Math.round(minutes / 60 / 24), "day");
}

export const SERVICES = ["spotify", "ytmusic", "soundcloud", "deezer"] as const;
export type Service = (typeof SERVICES)[number];

/** Services that can be searched with these settings. */
export function searchable(
  settings: Pick<Settings, "deezer" | "soundcloud">,
  spotify = false,
): Service[] {
  const { deezer, soundcloud } = settings;
  return [
    ...(spotify ? (["spotify"] as const) : []),
    "ytmusic",
    ...(soundcloud.mode !== "off" && soundcloud.client_id ? (["soundcloud"] as const) : []),
    ...(deezer.enabled ? (["deezer"] as const) : []),
  ];
}

const NAMES: Record<string, string> = {
  spotify: "Spotify",
  ytmusic: "YouTube Music",
  soundcloud: "SoundCloud",
  deezer: "Deezer",
};

export function serviceName(provider: string): string {
  return NAMES[provider] ?? provider;
}
