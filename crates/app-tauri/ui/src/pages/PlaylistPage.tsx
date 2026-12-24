import { useState } from "react";

import type { Member, Playlist, Role } from "../api/types";
import { PlayButtons } from "../components/PlayButtons";
import { TrackList } from "../components/TrackList";
import { FormDialog } from "../dialogs/FormDialog";
import { useAsync } from "../hooks/useAsync";
import { orderItems } from "../lib/menu";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { Button } from "../ui/Button";
import { Avatar, Cover } from "../ui/Cover";
import { SettingRow, TextField } from "../ui/fields";
import { EmptyState, Loaded, PageHeader, Section } from "../ui/layout";
import { Menu } from "../ui/Menu";

export function PlaylistPage({ id }: { id: string }) {
  const { api } = useServices();
  const { revision } = useLibrary();
  const playlist = useAsync(`playlist:${id}`, () => api.playlists.get(id), {
    revision,
    fresh: true,
  });
  return (
    <Loaded from={playlist}>
      {(data) => <Content playlist={data} reload={playlist.reload} />}
    </Loaded>
  );
}

function Content({ playlist, reload }: { playlist: Playlist; reload: () => void }) {
  const { api, t, run } = useServices();
  const { go, back, open } = useNavigation();
  const [editing, setEditing] = useState(false);
  const { id, tracks, members, myRole } = playlist;
  const writable = myRole === "owner" || myRole === "editor";
  const change = (action: () => Promise<unknown>) =>
    run(async () => {
      await action();
      reload();
    });

  return (
    <>
      <div className="hero">
        <Cover url={tracks.find((track) => track.artworkUrl)?.artworkUrl ?? null} large />
        <PageHeader
          title={playlist.title}
          subtitle={playlist.description || t("trackCount", { count: tracks.length })}
          back={back}
        >
          <PlayButtons tracks={tracks} />
          {myRole === "owner" && (
            <Button icon="link" onClick={() => open({ kind: "invite", playlist: id })}>
              {t("invite")}
            </Button>
          )}
          {writable && <Button onClick={() => setEditing(true)}>{t("edit")}</Button>}
          <Button
            variant="ghost"
            onClick={() => {
              run(async () => {
                const question = t("leaveConfirm", { title: playlist.title });
                if (!(await api.app.confirm(question))) return;
                await api.playlists.leave(id);
                go({ page: "library", tab: "playlists" });
              });
            }}
          >
            {t("leave")}
          </Button>
        </PageHeader>
      </div>
      {tracks.length === 0 ? (
        <EmptyState icon="music" title={t("playlistEmpty")} body={t("playlistEmptyBody")} />
      ) : (
        <TrackList
          within={id}
          tracks={tracks}
          extra={
            writable
              ? (index) =>
                  orderItems(
                    t,
                    index,
                    tracks.length,
                    (from, to) => change(() => api.playlists.move(id, from, to)),
                    {
                      label: t("removeFromPlaylist"),
                      icon: "trash",
                      run: () => change(() => api.playlists.remove(id, index)),
                    },
                  )
              : undefined
          }
        />
      )}
      <Section title={t("members")}>
        {members.map((member) => (
          <MemberRow
            key={member.user}
            member={member}
            manageable={myRole === "owner" && !member.me}
            onRole={(role) => change(() => api.playlists.setRole(id, member.user, role))}
          />
        ))}
      </Section>
      {editing && (
        <EditDialog playlist={playlist} onClose={() => setEditing(false)} onSaved={reload} />
      )}
    </>
  );
}

function MemberRow({
  member,
  manageable,
  onRole,
}: {
  member: Member;
  manageable: boolean;
  onRole: (role: "editor" | "reader" | "") => void;
}) {
  const { t } = useServices();
  const role: Exclude<Role, ""> = member.role || "reader";
  return (
    <SettingRow title={member.name} hint={t(`role_${role}`)}>
      <Avatar name={member.name} online={member.online} />
      {manageable && (
        <Menu
          label={t("moreFor", { title: member.name })}
          items={[
            { label: t("makeEditor"), run: () => onRole("editor") },
            { label: t("makeReader"), run: () => onRole("reader") },
            { label: t("removeMember"), icon: "trash", run: () => onRole("") },
          ]}
        />
      )}
    </SettingRow>
  );
}

function EditDialog({
  playlist,
  onClose,
  onSaved,
}: {
  playlist: Playlist;
  onClose: () => void;
  onSaved: () => void;
}) {
  const { api, t } = useServices();
  const [title, setTitle] = useState(playlist.title);
  const [description, setDescription] = useState(playlist.description);
  return (
    <FormDialog
      title={t("edit")}
      action={t("save")}
      ready={title.trim() !== ""}
      onClose={onClose}
      onSubmit={async () => {
        await api.playlists.rename(playlist.id, title.trim(), description.trim());
        onSaved();
      }}
    >
      <TextField
        label={t("name")}
        value={title}
        maxLength={60}
        onChange={(event) => setTitle(event.target.value)}
      />
      <TextField
        label={t("description")}
        value={description}
        maxLength={200}
        onChange={(event) => setDescription(event.target.value)}
      />
    </FormDialog>
  );
}
