import { type ReactNode, useState } from "react";

import { useServices } from "../state/services";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";

/** A dialog that sends one request: it stays open, with the reason, when that fails. */
export function FormDialog({
  title,
  action,
  ready,
  onSubmit,
  onClose,
  children,
}: {
  title: string;
  action: string;
  ready: boolean;
  onSubmit: () => Promise<void>;
  onClose: () => void;
  children: ReactNode;
}) {
  const { t } = useServices();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  return (
    <Modal title={title} onClose={onClose}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (!ready || busy) return;
          setBusy(true);
          setError(null);
          onSubmit().then(onClose, (reason: unknown) => {
            setError(String(reason));
            setBusy(false);
          });
        }}
      >
        {children}
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <div className="actions">
          <Button onClick={onClose}>{t("cancel")}</Button>
          <Button type="submit" variant="primary" disabled={!ready || busy}>
            {action}
          </Button>
        </div>
      </form>
    </Modal>
  );
}
