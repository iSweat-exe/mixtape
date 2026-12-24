import { useNavigation } from "../state/navigation";
import { AddFriendDialog } from "./AddFriendDialog";
import { CreditsDialog } from "./CreditsDialog";
import { InviteDialog } from "./InviteDialog";
import { JoinDialog } from "./JoinDialog";
import { NewPlaylistDialog } from "./NewPlaylistDialog";

export function Dialogs() {
  const { dialog, open } = useNavigation();
  const close = () => open(null);
  switch (dialog?.kind) {
    case "new-playlist":
      return <NewPlaylistDialog onClose={close} />;
    case "join":
      return <JoinDialog onClose={close} />;
    case "add-friend":
      return <AddFriendDialog onClose={close} />;
    case "credits":
      return <CreditsDialog track={dialog.track} onClose={close} />;
    case "invite":
      return <InviteDialog playlist={dialog.playlist} onClose={close} />;
    default:
      return null;
  }
}
