import { serviceName } from "../lib/format";
import { ServiceIcon } from "./ServiceIcon";

export function ServiceBadge({ provider, note }: { provider: string; note?: string }) {
  return (
    <span className="service">
      <ServiceIcon provider={provider} />
      {serviceName(provider)}
      {note && ` · ${note}`}
    </span>
  );
}
