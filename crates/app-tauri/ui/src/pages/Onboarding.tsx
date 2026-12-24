// The first launch: who is listening, then the services to connect.
import { useState } from "react";

import { Mark } from "../components/Brand";
import { useServices } from "../state/services";
import { useSettings } from "../state/settings";
import { Button } from "../ui/Button";
import { TextField } from "../ui/fields";
import { Icon } from "../ui/Icon";
import { DeezerAccount } from "./settings/Accounts";
import { FromComputer } from "./settings/FromComputer";
import { SoundCloudAccount } from "./settings/SoundCloudAccount";
import { YouTubeAccount } from "./settings/YouTubeAccount";

export function Onboarding({ onDone }: { onDone: (name: string) => void }) {
  const { api, t, run } = useServices();
  const { settings } = useSettings();
  const [name, setName] = useState("");
  const [named, setNamed] = useState(false);

  if (!named) {
    return (
      <main className="welcome">
        <form
          onSubmit={(event) => {
            event.preventDefault();
            run(async () => {
              await api.app.renameProfile(name.trim());
              setNamed(true);
            });
          }}
        >
          <Mark width={72} />
          <h1>{t("welcomeTitle")}</h1>
          <p className="muted">{t("welcomeBody")}</p>
          <TextField
            label={t("name")}
            value={name}
            maxLength={40}
            autoFocus
            onChange={(event) => setName(event.target.value)}
          />
          <Button type="submit" variant="primary" className="tall" disabled={!name.trim()}>
            {t("continue")}
            <Icon name="arrowRight" />
          </Button>
        </form>
        <div className="phone-only">
          <FromComputer fresh />
        </div>
      </main>
    );
  }
  return (
    <main className="welcome">
      <div>
        <h1>{t("connectTitle")}</h1>
        <p className="muted">{t("connectBody")}</p>
        <YouTubeAccount />
        <SoundCloudAccount />
        <DeezerAccount />
        <Button
          variant="primary"
          onClick={() =>
            run(async () => {
              // Saved settings are what tells that this was seen.
              await api.app.setSettings(settings);
              onDone(name.trim());
            })
          }
        >
          {t("startListening")}
        </Button>
      </div>
    </main>
  );
}
