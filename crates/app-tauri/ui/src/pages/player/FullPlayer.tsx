// The player over the whole window. Wide: the cover and the controls, and beside them the
// lyrics, the queue or the credits. Narrow: the layout of a phone, one thing at a time.
import { useEffect, useRef } from "react";

import { STACKED, useMediaQuery } from "../../hooks/useMediaQuery";
import { type PlayerTab, useNavigation } from "../../state/navigation";
import { useServices } from "../../state/services";
import { PhonePlayer } from "./PhonePlayer";
import { usePlayerSwipes } from "./usePlayerSwipes";
import { WidePlayer } from "./WidePlayer";

export function FullPlayer({ tab, closing }: { tab: PlayerTab; closing: boolean }) {
  const { t } = useServices();
  const { showPlayer } = useNavigation();
  const stacked = useMediaQuery(STACKED);
  const element = useRef<HTMLDivElement>(null);
  usePlayerSwipes(element, tab);

  useEffect(() => {
    const close = (event: KeyboardEvent) => {
      if (event.key === "Escape") showPlayer(null);
    };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [showPlayer]);

  return (
    <div
      ref={element}
      className="full-player"
      role="dialog"
      aria-label={t("openPlayer")}
      data-layout={stacked ? "phone" : "wide"}
      data-closing={closing || undefined}
      inert={closing}
    >
      {stacked ? <PhonePlayer tab={tab} /> : <WidePlayer tab={tab} />}
    </div>
  );
}
