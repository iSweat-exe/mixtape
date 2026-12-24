// What the files dropped on the window become.
import { useEffect, useEffectEvent, useState } from "react";

import type { FileDrag } from "../api/types";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";

export function FileDrop() {
  const { api, t, notify, run } = useServices();
  const { go } = useNavigation();
  const [over, setOver] = useState(false);

  const open = (paths: string[]) =>
    run(async () => {
      const dropped = await api.files.open(paths);
      for (const track of dropped.tracks) await api.player.enqueue(track);
      if (dropped.tracks.length) notify(t("dropQueued", { count: dropped.tracks.length }));
      if (dropped.playlist) go({ page: "playlist", id: dropped.playlist });
      else if (dropped.imported) go({ page: "import" });
    });
  const follow = useEffectEvent((event: FileDrag) => {
    setOver(event.type === "over");
    if (event.type === "drop" && event.paths.length) open(event.paths);
  });

  useEffect(() => {
    const stop = api.files.onDrag((event) => follow(event));
    return () => void stop.then((unsubscribe) => unsubscribe());
  }, [api]);

  return over ? (
    <div className="file-drop">
      <div>
        <strong>{t("dropTitle")}</strong>
        <p className="muted">{t("dropBody")}</p>
      </div>
    </div>
  ) : null;
}
