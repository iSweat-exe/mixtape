// The icons of the whole project (`assets/icons/ui`), painted with the current text colour.
import type { CSSProperties } from "react";

import check from "../../../../../assets/icons/ui/check.svg";
import chevron_down from "../../../../../assets/icons/ui/chevron-down.svg";
import chevron_right from "../../../../../assets/icons/ui/chevron-right.svg";
import chevron_up from "../../../../../assets/icons/ui/chevron-up.svg";
import close from "../../../../../assets/icons/ui/close.svg";
import copy from "../../../../../assets/icons/ui/copy.svg";
import external from "../../../../../assets/icons/ui/external.svg";
import friends from "../../../../../assets/icons/ui/friends.svg";
import globe from "../../../../../assets/icons/ui/globe.svg";
import gradient from "../../../../../assets/icons/ui/gradient.svg";
import grid from "../../../../../assets/icons/ui/grid.svg";
import headphones from "../../../../../assets/icons/ui/headphones.svg";
import heart from "../../../../../assets/icons/ui/heart.svg";
import heart_fill from "../../../../../assets/icons/ui/heart-fill.svg";
import home from "../../../../../assets/icons/ui/home.svg";
import home_fill from "../../../../../assets/icons/ui/home-fill.svg";
import image from "../../../../../assets/icons/ui/image.svg";
import info from "../../../../../assets/icons/ui/info.svg";
import importIcon from "../../../../../assets/icons/ui/import.svg";
import layers from "../../../../../assets/icons/ui/layers.svg";
import library from "../../../../../assets/icons/ui/library.svg";
import library_fill from "../../../../../assets/icons/ui/library-fill.svg";
import link from "../../../../../assets/icons/ui/link.svg";
import list from "../../../../../assets/icons/ui/list.svg";
import lyrics from "../../../../../assets/icons/ui/lyrics.svg";
import monitor from "../../../../../assets/icons/ui/monitor.svg";
import more from "../../../../../assets/icons/ui/more.svg";
import music from "../../../../../assets/icons/ui/music.svg";
import next from "../../../../../assets/icons/ui/next.svg";
import pause from "../../../../../assets/icons/ui/pause.svg";
import pin from "../../../../../assets/icons/ui/pin.svg";
import play_rounded from "../../../../../assets/icons/ui/play-rounded.svg";
import plus from "../../../../../assets/icons/ui/plus.svg";
import previous from "../../../../../assets/icons/ui/previous.svg";
import queue from "../../../../../assets/icons/ui/queue.svg";
import queue_fill from "../../../../../assets/icons/ui/queue-fill.svg";
import repeat from "../../../../../assets/icons/ui/repeat.svg";
import search from "../../../../../assets/icons/ui/search.svg";
import search_fill from "../../../../../assets/icons/ui/search-fill.svg";
import settings from "../../../../../assets/icons/ui/settings.svg";
import shuffle from "../../../../../assets/icons/ui/shuffle.svg";
import square from "../../../../../assets/icons/ui/square.svg";
import sync from "../../../../../assets/icons/ui/sync.svg";
import trash from "../../../../../assets/icons/ui/trash.svg";
import user from "../../../../../assets/icons/ui/user.svg";
import users from "../../../../../assets/icons/ui/users.svg";
import video from "../../../../../assets/icons/ui/video.svg";
import volume from "../../../../../assets/icons/ui/volume.svg";
import warning from "../../../../../assets/icons/ui/warning.svg";

const ICONS = {
  info: info,
  home: home,
  homeFill: home_fill,
  search: search,
  searchFill: search_fill,
  library: library,
  libraryFill: library_fill,
  queue: queue,
  queueFill: queue_fill,
  link: link,
  plus: plus,
  people: friends,
  settings: settings,
  heart: heart,
  heartFill: heart_fill,
  shuffle: shuffle,
  previous: previous,
  next: next,
  play: play_rounded,
  pause: pause,
  repeat: repeat,
  lyrics: lyrics,
  volume: volume,
  more: more,
  close: close,
  up: chevron_up,
  down: chevron_down,
  forward: chevron_right,
  trash: trash,
  check: check,
  music: music,
  file: importIcon,
  grid: grid,
  list: list,
  image: image,
  video: video,
  monitor: monitor,
  gradient: gradient,
  square: square,
  globe: globe,
  copy: copy,
  external: external,
  pin: pin,
  layers: layers,
  warning: warning,
  headphones: headphones,
  user: user,
  users: users,
  sync: sync,
  back: null,
};

export type IconName = keyof typeof ICONS;

export function Icon({ name, filled = false }: { name: IconName; filled?: boolean }) {
  // There is no left chevron among the files: the right one is mirrored.
  const file = name === "back" ? ICONS.forward : ICONS[filled ? fillOf(name) : name];
  return (
    <span
      className="icon"
      data-mirrored={name === "back" || undefined}
      aria-hidden="true"
      style={{ "--icon": `url("${file}")` } as CSSProperties}
    />
  );
}

/** The solid version of an icon, where there is one. */
function fillOf(name: IconName): IconName {
  const fill = `${name}Fill`;
  return fill in ICONS ? (fill as IconName) : name;
}
