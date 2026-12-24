/** Fast rise, slow fall: the bars drop back rather than flicker. */
export function settle(shown: number[], heard: number[]): number[] {
  return heard.map((target, i) => {
    const level = shown[i] ?? 0;
    return target > level ? level + (target - level) * 0.55 : level * 0.9 + target * 0.1;
  });
}

/** What the bars look like when motion is reduced: a fixed profile. */
export const STILL = Array.from(
  { length: 32 },
  (_, i) => 0.25 + 0.2 * Math.abs(Math.sin(i * 0.45)),
);
