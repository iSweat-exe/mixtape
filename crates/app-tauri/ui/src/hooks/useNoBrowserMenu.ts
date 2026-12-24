import { useEffect } from "react";

/** The web view's own menu (back, print, inspect) has no place here, except to edit text. */
export function useNoBrowserMenu(): void {
  useEffect(() => {
    const block = (event: MouseEvent) => {
      if (!(event.target as Element).closest("input, textarea")) event.preventDefault();
    };
    document.addEventListener("contextmenu", block);
    return () => document.removeEventListener("contextmenu", block);
  }, []);
}
