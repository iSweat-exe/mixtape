import { serviceName } from "../lib/format";
import { ServiceIcon } from "./ServiceIcon";

export function ServiceBadge({
  provider,
  note,
  off,
}: {
  provider: string;
  note?: string;
  /** Not available: its logo loses its colours. */
  off?: boolean;
}) {
  return (
    <span className="service" data-off={off || undefined}>
      <ServiceIcon provider={provider} />
      {serviceName(provider)}
      {note && ` · ${note}`}
    </span>
  );
}
