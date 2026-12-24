import { useState } from "react";

import { useAsync } from "../hooks/useAsync";
import { useCurrentTrack, useServices } from "../state/services";
import { useSettings } from "../state/settings";
import { Visualizer } from "./Visualizer";

/** The cover is drawn this many times smaller, then enlarged: a blur then costs little. */
const SHRINK = 8;

/** Behind everything: the cover blurred, the theme's gradient, or nothing. */
export function Background() {
  const { settings } = useSettings();
  const artwork = useCurrentTrack()?.artworkUrl ?? null;
  const { background, blur, dim } = settings.appearance;
  const kind = background ?? "artwork";
  return (
    <div className="background" data-kind={kind} aria-hidden="true">
      {kind === "artwork" && <Artwork url={artwork} blur={blur / SHRINK} square />}
      {kind === "image" && <Picture blur={blur / SHRINK} path={settings.appearance.image_path} />}
      {kind === "video" && (
        <Video
          blur={blur}
          path={settings.appearance.video_path}
          still={settings.appearance.reduce_motion}
        />
      )}
      {kind === "visualizer" && (
        <Visualizer blur={blur} still={settings.appearance.reduce_motion} />
      )}
      <div style={{ opacity: dim }} />
    </div>
  );
}

function Picture({ blur, path }: { blur: number; path: string | null }) {
  const { api } = useServices();
  const file = useAsync(`image:${path}`, () => api.profile.background(false));
  return <Artwork url={file.data ?? null} blur={blur} />;
}

function Video({ blur, path, still }: { blur: number; path: string | null; still: boolean }) {
  const { api } = useServices();
  const file = useAsync(`video:${path}`, () => api.profile.background(true));
  if (!file.data) return null;
  return (
    <video
      key={`${file.data}:${still}`}
      src={file.data}
      autoPlay={!still}
      muted
      loop
      playsInline
      style={{ filter: blur ? `blur(${blur}px)` : undefined }}
    />
  );
}

/**
 * The previous picture stays underneath until the next one has faded in. `square` keeps only
 * the middle square: the covers of videos carry their sleeve between two black bands.
 */
export function Artwork({
  url,
  blur,
  square,
}: {
  url: string | null;
  blur: number;
  square?: boolean;
}) {
  const [loaded, setLoaded] = useState<string[]>([]);
  const previous = loaded.filter((other) => other !== url).slice(-1);
  return [...previous, ...(url ? [url] : [])].map((source) => (
    <img
      key={source}
      src={source}
      alt=""
      referrerPolicy="no-referrer"
      data-loaded={loaded.includes(source)}
      data-square={square || undefined}
      style={{ filter: `blur(${blur}px)` }}
      onLoad={() => setLoaded((all) => [...all.filter((o) => o !== source), source].slice(-2))}
    />
  ));
}
