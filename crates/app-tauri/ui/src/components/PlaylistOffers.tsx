// Playlists friends offer to share, waiting for an answer.
import { useAsync } from "../hooks/useAsync";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { Button } from "../ui/Button";
import { SettingRow } from "../ui/fields";
import { Card } from "../ui/layout";

export function PlaylistOffers() {
  const { api, t, run } = useServices();
  const { go } = useNavigation();
  const { revision } = useLibrary();
  const offers = useAsync("offers", () => api.playlists.offers(), { revision, fresh: true });
  if (!offers.data?.length) return null;
  return (
    <Card title={t("offers")}>
      {offers.data.map((offer) => (
        <SettingRow
          key={offer.id}
          title={offer.title}
          hint={t("offeredBy", { name: offer.from, count: offer.trackCount })}
        >
          <Button
            variant="primary"
            onClick={() =>
              run(async () => {
                const id = await api.playlists.acceptOffer(offer.id);
                go({ page: "playlist", id });
              })
            }
          >
            {t("acceptOffer")}
          </Button>
          <Button
            onClick={() =>
              run(async () => {
                await api.playlists.declineOffer(offer.id);
                offers.reload();
              })
            }
          >
            {t("decline")}
          </Button>
        </SettingRow>
      ))}
    </Card>
  );
}
