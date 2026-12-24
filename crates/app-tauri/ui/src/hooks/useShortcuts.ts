import { useEffect, useEffectEvent } from "react";

const TYPING = ["INPUT", "TEXTAREA", "SELECT", "BUTTON"];

/** Window shortcuts: Ctrl/Cmd+K to search, Ctrl/Cmd+M for the mini player, Space to play. */
export function useShortcuts(actions: {
  search: () => void;
  toggle: () => void;
  mini: () => void;
}): void {
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      actions.search();
    } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "m") {
      event.preventDefault();
      actions.mini();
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
