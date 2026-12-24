import { useState } from "react";

import { useServices } from "../state/services";
import { Button } from "../ui/Button";
import { Pills } from "../ui/choices";
import { Modal } from "../ui/Modal";

export function InviteDialog({ playlist, onClose }: { playlist: string; onClose: () => void }) {
  const { api, t, run } = useServices();
  const [role, setRole] = useState<"editor" | "reader">("editor");
  const [link, setLink] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  return (
    <Modal title={t("invite")} onClose={onClose}>
      <p className="muted">{t("inviteNote")}</p>
      <Pills
        label={t("role")}
        value={role}
        options={[
          { value: "editor", label: t("role_editor") },
          { value: "reader", label: t("role_reader") },
        ]}
        onChange={(next) => {
          setRole(next);
          setLink(null);
        }}
      />
      <div className="name-row">
        <input
          type="text"
          readOnly
          value={link ?? ""}
          placeholder="mixtape://join/…"
          aria-label={t("invitationLink")}
        />
        <Button
          icon={copied ? "check" : "copy"}
          disabled={!link}
          onClick={() =>
            run(async () => {
              await navigator.clipboard.writeText(link ?? "");
              setCopied(true);
            })
          }
        >
          {t(copied ? "copied" : "copy")}
        </Button>
      </div>
      <div className="actions">
        <Button onClick={onClose}>{t("cancel")}</Button>
        <Button
          variant="primary"
          icon="link"
          onClick={() =>
            run(async () => {
              setLink(await api.playlists.invite(playlist, role));
              setCopied(false);
            })
          }
        >
          {t("createLink")}
        </Button>
      </div>
    </Modal>
  );
}
