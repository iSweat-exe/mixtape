// The application's logo, from the brand kit (`assets/brand/logo`). The colours are in base.css.
import type { CSSProperties } from "react";

import symbolSmall from "../../../../../assets/brand/logo/symbol/mixtape-symbol-small.svg";
import wordmark from "../../../../../assets/brand/logo/wordmark/mixtape-wordmark-black.svg";
import symbol from "../../../../../assets/brand/logo/symbol/mixtape-symbol-black.svg";

const shape = (file: string, style?: CSSProperties) =>
  ({ ...style, "--icon": `url("${file}")` }) as CSSProperties;

/** The cassette alone. Decorative: the name of the application is always near it. */
export function Mark({ width = 72 }: { width?: number }) {
  return <span className="mark" aria-hidden="true" style={shape(symbol, { width })} />;
}

/** The cassette and the name, for small places: the cassette is the one drawn for them. */
export function Brand() {
  return (
    <div className="logo" role="img" aria-label="Mixtape">
      <span className="mark small" style={shape(symbolSmall)} />
      <span className="wordmark" style={shape(wordmark)} />
    </div>
  );
}
