import type { ReactNode } from "react";

import { ServiceBadge } from "../../components/ServiceBadge";
import { useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Toggle } from "../../ui/fields";
import { Card, Section } from "../../ui/layout";
import { LastfmAccount } from "./LastfmAccount";
import { SoundCloudAccount } from "./SoundCloudAccount";
import { SpotifyAccount } from "./SpotifyAccount";
import { YouTubeAccount } from "./YouTubeAccount";

export function Accounts() {
  const { t } = useServices();
  return (
    <Section title={t("tab_accounts")}>
      <SpotifyAccount />
      <YouTubeAccount />
      <SoundCloudAccount />
      <DeezerAccount />
      <LastfmAccount />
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

export function DeezerAccount() {
  const { t } = useServices();
  const { settings, update } = useSettings();
  return (
    <Account service="deezer" state={t(settings.deezer.enabled ? "searchOnly" : "disabled")}>
      <Toggle
        title="Deezer"
        hint={t("deezerHint")}
        checked={settings.deezer.enabled}
        onChange={(on) => update((s) => void (s.deezer.enabled = on))}
      />
    </Account>
  );
}
