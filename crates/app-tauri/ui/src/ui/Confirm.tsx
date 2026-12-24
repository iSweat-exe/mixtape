// A yes or no question, asked in a dialog of the application rather than one of the system, which
// looks like nothing around it.
import { createContext, type ReactNode, useCallback, useContext, useRef, useState } from "react";

import { useServices } from "../state/services";
import { Button } from "./Button";
import { Modal } from "./Modal";

/** `action` names what happens on yes: it titles the dialog and its button. */
type Ask = (question: string, action: string) => Promise<boolean>;

const Context = createContext<Ask>(() => Promise.resolve(false));

export function useConfirm(): Ask {
  return useContext(Context);
}

export function ConfirmProvider({ children }: { children: ReactNode }) {
  const { t } = useServices();
  const [asked, setAsked] = useState<{ question: string; action: string }>();
  const answer = useRef<(yes: boolean) => void>(undefined);

  const settle = useCallback((yes: boolean) => {
    answer.current?.(yes);
    answer.current = undefined;
    setAsked(undefined);
  }, []);
  const ask = useCallback<Ask>(
    (question, action) => {
      // A question still open is given up for the new one.
      settle(false);
      setAsked({ question, action });
      return new Promise((resolve) => {
        answer.current = resolve;
      });
    },
    [settle],
  );

  return (
    <Context value={ask}>
      {children}
      {asked && (
        <Modal title={asked.action} onClose={() => settle(false)}>
          <p>{asked.question}</p>
          <div className="actions">
            <Button onClick={() => settle(false)}>{t("cancel")}</Button>
            <Button variant="primary" onClick={() => settle(true)}>
              {asked.action}
            </Button>
          </div>
        </Modal>
      )}
    </Context>
  );
}
