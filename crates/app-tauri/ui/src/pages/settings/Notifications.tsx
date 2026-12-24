import type { NotificationSettings } from "../../api/types";
import { useRecentNotices } from "../../state/integrations";
import { useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Button } from "../../ui/Button";
import { Toggle } from "../../ui/fields";
import { Card } from "../../ui/layout";

const WHEN = [
  ["friend_joined", "noticeWhenJoined"],
  ["new_tracks", "noticeWhenAdded"],
  ["connection_lost", "noticeWhenOffline"],
  ["quiet_while_playing", "noticeQuiet"],
] as const satisfies readonly (readonly [keyof NotificationSettings, string])[];

export function Notifications() {
  const { api, t, run } = useServices();
  const { settings, update } = useSettings();
  const recent = useRecentNotices();
  return (
    <>
      <Card title={t("noticeWhen")}>
        {WHEN.map(([key, label]) => (
          <Toggle
            key={key}
            title={t(label)}
            hint={t(`${label}Hint`)}
            checked={settings.notifications[key]}
            onChange={(on) => update((s) => void (s.notifications[key] = on))}
          />
        ))}
      </Card>
      <Card title={t("noticeRecent")}>
        {recent.length === 0 && <p className="muted">{t("noticeNone")}</p>}
        <ul className="notices">
          {recent.map((sent) => (
            <li key={sent.id}>
              <strong>{sent.title}</strong>
              <span className="muted">{sent.body}</span>
            </li>
          ))}
        </ul>
        <div className="actions">
          <Button onClick={() => run(() => api.integrations.notify("Mixtape", t("noticeTest")))}>
            {t("noticeSendTest")}
          </Button>
        </div>
      </Card>
    </>
  );
}
