import { useState } from "react";

import type { Peer, Playlist } from "../api/types";
import { AddFriend } from "../components/AddFriend";
import { Latency, usePeers } from "../components/Latency";
import { PersonAvatar } from "../components/PersonAvatar";
import { PlaylistOffers } from "../components/PlaylistOffers";
import { useAsync } from "../hooks/useAsync";
import { useMemberships } from "../hooks/useMemberships";
import { useLibrary } from "../state/library";
import { useListening } from "../state/listening";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { Button, IconButton } from "../ui/Button";
import { Pills } from "../ui/choices";
import { Card, EmptyState, Loaded, PageHeader } from "../ui/layout";
import { Menu } from "../ui/Menu";

interface Friend {
  user: string;
  name: string;
  online: boolean;
  shared: Playlist[];
}

/** Everyone who is a member of one of the playlists. */
function friendsIn(playlists: Playlist[]): Friend[] {
  const found = new Map<string, Friend>();
  for (const playlist of playlists) {
    for (const member of playlist.members.filter((m) => !m.me)) {
      const { user, name } = member;
      const friend = found.get(user) ?? { user, name, online: false, shared: [] };
      friend.online ||= member.online;
      friend.shared.push(playlist);
      found.set(user, friend);
    }
  }
  return [...found.values()].sort((a, b) => a.name.localeCompare(b.name));
}

export function FriendsPage() {
  const { t } = useServices();
  const { open } = useNavigation();
  const playlists = useMemberships();
  return (
    <>
      <PageHeader title={t("friends")} subtitle={t("friendsNote")}>
        <Button
          icon="userPlus"
          variant="primary"
          className="add-friends"
          onClick={() => open({ kind: "add-friend" })}
        >
          {t("addFriends")}
        </Button>
      </PageHeader>
      <div className="side-columns">
        <div>
          <Loaded from={playlists}>{(data) => <Friends list={friendsIn(data)} />}</Loaded>
          <PlaylistOffers />
        </div>
        <aside>
          <Card title={t("addFriends")}>
            <AddFriend />
          </Card>
          <Peers />
        </aside>
      </div>
    </>
  );
}

function Friends({ list }: { list: Friend[] }) {
  const { t } = useServices();
  const [text, setText] = useState("");
  const [shown, setShown] = useState<"all" | "online">("all");
  const peers = usePeers();
  if (list.length === 0) {
    return <EmptyState icon="people" title={t("noFriends")} body={t("noFriendsBody")} />;
  }
  const isOnline = (friend: Friend) => friend.online || peers.has(friend.user);
  const wanted = text.trim().toLowerCase();
  const found = list.filter(
    (friend) => (shown === "all" || isOnline(friend)) && friend.name.toLowerCase().includes(wanted),
  );
  return (
    <>
      <div className="friend-tools">
        <input
          type="search"
          value={text}
          placeholder={t("searchFriend")}
          aria-label={t("searchFriend")}
          onChange={(event) => setText(event.target.value)}
        />
        <Pills
          label={t("filter")}
          value={shown}
          onChange={setShown}
          options={[
            { value: "all", label: t("all"), count: list.length },
            { value: "online", label: t("online"), count: list.filter(isOnline).length },
          ]}
        />
      </div>
      {found.length === 0 && <p className="muted">{t("noResults")}</p>}
      <ul>
        {found.map((friend) => (
          <FriendRow
            key={friend.user}
            friend={friend}
            online={isOnline(friend)}
            peer={peers.get(friend.user)}
          />
        ))}
      </ul>
    </>
  );
}

function FriendRow({
  friend,
  online,
  peer,
}: {
  friend: Friend;
  online: boolean;
  peer: Peer | undefined;
}) {
  const { api, t, run } = useServices();
  const { go } = useNavigation();
  const { session } = useListening();
  const owned = friend.shared.filter((playlist) => playlist.myRole === "owner");
  const listen = () =>
    run(async () => {
      // One session at a time: the one going on is shown.
      if (!session) await api.listen.start(t("listenDefaultTitle"), true, [friend.user]);
      go({ page: "listen" });
    });
  return (
    <li className="person-row friend">
      <PersonAvatar person={friend} online={online} size="l" />
      <span className="names">
        <span>{friend.name}</span>
        <small>{friend.shared.map((playlist) => playlist.title).join(", ")}</small>
      </span>
      <Latency peer={peer} />
      {online && (
        <>
          <Button className="listen-with" icon="headphones" onClick={listen}>
            {t("listenTogether")}
          </Button>
          <IconButton
            className="listen-small"
            icon="headphones"
            label={t("listenWith", { name: friend.name })}
            onClick={listen}
          />
        </>
      )}
      {owned.length > 0 && (
        <Menu
          label={t("moreFor", { title: friend.name })}
          items={owned.map((playlist) => ({
            label: t("removeFrom", { title: playlist.title }),
            icon: "trash" as const,
            danger: true,
            run: () => run(() => api.playlists.setRole(playlist.id, friend.user, "")),
          }))}
        />
      )}
    </li>
  );
}

/** The other devices that are connected, ours included. */
function Peers() {
  const { api, t } = useServices();
  const { revision } = useLibrary();
  const diagnostics = useAsync("diagnostics", () => api.app.diagnostics(), { revision });
  const peers = Number(diagnostics.data?.find(([key]) => key === "peers")?.[1] ?? 0);
  return (
    <Card
      title={t("peers")}
      aside={diagnostics.data && <span className="ok">{t("upToDate")}</span>}
    >
      <p className="muted">{peers === 0 ? t("noPeers") : t("peersCount", { count: peers })}</p>
      <p className="muted">{t("peersNote")}</p>
    </Card>
  );
}
