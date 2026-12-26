import { useState } from "react";

import type { Addition, PlaylistSummary, Shelf as ShelfData, Track } from "../api/types";
import { PeopleStack, PersonAvatar } from "../components/PersonAvatar";
import { PlaylistOffers } from "../components/PlaylistOffers";
import { ServiceBadge } from "../components/ServiceBadge";
import { PageCards, TrackCard, TrackCards } from "../components/Tiles";
import { useAsync } from "../hooks/useAsync";
import { searchable, SERVICES } from "../lib/format";
import { MOBILE } from "../lib/platform";
import { trackKey } from "../lib/tracks";
import { useLibrary } from "../state/library";
import { useListening } from "../state/listening";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { useSettings } from "../state/settings";
import { Button, IconButton } from "../ui/Button";
import { Cover } from "../ui/Cover";
import { Icon } from "../ui/Icon";
import { Loaded, Section } from "../ui/layout";
import { Shelf } from "../ui/Shelf";

export function HomePage({ name }: { name: string }) {
  const { api, t } = useServices();
  const { go } = useNavigation();
  const { playlists, revision } = useLibrary();
  const additions = useAsync("additions", () => api.playlists.recentAdditions(), { revision });
  const hour = new Date().getHours();
  const greeting = hour >= 5 && hour < 18 ? "goodDay" : "goodEvening";
  return (
    <>
      <div className="home-top">
        <button type="button" className="search-pill" onClick={() => go({ page: "search" })}>
          <Icon name="search" />
          <span>{t("searchEverything")}</span>
          {!MOBILE && <kbd>Ctrl K</kbd>}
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
      <Lead additions={additions.data ?? []} />
      <Additions list={additions.data ?? []} />
      <Recommendations />
    </>
  );
}

/** Friends connected right now, from the playlists shared with them. */
function FriendsOnline() {
  const { t } = useServices();
  const { go } = useNavigation();
  const online = useListening().friends.filter((friend) => friend.online);
  return (
    <button type="button" className="online muted" onClick={() => go({ page: "friends" })}>
      <PeopleStack people={online} size="l" />
      {t("friendsOnline", { count: online.length })}
    </button>
  );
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
  const off = (service: string) => {
    if (service === "deezer") return !settings.deezer.enabled;
    return note(service) !== undefined;
  };
  return (
    <div className="statuses">
      {SERVICES.map((service) => (
        <ServiceBadge key={service} provider={service} note={note(service)} off={off(service)} />
      ))}
    </div>
  );
}

/** What to come back to: the playlist a friend added to last, or the first of the list; and
 * beside it, the playlists one tap away. */
function Lead({ additions }: { additions: Addition[] }) {
  const { t } = useServices();
  const { go } = useNavigation();
  const { playlists } = useLibrary();
  const latest = additions[0];
  const resume =
    playlists.items.find((playlist) => playlist.id === latest?.playlistId) ?? playlists.items[0];
  const added = latest
    ? additions.filter((a) => a.playlistId === latest.playlistId && a.by === latest.by).length
    : 0;
  const said =
    latest && resume?.id === latest.playlistId
      ? t("addedBySomeone", { name: latest.by, count: added })
      : resume && t("trackCount", { count: resume.trackCount });
  const others = playlists.items.filter((playlist) => playlist.id !== resume?.id).slice(0, 5);
  return (
    <div className="lead">
      {resume && <Resume playlist={resume} said={said ?? ""} />}
      <div className="quick">
        <button type="button" onClick={() => go({ page: "library", tab: "liked" })}>
          <span className="cover empty liked">
            <Icon name="heart" filled />
          </span>
          <span>{t("likedSongs")}</span>
        </button>
        {others.map((playlist) => (
          <button
            key={playlist.id}
            type="button"
            data-drop-playlist={playlist.id}
            onClick={() => go({ page: "playlist", id: playlist.id })}
          >
            <Cover url={playlist.image} />
            <span>{playlist.title}</span>
          </button>
        ))}
      </div>
    </div>
  );
}

function Resume({ playlist, said }: { playlist: PlaylistSummary; said: string }) {
  const { api, t, run } = useServices();
  const { go } = useNavigation();
  const play = (shuffled: boolean) =>
    run(async () => {
      const { tracks } = await api.playlists.get(playlist.id);
      if (!tracks.length) return;
      const from = shuffled ? Math.floor(Math.random() * tracks.length) : 0;
      await api.player.playList(tracks, from);
      if (shuffled) await api.player.toggleShuffle();
    });
  return (
    <div className="resume" data-drop-playlist={playlist.id}>
      <button
        type="button"
        className="resume-cover"
        aria-label={t("open")}
        onClick={() => go({ page: "playlist", id: playlist.id })}
      >
        <Cover url={playlist.image} large />
      </button>
      <div className="resume-text">
        <span className="eyebrow">{t("resume")}</span>
        <h2>{playlist.title}</h2>
        <span className="muted ell">{said}</span>
        <div className="actions">
          <Button variant="primary" icon="play" onClick={() => play(false)}>
            {t("play")}
          </Button>
          <IconButton
            icon="shuffle"
            className="round"
            label={t("shuffleAll")}
            onClick={() => play(true)}
          />
        </div>
      </div>
    </div>
  );
}

function Additions({ list }: { list: Addition[] }) {
  const { api, t, run } = useServices();
  const tracks = list.map((a) => a.track);
  const play = (index: number) => run(() => api.player.playList(tracks, index));
  if (list.length === 0) {
    return (
      <Section title={t("addedByFriends")}>
        <p className="muted">{t("addedByFriendsEmpty")}</p>
      </Section>
    );
  }
  return (
    <Shelf title={t("addedByFriends")}>
      {list.map((addition, index) => (
        <Added
          key={`${trackKey(addition.track)}:${index}`}
          track={addition.track}
          by={{ user: addition.user, name: addition.by }}
          onPlay={() => play(index)}
        />
      ))}
    </Shelf>
  );
}

function Added({
  track,
  by,
  onPlay,
}: {
  track: Track;
  by: { user: string; name: string };
  onPlay: () => void;
}) {
  const { t } = useServices();
  return (
    <div className="tile-badge" title={t("addedBy", { name: by.name })}>
      <TrackCard track={track} onPlay={onPlay} />
      <PersonAvatar person={by} />
      {/* On a phone the name takes the place of the artist and of the picture. */}
      <small className="muted ell narrow-by">{t("byName", { name: by.name })}</small>
    </div>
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
