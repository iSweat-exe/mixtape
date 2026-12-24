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

export function Avatar({
  name,
  online,
  image,
}: {
  name: string;
  online?: boolean;
  image?: string | null;
}) {
  return (
    <span className="avatar" aria-hidden="true">
      {image ? <img src={image} alt="" /> : name.trim().charAt(0).toUpperCase() || "?"}
      {online && <i className="dot" />}
    </span>
  );
}
