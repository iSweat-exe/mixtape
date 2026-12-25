import { type ReactNode, useEffect, useEffectEvent, useRef } from "react";

import { opened } from "../lib/overlays";
import { sheetSwipe } from "../lib/swipe";
import { useServices } from "../state/services";
import { IconButton } from "./Button";

/** A dialog box: focus stays inside, Escape closes it. */
export function Modal({
  title,
  onClose,
  children,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
}) {
  const { t } = useServices();
  const dialog = useRef<HTMLDialogElement>(null);
  const close = useEffectEvent(onClose);
  useEffect(() => {
    const element = dialog.current;
    if (!element) return;
    element.showModal();
    const closed = opened(close);
    const unwatch = sheetSwipe(element, close);
    return () => {
      closed();
      unwatch();
      element.close();
    };
  }, []);
  return (
    <dialog
      ref={dialog}
      className="modal"
      aria-label={title}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      <header>
        <h2>{title}</h2>
        <IconButton icon="close" label={t("close")} onClick={onClose} />
      </header>
      {children}
    </dialog>
  );
}
