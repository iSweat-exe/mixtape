import { useEffect, useEffectEvent } from "react";

const TYPING = ["INPUT", "TEXTAREA", "SELECT", "BUTTON"];

/** Window shortcuts: Ctrl/Cmd+K to search, Space to play or pause. */
export function useShortcuts(actions: { search: () => void; toggle: () => void }): void {
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      actions.search();
    } else if (event.code === "Space" && !TYPING.includes((event.target as Element).tagName)) {
      event.preventDefault();
      actions.toggle();
    }
  });

  useEffect(() => {
    const listener = (event: KeyboardEvent) => onKey(event);
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);
}
