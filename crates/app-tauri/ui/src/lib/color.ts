/** The most vivid tone of RGBA pixels, lightened to stay readable on dark surfaces. */
export function accentFrom(pixels: ArrayLike<number>): string | null {
  let best: [number, number, number] | null = null;
  let score = 0.12;
  for (let i = 0; i + 2 < pixels.length; i += 4) {
    const [r, g, b] = [pixels[i] ?? 0, pixels[i + 1] ?? 0, pixels[i + 2] ?? 0];
    const max = Math.max(r, g, b);
    const vivid = max === 0 ? 0 : ((max - Math.min(r, g, b)) / max) * (max / 255);
    if (vivid > score) {
      score = vivid;
      best = [r, g, b];
    }
  }
  if (!best) return null;
  // Contrast guard: raise dark colours until their brightest channel is bright enough.
  const lift = Math.max(1, 200 / Math.max(...best));
  const [r, g, b] = best.map((c) => Math.min(255, Math.round(c * lift)));
  return `rgb(${r}, ${g}, ${b})`;
}

/** Dark or white ink, whichever reads better on this `rgb()` colour. */
export function inkOn(colour: string): string {
  const [r = 0, g = 0, b = 0] = (colour.match(/\d+/g) ?? []).map((part) => {
    const value = Number(part) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.18 ? "#14100a" : "#ffffff";
}
