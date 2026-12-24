// An artist, an album or a playlist of an account: a header, tracks, albums.
import { PageCards } from "../components/Tiles";
import { TrackList } from "../components/TrackList";
import { useAsync } from "../hooks/useAsync";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { Cover } from "../ui/Cover";
import { Loaded, PageHeader, Section } from "../ui/layout";
import { PlayButtons } from "../components/PlayButtons";

export function CataloguePage({ kind, id }: { kind: "artist" | "album" | "spotify"; id: string }) {
  const { api, t } = useServices();
  const { back } = useNavigation();
  const { spotifyLibrary } = useLibrary();
  // The liked tracks were read with the library: they are not a playlist Spotify can open.
  const load = async () => {
    if (kind !== "spotify") return api.catalog[kind](id);
    if (id !== "liked") return api.spotify.playlist(id);
    const tracks = spotifyLibrary.data?.liked ?? [];
    return { title: t("spotifyLiked"), subtitle: "", image: null, tracks, albums: [] };
  };
  const page = useAsync(`${kind}:${id}`, load);
  return (
    <Loaded from={page}>
      {(data) => (
        <>
          <div className="hero">
            <Cover url={data.image} round={kind === "artist"} large />
            <PageHeader title={data.title} subtitle={data.subtitle} back={back}>
              <PlayButtons tracks={data.tracks} />
            </PageHeader>
          </div>
          <TrackList tracks={data.tracks} />
          {data.albums.length > 0 && (
            <Section title={t("albums")}>
              <div className="shelf">
                <PageCards tiles={data.albums} />
              </div>
            </Section>
          )}
        </>
      )}
    </Loaded>
  );
}
