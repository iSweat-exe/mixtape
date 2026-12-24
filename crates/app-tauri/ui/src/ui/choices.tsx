// Picking one value among several: pills, tabs.
import { type ReactNode, type Ref, type RefObject, useLayoutEffect, useRef } from "react";

export interface Option<V extends string> {
  value: V;
  label: ReactNode;
  count?: number;
  disabled?: boolean;
}

interface Props<V extends string> {
  label: string;
  options: Option<V>[];
  value: V;
  onChange: (value: V) => void;
}

function Choices<V extends string>({
  label,
  options,
  value,
  onChange,
  className,
  ref,
}: Props<V> & { className: string; ref?: Ref<HTMLDivElement> }) {
  return (
    <div ref={ref} className={className} role="group" aria-label={label}>
      {options.map((option) => (
        <button
          type="button"
          key={option.value}
          aria-pressed={option.value === value}
          disabled={option.disabled}
          onClick={() => onChange(option.value)}
        >
          {option.label}
          {option.count !== undefined && <small>{option.count}</small>}
        </button>
      ))}
    </div>
  );
}

export function Pills<V extends string>(props: Props<V>) {
  return <Choices {...props} className="pills" />;
}

export function Tabs<V extends string>(props: Props<V>) {
  const row = useRef<HTMLDivElement>(null);
  useUnderline(row);
  return <Choices {...props} ref={row} className="tabs" />;
}

/**
 * One line under the chosen tab, which slides to the next one. The tabs have the width of their
 * label, so their place is measured: after each render, and when the row is resized.
 */
function useUnderline(row: RefObject<HTMLDivElement | null>): void {
  useLayoutEffect(() => {
    const element = row.current;
    if (!element) return;
    const place = () => {
      const chosen = element.querySelector<HTMLElement>('[aria-pressed="true"]');
      if (!chosen) return;
      element.style.setProperty("--x", `${chosen.offsetLeft}px`);
      element.style.setProperty("--y", `${chosen.offsetTop + chosen.offsetHeight - 2}px`);
      element.style.setProperty("--width", `${chosen.offsetWidth}px`);
    };
    place();
    const resized = new ResizeObserver(place);
    resized.observe(element);
    // It slides only once it has been placed a first time.
    const frame = requestAnimationFrame(() => element.setAttribute("data-placed", ""));
    return () => {
      resized.disconnect();
      cancelAnimationFrame(frame);
    };
  });
}
