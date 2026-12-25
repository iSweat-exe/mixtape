// The Podcasts tab: the followed ones.
import { PageCards } from "../../components/Tiles";
import { useLibrary } from "../../state/library";
import { useServices } from "../../state/services";
import { EmptyState } from "../../ui/layout";

export function PodcastsTab() {
  const { t } = useServices();
  const { podcasts } = useLibrary();
  if (podcasts.length === 0) {
    return <EmptyState icon="radio" title={t("noPodcasts")} body={t("noPodcastsBody")} />;
  }
  return (
    <div className="grid">
      <PageCards tiles={podcasts} />
    </div>
  );
}
