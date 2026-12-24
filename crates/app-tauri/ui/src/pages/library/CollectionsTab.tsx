// The Albums and Artists tabs: liked tracks grouped.
import { Card } from "../../components/Tiles";
import { useAsync } from "../../hooks/useAsync";
import { type Collection, collections } from "../../lib/tracks";
import { useNavigation } from "../../state/navigation";
import { useServices } from "../../state/services";
import { EmptyState } from "../../ui/layout";
import { useLiked } from "./useLiked";

export function CollectionsTab({ kind }: { kind: "album" | "artist" }) {
  const { t } = useServices();
  const { tracks, details } = useLiked();
  const groups = collections(kind, tracks, details);
  if (groups.length === 0) {
    return (
      <EmptyState
        icon="music"
        title={t(kind === "album" ? "noAlbums" : "noArtists")}
        body={t("collectionsBody")}
      />
    );
  }
  return (
    <div className="grid">
      {groups.map((group) => (
        <CollectionCard key={group.name} kind={kind} group={group} />
      ))}
    </div>
  );
}

function CollectionCard({ kind, group }: { kind: "album" | "artist"; group: Collection }) {
  const { api, t, run } = useServices();
  const { go } = useNavigation();
  // Artists have no cover among the tracks: their photo is looked up.
  const photo = useAsync(`photo:${kind}:${group.name}`, async () =>
    kind === "artist" ? api.catalog.artistPhoto(group.name) : null,
  );
  const id = group.id ?? photo.data?.id;
  return (
    <Card
      title={group.name}
      subtitle={t("likedCount", { count: group.count })}
      image={group.image ?? photo.data?.image ?? null}
      round={kind === "artist"}
      onOpen={id ? () => go({ page: kind, id }) : undefined}
      onPlay={
        id
          ? () =>
              run(async () => {
                const page = await api.catalog[kind](id);
                if (page.tracks.length) await api.player.playList(page.tracks, 0);
              })
          : undefined
      }
    />
  );
}
