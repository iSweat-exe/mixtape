import type { ReactNode } from "react";

import { ServiceBadge } from "../../components/ServiceBadge";
import { useLibrary } from "../../state/library";
import { useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Button } from "../../ui/Button";
import { Toggle } from "../../ui/fields";
import { Card, Section } from "../../ui/layout";
import { SoundCloudAccount } from "./SoundCloudAccount";

export function Accounts() {
  const { t } = useServices();
  const { settings, update } = useSettings();
  return (
    <Section title={t("tab_accounts")}>
      <Unsupported service="spotify" note={t("spotifyNote")} />
      <YouTubeMusic />
      <SoundCloudAccount />
      <Account service="deezer" state={t(settings.deezer.enabled ? "searchOnly" : "disabled")}>
        <Toggle
          title="Deezer"
          hint={t("deezerHint")}
          checked={settings.deezer.enabled}
          onChange={(on) => update((s) => void (s.deezer.enabled = on))}
        />
      </Account>
    </Section>
  );
}

function Account({
  service,
  state,
  ok = false,
  children,
}: {
  service: string;
  state: string;
  ok?: boolean;
  children: ReactNode;
}) {
  return (
    <Card
      title={<ServiceBadge provider={service} />}
      aside={<span className={ok ? "chip ok" : "chip"}>{state}</span>}
    >
      {children}
    </Card>
  );
}

function Unsupported({ service, note }: { service: string; note: string }) {
  const { t } = useServices();
  return (
    <Account service={service} state={t("unavailable")}>
      <p className="muted">{note}</p>
    </Account>
  );
}

function YouTubeMusic() {
  const { api, t, run, cache } = useServices();
  const { signedIn, reload } = useSettings();
  const { account } = useLibrary();
  return (
    <Account service="ytmusic" state={t(signedIn ? "signedInState" : "notConnected")} ok={signedIn}>
      <p className="muted">{t(signedIn ? "signedIn" : "signInElsewhere")}</p>
      {signedIn && (
        <div className="actions">
          <Button
            onClick={() =>
              run(async () => {
                await api.catalog.signOut();
                // The recommendations were those of the account.
                cache.clear();
                reload();
                account.reload();
              })
            }
          >
            {t("signOut")}
          </Button>
        </div>
      )}
    </Account>
  );
}
