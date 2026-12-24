import { useEffect, useEffectEvent, useState } from "react";

import { useServices } from "../state/services";

export interface Async<T> {
  data: T | undefined;
  error: string | null;
  loading: boolean;
  reload: () => void;
}

interface Options {
  /** Loads again when this changes, without clearing what is shown. */
  revision?: number;
  /** Loads again on each visit; otherwise what was loaded once is reused. */
  fresh?: boolean;
  /** Keeps the previous key's data until the new one arrives (typing a search). */
  keepPrevious?: boolean;
}

interface Result<T> {
  key: string;
  stamp: string;
  data?: T;
  error?: string;
}

/**
 * Loads the data of `key` and remembers it, so that coming back to a page shows it at once.
 * Only the answer to the latest request is kept.
 */
export function useAsync<T>(
  key: string,
  load: () => Promise<T>,
  { revision = 0, fresh = false, keepPrevious = false }: Options = {},
): Async<T> {
  const { cache } = useServices();
  const [retries, setRetries] = useState(0);
  const [result, setResult] = useState<Result<T>>();
  const stamp = `${revision}:${retries}`;
  const known = cache.get(key) as Result<T> | undefined;
  const run = useEffectEvent(load);
  const reusable = useEffectEvent(() => !fresh && known?.stamp === stamp);

  useEffect(() => {
    if (reusable()) return;
    let alive = true;
    const keep = (next: Result<T>) => {
      if (!alive) return;
      if (!next.error) cache.set(key, next);
      setResult(next);
    };
    run().then(
      (data) => keep({ key, stamp, data }),
      (error: unknown) => keep({ key, stamp, error: String(error) }),
    );
    return () => {
      alive = false;
    };
  }, [cache, key, stamp]);

  const own = result?.key === key ? result : known;
  return {
    // An answer of `null` is an answer: only the absence of one means "still loading".
    data: own && !own.error ? own.data : keepPrevious ? result?.data : undefined,
    error: own?.stamp === stamp ? (own.error ?? null) : null,
    loading: own?.stamp !== stamp,
    reload: () => setRetries((n) => n + 1),
  };
}
