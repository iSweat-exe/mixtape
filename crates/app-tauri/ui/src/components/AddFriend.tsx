// Friends are whoever shares a playlist with us: one sends an invitation, or uses one.
import { useState } from "react";

import { useMemberships } from "../hooks/useMemberships";
import { copyWhenReady } from "../lib/clipboard";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { Button } from "../ui/Button";
import { Select } from "../ui/fields";

export function AddFriend({ onDone }: { onDone?: () => void }) {
  const { api, t, run } = useServices();
  const { go, open } = useNavigation();
  const owned = (useMemberships().data ?? []).filter((playlist) => playlist.myRole === "owner");
  const [chosen, setChosen] = useState<string>();
  const [link, setLink] = useState("");
  const [made, setMade] = useState<string>();
  const playlist = owned.find((found) => found.id === chosen) ?? owned[0];
  return (
    <div className="add-friend">
      <p className="muted">{t("inviteNote")}</p>
      {playlist ? (
        <>
          <Select
            label={t("playlistToShare")}
            value={playlist.id}
            options={owned.map(({ id, title }) => ({ value: id, label: title }))}
            onChange={(id) => {
              setChosen(id);
              setMade(undefined);
            }}
          />
          <Button
            variant="primary"
            icon={made ? "check" : "link"}
            onClick={() =>
              run(async () => {
                const invitation = api.playlists.invite(playlist.id, "editor");
                void invitation.then(setMade, () => {});
                await copyWhenReady(invitation);
              })
            }
          >
            {t(made ? "copied" : "listenCopyLink")}
          </Button>
          {made && <input type="text" readOnly value={made} aria-label={t("invitationLink")} />}
        </>
      ) : (
        <Button variant="primary" icon="plus" onClick={() => open({ kind: "new-playlist" })}>
          {t("newPlaylist")}
        </Button>
      )}
      <div className="divider" />
      <span className="muted">{t("gotLink")}</span>
      <form
        className="name-row"
        onSubmit={(event) => {
          event.preventDefault();
          run(async () => {
            const id = await api.playlists.join(link.trim());
            onDone?.();
            go({ page: "playlist", id });
          });
        }}
      >
        <input
          type="text"
          aria-label={t("invitationLink")}
          placeholder="mixtape://join/…"
          value={link}
          onChange={(event) => setLink(event.target.value)}
        />
        <Button type="submit" disabled={!link.trim().startsWith("mixtape://join/")}>
          {t("join")}
        </Button>
      </form>
    </div>
  );
}
