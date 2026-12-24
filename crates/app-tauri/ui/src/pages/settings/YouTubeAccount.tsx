// The YouTube Music account: Google's sign-in page, or the cookies of a browser.
import { useState } from "react";

import { ServiceBadge } from "../../components/ServiceBadge";
import { useLibrary } from "../../state/library";
import { useServices } from "../../state/services";
import { useSettings } from "../../state/settings";
import { Button } from "../../ui/Button";
import { Card } from "../../ui/layout";

export function YouTubeAccount() {
  const { api, t, cache } = useServices();
  const { signedIn, reload } = useSettings();
  const { account } = useLibrary();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string>();

  /** Signing in or out changes the recommendations and the library. */
  async function change(action: () => Promise<unknown>) {
    setBusy(true);
    setProblem(undefined);
    try {
      await action();
      cache.clear();
      reload();
      account.reload();
    } catch (error) {
      setProblem(String(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Card
      title={<ServiceBadge provider="ytmusic" />}
      aside={
        <span className={signedIn ? "chip ok" : "chip"}>
          {t(signedIn ? "signedInState" : "notConnected")}
        </span>
      }
    >
      <p className="muted">{t(signedIn ? "signedIn" : "youtubeSignInNote")}</p>
      <div className="actions">
        {signedIn ? (
          <Button disabled={busy} onClick={() => void change(() => api.catalog.signOut())}>
            {t("signOut")}
          </Button>
        ) : (
          <Button
            variant="primary"
            disabled={busy}
            onClick={() => void change(() => api.catalog.signIn(t("youtubeSignInTitle")))}
          >
            {t(busy ? "signingIn" : "signInGoogle")}
          </Button>
        )}
      </div>
      {!signedIn && <Cookies busy={busy} onSave={(header) => change(() => save(header))} />}
      {problem && (
        <p className="error" role="alert">
          {problem}
        </p>
      )}
    </Card>
  );

  function save(header: string) {
    return api.catalog.youtubeCookies(header);
  }
}

/** For when Google refuses its page inside an application. */
function Cookies({ busy, onSave }: { busy: boolean; onSave: (header: string) => void }) {
  const { t } = useServices();
  const [header, setHeader] = useState("");
  return (
    <details>
      <summary>{t("cookiesInstead")}</summary>
      <p className="muted">{t("cookiesHelp")}</p>
      <form
        className="name-row"
        onSubmit={(event) => {
          event.preventDefault();
          onSave(header);
          setHeader("");
        }}
      >
        <input
          type="password"
          aria-label="Cookie"
          placeholder="Cookie"
          autoComplete="off"
          value={header}
          onChange={(event) => setHeader(event.target.value)}
        />
        <Button type="submit" disabled={busy || !header.trim()}>
          {t("useCookie")}
        </Button>
      </form>
    </details>
  );
}
