// The window of the mini player: the same player, in little room.
import type { Api } from "../api/api";
import { useNoBrowserMenu } from "../hooks/useNoBrowserMenu";
import { ServicesProvider } from "../state/services";
import { SettingsProvider } from "../state/settings";
import { ErrorBoundary } from "../ui/ErrorBoundary";
import { MiniPlayer } from "./MiniPlayer";

export function MiniApp({ api }: { api: Api }) {
  useNoBrowserMenu();
  return (
    <ErrorBoundary>
      <ServicesProvider api={api}>
        <SettingsProvider>
          <MiniPlayer />
        </SettingsProvider>
      </ServicesProvider>
    </ErrorBoundary>
  );
}
