// Last.fm: the person brings their own API application; the password is used once.
import { useState } from "react";

import { useAsync } from "../../hooks/useAsync";
import { useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Button } from "../../ui/Button";
import { TextField } from "../../ui/fields";
import { Card } from "../../ui/layout";

export function LastfmAccount() {
  const { api, t } = useServices();
  const { settings, reload } = useSettings();
  const status = useAsync("lastfm", () => api.lastfm.status(), { fresh: true });
  const [apiKey, setApiKey] = useState(settings.lastfm.api_key);
  const [secret, setSecret] = useState("");
  const [user, setUser] = useState("");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string>();
  const connected = status.data?.connected ?? false;
  const hasSecret = status.data?.has_secret ?? false;

  async function change(action: () => Promise<unknown>) {
    setBusy(true);
    setProblem(undefined);
    try {
      await action();
      setPassword("");
      setSecret("");
    } catch (error) {
      setProblem(String(error));
    } finally {
      setBusy(false);
      reload();
      status.reload();
    }
  }

  return (
    <Card
      title="Last.fm"
      aside={
        <span className={connected ? "chip ok" : "chip"}>
          {t(connected ? "signedInState" : "notConnected")}
        </span>
      }
    >
      {connected ? (
        <>
          <p className="muted">{t("lastfmSignedAs", { name: status.data?.username ?? "" })}</p>
          <div className="actions">
            <Button disabled={busy} onClick={() => void change(() => api.lastfm.disconnect())}>
              {t("signOut")}
            </Button>
          </div>
        </>
      ) : (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void change(() => api.lastfm.connect(apiKey, secret, user, password));
          }}
        >
          <p className="muted">{t("lastfmNote")}</p>
          <TextField
            label={t("lastfmApiKey")}
            value={apiKey}
            autoComplete="off"
            onChange={(event) => setApiKey(event.target.value)}
          />
          <TextField
            label={t("lastfmSecret")}
            type="password"
            value={secret}
            placeholder={hasSecret ? t("kept") : ""}
            autoComplete="off"
            onChange={(event) => setSecret(event.target.value)}
          />
          <TextField
            label={t("lastfmUser")}
            value={user}
            autoComplete="off"
            onChange={(event) => setUser(event.target.value)}
          />
          <TextField
            label={t("lastfmPassword")}
            type="password"
            value={password}
            autoComplete="off"
            onChange={(event) => setPassword(event.target.value)}
          />
          <div className="actions">
            <Button
              type="submit"
              variant="primary"
              disabled={
                busy || !apiKey.trim() || (!secret && !hasSecret) || !user.trim() || !password
              }
            >
              {t(busy ? "signingIn" : "lastfmConnect")}
            </Button>
          </div>
        </form>
      )}
      {problem && (
        <p className="error" role="alert">
          {problem}
        </p>
      )}
    </Card>
  );
}
