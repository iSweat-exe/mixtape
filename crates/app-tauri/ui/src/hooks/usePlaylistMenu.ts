import type { PlaylistSummary } from "../api/types";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import type { MenuItem } from "../ui/Menu";
import { useConfirm } from "../ui/Confirm";

/** The menu of a shared playlist, wherever it is listed. */
export function usePlaylistMenu(): (playlist: PlaylistSummary) => MenuItem[] {
  const { api, t, run } = useServices();
  const confirm = useConfirm();
  const { route, go } = useNavigation();
  return ({ id, title }) => [
    { label: t("open"), icon: "forward", run: () => go({ page: "playlist", id }) },
    {
      label: t("play"),
      icon: "play",
      run: () =>
        run(async () => {
          const { tracks } = await api.playlists.get(id);
          if (tracks.length) await api.player.playList(tracks, 0);
        }),
    },
    {
      separated: true,
      danger: true,
      label: t("leave"),
      icon: "trash",
      run: () =>
        run(async () => {
          if (!(await confirm(t("leaveConfirm", { title }), t("leave")))) return;
          await api.playlists.leave(id);
          // The page of a playlist that was left has nothing to show.
          if (route.page === "playlist" && route.id === id) {
            go({ page: "library", tab: "playlists" });
          }
        }),
    },
  ];
}
