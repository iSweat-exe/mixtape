// Form controls, each with its label.
import type { ComponentProps, ReactNode } from "react";

import { Dropdown } from "./Dropdown";
import { Range } from "./Range";

export function SettingRow({
  title,
  hint,
  children,
}: {
  title: string;
  hint?: string;
  children?: ReactNode;
}) {
  return (
    <div className="setting-row">
      <div>
        <span>{title}</span>
        {hint && <p className="muted">{hint}</p>}
      </div>
      {children}
    </div>
  );
}

export function Toggle({
  title,
  hint,
  checked,
  disabled,
  onChange,
}: {
  title: string;
  hint?: string;
  checked: boolean;
  disabled?: boolean;
  onChange?: (checked: boolean) => void;
}) {
  return (
    <SettingRow title={title} hint={hint}>
      <input
        type="checkbox"
        role="switch"
        aria-label={title}
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange?.(event.target.checked)}
      />
    </SettingRow>
  );
}

export function Slider({
  label,
  value,
  text,
  onChange,
  ...rest
}: Omit<ComponentProps<"input">, "onChange" | "value" | "min" | "max"> & {
  min?: number;
  max?: number;
  label: string;
  value: number;
  /** The value as shown next to the slider. */
  text: string;
  onChange: (value: number) => void;
}) {
  return (
    <label className="slider">
      <span>{label}</span>
      <Range
        value={value}
        aria-valuetext={text}
        onChange={(event) => onChange(Number(event.target.value))}
        {...rest}
      />
      <output>{text}</output>
    </label>
  );
}

export function Select({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: { value: string; label: string }[];
  onChange: (value: string) => void;
}) {
  return (
    <div className="field inline">
      <span>{label}</span>
      <Dropdown label={label} value={value} options={options} onChange={onChange} />
    </div>
  );
}

export function TextField({ label, ...rest }: ComponentProps<"input"> & { label: string }) {
  return (
    <label className="field">
      <span>
        {label}
        {rest.maxLength !== undefined && (
          <small>
            {String(rest.value ?? "").length} / {rest.maxLength}
          </small>
        )}
      </span>
      <input type="text" {...rest} />
    </label>
  );
}
