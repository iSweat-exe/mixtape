import { useAsync } from "../../hooks/useAsync";
import { useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Button } from "../../ui/Button";
import { Select, Slider, Toggle } from "../../ui/fields";
import { Card } from "../../ui/layout";

const BANDS = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
const RANGE = 12;
const db = (value: number) => `${value > 0 ? "+" : ""}${Math.round(value * 10) / 10} dB`;

export function Equalizer() {
  const { api, t } = useServices();
  const { settings, update } = useSettings();
  const presets = useAsync("presets", () => api.app.equalizerPresets());
  const eq = settings.audio.equalizer;
  const current = presets.data?.find((p) => p.gains_db.every((gain, i) => gain === eq.gains_db[i]));

  function apply(id: string) {
    const preset = presets.data?.find((p) => p.id === id);
    if (!preset) return;
    update((s) => {
      s.audio.equalizer = {
        enabled: id !== "flat",
        preamp_db: preset.preamp_db,
        gains_db: preset.gains_db,
      };
    });
  }

  const band = (index: number, gain: number) =>
    update((s) => {
      s.audio.equalizer.gains_db[index] = gain;
      s.audio.equalizer.enabled = true;
    });

  return (
    <Card title={t("equalizer")}>
      <Toggle
        title={t("enableEqualizer")}
        hint={t("equalizerHint")}
        checked={eq.enabled}
        onChange={(on) => update((s) => void (s.audio.equalizer.enabled = on))}
      />
      <div className="actions">
        <Select
          label={t("preset")}
          value={current?.id ?? "custom"}
          onChange={apply}
          options={[
            ...(presets.data ?? []).map((p) => ({ value: p.id, label: p.id })),
            ...(current ? [] : [{ value: "custom", label: t("custom") }]),
          ]}
        />
        <Button onClick={() => apply("flat")}>{t("reset")}</Button>
      </div>
      <div className="bands">
        {BANDS.map((name, index) => (
          <label key={name} onDoubleClick={() => band(index, 0)}>
            <output>{db(eq.gains_db[index] ?? 0)}</output>
            <input
              type="range"
              min={-RANGE}
              max={RANGE}
              step={0.5}
              value={eq.gains_db[index] ?? 0}
              aria-label={`${name} Hz`}
              onChange={(event) => band(index, Number(event.target.value))}
            />
            <span>{name}</span>
          </label>
        ))}
      </div>
      <Slider
        label={t("preamp")}
        min={-RANGE}
        max={RANGE}
        step={0.5}
        value={eq.preamp_db}
        text={db(eq.preamp_db)}
        onChange={(gain) => update((s) => void (s.audio.equalizer.preamp_db = gain))}
      />
    </Card>
  );
}
