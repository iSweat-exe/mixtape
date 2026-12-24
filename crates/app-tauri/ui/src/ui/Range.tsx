import type { ComponentProps, CSSProperties, ReactNode } from "react";

/** The thumb is this wide: its middle travels the track less one thumb. */
export const THUMB = 14;

/** Where the middle of the thumb stands for a part of the travel, from 0 to 1. */
export const at = (part: number) => `calc(${THUMB / 2}px + (100% - ${THUMB}px) * ${part})`;

/**
 * A horizontal slider filled up to its value, the same on every system. `mark` points at the
 * usual value, and `bubble` says a value above the track.
 */
export function Range({
  value,
  min = 0,
  max = 100,
  mark,
  bubble,
  ...rest
}: ComponentProps<"input"> & {
  value: number;
  min?: number;
  max?: number;
  mark?: number;
  bubble?: { part: number; text: ReactNode } | null;
}) {
  const span = max - min;
  const fill = span > 0 ? (value - min) / span : 0;
  return (
    <span className="range-box">
      {mark !== undefined && span > 0 && (
        <i className="range-mark" style={{ left: at((mark - min) / span) }} />
      )}
      <input
        type="range"
        className="range"
        value={value}
        min={min}
        max={max}
        style={{ "--fill": at(fill) } as CSSProperties}
        {...rest}
      />
      {bubble && (
        <span className="range-bubble" style={{ left: at(bubble.part) }} aria-hidden="true">
          {bubble.text}
        </span>
      )}
    </span>
  );
}
