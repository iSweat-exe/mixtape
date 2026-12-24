import { PlayButtons } from "../../components/PlayButtons";
import { TrackList } from "../../components/TrackList";
import { useServices } from "../../state/services";
import { EmptyState } from "../../ui/layout";
import { useLiked } from "./useLiked";

export function LikedTab() {
  const { t } = useServices();
  const { tracks } = useLiked();
  if (tracks.length === 0) {
    return <EmptyState icon="heart" title={t("noLikes")} body={t("noLikesBody")} />;
  }
  return (
    <>
      <div className="hero-actions">
        <PlayButtons tracks={tracks} />
      </div>
      <TrackList tracks={tracks} />
    </>
  );
}
