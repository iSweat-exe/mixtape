// What plays the tracks YouTube does not hand out directly.
import { useState } from "react";

import type { PlaybackTools as Tools } from "../../api/types";
import { useAsync } from "../../hooks/useAsync";
import { useServices } from "../../state/services";
import { Button } from "../../ui/Button";
import { Card } from "../../ui/layout";

export function PlaybackTools() {
  const { api, t, run } = useServices();
  const found = useAsync("tools", () => api.app.playbackTools(), { fresh: true });
  const [installed, setInstalled] = useState<Tools>();
  const [busy, setBusy] = useState(false);
  const tools = installed ?? found.data;

  function install() {
    setBusy(true);
    run(async () => {
      try {
        setInstalled(await api.app.installPlaybackTools());
      } finally {
        setBusy(false);
      }
    });
  }

  const version = (value: string | null) => value ?? t("toolMissing");
  return (
    <Card title={t("playbackTools")}>
      <p className="muted">{t("playbackToolsNote")}</p>
      {tools && (
        <dl className="facts">
          <div>
            <dt>yt-dlp</dt>
            <dd>{version(tools.ytDlp)}</dd>
          </div>
          <div>
            <dt>{t("jsRuntime")}</dt>
            <dd>{version(tools.runtime)}</dd>
          </div>
        </dl>
      )}
      <Button variant="primary" disabled={busy || tools?.canInstall === false} onClick={install}>
        {t(busy ? "installingTools" : "installTools")}
      </Button>
      {installed && <p role="status">{t("toolsInstalled")}</p>}
    </Card>
  );
}
