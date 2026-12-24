import { useState } from "react";

import type { Shelf as ShelfData } from "../api/types";
import { PlaylistOffers } from "../components/PlaylistOffers";
import { ServiceBadge } from "../components/ServiceBadge";
import { PageCards, TrackCards } from "../components/Tiles";
import { TrackList } from "../components/TrackList";
import { useAsync } from "../hooks/useAsync";
import { searchable, SERVICES } from "../lib/format";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { useSettings } from "../state/settings";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Card, Loaded, Section } from "../ui/layout";
import { Shelf } from "../ui/Shelf";

export function HomePage({ name }: { name: string }) {
  const { t } = useServices();
  const { go } = useNavigation();
  const { playlists } = useLibrary();
  const hour = new Date().getHours();
  const greeting = hour >= 5 && hour < 18 ? "goodDay" : "goodEvening";
  return (
    <>
      <div className="home-top">
        <button type="button" className="search-pill" onClick={() => go({ page: "search" })}>
          <Icon name="search" />
          <span>{t("searchEverything")}</span>
          <kbd>Ctrl K</kbd>
        </button>
        <ServiceStatus />
      </div>
      <header className="greeting">
        <h1>{t(greeting, { name })}</h1>
        <FriendsOnline />
      </header>
      {/* Its place is kept while sharing starts, so that nothing below moves. */}
      {playlists.items.length === 0 && (
        <p className={playlists.state === "ready" ? "muted" : "muted reserved"}>
          {t("noPlaylistsYet")}
        </p>
      )}
      <PlaylistOffers />
      <div className="home-columns">
        <Additions />
        <div className="peers">
          <Peers />
        </div>
      </div>
      <Recommendations />
    </>
  );
}

/** Friends connected right now, from the playlists shared with them. */
function FriendsOnline() {
  const { t } = useServices();
  const { revision } = useLibrary();
  const { api } = useServices();
  const diagnostics = useAsync("diagnostics", () => api.app.diagnostics(), { revision });
  const online = Number(diagnostics.data?.find(([key]) => key === "peers")?.[1] ?? 0);
  return <span className="muted">{t("friendsOnline", { count: online })}</span>;
}

function ServiceStatus() {
  const { t } = useServices();
  const { signedIn, settings } = useSettings();
  const { spotify } = useLibrary();
  const note = (service: string) => {
    if (service === "ytmusic") return signedIn ? undefined : t("notConnected");
    if (service === "deezer") return t(settings.deezer.enabled ? "searchOnly" : "disabled");
    if (service === "soundcloud") {
      return searchable(settings).includes("soundcloud") ? undefined : t("notConnected");
    }
    return spotify.data?.connected ? undefined : t("notConnected");
  };
  return (
    <div className="statuses">
      {SERVICES.map((service) => (
        <ServiceBadge key={service} provider={service} note={note(service)} />
      ))}
    </div>
  );
}

function Additions() {
  const { api, t, run } = useServices();
  const { revision } = useLibrary();
  const additions = useAsync("additions", () => api.playlists.recentAdditions(), { revision });
  const list = additions.data ?? [];
  const tracks = list.map((a) => a.track);
  return (
    <Section title={t("addedByFriends")}>
      {list.length === 0 ? (
        <p className="muted">{t("addedByFriendsEmpty")}</p>
      ) : (
        <TrackList
          tracks={tracks}
          onPlay={(index) => run(() => api.player.playList(tracks, index))}
        />
      )}
    </Section>
  );
}

function Peers() {
  const { api, t } = useServices();
  const { revision } = useLibrary();
  const diagnostics = useAsync("diagnostics", () => api.app.diagnostics(), { revision });
  const peers = Number(diagnostics.data?.find(([key]) => key === "peers")?.[1] ?? 0);
  return (
    <Card
      title={t("peers")}
      aside={diagnostics.data && <span className="ok">{t("upToDate")}</span>}
    >
      <p className="muted">{peers === 0 ? t("noPeers") : t("peersCount", { count: peers })}</p>
      <p className="muted">{t("peersNote")}</p>
    </Card>
  );
}

interface More {
  shelves: ShelfData[];
  next: string | null;
}

/** YouTube Music's home, page after page. */
function Recommendations() {
  const { api, t, run, cache } = useServices();
  const first = useAsync("home", () => api.catalog.home(null));
  const [more, setMore] = useState(() => cache.get("home:more") as More | undefined);
  const [busy, setBusy] = useState(false);
  return (
    <Loaded from={first}>
      {(page) => {
        const shelves = [...page.shelves, ...(more?.shelves ?? [])];
        const next = more ? more.next : page.next;
        return (
          <>
            {shelves.map((shelf, index) => (
              <Shelf key={`${shelf.title}:${index}`} title={shelf.title}>
                <TrackCards tracks={shelf.tracks} />
                <PageCards tiles={shelf.tiles} />
              </Shelf>
            ))}
            {next && (
              <Button
                variant="ghost"
                className="more"
                disabled={busy}
                onClick={() => {
                  setBusy(true);
                  run(async () => {
                    try {
                      const found = await api.catalog.home(next);
                      const all = {
                        shelves: [...(more?.shelves ?? []), ...found.shelves],
                        next: found.next,
                      };
                      cache.set("home:more", all);
                      setMore(all);
                    } finally {
                      setBusy(false);
                    }
                  });
                }}
              >
                {t(busy ? "loading" : "showMore")}
              </Button>
            )}
          </>
        );
      }}
    </Loaded>
  );
}
