import { useEffect, useRef } from "react";

import type { LyricLine, Track } from "../../api/types";
import { useAsync } from "../../hooks/useAsync";
import { useWordFill } from "../../hooks/useWordFill";
import { trackKey } from "../../lib/tracks";
import { usePlayer, useServices } from "../../state/services";
import { Button } from "../../ui/Button";
import { Skeleton } from "../../ui/Skeleton";

export function LyricsPanel({ track }: { track: Track }) {
  const { api, t } = useServices();
  const lyrics = useAsync(`lyrics:${trackKey(track)}`, () => api.catalog.lyrics(track));
  const found = lyrics.data;
  if (lyrics.error) {
    return (
      <div className="lyrics-message" role="alert">
        <h2>{t("lyricsFailed")}</h2>
        <p className="muted">{lyrics.error}</p>
        <Button onClick={lyrics.reload}>{t("retry")}</Button>
      </div>
    );
  }
  if (found === undefined) return <Skeleton label={t("loading")} />;
  if (!found || found.lines.length === 0) {
    return (
      <div className="lyrics-message">
        <h2>{t("noLyrics")}</h2>
        <p className="muted">{t("noLyricsBody")}</p>
      </div>
    );
  }
  return (
    <>
      <Lines lines={found.lines} />
      {found.source && (
        <p className="muted lyrics-source">
          {found.submitter
            ? t("sourceBy", { name: found.source, author: found.submitter })
            : t("source", { name: found.source })}
        </p>
      )}
    </>
  );
}

function Lines({ lines }: { lines: LyricLine[] }) {
  // The index of the line being sung: the state holds it, so it changes only between lines.
  const active = usePlayer((s) =>
    lines.findLastIndex((line) => line.startMs !== null && line.startMs <= s.positionMs),
  );
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => {
    // Only the list moves: `scrollIntoView` would also scroll the player around it.
    const box = list.current;
    const line = box?.children[active] as HTMLElement | undefined;
    if (!box || !line) return;
    box.scrollTo({
      top: line.offsetTop - (box.clientHeight - line.offsetHeight) / 2,
      behavior: "smooth",
    });
  }, [active]);
  const synced = lines.some((line) => line.startMs !== null);
  return (
    <ol className="lyrics" data-synced={synced || undefined} ref={list}>
      {lines.map((line, index) => (
        <Line key={index} line={line} active={index === active} />
      ))}
    </ol>
  );
}

function Line({ line, active }: { line: LyricLine; active: boolean }) {
  const { api, run } = useServices();
  const words = useRef<HTMLSpanElement>(null);
  const sung = active && line.words.length > 0;
  useWordFill(words, line.words, sung);
  const { startMs } = line;
  return (
    <li aria-current={active || undefined}>
      <button
        type="button"
        disabled={startMs === null}
        onClick={() => startMs !== null && run(() => api.player.seek(startMs))}
      >
        {sung ? (
          <span className="words" ref={words}>
            {line.words.map((word, index) => (
              <span key={index}>{word.text}</span>
            ))}
          </span>
        ) : (
          line.text || "♪"
        )}
      </button>
    </li>
  );
}
