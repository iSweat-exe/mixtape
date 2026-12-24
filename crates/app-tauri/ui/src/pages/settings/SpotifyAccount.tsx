// The Spotify account: with the person's own Spotify application, or for playback only.
import { useState } from "react";

import type { SpotifyMode } from "../../api/types";
import { ServiceBadge } from "../../components/ServiceBadge";
import { useLibrary } from "../../state/library";
import { useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Button } from "../../ui/Button";
import { Pills } from "../../ui/choices";
import { TextField } from "../../ui/fields";
import { Card } from "../../ui/layout";

export function SpotifyAccount() {
  const { api, t, cache } = useServices();
  const { settings, reload } = useSettings();
  const { spotify, spotifyLibrary } = useLibrary();
  const [mode, setMode] = useState<SpotifyMode>(settings.spotify.mode);
  const [clientId, setClientId] = useState(settings.spotify.client_id);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string>();
  const status = spotify.data;
  const signedIn = status?.signedIn ?? false;

  async function change(action: () => Promise<unknown>) {
    setBusy(true);
    setProblem(undefined);
    try {
      await action();
    } catch (error) {
      setProblem(String(error));
    } finally {
      setBusy(false);
      // Signing in or out changes the search and the library, and the saved settings.
      cache.clear();
      reload();
      spotify.reload();
      spotifyLibrary.reload();
    }
  }

  return (
    <Card
      title={<ServiceBadge provider="spotify" />}
      aside={
        <span className={signedIn ? "chip ok" : "chip"}>
          {t(signedIn ? "signedInState" : "notConnected")}
        </span>
      }
    >
      {signedIn && status ? (
        <>
          <p className="muted">
            {status.name ? t("spotifySignedAs", { name: status.name }) : t("spotifyPlaybackOnly")}
          </p>
          <p className="muted">
            {t(
              status.playback === "ready"
                ? "spotifyPlays"
                : status.playback === "premium"
                  ? "spotifyNeedsPremium"
                  : "spotifyThroughYouTube",
            )}
          </p>
          <div className="actions">
            <Button disabled={busy} onClick={() => void change(() => api.spotify.signOut())}>
              {t("signOut")}
            </Button>
          </div>
        </>
      ) : (
        <>
          {status?.canPlay && (
            <Pills
              label={t("spotifyMode")}
              value={mode}
              onChange={setMode}
              options={[
                { value: "official", label: t("spotifyOfficial") },
                { value: "unofficial", label: t("spotifyUnofficial") },
              ]}
            />
          )}
          {mode === "official" ? (
            <>
              <p className="muted">{t("spotifyAppHelp", { uri: status?.redirectUri ?? "" })}</p>
              <TextField
                label="Spotify Client ID"
                value={clientId}
                autoComplete="off"
                onChange={(event) => setClientId(event.target.value)}
              />
            </>
          ) : (
            <p className="muted">{t("spotifyUnofficialNote")}</p>
          )}
          <div className="actions">
            <Button
              variant="primary"
              disabled={busy || (mode === "official" && !clientId.trim())}
              onClick={() => void change(() => api.spotify.signIn(mode, clientId.trim()))}
            >
              {t(busy ? "signingIn" : "spotifySignIn")}
            </Button>
            {busy && <Button onClick={() => void api.spotify.cancelSignIn()}>{t("cancel")}</Button>}
          </div>
        </>
      )}
      {(problem ?? status?.error) && (
        <p className="error" role="alert">
          {problem ?? status?.error}
        </p>
      )}
    </Card>
  );
}
