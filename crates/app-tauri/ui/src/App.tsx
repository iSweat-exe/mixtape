import { useState } from "react";

import type { Api } from "./api/api";
import { useAsync } from "./hooks/useAsync";
import { useNoBrowserMenu } from "./hooks/useNoBrowserMenu";
import { Shell } from "./layout/Shell";
import { TitleBar } from "./layout/TitleBar";
import { Onboarding } from "./pages/Onboarding";
import { ProfilePicker } from "./pages/ProfilePicker";
import { IntegrationsProvider } from "./state/integrations";
import { LibraryProvider } from "./state/library";
import { ListeningProvider } from "./state/listening";
import { NavigationProvider } from "./state/navigation";
import { ServicesProvider, useServices } from "./state/services";
import { SettingsProvider } from "./state/settings";
import { ConfirmProvider } from "./ui/Confirm";
import { ErrorBoundary } from "./ui/ErrorBoundary";
import { Loaded } from "./ui/layout";

export function App({ api }: { api: Api }) {
  useNoBrowserMenu();
  return (
    <ErrorBoundary>
      <ServicesProvider api={api}>
        <ConfirmProvider>
          <div className="window">
            <TitleBar />
            <ProfileGate />
          </div>
        </ConfirmProvider>
      </ServicesProvider>
    </ErrorBoundary>
  );
}

/** Nothing of a profile is read before one is chosen. */
function ProfileGate() {
  const { api, run } = useServices();
  const boot = useAsync("boot", () => api.app.boot());
  const [chosen, setChosen] = useState<string>();
  // The name given on the welcome screens, once they are passed.
  const [welcomed, setWelcomed] = useState<string>();
  return (
    <Loaded from={boot}>
      {({ profiles, active, first_run }) => {
        const id = chosen ?? active;
        if (!id) {
          return (
            <ProfilePicker
              profiles={profiles}
              onOpen={(next) =>
                run(async () => {
                  await api.app.openProfile(next);
                  setChosen(next);
                })
              }
            />
          );
        }
        const name = welcomed ?? (profiles.find((p) => p.id === id)?.name || "Mixtape");
        return (
          <SettingsProvider>
            <LibraryProvider>
              <NavigationProvider>
                <IntegrationsProvider>
                  <ListeningProvider>
                    {first_run && welcomed === undefined ? (
                      <Onboarding onDone={setWelcomed} />
                    ) : (
                      <Shell name={name} />
                    )}
                  </ListeningProvider>
                </IntegrationsProvider>
              </NavigationProvider>
            </LibraryProvider>
          </SettingsProvider>
        );
      }}
    </Loaded>
  );
}
