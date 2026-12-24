import { MOBILE } from "../../lib/platform";
import type { Background } from "../../api/types";
import { useServices } from "../../state/services";
import { type Theme, THEMES, useSettings } from "../../state/settings";
import { Slider, Toggle } from "../../ui/fields";
import { Card, Section } from "../../ui/layout";
import { Language } from "./Language";

const THEME_NAMES: Record<Theme, [name: string, kind: "dark" | "light"]> = {
  aurora: ["Aurora", "dark"],
  "bobine-dark": ["Bobine Dark", "dark"],
  "bobine-light": ["Bobine Light", "light"],
};

const BACKGROUNDS: Background[] = ["artwork", "image", "video", "visualizer", "gradient", "plain"];

export function Appearance() {
  return (
    <>
      <Themes />
      <Backgrounds />
      <Options />
      <Language />
    </>
  );
}

function Themes() {
  const { t } = useServices();
  const store = useSettings();
  return (
    <Section title={t("theme")}>
      <div className="options themes">
        {THEMES.map((theme) => (
          <button
            type="button"
            key={theme}
            className="option"
            aria-pressed={store.theme === theme}
            onClick={() => store.setTheme(theme)}
          >
            <strong>{THEME_NAMES[theme][0]}</strong>
            <small className="muted">{t(THEME_NAMES[theme][1])}</small>
          </button>
        ))}
      </div>
    </Section>
  );
}

function Backgrounds() {
  const { api, t, run } = useServices();
  const { settings, update } = useSettings();
  const { appearance } = settings;

  function choose(kind: Background) {
    if (kind !== "image" && kind !== "video") {
      update((s) => void (s.appearance.background = kind));
      return;
    }
    // A picture or a video needs its file first; choosing again replaces it.
    run(async () => {
      const path = await api.profile.chooseBackground(kind === "video");
      if (!path) return;
      update((s) => {
        s.appearance.background = kind;
        s.appearance[kind === "video" ? "video_path" : "image_path"] = path;
      });
    });
  }

  return (
    <Section title={t("background")} hint={t("backgroundNote")}>
      <div className="options backgrounds">
        {/* A phone gives no path to a chosen picture or video. */}
        {BACKGROUNDS.filter((kind) => !MOBILE || (kind !== "image" && kind !== "video")).map(
          (kind) => (
            <button
              type="button"
              key={kind}
              className="option"
              aria-pressed={(appearance.background ?? "artwork") === kind}
              onClick={() => choose(kind)}
            >
              <strong>{t(`background_${kind}`)}</strong>
              <small className="muted">{t(`background_${kind}_hint`)}</small>
            </button>
          ),
        )}
      </div>
      <div className="pair">
        <Slider
          label={t("dim")}
          min={0}
          max={1}
          step={0.05}
          value={appearance.dim}
          text={`${Math.round(appearance.dim * 100)} %`}
          fallback={0.35}
          onChange={(dim) => update((s) => void (s.appearance.dim = dim))}
        />
        <Slider
          label={t("blur")}
          min={0}
          max={60}
          value={appearance.blur}
          text={`${Math.round(appearance.blur)} px`}
          fallback={28}
          onChange={(blur) => update((s) => void (s.appearance.blur = blur))}
        />
      </div>
    </Section>
  );
}

function Options() {
  const { t } = useServices();
  const store = useSettings();
  const { appearance } = store.settings;
  return (
    <Card>
      <Toggle
        title={t("accentFromArtwork")}
        hint={t("accentFromArtworkHint")}
        checked={appearance.accent_from_artwork}
        onChange={(on) => store.update((s) => void (s.appearance.accent_from_artwork = on))}
      />
      <Toggle
        title={t("reduceMotion")}
        hint={t("reduceMotionHint")}
        checked={appearance.reduce_motion}
        onChange={(on) => store.update((s) => void (s.appearance.reduce_motion = on))}
      />
      <Toggle
        title={t("followSystem")}
        hint={t("followSystemHint")}
        checked={store.followSystem}
        onChange={store.setFollowSystem}
      />
    </Card>
  );
}
