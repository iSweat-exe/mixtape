import { useState } from "react";

import { useAsync } from "../../hooks/useAsync";
import { useLibrary } from "../../state/library";
import { useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Button } from "../../ui/Button";
import { TextField, Toggle } from "../../ui/fields";
import { Icon } from "../../ui/Icon";
import { Card, Loaded } from "../../ui/layout";

export function Network({ profile }: { profile: string }) {
  return (
    <>
      <Diagnostic />
      <Sharing profile={profile} />
    </>
  );
}

function Diagnostic() {
  const { api, t } = useServices();
  const { revision } = useLibrary();
  const diagnostics = useAsync("diagnostics", () => api.app.diagnostics(), {
    revision,
    fresh: true,
  });
  return (
    <Card title={t("diagnostic")}>
      <p className="muted">{t("diagnosticNote")}</p>
      <Loaded from={diagnostics}>
        {(rows) => {
          const found = Object.fromEntries(rows);
          const online = found.online === "true" || found.online === "yes";
          return (
            <>
              <p className={online ? "status ok" : "status"}>
                <Icon name={online ? "check" : "warning"} />
                <strong>{t(online ? "everythingWorks" : "offlineState")}</strong>
              </p>
              <div className="desktop-only">
                <div className="stats">
                  <Stat label={t("diag_relay")} value={found.relay || t("notConnected")} />
                  <Stat label={t("peers")} value={found.peers ?? "0"} />
                  <Stat label={t("diag_device")} value={found.device ?? ""} />
                </div>
              </div>
            </>
          );
        }}
      </Loaded>
      <Button variant="primary" onClick={diagnostics.reload}>
        {t("runDiagnostic")}
      </Button>
    </Card>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="stat">
      <span className="muted">{label}</span>
      <strong title={value}>{value}</strong>
    </div>
  );
}

function Sharing({ profile }: { profile: string }) {
  const { api, t, run } = useServices();
  const { settings, update, reload } = useSettings();
  const { relay, dns, pseudo, offline } = settings.network;
  const [relays, setRelays] = useState(
    relay.mode === "custom"
      ? (relay.urls ?? []).join(", ")
      : relay.mode === "disabled"
        ? "off"
        : "",
  );
  const [host, setHost] = useState(
    dns.mode === "custom" ? (dns.host ?? "") : dns.mode === "disabled" ? "off" : "",
  );
  const [name, setName] = useState(pseudo);
  const [busy, setBusy] = useState(false);
  return (
    <Card title={t("tab_network")}>
      <Toggle
        title={t("workOffline")}
        checked={offline}
        onChange={(on) => update((s) => void (s.network.offline = on))}
      />
      <div className="desktop-only">
        <div className="pair">
          <TextField
            label={t("relays")}
            value={relays}
            placeholder={t("relaysDefault")}
            onChange={(event) => setRelays(event.target.value)}
          />
          <TextField
            label={t("dnsDirectory")}
            value={host}
            placeholder="dns.iroh.link"
            onChange={(event) => setHost(event.target.value)}
          />
        </div>
        <p className="muted">{t("networkNote")}</p>
      </div>
      <TextField
        label={t("memberName")}
        value={name}
        placeholder={profile}
        onChange={(event) => setName(event.target.value)}
      />
      <Button
        variant="primary"
        disabled={busy}
        onClick={() => {
          setBusy(true);
          run(async () => {
            try {
              await api.app.applyNetwork(relays, host, name);
              reload();
            } finally {
              setBusy(false);
            }
          });
        }}
      >
        {t("applyNetwork")}
      </Button>
    </Card>
  );
}
