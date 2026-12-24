// The phone's side of pairing: reads the code of a computer and receives its profile.
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

import { useServices } from "../../state/services";
import { Button } from "../../ui/Button";
import { TextField } from "../../ui/fields";
import { Icon } from "../../ui/Icon";
import { Card } from "../../ui/layout";
import { Modal } from "../../ui/Modal";
import { useConfirm } from "../../ui/Confirm";

type Step = "idle" | "scanning" | "connecting";

/** `fresh` is a phone that has nothing yet: there is nothing to warn about. */
export function FromComputer({ fresh = false }: { fresh?: boolean }) {
  const { api, t } = useServices();
  const confirm = useConfirm();
  const [link, setLink] = useState("");
  const [step, setStep] = useState<Step>("idle");
  const [code, setCode] = useState<string>();
  const [error, setError] = useState<string>();
  const [open, setOpen] = useState(false);
  const [pasting, setPasting] = useState(false);
  // A scan the person closed fails: that is not an error to show.
  const cancelled = useRef(false);

  useEffect(() => {
    const subscription = api.pairing.onCode(setCode);
    return () => void subscription.then((stop) => stop());
  }, [api]);

  const receive = async (text: string) => {
    if (!fresh && !(await confirm(t("pairingWarning"), t("continue")))) return;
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

  const cancel = () => {
    cancelled.current = true;
    void api.pairing.cancelScan();
    setStep("idle");
  };
  const close = () => {
    cancel();
    setOpen(false);
  };

  return (
    <Card title={t("fromComputer")}>
      <p className="muted">{t("fromComputerNote")}</p>
      <div className="actions">
        <Button variant="primary" icon="laptop" onClick={() => setOpen(true)}>
          {t("fromComputerStart")}
        </Button>
      </div>
      {/* A modal dialog would cover the camera and keep its buttons out of reach. */}
      {open && step !== "scanning" && (
        <Modal title={t("fromComputerTitle")} onClose={close}>
          {step === "connecting" ? (
            <div className="pairing confirm" role="status">
              <Icon name="laptop" />
              {code && <p>{t("pairingCompare")}</p>}
              {code && <p className="pairing-digits">{code}</p>}
              <span className="spinner">
                <Icon name="spinner" />
                {t("pairingConnecting")}
              </span>
              <Button onClick={close}>{t("cancel")}</Button>
            </div>
          ) : (
            <>
              <p className="muted">{t("fromComputerGuide")}</p>
              <ol className="steps">
                {(["pairingStep1", "pairingStep2", "pairingStep3", "pairingStep4"] as const).map(
                  (key) => (
                    <li key={key}>{t(key)}</li>
                  ),
                )}
              </ol>
              <Button variant="primary" className="tall" onClick={scan}>
                {t("pairingScan")}
                <Icon name="arrowRight" />
              </Button>
              {pasting ? (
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
                    autoFocus
                    onChange={(event) => setLink(event.target.value)}
                  />
                  <Button type="submit" disabled={!link.trim()}>
                    {t("pairingConnect")}
                  </Button>
                </form>
              ) : (
                <Button variant="ghost" onClick={() => setPasting(true)}>
                  {t("pairingNoCamera")}
                </Button>
              )}
            </>
          )}
          {error && <p role="alert">{error}</p>}
        </Modal>
      )}
      {step === "scanning" && (
        <Scanner
          onCancel={cancel}
          onPaste={() => {
            cancel();
            setPasting(true);
          }}
        />
      )}
    </Card>
  );
}

/** What is drawn over the camera, which shows behind the page while it is open. */
function Scanner({ onCancel, onPaste }: { onCancel: () => void; onPaste: () => void }) {
  const { t } = useServices();
  useEffect(() => {
    document.documentElement.toggleAttribute("data-scanning", true);
    return () => void document.documentElement.toggleAttribute("data-scanning", false);
  }, []);
  return createPortal(
    <div className="scan-overlay">
      <div className="scan-frame" />
      <p>{t("pairingAim")}</p>
      <Button onClick={onPaste}>{t("pairingNoCamera")}</Button>
      <Button onClick={onCancel}>{t("cancel")}</Button>
    </div>,
    document.body,
  );
}
