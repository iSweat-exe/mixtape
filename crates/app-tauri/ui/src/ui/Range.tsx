import {
  type ComponentProps,
  type CSSProperties,
  type ReactNode,
  useEffect,
  useEffectEvent,
  useRef,
} from "react";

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
  onCommit,
  ...rest
}: ComponentProps<"input"> & {
  value: number;
  min?: number;
  max?: number;
  mark?: number;
  bubble?: { part: number; text: ReactNode } | null;
  /**
   * The value chosen, once the slider is let go. Not the same as the finger leaving: on an iPhone
   * a tap only moves the slider after that.
   */
  onCommit?: (value: number) => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const commit = useEffectEvent((value: number) => onCommit?.(value));
  useEffect(() => {
    // React's `onChange` is the browser's `input`: its `change` has to be listened to directly.
    const slider = input.current;
    const change = () => slider && commit(Number(slider.value));
    slider?.addEventListener("change", change);
    return () => slider?.removeEventListener("change", change);
  }, []);
  const span = max - min;
  const fill = span > 0 ? (value - min) / span : 0;
  return (
    <span className="range-box">
      {mark !== undefined && span > 0 && (
        <i className="range-mark" style={{ left: at((mark - min) / span) }} />
      )}
      <input
        ref={input}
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
