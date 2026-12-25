import type { Settings } from "../../api/types";
import { useAsync } from "../../hooks/useAsync";
import { useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Select, Slider, Toggle } from "../../ui/fields";
import { Card, Section } from "../../ui/layout";
import { Equalizer } from "./Equalizer";
import { PlaybackTools } from "./PlaybackTools";

export function Playback() {
  const { api, t } = useServices();
  const { settings, update } = useSettings();
  const outputs = useAsync("outputs", () => api.app.outputs(), { fresh: true });
  const audio = settings.audio;
  const set = (change: (audio: Settings["audio"]) => void) => update((s) => change(s.audio));
  return (
    <Section title={t("tab_playback")} hint={t("playbackNote")}>
      <Card title={t("crossfade")}>
        <Toggle
          title={t("crossfadeTitle")}
          hint={t("crossfadeHint")}
          checked={audio.crossfade}
          onChange={(on) => set((a) => void (a.crossfade = on))}
        />
        <Slider
          label={t("length")}
          min={1}
          max={12}
          value={audio.crossfade_secs}
          fallback={5}
          disabled={!audio.crossfade}
          text={`${audio.crossfade_secs} s`}
          onChange={(secs) => set((a) => void (a.crossfade_secs = secs))}
        />
      </Card>
      <Equalizer />
      <Card title={t("sound")}>
        <Toggle
          title={t("limiter")}
          hint={t("limiterHint")}
          checked={audio.limiter}
          onChange={(on) => set((a) => void (a.limiter = on))}
        />
        <Toggle
          title={t("normalize")}
          hint={t("normalizeHint")}
          checked={audio.normalize}
          onChange={(on) => set((a) => void (a.normalize = on))}
        />
        <Toggle
          title={t("radio")}
          hint={t("radioHint")}
          checked={audio.keep_playing}
          onChange={(on) => set((a) => void (a.keep_playing = on))}
        />
        <Slider
          label={t("speed")}
          min={0.5}
          max={2}
          step={0.05}
          value={audio.speed}
          fallback={1}
          text={`${audio.speed.toFixed(2)} ×`}
          onChange={(speed) => set((a) => void (a.speed = speed))}
        />
        <div className="desktop-only">
          <Toggle
            title={t("preservePitch")}
            checked={audio.preserve_pitch}
            onChange={(on) => set((a) => void (a.preserve_pitch = on))}
          />
          <Slider
            label={t("pitch")}
            min={-12}
            max={12}
            value={audio.semitones}
            fallback={0}
            text={String(audio.semitones)}
            onChange={(semitones) => set((a) => void (a.semitones = semitones))}
          />
          <Select
            label={t("output")}
            value={audio.output ?? ""}
            options={[
              { value: "", label: t("systemOutput") },
              ...(outputs.data ?? []).map((name) => ({ value: name, label: name })),
            ]}
            onChange={(name) => set((a) => void (a.output = name || null))}
          />
        </div>
      </Card>
      <div className="desktop-only">
        <PlaybackTools />
      </div>
    </Section>
  );
}
