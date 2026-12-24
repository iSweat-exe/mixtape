// An artist or an album (or a playlist of the account): a header, tracks, albums.
import { PageCards } from "../components/Tiles";
import { TrackList } from "../components/TrackList";
import { useAsync } from "../hooks/useAsync";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { Cover } from "../ui/Cover";
import { Loaded, PageHeader, Section } from "../ui/layout";
import { PlayButtons } from "../components/PlayButtons";

export function CataloguePage({ kind, id }: { kind: "artist" | "album"; id: string }) {
  const { api, t } = useServices();
  const { back } = useNavigation();
  const page = useAsync(`${kind}:${id}`, () => api.catalog[kind](id));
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
