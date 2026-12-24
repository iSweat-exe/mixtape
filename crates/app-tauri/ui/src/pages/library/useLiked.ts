import { allLiked } from "../../lib/tracks";
import { useLibrary } from "../../state/library";

/** Liked tracks of this device and of the signed-in account. */
export function useLiked() {
  const { likes, account } = useLibrary();
  const details = account.data?.liked ?? [];
  return { tracks: allLiked(likes, details), details };
}
