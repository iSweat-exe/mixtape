import { useBack } from "../hooks/useBack";
import { useLongPress } from "../hooks/useLongPress";
import { ChoiceBanner } from "../dialogs/ChoiceBanner";
import { Dialogs } from "../dialogs/Dialogs";
import { useScrollMemory } from "../hooks/useScrollMemory";
import { useShortcuts } from "../hooks/useShortcuts";
import { useLingering } from "../hooks/useLingering";
import { MOBILE } from "../lib/platform";
import { FullPlayer } from "../pages/player/FullPlayer";
import { Router } from "../pages/Router";
import { useNavigation } from "../state/navigation";
import { usePlayer, useServices } from "../state/services";
import { useSettings } from "../state/settings";
import { Background } from "./Background";
import { FileDrop } from "./FileDrop";
import { NavLinks } from "./NavLinks";
import { PlayerBar } from "./PlayerBar";
import { Sidebar } from "./Sidebar";
import { TopBar } from "./TopBar";
import { UpdateBanner } from "./UpdateBanner";

/** As long as the `slide-down` animation. */
const SLIDE_OUT_MS = 340;

export function Shell({ name }: { name: string }) {
  const { api, t, run } = useServices();
  const { route, go, player } = useNavigation();
  // Under the full screen player, the rest can be neither clicked nor reached by the keyboard.
  const hidden = player !== null;
  // Kept on screen while it slides away.
  const reduceMotion = useSettings().settings.appearance.reduce_motion;
  const full = useLingering(player, reduceMotion ? 0 : SLIDE_OUT_MS);
  // Switching tabs stays on the same page; another artist or playlist is another one.
  const page = "id" in route ? `${route.page}:${route.id}` : route.page;
  const scroller = useScrollMemory(page);
  useBack();
  useLongPress();
  useShortcuts({
    search: () => go({ page: "search" }),
    toggle: () => run(() => api.player.toggle()),
    mini: () => {
      if (!MOBILE) run(() => api.mini.toggle());
    },
  });
  return (
    <div className="shell">
      <Background />
      <Sidebar name={name} hidden={hidden} />
      <TopBar name={name} hidden={hidden} />
      <main key={page} ref={scroller} inert={hidden}>
        <UpdateBanner />
        <ChoiceBanner />
        <Router name={name} />
      </main>
      <PlayerBar hidden={hidden} />
      <nav className="bottom-nav" aria-label={t("navigation")} inert={hidden}>
        <NavLinks tabs />
      </nav>
      {full && <FullPlayer tab={full} closing={!hidden} />}
      <Dialogs />
      <FileDrop />
      <Toast />
    </div>
  );
}

function Toast() {
  const { message } = useServices();
  const error = usePlayer((s) => s.error);
  const text = message ?? error;
  return text ? (
    <p className="toast" role="alert">
      {text}
    </p>
  ) : null;
}
