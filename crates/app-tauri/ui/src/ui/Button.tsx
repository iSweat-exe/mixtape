import type { ComponentProps, ReactNode } from "react";

import { Icon, type IconName } from "./Icon";

type Props = ComponentProps<"button"> & {
  variant?: "primary" | "secondary" | "ghost";
  icon?: IconName;
  children?: ReactNode;
};

export function Button({ variant = "secondary", icon, children, className, ...rest }: Props) {
  return (
    <button type="button" className={`button ${variant} ${className ?? ""}`} {...rest}>
      {icon && <Icon name={icon} />}
      {children}
    </button>
  );
}

type IconButtonProps = Omit<ComponentProps<"button">, "children"> & {
  icon: IconName;
  /** Read by screen readers and shown on hover. */
  label: string;
  filled?: boolean;
  active?: boolean;
};

export function IconButton({ icon, label, filled, active, className, ...rest }: IconButtonProps) {
  return (
    <button
      type="button"
      className={`icon-button ${className ?? ""}`}
      aria-label={label}
      title={label}
      aria-pressed={active}
      {...rest}
    >
      <Icon name={icon} filled={filled} />
    </button>
  );
}
