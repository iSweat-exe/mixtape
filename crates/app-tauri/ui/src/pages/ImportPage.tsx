// Spotify import: files of the data export or a public link, matched on YouTube Music,
// then reviewed and kept as playlists. The matching goes on when the page is left.
import { useEffect, useState } from "react";

import type { ImportState } from "../api/types";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { useSettings } from "../state/settings";
import { Button } from "../ui/Button";
import { Toggle } from "../ui/fields";
import { Icon } from "../ui/Icon";
import { Card, PageHeader, Section } from "../ui/layout";

export function ImportPage() {
  const { api, t } = useServices();
  const { back } = useNavigation();
  const [state, setState] = useState<ImportState>();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string>();

  useEffect(() => {
    let alive = true;
    const keep = (next: ImportState) => {
      if (alive) setState(next);
    };
    void api.importer.state().then(keep, (error: unknown) => setProblem(String(error)));
    const stop = api.importer.subscribe(keep);
    return () => {
      alive = false;
      void stop.then((unsubscribe) => unsubscribe());
    };
  }, [api]);

  /** Acts, then shows where the import now is. */
  async function act(action: () => Promise<unknown>) {
    setBusy(true);
    setProblem(undefined);
    try {
      await action();
    } catch (error) {
      setProblem(String(error));
    } finally {
      setState(await api.importer.state());
      setBusy(false);
    }
  }

  return (
    <>
      <PageHeader title={t("importTitle")} subtitle={t("importNote")} back={back} />
      {problem && (
        <p className="error" role="alert">
          {problem}
        </p>
      )}
      {state && <Step state={state} busy={busy} act={act} />}
    </>
  );
}

interface StepProps {
  state: ImportState;
  busy: boolean;
  act: (action: () => Promise<unknown>) => Promise<void>;
}

function Step(props: StepProps) {
  switch (props.state.step) {
    case "files":
      return <Choose {...props} />;
    case "matching":
      return <Matching {...props} />;
    case "review":
      return <Review {...props} />;
    case "done":
      return <Done {...props} />;
  }
}

function Choose({ state, busy, act }: StepProps) {
  const { api, t } = useServices();
  const [link, setLink] = useState("");
  const chosen = state.playlists.filter((p) => p.selected).length;
  return (
    <>
      <Card title={t("importFromLink")}>
        <p className="muted">{t("importLinkNote")}</p>
        <form
          className="name-row stacked"
          onSubmit={(event) => {
            event.preventDefault();
            void act(async () => {
              await api.importer.addLink(link.trim());
              setLink("");
            });
          }}
        >
          <input
            type="text"
            aria-label={t("importLink")}
            placeholder="https://open.spotify.com/playlist/…"
            value={link}
            onChange={(event) => setLink(event.target.value)}
          />
          <Button type="submit" disabled={busy || !link.trim()}>
            {t("add")}
          </Button>
        </form>
      </Card>
      <Card title={t("importFromFiles")}>
        <p className="muted">{t("importFilesNote")}</p>
        {/* The content is read here: phones give no path to a file. */}
        <label className="button secondary file-pick">
          <Icon name="file" />
          {t("chooseFiles")}
          <input
            type="file"
            accept=".json,application/json"
            multiple
            aria-label={t("importFromFiles")}
            disabled={busy}
            onChange={(event) => {
              const files = [...(event.target.files ?? [])];
              event.target.value = "";
              void act(async () => {
                for (const file of files) await api.importer.addExport(await file.text());
              });
            }}
          />
        </label>
      </Card>
      {state.playlists.length > 0 && (
        <Section title={t("importChoose")}>
          {state.playlists.map((playlist, index) => (
            <Toggle
              key={`${index}:${playlist.name}`}
              title={playlist.liked ? t("likedSongs") : playlist.name || t("importUntitled")}
              hint={t("trackCount", { count: playlist.count })}
              checked={playlist.selected}
              onChange={(on) => void act(() => api.importer.select(index, on))}
            />
          ))}
          <div className="actions">
            <Button
              variant="primary"
              disabled={busy || chosen === 0}
              onClick={() => void act(() => api.importer.start())}
            >
              {t("importStart")}
            </Button>
            <Button onClick={() => void act(() => api.importer.reset())}>{t("cancel")}</Button>
          </div>
        </Section>
      )}
    </>
  );
}

function Matching({ state, act }: StepProps) {
  const { api, t } = useServices();
  return (
    <Card title={t("importMatching")}>
      <progress max={state.total} value={state.done} />
      <p className="muted" role="status">
        {t("importProgress", { done: state.done, total: state.total })}
      </p>
      <p className="muted">{t("importMayLeave")}</p>
      <div className="actions">
        <Button onClick={() => void act(() => api.importer.reset())}>{t("cancel")}</Button>
      </div>
    </Card>
  );
}

function Review({ state, busy, act }: StepProps) {
  const { api, t } = useServices();
  const { signedIn } = useSettings();
  const [youtube, setYoutube] = useState(false);
  const review = state.review;
  return (
    <>
      <Card title={t("importResult")}>
        <p>
          {t("importCounts", {
            matched: state.matched,
            review: state.toReview,
            missing: state.notFound,
          })}
        </p>
        {signedIn && (
          <Toggle
            title={t("importToYouTube")}
            hint={t("importToYouTubeHint")}
            checked={youtube}
            onChange={setYoutube}
          />
        )}
        <div className="actions">
          <Button
            variant="primary"
            disabled={busy}
            onClick={() =>
              void act(() =>
                api.importer.finish(
                  { liked: t("likedSongs"), untitled: t("importUntitled") },
                  youtube,
                ),
              )
            }
          >
            {t("importCreate")}
          </Button>
          <Button onClick={() => void act(() => api.importer.reset())}>{t("cancel")}</Button>
        </div>
      </Card>
      {review && <ReviewCard key={`${review.playlist}:${review.item}`} review={review} act={act} />}
      <Missing tracks={state.missing} />
    </>
  );
}

function ReviewCard({
  review,
  act,
}: {
  review: NonNullable<ImportState["review"]>;
  act: StepProps["act"];
}) {
  const { api, t } = useServices();
  const [query, setQuery] = useState(`${review.artist} ${review.title}`);
  const { playlist, item } = review;
  return (
    <Card title={t("importReview", { title: review.title, artist: review.artist })}>
      {review.options.map((option, index) => (
        <label key={option.track.id} className="setting-row">
          <span>
            {option.track.title}
            <span className="muted">
              {" "}
              · {option.track.artist} · {option.score} %
            </span>
          </span>
          <input
            type="radio"
            name="candidate"
            checked={index === review.choice}
            onChange={() => void act(() => api.importer.choose(playlist, item, index))}
          />
        </label>
      ))}
      <form
        className="name-row"
        onSubmit={(event) => {
          event.preventDefault();
          void act(() => api.importer.search(playlist, item, query));
        }}
      >
        <input
          type="search"
          aria-label={t("search")}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        <Button type="submit" disabled={!query.trim()}>
          {t("search")}
        </Button>
      </form>
      <div className="actions">
        <Button
          variant="primary"
          onClick={() => void act(() => api.importer.confirm(playlist, item))}
        >
          {t("importConfirm")}
        </Button>
        <Button onClick={() => void act(() => api.importer.skip(playlist, item))}>
          {t("importSkip")}
        </Button>
      </div>
    </Card>
  );
}

function Missing({ tracks }: { tracks: ImportState["missing"] }) {
  const { t } = useServices();
  if (tracks.length === 0) return null;
  return (
    <details>
      <summary>{t("importMissing", { count: tracks.length })}</summary>
      <ul>
        {tracks.map((track, index) => (
          <li key={`${index}:${track.title}`}>
            {track.title} <span className="muted">· {track.artist}</span>
          </li>
        ))}
      </ul>
    </details>
  );
}

function Done({ state, act }: StepProps) {
  const { api, t } = useServices();
  const { go } = useNavigation();
  return (
    <>
      <Card title={t("importDone")}>
        {state.created.map((playlist) => (
          <div className="actions" key={playlist.id}>
            <Button icon="library" onClick={() => go({ page: "playlist", id: playlist.id })}>
              {playlist.title}
            </Button>
          </div>
        ))}
        <div className="actions">
          <Button variant="primary" onClick={() => void act(() => api.importer.reset())}>
            {t("importAnother")}
          </Button>
        </div>
      </Card>
      <Missing tracks={state.missing} />
    </>
  );
}
