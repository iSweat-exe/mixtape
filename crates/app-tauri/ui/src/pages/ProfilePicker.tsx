// "Who's listening today?", shown when there are several profiles.
import { useState } from "react";

import type { Profile } from "../api/types";
import { Mark } from "../components/Brand";
import { useServices } from "../state/services";
import { Button, IconButton } from "../ui/Button";
import { Avatar } from "../ui/Cover";
import { Icon } from "../ui/Icon";
import { useConfirm } from "../ui/Confirm";

export function ProfilePicker({
  profiles: initial,
  onOpen,
}: {
  profiles: Profile[];
  onOpen: (id: string) => void;
}) {
  const { api, t, run } = useServices();
  const confirm = useConfirm();
  const [profiles, setProfiles] = useState(initial);
  const [adding, setAdding] = useState(false);
  const [managing, setManaging] = useState(false);
  return (
    <main className="picker">
      <header>
        <Mark width={56} />
        <h1>{t(managing ? "manageProfiles" : "whoIsListening")}</h1>
        {managing && <p className="muted">{t("manageProfilesNote")}</p>}
      </header>
      <ul>
        {profiles.map((profile) => (
          <li key={profile.id}>
            <button type="button" className="person" onClick={() => onOpen(profile.id)}>
              <Avatar name={profile.name} />
              <span>{profile.name}</span>
            </button>
            {managing && profiles.length > 1 && (
              <IconButton
                icon="trash"
                className="remove"
                label={t("deleteProfile", { name: profile.name })}
                onClick={() => {
                  run(async () => {
                    const question = t("deleteProfileConfirm", { name: profile.name });
                    if (!(await confirm(question, t("delete")))) return;
                    setProfiles(await api.profile.remove(profile.id));
                  });
                }}
              />
            )}
          </li>
        ))}
        <li>
          <button type="button" className="person add" onClick={() => setAdding(true)}>
            <i>
              <Icon name="plus" />
            </i>
            <span>{t("addProfile")}</span>
          </button>
        </li>
      </ul>
      {adding && (
        <NewProfile
          onAdded={(all) => {
            setProfiles(all);
            setAdding(false);
          }}
        />
      )}
      <div className="actions">
        <Button
          variant={managing ? "primary" : "secondary"}
          aria-pressed={managing}
          onClick={() => setManaging(!managing)}
        >
          {t(managing ? "done" : "manageProfiles")}
        </Button>
        <Button
          icon="file"
          onClick={() =>
            run(async () => {
              const all = await api.profile.import();
              if (all) setProfiles(all);
            })
          }
        >
          {t("importProfile")}
        </Button>
      </div>
    </main>
  );
}

function NewProfile({ onAdded }: { onAdded: (profiles: Profile[]) => void }) {
  const { api, t, run } = useServices();
  const [name, setName] = useState("");
  return (
    <form
      className="name-row"
      onSubmit={(event) => {
        event.preventDefault();
        run(async () => onAdded(await api.app.addProfile(name.trim())));
      }}
    >
      <input
        type="text"
        aria-label={t("name")}
        placeholder={t("name")}
        value={name}
        autoFocus
        onChange={(event) => setName(event.target.value)}
      />
      <Button type="submit" variant="primary" disabled={!name.trim()}>
        {t("add")}
      </Button>
    </form>
  );
}
