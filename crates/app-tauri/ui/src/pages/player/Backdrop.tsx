import { Artwork } from "../../layout/Background";
import { Visualizer } from "../../layout/Visualizer";
import { useSettings } from "../../state/settings";

/** What is behind the player: the cover, blurred, or the visualizer. */
export function Backdrop({ url }: { url: string | null }) {
  const { appearance } = useSettings().settings;
  return (
    <div className="background" aria-hidden="true">
      {appearance.background === "visualizer" ? (
        <Visualizer blur={appearance.blur} still={appearance.reduce_motion} />
      ) : (
        <Artwork url={url} blur={appearance.blur / 8} square />
      )}
      <div />
    </div>
  );
}
