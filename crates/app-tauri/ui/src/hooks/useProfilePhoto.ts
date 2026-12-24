import { useServices } from "../state/services";
import { useAsync } from "./useAsync";

/** The picture of the open profile, or `null` when it has none. */
export function useProfilePhoto(): string | null {
  const { api, photoRevision } = useServices();
  const photo = useAsync("photo", () => api.profile.photo(), { revision: photoRevision });
  return photo.data ?? null;
}
