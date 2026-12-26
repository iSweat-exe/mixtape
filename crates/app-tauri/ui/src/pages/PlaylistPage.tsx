import { useState } from "react";

import type { Member, Peer, Playlist, Role, Visibility } from "../api/types";
import { Latency, usePeers } from "../components/Latency";
import { PeopleStack, PersonAvatar } from "../components/PersonAvatar";
import { PlayButtons } from "../components/PlayButtons";
import { PlaylistActivity } from "../components/PlaylistActivity";
import { TrackList } from "../components/TrackList";
import { FormDialog } from "../dialogs/FormDialog";
import { useAsync } from "../hooks/useAsync";
import { orderItems } from "../lib/menu";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { Button, IconButton } from "../ui/Button";
import { Cover } from "../ui/Cover";
import { Select, TextField } from "../ui/fields";
import { base64Of } from "../lib/files";
import { EmptyState, Loaded, Section } from "../ui/layout";
import { Menu } from "../ui/Menu";
import { useConfirm } from "../ui/Confirm";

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
  const [editing, setEditing] = useState(false);
  const { id, tracks, members, myRole } = playlist;
  const writable = myRole === "owner" || myRole === "editor";
  const peers = usePeers();
  const change = (action: () => Promise<unknown>) =>
    run(async () => {
      await action();
      reload();
    });

  return (
    <>
      <Hero playlist={playlist} onEdit={() => setEditing(true)} />
      <div className="split">
        <div>
          {tracks.length === 0 ? (
            <EmptyState icon="music" title={t("playlistEmpty")} body={t("playlistEmptyBody")} />
          ) : (
            <TrackList
              within={id}
              tracks={tracks}
              author={(index) => playlist.addedBy[index]}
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
        </div>
        <aside>
          <Section title={t("members")}>
            {members.map((member) => (
              <MemberRow
                key={member.user}
                member={member}
                peer={peers.get(member.user)}
                manageable={myRole === "owner" && !member.me}
                onRole={(role) => change(() => api.playlists.setRole(id, member.user, role))}
              />
            ))}
          </Section>
          <PlaylistActivity id={id} onUndone={reload} />
        </aside>
      </div>
      {editing && (
        <EditDialog playlist={playlist} onClose={() => setEditing(false)} onSaved={reload} />
      )}
    </>
  );
}

/** The top of the page: the cover, what the playlist is and who is in it, what to do with it. */
function Hero({ playlist, onEdit }: { playlist: Playlist; onEdit: () => void }) {
  const { api, t, run, language } = useServices();
  const confirm = useConfirm();
  const { go, back, open } = useNavigation();
  const { id, tracks, members, myRole } = playlist;
  const writable = myRole === "owner" || myRole === "editor";
  const total = tracks.reduce((sum, track) => sum + (track.durationMs ?? 0), 0);
  const minutes = Math.round(total / 60_000);
  const names = members.map((member) => (member.me ? t("activityYou") : member.name));
  const list = new Intl.ListFormat(language === "system" ? undefined : language);
  return (
    <>
      {back && <IconButton icon="back" className="hero-back" label={t("back")} onClick={back} />}
      <header className="hero">
        <Cover
          url={playlist.cover ?? tracks.find((track) => track.artworkUrl)?.artworkUrl ?? null}
          large
        />
        <div className="hero-text">
          <span className="eyebrow">
            {t(members.length > 1 ? "sharedPlaylist" : "playlist")} ·{" "}
            {t(`seenBy_${playlist.visibility}`)}
          </span>
          <h1>{playlist.title}</h1>
          {playlist.description && <p className="muted">{playlist.description}</p>}
          <div className="byline">
            <PeopleStack people={members} />
            <span className="muted">
              {t("trackCount", { count: tracks.length })}
              {minutes > 0 && ` · ${t("durationMinutes", { count: minutes })}`}
              {members.length > 1 && ` · ${list.format(names)}`}
            </span>
          </div>
        </div>
      </header>
      <div className="hero-actions">
        <PlayButtons tracks={tracks} />
        {myRole === "owner" && (
          <Button icon="userPlus" onClick={() => open({ kind: "invite", playlist: id })}>
            {t("invite")}
          </Button>
        )}
        <Menu
          label={t("moreActions")}
          items={[
            ...(writable ? [{ label: t("edit"), icon: "edit" as const, run: onEdit }] : []),
            {
              label: t("leave"),
              icon: "logOut",
              danger: true,
              run: () =>
                run(async () => {
                  const question = t("leaveConfirm", { title: playlist.title });
                  if (!(await confirm(question, t("leave")))) return;
                  await api.playlists.leave(id);
                  go({ page: "library", tab: "playlists" });
                }),
            },
          ]}
        />
      </div>
    </>
  );
}

function MemberRow({
  member,
  peer,
  manageable,
  onRole,
}: {
  member: Member;
  peer: Peer | undefined;
  manageable: boolean;
  onRole: (role: "editor" | "reader" | "") => void;
}) {
  const { t } = useServices();
  const role: Exclude<Role, ""> = member.role || "reader";
  return (
    <div className="person-row">
      <PersonAvatar person={member} online={member.online} />
      <span className="names">
        <span>{member.me ? t("activityYou") : member.name}</span>
        <small>{t(`role_${role}`)}</small>
        {!member.me && <Latency peer={peer} />}
      </span>
      {manageable && (
        <Menu
          label={t("moreFor", { title: member.name })}
          items={[
            { label: t("makeEditor"), run: () => onRole("editor") },
            { label: t("makeReader"), run: () => onRole("reader") },
            { label: t("removeMember"), icon: "trash", danger: true, run: () => onRole("") },
          ]}
        />
      )}
    </div>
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
  const [visibility, setVisibility] = useState(playlist.visibility);
  // Undefined: left as it is. Null: taken away.
  const [picture, setPicture] = useState<string | null>();
  const owner = playlist.myRole === "owner";
  return (
    <FormDialog
      title={t("edit")}
      action={t("save")}
      ready={title.trim() !== ""}
      onClose={onClose}
      onSubmit={async () => {
        await api.playlists.rename(playlist.id, title.trim(), description.trim());
        if (owner && visibility !== playlist.visibility) {
          await api.playlists.setVisibility(playlist.id, visibility);
        }
        if (owner && picture !== undefined) await api.playlists.setCover(playlist.id, picture);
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
      {owner && (
        <>
          <Select
            label={t("visibility")}
            value={visibility}
            options={[
              { value: "private", label: t("visibility_private") },
              { value: "friends", label: t("visibility_friends") },
              { value: "link", label: t("visibility_link") },
            ]}
            onChange={(value) => setVisibility(value as Visibility)}
          />
          <p className="muted">{t(`visibility_${visibility}_hint`)}</p>
          <label className="field">
            <span>{t("picture")}</span>
            <input
              type="file"
              accept="image/*"
              onChange={(event) => {
                const file = event.target.files?.[0];
                if (file) void base64Of(file).then(setPicture);
              }}
            />
          </label>
          {playlist.cover && picture !== null && (
            <Button onClick={() => setPicture(null)}>{t("removePhoto")}</Button>
          )}
        </>
      )}
    </FormDialog>
  );
}
