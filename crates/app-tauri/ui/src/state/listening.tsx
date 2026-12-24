// The listening session, its invitations and the friends, as the application reports them.
import { createContext, type ReactNode, use, useEffect, useEffectEvent, useState } from "react";

import type { ListenNotice, ListenState } from "../api/types";
import { useServices } from "./services";

const NOTHING: ListenState = { session: null, invites: [], friends: [], groupRadio: false };
const Context = createContext<ListenState>(NOTHING);

export function ListeningProvider({ children }: { children: ReactNode }) {
  const { api, t, notify, run } = useServices();
  const [state, setState] = useState(NOTHING);

  const tell = useEffectEvent((notice: ListenNotice) => {
    if (notice.kind === "invited") {
      const title = t("listenInvitedTitle", { name: notice.name });
      notify(title);
      run(() => api.integrations.notify(title, notice.title));
    } else if (notice.kind === "radio") {
      notify(t("groupRadioAdded", { count: notice.count, people: notice.people }));
    } else if (notice.kind === "radioEmpty") {
      notify(t("groupRadioEmpty"));
    } else {
      notify(t(notice.kind === "ended" ? "listenEnded" : "listenNowHost"));
    }
  });

  useEffect(() => {
    let alive = true;
    const keep = (next: ListenState) => {
      if (alive) setState(next);
    };
    // Sharing may still be starting: the events bring the state then.
    void api.listen.state().then(keep, () => {});
    const stops = [api.listen.subscribe(keep), api.listen.onNotice((notice) => tell(notice))];
    return () => {
      alive = false;
      for (const stop of stops) void stop.then((unsubscribe) => unsubscribe());
    };
  }, [api]);

  return <Context value={state}>{children}</Context>;
}

export function useListening(): ListenState {
  return use(Context);
}
