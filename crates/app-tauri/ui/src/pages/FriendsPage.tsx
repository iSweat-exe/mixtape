import type { Member } from "../api/types";
import { useAsync } from "../hooks/useAsync";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { Button } from "../ui/Button";
import { Avatar } from "../ui/Cover";
import { SettingRow } from "../ui/fields";
import { EmptyState, Loaded, PageHeader } from "../ui/layout";

interface Friend extends Member {
  shared: string[];
}

/** Everyone who is a member of one of the playlists. */
export function FriendsPage() {
  const { api, t } = useServices();
  const { playlists, revision } = useLibrary();
  const { go } = useNavigation();
  const ids = playlists.items.map((p) => p.id);
  const load = async () => {
    const found = new Map<string, Friend>();
    for (const playlist of await Promise.all(ids.map((id) => api.playlists.get(id)))) {
      for (const member of playlist.members.filter((m) => !m.me)) {
        const friend = found.get(member.user) ?? { ...member, shared: [] };
        friend.online ||= member.online;
        friend.shared.push(playlist.title);
        found.set(member.user, friend);
      }
    }
    return [...found.values()].sort((a, b) => a.name.localeCompare(b.name));
  };
  const friends = useAsync(`friends:${ids.join()}`, load, { revision, fresh: true });
  return (
    <>
      <PageHeader title={t("friends")} subtitle={t("friendsNote")}>
        <Button icon="people" variant="primary" onClick={() => go({ page: "listen" })}>
          {t("listenTogether")}
        </Button>
      </PageHeader>
      <Loaded from={friends}>
        {(list) =>
          list.length === 0 ? (
            <EmptyState icon="people" title={t("noFriends")} body={t("noFriendsBody")} />
          ) : (
            list.map((friend) => (
              <SettingRow key={friend.user} title={friend.name} hint={friend.shared.join(", ")}>
                <span className="muted">{t(friend.online ? "online" : "offline")}</span>
                <Avatar name={friend.name} online={friend.online} />
              </SettingRow>
            ))
          )
        }
      </Loaded>
    </>
  );
}
