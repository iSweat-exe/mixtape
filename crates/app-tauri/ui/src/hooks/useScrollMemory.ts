import { useLayoutEffect, useRef, useState } from "react";

/** Puts each page back where it was left. Returns the ref of the scrolling element. */
export function useScrollMemory(key: string) {
  const element = useRef<HTMLElement>(null);
  const [positions] = useState(() => new Map<string, number>());

  useLayoutEffect(() => {
    const node = element.current;
    if (!node) return;
    node.scrollTop = positions.get(key) ?? 0;
    const remember = () => positions.set(key, node.scrollTop);
    node.addEventListener("scroll", remember, { passive: true });
    return () => node.removeEventListener("scroll", remember);
  }, [key, positions]);

  return element;
}
