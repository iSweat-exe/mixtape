// The interface icon set (`assets/icons/ui-v2`), painted with the current text colour.
import type { CSSProperties } from "react";

import i_album from "../../../../../assets/icons/ui-v2/album.svg";
import i_arrow_right from "../../../../../assets/icons/ui-v2/arrow-right.svg";
import i_back from "../../../../../assets/icons/ui-v2/back.svg";
import i_check from "../../../../../assets/icons/ui-v2/check.svg";
import i_chevron_down from "../../../../../assets/icons/ui-v2/chevron-down.svg";
import i_chevron_right from "../../../../../assets/icons/ui-v2/chevron-right.svg";
import i_chevron_up from "../../../../../assets/icons/ui-v2/chevron-up.svg";
import i_clock from "../../../../../assets/icons/ui-v2/clock.svg";
import i_close from "../../../../../assets/icons/ui-v2/close.svg";
import i_copy from "../../../../../assets/icons/ui-v2/copy.svg";
import i_edit from "../../../../../assets/icons/ui-v2/edit.svg";
import i_external from "../../../../../assets/icons/ui-v2/external.svg";
import i_friends from "../../../../../assets/icons/ui-v2/friends.svg";
import i_friends_fill from "../../../../../assets/icons/ui-v2/friends-fill.svg";
import i_globe from "../../../../../assets/icons/ui-v2/globe.svg";
import i_gradient from "../../../../../assets/icons/ui-v2/gradient.svg";
import i_grid from "../../../../../assets/icons/ui-v2/grid.svg";
import i_grip from "../../../../../assets/icons/ui-v2/grip.svg";
import i_headphones from "../../../../../assets/icons/ui-v2/headphones.svg";
import i_headphones_fill from "../../../../../assets/icons/ui-v2/headphones-fill.svg";
import i_heart from "../../../../../assets/icons/ui-v2/heart.svg";
import i_heart_fill from "../../../../../assets/icons/ui-v2/heart-fill.svg";
import i_home from "../../../../../assets/icons/ui-v2/home.svg";
import i_home_fill from "../../../../../assets/icons/ui-v2/home-fill.svg";
import i_image from "../../../../../assets/icons/ui-v2/image.svg";
import i_import from "../../../../../assets/icons/ui-v2/import.svg";
import i_info from "../../../../../assets/icons/ui-v2/info.svg";
import i_laptop from "../../../../../assets/icons/ui-v2/laptop.svg";
import i_layers from "../../../../../assets/icons/ui-v2/layers.svg";
import i_library from "../../../../../assets/icons/ui-v2/library.svg";
import i_library_fill from "../../../../../assets/icons/ui-v2/library-fill.svg";
import i_link from "../../../../../assets/icons/ui-v2/link.svg";
import i_list from "../../../../../assets/icons/ui-v2/list.svg";
import i_log_out from "../../../../../assets/icons/ui-v2/log-out.svg";
import i_lyrics from "../../../../../assets/icons/ui-v2/lyrics.svg";
import i_monitor from "../../../../../assets/icons/ui-v2/monitor.svg";
import i_more from "../../../../../assets/icons/ui-v2/more.svg";
import i_music from "../../../../../assets/icons/ui-v2/music.svg";
import i_mute from "../../../../../assets/icons/ui-v2/mute.svg";
import i_next from "../../../../../assets/icons/ui-v2/next.svg";
import i_pause from "../../../../../assets/icons/ui-v2/pause.svg";
import i_pin from "../../../../../assets/icons/ui-v2/pin.svg";
import i_play from "../../../../../assets/icons/ui-v2/play.svg";
import i_play_next from "../../../../../assets/icons/ui-v2/play-next.svg";
import i_plus from "../../../../../assets/icons/ui-v2/plus.svg";
import i_previous from "../../../../../assets/icons/ui-v2/previous.svg";
import i_queue from "../../../../../assets/icons/ui-v2/queue.svg";
import i_queue_fill from "../../../../../assets/icons/ui-v2/queue-fill.svg";
import i_radio from "../../../../../assets/icons/ui-v2/radio.svg";
import i_repeat from "../../../../../assets/icons/ui-v2/repeat.svg";
import i_repeat_one from "../../../../../assets/icons/ui-v2/repeat-one.svg";
import i_search from "../../../../../assets/icons/ui-v2/search.svg";
import i_search_fill from "../../../../../assets/icons/ui-v2/search-fill.svg";
import i_settings from "../../../../../assets/icons/ui-v2/settings.svg";
import i_settings_fill from "../../../../../assets/icons/ui-v2/settings-fill.svg";
import i_shuffle from "../../../../../assets/icons/ui-v2/shuffle.svg";
import i_spinner from "../../../../../assets/icons/ui-v2/spinner.svg";
import i_square from "../../../../../assets/icons/ui-v2/square.svg";
import i_sync from "../../../../../assets/icons/ui-v2/sync.svg";
import i_trash from "../../../../../assets/icons/ui-v2/trash.svg";
import i_user from "../../../../../assets/icons/ui-v2/user.svg";
import i_user_plus from "../../../../../assets/icons/ui-v2/user-plus.svg";
import i_users from "../../../../../assets/icons/ui-v2/users.svg";
import i_video from "../../../../../assets/icons/ui-v2/video.svg";
import i_volume from "../../../../../assets/icons/ui-v2/volume.svg";
import i_volume_low from "../../../../../assets/icons/ui-v2/volume-low.svg";
import i_vote from "../../../../../assets/icons/ui-v2/vote.svg";
import i_warning from "../../../../../assets/icons/ui-v2/warning.svg";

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
