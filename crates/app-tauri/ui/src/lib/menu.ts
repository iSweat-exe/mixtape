import type { Translate } from "../i18n";
import type { MenuItem } from "../ui/Menu";

/** "Move up", "Move down" and a removal, for an entry of an ordered list. */
export function orderItems(
  t: Translate,
  index: number,
  length: number,
  move: (from: number, to: number) => void,
  removal: MenuItem,
): MenuItem[] {
  const items: MenuItem[] = [];
  if (index > 0) items.push({ label: t("moveUp"), icon: "up", run: () => move(index, index - 1) });
  if (index < length - 1) {
    items.push({ label: t("moveDown"), icon: "down", run: () => move(index, index + 1) });
  }
  return [...items, removal];
}
