// A newer version was published. Asked once per launch; without a network, nothing is said.
import { useState } from "react";

import { useAsync } from "../hooks/useAsync";
import { load, save } from "../lib/storage";
import { useServices } from "../state/services";
import { Button, IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";

const DISMISSED = "dismissed-version";

export function UpdateBanner() {
  const { api, t, run } = useServices();
  const update = useAsync("update", () => api.app.checkUpdate()).data;
  const [dismissed, setDismissed] = useState(() => load(DISMISSED));
  if (!update || update.version === dismissed) return null;
  return (
    <aside className="banner" role="status">
      <Icon name="info" />
      <div>
        <strong>{t("updateAvailable", { version: update.version })}</strong>
        <p className="muted">{t(update.ready ? "updateReady" : "updateBody")}</p>
      </div>
      {update.ready ? (
        <Button variant="primary" onClick={() => run(() => api.app.installUpdate())}>
          {t("updateRestart")}
        </Button>
      ) : (
        <Button onClick={() => run(() => api.app.openRelease(update.url))}>{t("download")}</Button>
      )}
      <IconButton
        icon="close"
        label={t("later")}
        onClick={() => {
          save(DISMISSED, update.version);
          setDismissed(update.version);
        }}
      />
    </aside>
  );
}
