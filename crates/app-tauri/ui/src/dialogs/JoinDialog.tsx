import { useState } from "react";

import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { TextField } from "../ui/fields";
import { FormDialog } from "./FormDialog";

export function JoinDialog({ onClose }: { onClose: () => void }) {
  const { api, t } = useServices();
  const { go } = useNavigation();
  const [link, setLink] = useState("");
  return (
    <FormDialog
      title={t("joinByLink")}
      action={t("join")}
      ready={link.trim().startsWith("mixtape://")}
      onClose={onClose}
      onSubmit={async () => go({ page: "playlist", id: await api.playlists.join(link.trim()) })}
    >
      <TextField
        label={t("invitationLink")}
        value={link}
        placeholder="mixtape://join/…"
        autoFocus
        onChange={(event) => setLink(event.target.value)}
      />
    </FormDialog>
  );
}
