// The pictograms are those of the whole project: one file per service, in `assets/icons`.
import deezer from "../../../../../assets/icons/deezer.svg";
import local from "../../../../../assets/icons/local.svg";
import soundcloud from "../../../../../assets/icons/soundcloud.svg";
import spotify from "../../../../../assets/icons/spotify.svg";
import ytmusic from "../../../../../assets/icons/ytmusic.svg";

const ICONS: Partial<Record<string, string>> = { deezer, local, soundcloud, spotify, ytmusic };

/** Decorative: the name of the service is always written next to it. */
export function ServiceIcon({ provider }: { provider: string }) {
  const icon = ICONS[provider];
  return icon ? <img className="service-icon" src={icon} alt="" /> : null;
}
