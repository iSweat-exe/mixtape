import { useEffect, useEffectEvent } from "react";

import type { Unsubscribe } from "../api/api";

/** Listens for as long as the component is shown. */
export function useSubscription(
  subscribe: (listener: () => void) => Promise<Unsubscribe>,
  listener: () => void,
): void {
  const notify = useEffectEvent(listener);
  const start = useEffectEvent(() => subscribe(() => notify()));

  useEffect(() => {
    let stop: Unsubscribe | undefined;
    let over = false;
    void start().then((unsubscribe) => {
      if (over) unsubscribe();
      else stop = unsubscribe;
    });
    return () => {
      over = true;
      stop?.();
    };
  }, []);
}
