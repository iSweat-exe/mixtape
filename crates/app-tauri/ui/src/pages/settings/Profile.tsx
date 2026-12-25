import { useState } from "react";

import { useAsync } from "../../hooks/useAsync";
import { useProfilePhoto } from "../../hooks/useProfilePhoto";
import { useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Button } from "../../ui/Button";
import { Avatar } from "../../ui/Cover";
import { Toggle } from "../../ui/fields";
import { Card } from "../../ui/layout";
import { AddDevice } from "./AddDevice";
import { FromComputer } from "./FromComputer";
import { MyDevices } from "./MyDevices";
import { Photo } from "./Photo";

export function Profile({ name }: { name: string }) {
  return (
    <>
      <Identity name={name} />
      <div className="desktop-only">
        <AddDevice />
      </div>
      <div className="phone-only">
        <FromComputer />
      </div>
      <MyDevices />
      {/* Files and folders are chosen by path, which phones do not give. */}
      <div className="desktop-only">
        <Transfer />
        <Backup />
      </div>
    </>
  );
}

function Identity({ name }: { name: string }) {
  const { api, t, run } = useServices();
  const [text, setText] = useState(name);
  const [saved, setSaved] = useState(false);
  const photo = useProfilePhoto();
  return (
    <>
      <Card title={t("tab_profile")}>
        <form
          className="name-row"
          onSubmit={(event) => {
            event.preventDefault();
            run(async () => {
              await api.app.renameProfile(text.trim());
              setSaved(true);
            });
          }}
        >
          <Avatar name={text} image={photo} />
          <input
            type="text"
            aria-label={t("name")}
            value={text}
            onChange={(event) => {
              setText(event.target.value);
              setSaved(false);
            }}
          />
          <Button type="submit" disabled={!text.trim()}>
            {t(saved ? "savedRestart" : "save")}
          </Button>
        </form>
        <p className="muted">{t("profileNote")}</p>
        <div className="desktop-only">
          <div className="actions">
            <Button
              variant="primary"
              icon="people"
              onClick={() => run(() => api.app.switchProfile())}
            >
              {t("switchProfile")}
            </Button>
          </div>
        </div>
      </Card>
      <div className="desktop-only">
        <Photo name={name} />
      </div>
    </>
  );
}

function Transfer() {
  const { api, t, run } = useServices();
  const [done, setDone] = useState<string>();
  return (
    <Card title={t("exportImport")}>
      <p className="muted">{t("exportNote")}</p>
      <div className="actions">
        <Button
          onClick={() =>
            run(async () => {
              if (await api.profile.export()) setDone(t("exported"));
            })
          }
        >
          {t("exportProfile")}
        </Button>
        <Button
          icon="file"
          onClick={() =>
            run(async () => {
              if (await api.profile.import()) setDone(t("imported"));
            })
          }
        >
          {t("importProfile")}
        </Button>
      </div>
      {done && <p role="status">{done}</p>}
    </Card>
  );
}

function Backup() {
  const { api, t, run } = useServices();
  const { settings, update } = useSettings();
  const { enabled, folder } = settings.backup;
  const clouds = useAsync("clouds", () => api.profile.cloudFolders());
  const [done, setDone] = useState<string>();
  const use = (path: string) => update((s) => void (s.backup.folder = path));
  return (
    <Card title={t("cloudBackup")}>
      <p className="muted">{t("cloudNote")}</p>
      <Toggle
        title={t("autoBackup")}
        hint={t("autoBackupHint")}
        checked={enabled}
        disabled={!folder}
        onChange={(on) => update((s) => void (s.backup.enabled = on))}
      />
      <p>{folder ?? t("noFolder")}</p>
      <div className="actions">
        {(clouds.data ?? []).map((cloud) => (
          <Button key={cloud.path} onClick={() => use(cloud.path)}>
            {t("useCloud", { service: cloud.service })}
          </Button>
        ))}
        <Button
          onClick={() =>
            run(async () => {
              const path = await api.profile.chooseFolder();
              if (path) use(path);
            })
          }
        >
          {t("chooseFolder")}
        </Button>
        <Button
          variant="primary"
          disabled={!folder}
          onClick={() => run(async () => setDone(await api.profile.backupNow()))}
        >
          {t("backupNow")}
        </Button>
      </div>
      {done && <p role="status">{t("backedUp", { path: done })}</p>}
    </Card>
  );
}
