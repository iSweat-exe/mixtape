import { useSystemFailures } from "../../state/integrations";
import { useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Toggle } from "../../ui/fields";
import { Card } from "../../ui/layout";

export function System() {
  const { t } = useServices();
  const { settings, update } = useSettings();
  const failures = useSystemFailures();
  const { system } = settings;
  const problem = (error: string | null | undefined) =>
    error && (
      <p className="error" role="alert">
        {t("systemRefused", { error })}
      </p>
    );
  return (
    <>
      <Card>
        <Toggle
          title={t("keepHistory")}
          hint={t("keepHistoryHint")}
          checked={system.history}
          onChange={(on) => update((s) => void (s.system.history = on))}
        />
      </Card>
      {/* Phones have their own media controls, always on. */}
      <div className="desktop-only">
        <Card title={t("systemControls")}>
          <Toggle
            title={t("mediaKeys")}
            hint={t("mediaKeysHint")}
            checked={system.media_keys}
            onChange={(on) => update((s) => void (s.system.media_keys = on))}
          />
          {problem(failures?.mediaKeys)}
          <Toggle
            title={t("trayIcon")}
            hint={t("trayIconHint")}
            checked={system.tray_icon}
            onChange={(on) => update((s) => void (s.system.tray_icon = on))}
          />
          {problem(failures?.trayIcon)}
          <Toggle
            title={t("globalShortcuts")}
            hint={t("globalShortcutsHint")}
            checked={system.global_shortcuts}
            onChange={(on) => update((s) => void (s.system.global_shortcuts = on))}
          />
          {problem(failures?.globalShortcuts)}
        </Card>
      </div>
    </>
  );
}
