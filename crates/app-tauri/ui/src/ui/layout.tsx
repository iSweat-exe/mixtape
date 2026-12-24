// The blocks every page is made of.
import type { ReactNode } from "react";

import type { Async } from "../hooks/useAsync";
import { useServices } from "../state/services";
import { Button, IconButton } from "./Button";
import { Icon, type IconName } from "./Icon";
import { Skeleton } from "./Skeleton";

export function PageHeader({
  title,
  subtitle,
  back,
  children,
}: {
  title: string;
  subtitle?: string;
  back?: (() => void) | null;
  children?: ReactNode;
}) {
  const { t } = useServices();
  return (
    <header className="page-header">
      {back && <IconButton icon="back" label={t("back")} onClick={back} />}
      <div>
        <h1>{title}</h1>
        {subtitle && <p className="muted">{subtitle}</p>}
      </div>
      <div className="actions">{children}</div>
    </header>
  );
}

export function Section({
  title,
  hint,
  children,
}: {
  title?: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <section className="section">
      {title && <h2>{title}</h2>}
      {hint && <p className="muted">{hint}</p>}
      {children}
    </section>
  );
}

export function Card({
  title,
  aside,
  children,
}: {
  title?: ReactNode;
  /** A state or a count, at the end of the title's line. */
  aside?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="card">
      {title && (
        <header className="card-title">
          <h3>{title}</h3>
          {aside}
        </header>
      )}
      {children}
    </div>
  );
}

export function EmptyState({
  icon,
  title,
  body,
  children,
}: {
  icon: IconName;
  title: string;
  body?: string;
  children?: ReactNode;
}) {
  return (
    <div className="empty-state">
      <span className="badge">
        <Icon name={icon} />
      </span>
      <h2>{title}</h2>
      {body && <p className="muted">{body}</p>}
      {children}
    </div>
  );
}

/** Loading, failure with a retry, then the content. */
export function Loaded<T>({
  from,
  children,
}: {
  from: Async<T>;
  children: (data: T) => ReactNode;
}) {
  const { t } = useServices();
  if (from.error) {
    return (
      <div className="empty-state" role="alert">
        <p className="error">{from.error}</p>
        <Button onClick={from.reload}>{t("retry")}</Button>
      </div>
    );
  }
  if (from.data === undefined) {
    return <Skeleton label={t("loading")} />;
  }
  return children(from.data);
}
