import type { ComponentProps, CSSProperties } from "react";

/** A horizontal slider filled up to its value, the same on every system. */
export function Range({
  value,
  min = 0,
  max = 100,
  ...rest
}: ComponentProps<"input"> & { value: number; min?: number; max?: number }) {
  const fill = max > min ? ((value - min) / (max - min)) * 100 : 0;
  return (
    <input
      type="range"
      className="range"
      value={value}
      min={min}
      max={max}
      style={{ "--fill": `${fill}%` } as CSSProperties}
      {...rest}
    />
  );
}
