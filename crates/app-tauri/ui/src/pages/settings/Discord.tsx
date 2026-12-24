import type { DiscordSettings, Track } from "../../api/types";
import { useAsync } from "../../hooks/useAsync";
import { listening, presenceTexts } from "../../state/integrations";
import { useCurrentTrack, usePlayer, useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Cover } from "../../ui/Cover";
import { Toggle } from "../../ui/fields";
import { Card } from "../../ui/layout";

type Choice = Exclude<keyof DiscordSettings, "enabled">;

const SHOWN = [
  ["show_title", "presenceTitle"],
  ["show_artist", "presenceArtist"],
  ["show_artwork", "presenceArtwork"],
  ["show_progress", "presenceProgress"],
  ["show_service", "presenceService"],
  ["show_link", "presenceLink"],
] as const satisfies readonly (readonly [Choice, string])[];

const BEHAVIOUR = [
  ["keep_when_paused", "presenceKeepPaused"],
  ["share_local_files", "presenceShareLocal"],
] as const satisfies readonly (readonly [Choice, string])[];

export function Discord() {
  const { api, t } = useServices();
  const { settings, update } = useSettings();
  const { discord } = settings;
  const available = useAsync("discord", () => api.integrations.discordAvailable());
  const usable = available.data === true;
  const toggles = (list: typeof SHOWN | typeof BEHAVIOUR) =>
    list.map(([key, label]) => (
      <Toggle
        key={key}
        title={t(label)}
        hint={t(`${label}Hint`)}
        checked={discord[key]}
        disabled={!usable || !discord.enabled}
        onChange={(on) => update((s) => void (s.discord[key] = on))}
      />
    ));
  return (
    <>
      <Card title="Discord Rich Presence">
        <p className="muted">{t("presenceIntro")}</p>
        <Toggle
          title={t("presenceEnable")}
          hint={t("presenceEnableHint")}
          checked={discord.enabled}
          disabled={!usable}
          onChange={(on) => update((s) => void (s.discord.enabled = on))}
        />
        {available.data === false && <p role="status">{t("presenceUnavailable")}</p>}
      </Card>
      <Preview />
      <Card title={t("presenceShow")}>{toggles(SHOWN)}</Card>
      <Card title={t("presenceBehaviour")}>{toggles(BEHAVIOUR)}</Card>
    </>
  );
}

/** How the activity would look, with the current track or a sample. */
function Preview() {
  const { api, player, t } = useServices();
  const { discord } = useSettings().settings;
  const current = useCurrentTrack();
  const playing = usePlayer((s) => s.playing);
  const track: Track = current ?? {
    provider: "ytmusic",
    id: "sample",
    title: t("presenceSampleTitle"),
    artist: t("presenceSampleArtist"),
    durationMs: 225_000,
    artworkUrl: null,
    isrc: null,
  };
  const key = `presence:${JSON.stringify([discord, track.provider, track.id, playing])}`;
  const card = useAsync(
    key,
    () =>
      api.integrations.discordPresence(
        listening(track, current ? player.get() : { ...player.get(), playing: true }),
        presenceTexts(t, track),
        discord,
        true,
      ),
    { keepPrevious: true },
  ).data;
  return (
    <Card title={t("presencePreview")}>
      {card ? (
        <div className="presence">
          <Cover url={card.artwork} />
          <div className="names">
            <small className="muted">{t("presenceListening")}</small>
            <strong>{card.details}</strong>
            {card.state && <span>{card.state}</span>}
            {card.smallText && <small className="muted">{card.smallText}</small>}
            {card.progress && <i className="presence-progress" aria-hidden="true" />}
            {card.button && <span className="presence-button">{card.button}</span>}
          </div>
        </div>
      ) : (
        <p className="muted">{t("presenceNothing")}</p>
      )}
    </Card>
  );
}
