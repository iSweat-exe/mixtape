import {
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  type Ref,
  type ToggleEvent,
  useEffect,
  useId,
  useImperativeHandle,
  useRef,
} from "react";

import { opened } from "../lib/overlays";
import { release, sheetSwipe } from "../lib/swipe";
import { Icon, type IconName } from "./Icon";

export interface MenuItem {
  label: string;
  icon?: IconName;
  /** The address of a small picture shown instead of the icon, such as a flag. */
  picture?: string;
  /** Said more quietly at the end of the line. */
  note?: string;
  /** The current choice of a list. */
  checked?: boolean;
  /** A line is drawn above, to open another group. */
  separated?: boolean;
  /** Takes something away: drawn in red. */
  danger?: boolean;
  run?: () => void;
  /** A list opening beside this line. */
  items?: MenuItem[];
}

/** What the menu was opened on, named at its top. */
export interface MenuHeading {
  title: string;
  subtitle?: string;
  picture?: string | null;
}

export interface MenuHandle {
  /** Opens the menu at the pointer, for a right click. */
  openAt: (x: number, y: number) => void;
}

/** Room kept between the menu and the edges of the window. */
const MARGIN = 8;

interface Props {
  label: string;
  items: MenuItem[];
  heading?: MenuHeading;
  trigger?: ReactNode;
  /** No button: the menu only opens with a right click. */
  bare?: boolean;
  ref?: Ref<MenuHandle>;
}

/** A menu on the browser's popover. Without `trigger`, its button is a "…". */
export function Menu({ label, items, heading, trigger, bare, ref }: Props) {
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const pointer = useRef<{ x: number; y: number }>(null);
  const anchor = `--${CSS.escape(id)}`;

  useImperativeHandle(ref, () => ({
    openAt(x, y) {
      const element = menu.current;
      if (!element) return;
      pointer.current = { x, y };
      element.dataset.pointer = "true";
      element.showPopover();
      // Clear of the edges of the window, and of what a phone puts over them.
      const style = getComputedStyle(element);
      const room = (inset: string) => MARGIN + (parseFloat(inset) || 0);
      const right = window.innerWidth - room(style.scrollMarginRight);
      const bottom = window.innerHeight - room(style.scrollMarginBottom);
      const left = Math.min(x, right - element.offsetWidth);
      const top = Math.min(y, bottom - element.offsetHeight);
      element.style.left = `${Math.max(room(style.scrollMarginLeft), left)}px`;
      element.style.top = `${Math.max(room(style.scrollMarginTop), top)}px`;
      growFrom(element, x, y);
    },
  }));

  const sheet = useSheet();

  function toggled(event: ToggleEvent<HTMLElement>) {
    sheet(event);
    if (event.target !== event.currentTarget) return;
    const element = menu.current;
    if (!element) return;
    if (element.matches(":popover-open")) {
      // Under its button, or above it when there is no room: it grows from that side.
      const from = !pointer.current && button.current?.getBoundingClientRect();
      if (from) growFrom(element, from.left + from.width / 2, from.top + from.height / 2);
    } else {
      // Once closed, the menu goes back under its button.
      pointer.current = null;
      delete element.dataset.pointer;
      element.style.left = element.style.top = "";
    }
  }

  return (
    <>
      {!bare && (
        <button
          ref={button}
          type="button"
          className={trigger ? "dropdown" : "icon-button"}
          aria-label={label}
          title={label}
          popoverTarget={id}
          style={{ anchorName: anchor }}
        >
          {trigger ?? <Icon name="more" />}
        </button>
      )}
      <div
        ref={menu}
        id={id}
        popover="auto"
        className={trigger ? "menu matched" : "menu"}
        role="group"
        aria-label={label}
        style={{ positionAnchor: anchor } as CSSProperties}
        onKeyDown={walk}
        onPointerOver={closeOtherLists}
        onBeforeToggle={putBack}
        onToggle={toggled}
        // A click in the menu is not a click on what lies under it.
        onClick={(event) => event.stopPropagation()}
        onContextMenu={(event) => {
          event.preventDefault();
          event.stopPropagation();
        }}
      >
        {heading && <Heading {...heading} />}
        <Entries items={items} root={id} />
      </div>
    </>
  );
}

/** While a menu is open, going back or pulling it down closes it. */
function useSheet() {
  const close = useRef<() => void>(undefined);
  useEffect(() => () => close.current?.(), []);
  return (event: ToggleEvent<HTMLElement>) => {
    const element = event.currentTarget;
    // The event of a list goes through the menu it is in.
    if (event.target !== element) return;
    close.current?.();
    close.current = undefined;
    if (!element.matches(":popover-open")) return;
    const hide = () => {
      if (element.matches(":popover-open")) element.hidePopover();
    };
    const closed = opened(hide);
    const unwatch = sheetSwipe(element, hide);
    close.current = () => {
      closed();
      unwatch();
    };
  };
}

/** Where the last swipe left it, a sheet would open out of sight. */
function putBack(event: ToggleEvent<HTMLElement>) {
  if (event.target === event.currentTarget && event.newState === "open") {
    release(event.currentTarget);
  }
}

/** The point the menu appears from, in its own coordinates. */
function growFrom(menu: HTMLElement, x: number, y: number) {
  const inside = (value: number, size: number) => Math.min(size, Math.max(0, value));
  const left = inside(x - menu.offsetLeft, menu.offsetWidth);
  const top = inside(y - menu.offsetTop, menu.offsetHeight);
  menu.style.transformOrigin = `${left}px ${top}px`;
}

function Heading({ title, subtitle, picture }: MenuHeading) {
  return (
    <div className="menu-heading">
      {picture && <img src={picture} alt="" referrerPolicy="no-referrer" />}
      <div>
        <strong>{title}</strong>
        {subtitle && <small>{subtitle}</small>}
      </div>
    </div>
  );
}

function Line({ item }: { item: MenuItem }) {
  return (
    <>
      {item.picture ? (
        <img className="flag" src={item.picture} alt="" />
      ) : (
        item.icon && <Icon name={item.icon} />
      )}
      <span>{item.label}</span>
      {item.note && <small>{item.note}</small>}
      {item.checked && <Icon name="check" />}
      {item.items && <Icon name="forward" />}
    </>
  );
}

/** The lines of a menu; choosing one closes the whole menu, `root`. */
function Entries({ items, root }: { items: MenuItem[]; root: string }) {
  return items.map((item) =>
    item.items ? (
      <SubMenu key={item.label} item={item} root={root} />
    ) : (
      <button
        type="button"
        key={item.label}
        data-separated={item.separated || undefined}
        data-danger={item.danger || undefined}
        aria-current={item.checked || undefined}
        popoverTarget={root}
        popoverTargetAction="hide"
        onClick={item.run}
      >
        <Line item={item} />
      </button>
    ),
  );
}

/** A line and the list opening beside it: on hover, click or the right arrow. */
function SubMenu({ item, root }: { item: MenuItem; root: string }) {
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const sheet = useSheet();
  const anchor = `--${CSS.escape(id)}`;
  const open = () => {
    if (!list.current?.matches(":popover-open")) list.current?.showPopover();
  };
  return (
    <>
      <button
        ref={button}
        type="button"
        data-separated={item.separated || undefined}
        data-list
        aria-haspopup="menu"
        style={{ anchorName: anchor }}
        onClick={open}
        onPointerEnter={open}
        onKeyDown={(event) => {
          if (event.key !== "ArrowRight") return;
          event.preventDefault();
          open();
          list.current?.querySelector("button")?.focus();
        }}
      >
        <Line item={item} />
      </button>
      <div
        ref={list}
        popover="auto"
        className="menu sub"
        role="group"
        aria-label={item.label}
        style={{ positionAnchor: anchor } as CSSProperties}
        onKeyDown={(event) => {
          event.stopPropagation();
          if (event.key !== "ArrowLeft") return walk(event);
          list.current?.hidePopover();
          button.current?.focus();
        }}
        onPointerOver={(event) => event.stopPropagation()}
        onBeforeToggle={putBack}
        onToggle={sheet}
      >
        <Entries items={item.items ?? []} root={root} />
      </div>
    </>
  );
}

/** Pointing at another line closes the list opened beside one. */
function closeOtherLists(event: PointerEvent<HTMLElement>) {
  const line = (event.target as Element).closest("button");
  if (!line || line.hasAttribute("data-list")) return;
  for (const list of event.currentTarget.querySelectorAll<HTMLElement>(":scope > .sub")) {
    if (list.matches(":popover-open")) list.hidePopover();
  }
}

/** The arrows go from one line to the next, round and round. */
function walk(event: KeyboardEvent<HTMLElement>) {
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  if (!step) return;
  event.preventDefault();
  const lines = [...event.currentTarget.querySelectorAll<HTMLElement>(":scope > button")];
  const from = lines.indexOf(document.activeElement as HTMLElement);
  const next = from < 0 && step < 0 ? lines.length - 1 : from + step;
  lines[(next + lines.length) % lines.length]?.focus();
}
