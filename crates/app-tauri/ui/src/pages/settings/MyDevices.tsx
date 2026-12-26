// The person's other devices, kept alike by themselves.
import { useState } from "react";

import type { OwnDevice } from "../../api/types";
import { useAsync } from "../../hooks/useAsync";
import { ago } from "../../lib/format";
import { useLibrary } from "../../state/library";
import { useServices } from "../../state/services";
import { Button } from "../../ui/Button";
import { Card } from "../../ui/layout";

const SYSTEMS: Record<string, string> = {
  windows: "Windows",
  macos: "macOS",
  linux: "Linux",
  android: "Android",
  ios: "iPhone",
};

export function MyDevices() {
  const { api, t, run, language } = useServices();
  const { revision } = useLibrary();
  const devices = useAsync("own-devices", () => api.devices.list(), { revision, fresh: true });
  const [busy, setBusy] = useState(false);
  const list = devices.data ?? [];
  const when = (device: OwnDevice) =>
    device.syncedAt === null
      ? t("deviceNeverSynced")
      : t("deviceSynced", { when: ago(device.syncedAt, Date.now(), language) });
  return (
    <Card title={t("myDevices")}>
      <p className="muted">{t("myDevicesNote")}</p>
      {list.length > 0 ? (
        <ul className="devices">
          {list.map((device) => (
            <li key={device.id}>
              <span>{SYSTEMS[device.system] ?? t("unknownDevice")}</span>
              <span className="muted">{when(device)}</span>
            </li>
          ))}
        </ul>
      ) : (
        <p>{t("noDevices")}</p>
      )}
      {list.length > 0 && (
        <div className="actions">
          <Button
            disabled={busy}
            onClick={() =>
              run(async () => {
                setBusy(true);
                try {
                  if ((await api.devices.sync()) === 0) throw new Error(t("noDeviceReached"));
                } finally {
                  setBusy(false);
                  devices.reload();
                }
              })
            }
          >
            {t(busy ? "syncing" : "syncNow")}
          </Button>
        </div>
      )}
    </Card>
  );
}
