// The interface icon set (`assets/brand/ui-icons`), painted with the current text colour.
import type { CSSProperties } from "react";

import i_album from "../../../../../assets/brand/ui-icons/black/album.svg";
import i_arrow_right from "../../../../../assets/brand/ui-icons/black/arrow-right.svg";
import i_back from "../../../../../assets/brand/ui-icons/black/back.svg";
import i_check from "../../../../../assets/brand/ui-icons/black/check.svg";
import i_chevron_down from "../../../../../assets/brand/ui-icons/black/chevron-down.svg";
import i_chevron_right from "../../../../../assets/brand/ui-icons/black/chevron-right.svg";
import i_chevron_up from "../../../../../assets/brand/ui-icons/black/chevron-up.svg";
import i_clock from "../../../../../assets/brand/ui-icons/black/clock.svg";
import i_close from "../../../../../assets/brand/ui-icons/black/close.svg";
import i_copy from "../../../../../assets/brand/ui-icons/black/copy.svg";
import i_edit from "../../../../../assets/brand/ui-icons/black/edit.svg";
import i_external from "../../../../../assets/brand/ui-icons/black/external.svg";
import i_friends from "../../../../../assets/brand/ui-icons/black/friends.svg";
import i_friends_fill from "../../../../../assets/brand/ui-icons/black/friends-fill.svg";
import i_globe from "../../../../../assets/brand/ui-icons/black/globe.svg";
import i_gradient from "../../../../../assets/brand/ui-icons/black/gradient.svg";
import i_grid from "../../../../../assets/brand/ui-icons/black/grid.svg";
import i_grip from "../../../../../assets/brand/ui-icons/black/grip.svg";
import i_headphones from "../../../../../assets/brand/ui-icons/black/headphones.svg";
import i_headphones_fill from "../../../../../assets/brand/ui-icons/black/headphones-fill.svg";
import i_heart from "../../../../../assets/brand/ui-icons/black/heart.svg";
import i_heart_fill from "../../../../../assets/brand/ui-icons/black/heart-fill.svg";
import i_home from "../../../../../assets/brand/ui-icons/black/home.svg";
import i_home_fill from "../../../../../assets/brand/ui-icons/black/home-fill.svg";
import i_image from "../../../../../assets/brand/ui-icons/black/image.svg";
import i_import from "../../../../../assets/brand/ui-icons/black/import.svg";
import i_info from "../../../../../assets/brand/ui-icons/black/info.svg";
import i_laptop from "../../../../../assets/brand/ui-icons/black/laptop.svg";
import i_layers from "../../../../../assets/brand/ui-icons/black/layers.svg";
import i_library from "../../../../../assets/brand/ui-icons/black/library.svg";
import i_library_fill from "../../../../../assets/brand/ui-icons/black/library-fill.svg";
import i_link from "../../../../../assets/brand/ui-icons/black/link.svg";
import i_list from "../../../../../assets/brand/ui-icons/black/list.svg";
import i_log_out from "../../../../../assets/brand/ui-icons/black/log-out.svg";
import i_lyrics from "../../../../../assets/brand/ui-icons/black/lyrics.svg";
import i_monitor from "../../../../../assets/brand/ui-icons/black/monitor.svg";
import i_more from "../../../../../assets/brand/ui-icons/black/more.svg";
import i_music from "../../../../../assets/brand/ui-icons/black/music.svg";
import i_mute from "../../../../../assets/brand/ui-icons/black/mute.svg";
import i_next from "../../../../../assets/brand/ui-icons/black/next.svg";
import i_pause from "../../../../../assets/brand/ui-icons/black/pause.svg";
import i_pin from "../../../../../assets/brand/ui-icons/black/pin.svg";
import i_play from "../../../../../assets/brand/ui-icons/black/play.svg";
import i_play_next from "../../../../../assets/brand/ui-icons/black/play-next.svg";
import i_plus from "../../../../../assets/brand/ui-icons/black/plus.svg";
import i_previous from "../../../../../assets/brand/ui-icons/black/previous.svg";
import i_queue from "../../../../../assets/brand/ui-icons/black/queue.svg";
import i_queue_fill from "../../../../../assets/brand/ui-icons/black/queue-fill.svg";
import i_radio from "../../../../../assets/brand/ui-icons/black/radio.svg";
import i_repeat from "../../../../../assets/brand/ui-icons/black/repeat.svg";
import i_repeat_one from "../../../../../assets/brand/ui-icons/black/repeat-one.svg";
import i_search from "../../../../../assets/brand/ui-icons/black/search.svg";
import i_search_fill from "../../../../../assets/brand/ui-icons/black/search-fill.svg";
import i_settings from "../../../../../assets/brand/ui-icons/black/settings.svg";
import i_settings_fill from "../../../../../assets/brand/ui-icons/black/settings-fill.svg";
import i_shuffle from "../../../../../assets/brand/ui-icons/black/shuffle.svg";
import i_spinner from "../../../../../assets/brand/ui-icons/black/spinner.svg";
import i_square from "../../../../../assets/brand/ui-icons/black/square.svg";
import i_sync from "../../../../../assets/brand/ui-icons/black/sync.svg";
import i_trash from "../../../../../assets/brand/ui-icons/black/trash.svg";
import i_user from "../../../../../assets/brand/ui-icons/black/user.svg";
import i_user_plus from "../../../../../assets/brand/ui-icons/black/user-plus.svg";
import i_users from "../../../../../assets/brand/ui-icons/black/users.svg";
import i_video from "../../../../../assets/brand/ui-icons/black/video.svg";
import i_volume from "../../../../../assets/brand/ui-icons/black/volume.svg";
import i_volume_low from "../../../../../assets/brand/ui-icons/black/volume-low.svg";
import i_vote from "../../../../../assets/brand/ui-icons/black/vote.svg";
import i_warning from "../../../../../assets/brand/ui-icons/black/warning.svg";

const ICONS = {
  info: i_info,
  home: i_home,
  homeFill: i_home_fill,
  search: i_search,
  searchFill: i_search_fill,
  library: i_library,
  libraryFill: i_library_fill,
  queue: i_queue,
  queueFill: i_queue_fill,
  link: i_link,
  plus: i_plus,
  people: i_friends,
  peopleFill: i_friends_fill,
  settings: i_settings,
  settingsFill: i_settings_fill,
  heart: i_heart,
  heartFill: i_heart_fill,
  shuffle: i_shuffle,
  previous: i_previous,
  next: i_next,
  play: i_play,
  pause: i_pause,
  repeat: i_repeat,
  repeatOne: i_repeat_one,
  lyrics: i_lyrics,
  volume: i_volume,
  volumeLow: i_volume_low,
  mute: i_mute,
  more: i_more,
  close: i_close,
  up: i_chevron_up,
  down: i_chevron_down,
  forward: i_chevron_right,
  back: i_back,
  trash: i_trash,
  check: i_check,
  music: i_music,
  file: i_import,
  grid: i_grid,
  list: i_list,
  image: i_image,
  video: i_video,
  monitor: i_monitor,
  gradient: i_gradient,
  square: i_square,
  globe: i_globe,
  copy: i_copy,
  external: i_external,
  pin: i_pin,
  layers: i_layers,
  warning: i_warning,
  headphones: i_headphones,
  headphonesFill: i_headphones_fill,
  user: i_user,
  userPlus: i_user_plus,
  users: i_users,
  sync: i_sync,
  arrowRight: i_arrow_right,
  laptop: i_laptop,
  grip: i_grip,
  logOut: i_log_out,
  playNext: i_play_next,
  album: i_album,
  spinner: i_spinner,
  edit: i_edit,
  clock: i_clock,
  radio: i_radio,
  vote: i_vote,
};

export type IconName = keyof typeof ICONS;

export function Icon({ name, filled = false }: { name: IconName; filled?: boolean }) {
  const file = ICONS[filled ? fillOf(name) : name];
  return (
    <span
      className="icon"
      aria-hidden="true"
      style={{ "--icon": `url("${file}")` } as CSSProperties}
    />
  );
}

/** The active version of an icon, where there is one. */
function fillOf(name: IconName): IconName {
  const fill = `${name}Fill`;
  return fill in ICONS ? (fill as IconName) : name;
}
