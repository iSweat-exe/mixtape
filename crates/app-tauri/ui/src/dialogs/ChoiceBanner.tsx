// Asked when a track can only be played through a look-alike that is not certain.
import { usePlayer, useServices } from "../state/services";
import { Button, IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { duration, serviceName } from "../lib/format";

export function ChoiceBanner() {
  const { api, t, run } = useServices();
  const choices = usePlayer((s) => s.choices);
  const choose = (index: number | null) => run(() => api.player.choose(index));
  const [best, ...others] = choices;
  if (!best) return null;
  const described = (choice: typeof best) =>
    `${choice.track.title} — ${choice.track.artist} (${duration(choice.track.durationMs)})`;
  return (
    <aside className="banner" role="alert">
      <Icon name="warning" />
      <div>
        <strong>{t("confirmMatch")}</strong>
        <p className="muted">
          {t("closestMatch", {
            service: serviceName(best.track.provider),
            track: described(best),
            score: best.score,
          })}
        </p>
        {others.map((choice, index) => (
          <button
            type="button"
            className="link"
            key={choice.track.id}
            onClick={() => choose(index + 1)}
          >
            {described(choice)} · {choice.score} %
          </button>
        ))}
      </div>
      <Button onClick={() => choose(0)}>{t("playThisOne")}</Button>
      <IconButton icon="close" label={t("skip")} onClick={() => choose(null)} />
    </aside>
  );
}
