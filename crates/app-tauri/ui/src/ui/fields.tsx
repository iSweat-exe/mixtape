// Form controls, each with its label.
import type { ComponentProps, ReactNode } from "react";

import { useServices } from "../state/services";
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
  fallback,
  min = 0,
  max = 100,
  step = 1,
  disabled,
  ...rest
}: Omit<ComponentProps<"input">, "onChange" | "value" | "min" | "max" | "step"> & {
  min?: number;
  max?: number;
  step?: number;
  label: string;
  value: number;
  /** The value as shown next to the slider. */
  text: string;
  /** The usual value: marked on the track, and given back by "Reset". */
  fallback?: number;
  onChange: (value: number) => void;
}) {
  const { t } = useServices();
  // Steps of a tenth or a twentieth must not drift.
  const nudge = (by: number) =>
    onChange(Math.min(max, Math.max(min, Math.round((value + by) * 1000) / 1000)));
  return (
    <div className="slider" data-disabled={disabled || undefined}>
      <div className="slider-head">
        <span className="ell">{label}</span>
        {fallback !== undefined && (
          <button
            type="button"
            className="slider-reset"
            disabled={disabled || value === fallback}
            onClick={() => onChange(fallback)}
          >
            {t("reset")}
          </button>
        )}
        <output>{text}</output>
      </div>
      <div className="slider-row">
        <button
          type="button"
          className="nudge"
          aria-label={t("decrease", { name: label })}
          disabled={disabled || value <= min}
          onClick={() => nudge(-step)}
        >
          −
        </button>
        <Range
          value={value}
          min={min}
          max={max}
          step={step}
          mark={fallback}
          disabled={disabled}
          aria-label={label}
          aria-valuetext={text}
          onChange={(event) => onChange(Number(event.target.value))}
          {...rest}
        />
        <button
          type="button"
          className="nudge"
          aria-label={t("increase", { name: label })}
          disabled={disabled || value >= max}
          onClick={() => nudge(step)}
        >
          +
        </button>
      </div>
    </div>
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
