import { useState } from "react";

import type { Visibility } from "../api/types";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { Pills } from "../ui/choices";
import { TextField } from "../ui/fields";
import { FormDialog } from "./FormDialog";

export function NewPlaylistDialog({ onClose }: { onClose: () => void }) {
  const { api, t } = useServices();
  const { go } = useNavigation();
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [visibility, setVisibility] = useState<Visibility>("private");
  return (
    <FormDialog
      title={t("newPlaylist")}
      action={t("createPlaylist")}
      ready={name.trim() !== ""}
      onClose={onClose}
      onSubmit={async () => {
        const id = await api.playlists.create(name.trim());
        if (description.trim()) {
          await api.playlists.rename(id, name.trim(), description.trim());
        }
        if (visibility !== "private") await api.playlists.setVisibility(id, visibility);
        go({ page: "playlist", id });
      }}
    >
      <TextField
        label={t("name")}
        value={name}
        maxLength={60}
        placeholder={t("namePlaceholder")}
        autoFocus
        onChange={(event) => setName(event.target.value)}
      />
      <TextField
        label={t("description")}
        value={description}
        maxLength={200}
        placeholder={t("descriptionPlaceholder")}
        onChange={(event) => setDescription(event.target.value)}
      />
      <Pills
        label={t("visibility")}
        value={visibility}
        onChange={setVisibility}
        options={[
          { value: "private", label: t("visibility_private") },
          { value: "friends", label: t("visibility_friends") },
          { value: "link", label: t("visibility_byLink") },
        ]}
      />
      <p className="muted">{t(`visibility_${visibility}_hint`)}</p>
      <p className="muted">{t("matchingNote")}</p>
    </FormDialog>
  );
}
