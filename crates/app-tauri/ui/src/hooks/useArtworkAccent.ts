import { accentFrom } from "../lib/color";
import { useServices } from "../state/services";
import { useAsync } from "./useAsync";

/** Accent colour taken from a cover; `null` when there is none or it cannot be read. */
export function useArtworkAccent(url: string | null): string | null {
  const { api } = useServices();
  const found = useAsync(`accent:${url ?? ""}`, async () =>
    url ? accentFrom(await api.catalog.artworkSample(url)) : null,
  );
  return found.data ?? null;
}
