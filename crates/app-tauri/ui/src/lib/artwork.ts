// The services give pictures sized for lists. Their addresses say which size, so a larger one
// can be asked for where it is shown large.

type Larger = [host: RegExp, sizes: (url: string) => string[]];

const SERVICES: Larger[] = [
  // YouTube Music and Google accounts: `=w120-h120…` or `=s88…` at the end.
  [
    /\.(googleusercontent|ggpht)\.com$/,
    (url) => [url.replace(/=w\d+-h\d+/, "=w1440-h1440").replace(/=s\d+(?=-|$)/, "=s1440")],
  ],
  // YouTube videos: the name of the file is the size. The two largest are not always there.
  [
    /^i\d*\.ytimg\.com$/,
    (url) => {
      const video = /^(.*\/vi(?:_webp)?\/[^/]+\/)\w*(default|720)\.(jpg|webp)/.exec(url);
      return video
        ? ["maxresdefault", "hq720"].map((name) => `${video[1]}${name}.${video[3]}`)
        : [];
    },
  ],
  // Deezer draws the size asked, up to 1000 pixels for all covers.
  [/\.dzcdn\.net$/, (url) => [url.replace(/\/\d+x\d+(?=-)/, "/1000x1000")]],
  // SoundCloud: the picture as sent by the artist, when it was a JPEG.
  [/\.sndcdn\.com$/, (url) => [url.replace(/-(large|t\d+x\d+)\.jpg/, "-original.jpg")]],
];

/** The addresses to try for a picture shown large: the best first, the one given last. */
export function largeArtwork(url: string): string[] {
  const host = URL.canParse(url) ? new URL(url).hostname : "";
  const sizes = SERVICES.find(([pattern]) => pattern.test(host))?.[1](url) ?? [];
  return [...new Set([...sizes, url])];
}
