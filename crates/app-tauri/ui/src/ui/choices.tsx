// Picking one value among several: pills, tabs.
import type { ReactNode } from "react";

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
}: Props<V> & { className: string }) {
  return (
    <div className={className} role="group" aria-label={label}>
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
  return <Choices {...props} className="tabs" />;
}
