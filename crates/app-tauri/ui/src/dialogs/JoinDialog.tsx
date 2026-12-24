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
      onSubmit={async () => {
        const wanted = link.trim();
        // A listening link and a playlist link are pasted in the same place.
        if (wanted.startsWith("mixtape://listen/")) {
          await api.listen.join(wanted);
          go({ page: "listen" });
        } else {
          go({ page: "playlist", id: await api.playlists.join(wanted) });
        }
      }}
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
