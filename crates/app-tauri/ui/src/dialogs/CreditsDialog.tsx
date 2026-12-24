import type { Track } from "../api/types";
import { Credits } from "../pages/player/Credits";
import { useServices } from "../state/services";
import { Modal } from "../ui/Modal";

/** The credits of any track, from its menu. */
export function CreditsDialog({ track, onClose }: { track: Track; onClose: () => void }) {
  const { t } = useServices();
  return (
    <Modal title={t("credits")} onClose={onClose}>
      <Credits track={track} />
    </Modal>
  );
}
