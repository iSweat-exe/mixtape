import { useProfilePhoto } from "../hooks/useProfilePhoto";
import { useLibrary } from "../state/library";
import { useListening } from "../state/listening";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { Avatar, Cover } from "../ui/Cover";
import { Icon } from "../ui/Icon";

/** The header of the narrow layout: what the sidebar holds and the tabs do not. It floats over
 * the page, which is seen scrolling behind it. */
export function TopBar({ name, hidden }: { name: string; hidden: boolean }) {
  const { t } = useServices();
  const { route, go, open } = useNavigation();
  const photo = useProfilePhoto();
  const { playlists } = useLibrary();
  const { session, invites, friends } = useListening();
  const online = friends.filter((friend) => friend.online).length;
  const live = session !== null || invites.length > 0;
  const current = (on: boolean) => on || undefined;
  return (
    <header className="top-bar" inert={hidden}>
      <div className="top-row">
        <button
          type="button"
          className="top-profile"
          aria-label={name}
          onClick={() => go({ page: "settings", tab: "profile" })}
        >
          <Avatar name={name} image={photo} />
        </button>
        <button
          type="button"
          className="chip"
          aria-current={current(route.page === "friends")}
          onClick={() => go({ page: "friends" })}
        >
          <Icon name="people" />
          {t("friendsCount", { count: online })}
        </button>
        <button
          type="button"
          className="chip"
          aria-label={t("addFriends")}
          onClick={() => open({ kind: "add-friend" })}
        >
          <Icon name="userPlus" />
          {t("add")}
        </button>
        <button
          type="button"
          className="chip"
          aria-current={current(route.page === "listen")}
          onClick={() => go({ page: "listen" })}
        >
          <Icon name="headphones" />
          {t("listenTogether")}
          {live && <span className="live" aria-hidden="true" />}
        </button>
        <button type="button" className="chip" onClick={() => open({ kind: "join" })}>
          <Icon name="link" />
          {t("joinByLink")}
        </button>
        <button type="button" className="chip" onClick={() => open({ kind: "new-playlist" })}>
          <Icon name="plus" />
          {t("newPlaylist")}
        </button>
        {playlists.items.map((playlist) => (
          <button
            key={playlist.id}
            type="button"
            className="chip"
            data-drop-playlist={playlist.id}
            aria-current={current(route.page === "playlist" && route.id === playlist.id)}
            onClick={() => go({ page: "playlist", id: playlist.id })}
          >
            <Cover url={playlist.image} />
            {playlist.title}
          </button>
        ))}
      </div>
    </header>
  );
}
