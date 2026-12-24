import { useEffect, useState } from "react";

import type { Api, Unsubscribe, WindowState } from "../api/api";

/** Whether the window fills the screen, and whether it is the one in use. */
export function useWindowState(window: Api["window"]): WindowState {
  const [state, setState] = useState<WindowState>({ maximized: false, focused: true });

  useEffect(() => {
    let stop: Unsubscribe | undefined;
    let over = false;
    void window.subscribe(setState).then((unsubscribe) => {
      if (over) unsubscribe();
      else stop = unsubscribe;
    });
    return () => {
      over = true;
      stop?.();
    };
  }, [window]);

  return state;
}
