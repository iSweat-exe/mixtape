import { AddFriend } from "../components/AddFriend";
import { useServices } from "../state/services";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";

export function AddFriendDialog({ onClose }: { onClose: () => void }) {
  const { t } = useServices();
  return (
    <Modal title={t("addFriends")} onClose={onClose}>
      <AddFriend onDone={onClose} />
      <Button onClick={onClose}>{t("close")}</Button>
    </Modal>
  );
}
