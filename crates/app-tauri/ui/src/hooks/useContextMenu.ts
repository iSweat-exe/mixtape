import { type MouseEvent, useRef } from "react";

import type { MenuHandle } from "../ui/Menu";

/** Ties a right click on an element to a `Menu`. */
export function useContextMenu() {
  const menu = useRef<MenuHandle>(null);
  const onContextMenu = (event: MouseEvent) => {
    event.preventDefault();
    menu.current?.openAt(event.clientX, event.clientY);
  };
  return { menu, onContextMenu };
}
