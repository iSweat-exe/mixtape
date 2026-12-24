// The computer's side of pairing: the code a phone scans to receive this profile.
import { useEffect, useState } from "react";

import type { PairingCode, PairingState } from "../../api/types";
import { useServices } from "../../state/services";
import { Button } from "../../ui/Button";
import { TextField } from "../../ui/fields";
import { Card } from "../../ui/layout";

const OVER = {
  done: "pairingDone",
  refused: "pairingRefused",
  expired: "pairingExpired",
} as const;

export function AddDevice() {
  const { api, t, run } = useServices();
  const [code, setCode] = useState<PairingCode>();
  const [status, setStatus] = useState<PairingState>({ state: "closed" });
  const [starting, setStarting] = useState(false);

  const open = code !== undefined && ["waiting", "asking", "sending"].includes(status.state);
  useEffect(() => {
    if (!open) return;
    const timer = setInterval(() => void api.pairing.state().then(setStatus, () => {}), 500);
    return () => clearInterval(timer);
  }, [api, open]);
  // Leaving the page withdraws the code.
  useEffect(() => () => void api.pairing.stop().catch(() => {}), [api]);

  const start = () =>
    run(async () => {
      setStarting(true);
      try {
        setCode(await api.pairing.start());
        setStatus({ state: "waiting" });
      } finally {
        setStarting(false);
      }
    });
  const close = () =>
    run(async () => {
      await api.pairing.stop();
      setCode(undefined);
      setStatus({ state: "closed" });
    });

  return (
    <Card title={t("addDevice")}>
      <p className="muted">{t("addDeviceNote")}</p>
      {code && status.state === "waiting" && (
        <div className="pairing">
          <img
            className="pairing-qr"
            alt={t("pairingQr")}
            src={`data:image/svg+xml;utf8,${encodeURIComponent(code.image)}`}
          />
          <p>{t("pairingScanHint")}</p>
          <TextField
            label={t("pairingLink")}
            value={code.link}
            readOnly
            onFocus={(event) => event.target.select()}
          />
          <Button onClick={() => run(() => navigator.clipboard.writeText(code.link))}>
            {t("copy")}
          </Button>
        </div>
      )}
      {status.state === "asking" && (
        <div className="pairing" role="status">
          <p>{t("pairingAsk")}</p>
          <p className="pairing-digits">{status.code}</p>
          <div className="actions">
            <Button variant="primary" onClick={() => run(() => api.pairing.answer(true))}>
              {t("pairingAccept")}
            </Button>
            <Button onClick={() => run(() => api.pairing.answer(false))}>
              {t("pairingRefuse")}
            </Button>
          </div>
        </div>
      )}
      {status.state === "sending" && <p role="status">{t("pairingSending")}</p>}
      {(status.state === "done" || status.state === "refused" || status.state === "expired") && (
        <p role="status">{t(OVER[status.state])}</p>
      )}
      {status.state === "failed" && <p role="alert">{status.message}</p>}
      <div className="actions">
        {open ? (
          <Button onClick={close}>{t("cancel")}</Button>
        ) : (
          <Button variant="primary" disabled={starting} onClick={start}>
            {t(starting ? "pairingStarting" : "addDeviceButton")}
          </Button>
        )}
      </div>
    </Card>
  );
}
