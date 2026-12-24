import { useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Toggle } from "../../ui/fields";
import { Card } from "../../ui/layout";

export function System() {
  const { t } = useServices();
  const { settings, update } = useSettings();
  return (
    <>
      <Card>
        <Toggle
          title={t("keepHistory")}
          hint={t("keepHistoryHint")}
          checked={settings.system.history}
          onChange={(on) => update((s) => void (s.system.history = on))}
        />
      </Card>
      <div className="desktop-only">
        <p className="muted">{t("systemUnavailable")}</p>
      </div>
    </>
  );
}
