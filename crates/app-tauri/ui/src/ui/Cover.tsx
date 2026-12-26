import { useState } from "react";

import { largeArtwork } from "../lib/artwork";
import { Icon, type IconName } from "./Icon";

/** YouTube answers a picture it does not have with a grey one of this width. */
const MISSING_WIDTH = 120;

/** A square picture, or an icon when there is none or it cannot be loaded. */
export function Cover({
  url,
  round = false,
  fallback = "music",
  large = false,
}: {
  url: string | null;
  round?: boolean;
  fallback?: IconName;
  /** Shown large: the best size the service has is asked for. */
  large?: boolean;
}) {
  const [refused, setRefused] = useState<string[]>([]);
  const className = round ? "cover round" : "cover";
  const sizes = url ? (large ? largeArtwork(url) : [url]) : [];
  const source = sizes.find((size) => !refused.includes(size));
  const refuse = (size: string) => setRefused((all) => [...all, size]);
  return source ? (
    <img
      key={source}
      className={className}
      src={source}
      alt=""
      loading="lazy"
      decoding="async"
      // Google's image hosts refuse some requests that name the page asking.
      referrerPolicy="no-referrer"
      onError={() => refuse(source)}
      onLoad={(event) => {
        if (source !== url && event.currentTarget.naturalWidth <= MISSING_WIDTH) refuse(source);
      }}
    />
  ) : (
    <span className={`${className} empty`}>
      <Icon name={fallback} />
    </span>
  );
}

/** One colour per name, the same everywhere, dark enough for white letters. */
const COLOURS = ["#3d5a6c", "#3f6b52", "#8a4a6f", "#7a5a2e", "#4a5a8a", "#7a4a3a"];

function colourOf(name: string): string {
  let sum = 0;
  for (const letter of name) sum = (sum + (letter.codePointAt(0) ?? 0)) % 4096;
  return COLOURS[sum % COLOURS.length] as string;
}

export function Avatar({
  name,
  online,
  image,
  size,
}: {
  name: string;
  online?: boolean;
  image?: string | null;
  size?: "s" | "l" | "xl";
}) {
  return (
    <span
      className="avatar"
      data-size={size}
      style={{ background: colourOf(name) }}
      aria-hidden="true"
    >
      {image ? <img src={image} alt="" /> : name.trim().charAt(0).toUpperCase() || "?"}
      {online && <i className="dot" />}
    </span>
  );
}

/** How many faces a stack shows before counting the others. */
const FACES = 3;

interface Face {
  user: string;
  name: string;
  image?: string | undefined;
}

export function AvatarStack({ people, size = "s" }: { people: Face[]; size?: "s" | "l" }) {
  if (people.length === 0) return null;
  const more = people.length - FACES;
  return (
    <span className="stack" aria-hidden="true">
      {people.slice(0, FACES).map(({ user, name, image }) => (
        <Avatar key={user} name={name} image={image ?? null} size={size} />
      ))}
      {more > 0 && (
        <span className="avatar count" data-size={size}>
          +{more}
        </span>
      )}
    </span>
  );
}
