import { useState } from "react";

import type { SoundCloudSettings } from "../../api/types";
import { ServiceBadge } from "../../components/ServiceBadge";
import { searchable } from "../../lib/format";
import { useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Button } from "../../ui/Button";
import { Dropdown } from "../../ui/Dropdown";
import { SettingRow } from "../../ui/fields";
import { Card } from "../../ui/layout";

type Mode = SoundCloudSettings["mode"];

export function SoundCloudAccount() {
  const { api, t } = useServices();
  const { settings, reload } = useSettings();
  const [account, setAccount] = useState(settings.soundcloud);
  // Never read back: the secret stays in the vault of the system.
  const [secret, setSecret] = useState("");
  const [busy, setBusy] = useState(false);
  const [answer, setAnswer] = useState<string>();
  const connected = searchable(settings).includes("soundcloud");

  async function save() {
    setBusy(true);
    setAnswer(undefined);
    try {
      const found = await api.catalog.setSoundcloud(
        { ...account, client_id: account.client_id.trim() },
        secret,
      );
      setSecret("");
      reload();
      setAnswer(found === null ? t("soundcloudSavedOff") : t("soundcloudWorks", { count: found }));
    } catch (error) {
      reload();
      setAnswer(t("soundcloudFailed", { error: String(error) }));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Card
      title={<ServiceBadge provider="soundcloud" />}
      aside={
        <span className={connected ? "chip ok" : "chip"}>
          {t(connected ? "soundcloudConnected" : "notConnected")}
        </span>
      }
    >
      <p className="muted">{t("soundcloudNote")}</p>
      <SettingRow title={t("soundcloudMode")}>
        <Dropdown
          label={t("soundcloudMode")}
          value={account.mode}
          options={[
            { value: "off", label: t("disabled") },
            { value: "official", label: t("soundcloudOfficial") },
            { value: "web-client-id", label: t("soundcloudWeb") },
          ]}
          onChange={(mode) => setAccount({ ...account, mode: mode as Mode })}
        />
      </SettingRow>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        {account.mode !== "off" && (
          <input
            type="text"
            aria-label="Client ID"
            placeholder="Client ID"
            autoComplete="off"
            spellCheck={false}
            value={account.client_id}
            onChange={(event) => setAccount({ ...account, client_id: event.target.value })}
          />
        )}
        {account.mode === "official" && (
          <input
            type="password"
            aria-label="Client secret"
            placeholder={t("soundcloudSecret")}
            autoComplete="off"
            value={secret}
            onChange={(event) => setSecret(event.target.value)}
          />
        )}
        <div className="actions">
          <Button type="submit" variant="primary" disabled={busy}>
            {t(busy ? "soundcloudTesting" : "save")}
          </Button>
        </div>
      </form>
      {answer && <p role="status">{answer}</p>}
    </Card>
  );
}
