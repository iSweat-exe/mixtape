// The phone's side of pairing: reads the code of a computer and receives its profile.
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

import { useServices } from "../../state/services";
import { Button } from "../../ui/Button";
import { TextField } from "../../ui/fields";
import { Card } from "../../ui/layout";

type Step = "idle" | "scanning" | "connecting";

/** `fresh` is a phone that has nothing yet: there is nothing to warn about. */
export function FromComputer({ fresh = false }: { fresh?: boolean }) {
  const { api, t } = useServices();
  const [link, setLink] = useState("");
  const [step, setStep] = useState<Step>("idle");
  const [code, setCode] = useState<string>();
  const [error, setError] = useState<string>();
  // A scan the person closed fails: that is not an error to show.
  const cancelled = useRef(false);

  useEffect(() => {
    const subscription = api.pairing.onCode(setCode);
    return () => void subscription.then((stop) => stop());
  }, [api]);

  const receive = async (text: string) => {
    if (!fresh && !(await api.app.confirm(t("pairingWarning")))) return;
    setCode(undefined);
    setStep("connecting");
    await api.pairing.receive(text);
  };
  const attempt = (action: () => Promise<void>) => {
    setError(undefined);
    cancelled.current = false;
    void action()
      .catch((failure: unknown) => {
        if (!cancelled.current) setError(String(failure));
      })
      .finally(() => setStep("idle"));
  };
  const scan = () =>
    attempt(async () => {
      setStep("scanning");
      const text = await api.pairing.scan();
      setStep("idle");
      await receive(text);
    });

  return (
    <Card title={t("fromComputer")}>
      <p className="muted">{t("fromComputerNote")}</p>
      {step === "connecting" ? (
        <div className="pairing" role="status">
          <p>{t(code ? "pairingCompare" : "pairingConnecting")}</p>
          {code && <p className="pairing-digits">{code}</p>}
        </div>
      ) : (
        <>
          <Button variant="primary" onClick={scan}>
            {t("pairingScan")}
          </Button>
          <form
            className="pairing"
            onSubmit={(event) => {
              event.preventDefault();
              attempt(() => receive(link));
            }}
          >
            <TextField
              label={t("pairingPaste")}
              value={link}
              onChange={(event) => setLink(event.target.value)}
            />
            <Button type="submit" disabled={!link.trim()}>
              {t("pairingConnect")}
            </Button>
          </form>
        </>
      )}
      {error && <p role="alert">{error}</p>}
      {step === "scanning" && (
        <Scanner
          onCancel={() => {
            cancelled.current = true;
            void api.pairing.cancelScan();
            setStep("idle");
          }}
        />
      )}
    </Card>
  );
}

/** What is drawn over the camera, which shows behind the page while it is open. */
function Scanner({ onCancel }: { onCancel: () => void }) {
  const { t } = useServices();
  useEffect(() => {
    document.documentElement.toggleAttribute("data-scanning", true);
    return () => void document.documentElement.toggleAttribute("data-scanning", false);
  }, []);
  return createPortal(
    <div className="scan-overlay">
      <div className="scan-frame" />
      <p>{t("pairingAim")}</p>
      <Button onClick={onCancel}>{t("cancel")}</Button>
    </div>,
    document.body,
  );
}
