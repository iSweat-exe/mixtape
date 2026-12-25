// The top of the page of an artist, an album or a podcast.
import type { ReactNode } from "react";

import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { IconButton } from "../ui/Button";
import { Cover } from "../ui/Cover";

export function Hero({
  title,
  subtitle,
  image,
  round = false,
  children,
}: {
  title: string;
  subtitle: string;
  image: string | null;
  round?: boolean;
  /** The buttons. */
  children: ReactNode;
}) {
  const { t } = useServices();
  const { back } = useNavigation();
  return (
    <>
      {back && <IconButton icon="back" className="hero-back" label={t("back")} onClick={back} />}
      <header className="hero">
        <Cover url={image} round={round} large />
        <div className="hero-text">
          <h1>{title}</h1>
          {subtitle && <p className="muted">{subtitle}</p>}
        </div>
      </header>
      <div className="hero-actions">{children}</div>
    </>
  );
}
