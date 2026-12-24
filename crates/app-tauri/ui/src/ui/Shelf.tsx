import { type ReactNode, useRef } from "react";

import { useServices } from "../state/services";
import { IconButton } from "./Button";

/** A titled row that scrolls sideways, with arrows for those without a touchpad. */
export function Shelf({ title, children }: { title: string; children: ReactNode }) {
  const { t } = useServices();
  const row = useRef<HTMLDivElement>(null);
  const move = (direction: number) => {
    const element = row.current;
    element?.scrollBy({ left: direction * element.clientWidth * 0.85, behavior: "smooth" });
  };
  return (
    <section className="section">
      <header className="shelf-header">
        <h2>{title}</h2>
        <IconButton icon="back" label={t("scrollLeft")} onClick={() => move(-1)} />
        <IconButton icon="forward" label={t("scrollRight")} onClick={() => move(1)} />
      </header>
      <div className="shelf" ref={row}>
        {children}
      </div>
    </section>
  );
}
