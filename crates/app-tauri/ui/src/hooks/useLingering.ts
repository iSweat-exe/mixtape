import { useEffect, useState } from "react";

/** `value`, and for `ms` after it becomes null, what it was: time to animate it away. */
export function useLingering<T>(value: T | null, ms: number): T | null {
  const [kept, setKept] = useState(value);
  if (value !== null && value !== kept) setKept(value);

  useEffect(() => {
    if (value !== null) return;
    const timer = setTimeout(() => setKept(null), ms);
    return () => clearTimeout(timer);
  }, [value, ms]);

  return value ?? kept;
}
