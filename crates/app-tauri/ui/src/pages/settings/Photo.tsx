import { useProfilePhoto } from "../../hooks/useProfilePhoto";
import { useServices } from "../../state/services";
import { Button } from "../../ui/Button";
import { Avatar } from "../../ui/Cover";
import { Card } from "../../ui/layout";

/** The picture friends see next to the name. */
export function Photo({ name }: { name: string }) {
  const { api, t, run, photoChanged } = useServices();
  const photo = useProfilePhoto();
  const change = (work: () => Promise<unknown>) =>
    run(async () => {
      await work();
      photoChanged();
    });
  return (
    <Card title={t("photo")}>
      <div className="name-row">
        <Avatar name={name} image={photo} />
        <Button variant="primary" icon="file" onClick={() => change(api.profile.choosePhoto)}>
          {t("choosePhoto")}
        </Button>
        {photo && (
          <Button onClick={() => change(api.profile.removePhoto)}>{t("removePhoto")}</Button>
        )}
      </div>
      <p className="muted">{t("photoNote")}</p>
    </Card>
  );
}
