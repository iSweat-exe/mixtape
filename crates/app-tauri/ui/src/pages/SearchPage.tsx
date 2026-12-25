import { useState } from "react";

import type { SearchPage as Results } from "../api/types";
import { ServiceBadge } from "../components/ServiceBadge";
import { PageCards } from "../components/Tiles";
import { TrackList } from "../components/TrackList";
import { useAsync } from "../hooks/useAsync";
import { searchable, SERVICES, type Service } from "../lib/format";
import { MOBILE } from "../lib/platform";
import { useLibrary } from "../state/library";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { useSettings } from "../state/settings";
import { IconButton } from "../ui/Button";
import { Pills } from "../ui/choices";
import { Icon } from "../ui/Icon";
import { EmptyState, Loaded, Section } from "../ui/layout";

type Filter = "all" | Service;
/** Waits for a pause in typing before asking the services. */
const PAUSE_MS = 350;
const EMPTY: Results = { tracks: [], albums: [], artists: [], podcasts: [], episodes: [] };
let lastQuery = "";

export function SearchPage() {
  const { api, t } = useServices();
  const { back } = useNavigation();
  const { settings } = useSettings();
  const [text, setText] = useState(lastQuery);
  const [query, setQuery] = useState(lastQuery);
  const [timer, setTimer] = useState<ReturnType<typeof setTimeout>>();
  const [filter, setFilter] = useState<Filter>("all");

  const { spotify } = useLibrary();
  const searched = searchable(settings, spotify.data?.connected ?? false);
  const load = async () => {
    if (query.length < 2) return [];
    const answers = await Promise.allSettled(searched.map((s) => api.catalog.search(s, query)));
    // One service failing does not hide what the others found.
    if (answers.every((a) => a.status === "rejected")) {
      throw (answers[0] as PromiseRejectedResult).reason;
    }
    return answers.map((a, i) => ({
      service: searched[i] as Service,
      page: a.status === "fulfilled" ? a.value : EMPTY,
    }));
  };
  const results = useAsync(`search:${query}:${searched.join()}`, load, { keepPrevious: true });

  function type(next: string) {
    setText(next);
    clearTimeout(timer);
    setTimer(
      setTimeout(() => {
        lastQuery = next.trim();
        setQuery(lastQuery);
      }, PAUSE_MS),
    );
  }

  const found = results.data ?? [];
  const shown = found.filter((f) => filter === "all" || f.service === filter);
  const tracks = shown.flatMap((f) => f.page.tracks);
  const artists = shown.flatMap((f) => f.page.artists);
  const albums = shown.flatMap((f) => f.page.albums);
  const podcasts = shown.flatMap((f) => f.page.podcasts);
  const episodes = shown.flatMap((f) => f.page.episodes);
  const nothing = !(tracks.length + artists.length + albums.length + podcasts.length);
  const count = (service: Filter) =>
    found
      .filter((f) => service === "all" || f.service === service)
      .reduce((n, f) => n + f.page.tracks.length, 0);

  return (
    <>
      <label className="search-box">
        <Icon name="search" />
        <input
          type="search"
          value={text}
          placeholder={t("searchEverything")}
          aria-label={t("searchEverything")}
          autoFocus
          onChange={(event) => type(event.target.value)}
          onKeyDown={(event) => event.key === "Escape" && (text ? type("") : back?.())}
        />
        {MOBILE ? (
          text && (
            <IconButton
              icon="close"
              label={t("clearSearch")}
              // The keyboard stays open: the next search is typed at once.
              onPointerDown={(event) => event.preventDefault()}
              onClick={() => type("")}
            />
          )
        ) : (
          <button type="button" onClick={() => (text ? type("") : back?.())}>
            Esc
          </button>
        )}
      </label>
      <Pills
        label={t("services")}
        value={filter}
        onChange={setFilter}
        options={(["all", ...SERVICES] as const).map((value) => ({
          value,
          label: value === "all" ? t("all") : <ServiceBadge provider={value} />,
          count: count(value),
          disabled: value !== "all" && !searched.includes(value),
        }))}
      />
      {query.length < 2 ? (
        <EmptyState icon="search" title={t("searchTitle")} body={t("searchBody")} />
      ) : (
        <Loaded from={results}>
          {() =>
            nothing && !episodes.length ? (
              <p className="muted">{t("noResults")}</p>
            ) : (
              <>
                {artists.length + albums.length > 0 && (
                  <div className="search-columns">
                    {artists.length > 0 && (
                      <Section title={t("artists")}>
                        <div className="shelf">
                          <PageCards tiles={artists} />
                        </div>
                      </Section>
                    )}
                    {albums.length > 0 && (
                      <Section title={t("albums")}>
                        <div className="shelf">
                          <PageCards tiles={albums} />
                        </div>
                      </Section>
                    )}
                  </div>
                )}
                {tracks.length > 0 && (
                  <Section title={t("tracks")}>
                    <TrackList tracks={tracks} />
                  </Section>
                )}
                {podcasts.length > 0 && (
                  <Section title={t("podcasts")}>
                    <div className="shelf">
                      <PageCards tiles={podcasts} />
                    </div>
                  </Section>
                )}
                {episodes.length > 0 && (
                  <Section title={t("episodes")}>
                    <TrackList tracks={episodes} />
                  </Section>
                )}
              </>
            )
          }
        </Loaded>
      )}
    </>
  );
}
