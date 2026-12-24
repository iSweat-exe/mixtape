import type { PlaylistSummary } from "../api/types";
import { Brand } from "../components/Brand";
import { useContextMenu } from "../hooks/useContextMenu";
import { usePlaylistMenu } from "../hooks/usePlaylistMenu";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { useSettings } from "../state/settings";
import { IconButton } from "../ui/Button";
import { Avatar, Cover } from "../ui/Cover";
import { useProfilePhoto } from "../hooks/useProfilePhoto";
import { Menu } from "../ui/Menu";
import { NavLinks } from "./NavLinks";

export function Sidebar({ name, hidden }: { name: string; hidden: boolean }) {
  const { t } = useServices();
  return (
    <nav className="sidebar" aria-label={t("navigation")} inert={hidden}>
      <Brand />
      <NavLinks />
      <SharedPlaylists />
      <ProfileFooter name={name} />
    </nav>
  );
}

function SharedPlaylists() {
  const { t } = useServices();
  const { playlists } = useLibrary();
  const { open } = useNavigation();
  return (
    <div className="shared">
      <header>
        <h2>{t("sharedPlaylists")}</h2>
        <IconButton icon="link" label={t("joinByLink")} onClick={() => open({ kind: "join" })} />
        <IconButton
          icon="plus"
          label={t("newPlaylist")}
          onClick={() => open({ kind: "new-playlist" })}
        />
      </header>
      <ul>
        {playlists.items.map((playlist) => (
          <PlaylistLink key={playlist.id} playlist={playlist} />
        ))}
      </ul>
    </div>
  );
}

function PlaylistLink({ playlist }: { playlist: PlaylistSummary }) {
  const { t } = useServices();
  const { route, go } = useNavigation();
  const items = usePlaylistMenu()(playlist);
  const { menu, onContextMenu } = useContextMenu();
  return (
    <li onContextMenu={onContextMenu} data-drop-playlist={playlist.id}>
      <button
        type="button"
        className="playlist-link"
        title={playlist.title}
        aria-current={(route.page === "playlist" && route.id === playlist.id) || undefined}
        onClick={() => go({ page: "playlist", id: playlist.id })}
      >
        <Cover url={playlist.image} />
        <span>
          <strong className="ell">{playlist.title}</strong>
          <small className="ell">
            {playlist.members > 1
              ? t("membersCount", { count: playlist.members })
              : t("trackCount", { count: playlist.trackCount })}
          </small>
        </span>
      </button>
      <Menu
        bare
        ref={menu}
        label={playlist.title}
        heading={{ title: playlist.title, picture: playlist.image }}
        items={items}
      />
    </li>
  );
}

function ProfileFooter({ name }: { name: string }) {
  const { t } = useServices();
  const photo = useProfilePhoto();
  const { playlists } = useLibrary();
  const { settings } = useSettings();
  const { route, go } = useNavigation();
  const sharing = settings.network.offline ? "offline" : playlists.state;
  const state = sharing === "ready" ? "online" : sharing === "starting" ? "connecting" : "offline";
  return (
    <footer>
      <button
        type="button"
        className="profile"
        onClick={() => go({ page: "settings", tab: "profile" })}
      >
        <Avatar name={name} online={state === "online"} image={photo} />
        <span>
          <strong className="ell">{name}</strong>
          <small className="ell">{t(state)}</small>
        </span>
      </button>
      <IconButton
        icon="settings"
        filled={route.page === "settings"}
        label={t("settings")}
        active={route.page === "settings"}
        onClick={() => go({ page: "settings", tab: "appearance" })}
      />
    </footer>
  );
}
