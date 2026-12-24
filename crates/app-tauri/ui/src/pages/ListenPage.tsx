// Listening together: start a session or join one; then who is there, what comes next, and
// what the host lets the others do. The player is driven by the application.
import { useState } from "react";

import type { ListenSession, ListenState } from "../api/types";
import { useListening } from "../state/listening";
import { useNavigation } from "../state/navigation";
import { useServices } from "../state/services";
import { Button } from "../ui/Button";
import { Avatar } from "../ui/Cover";
import { SettingRow, Toggle } from "../ui/fields";
import { Card, PageHeader, Section } from "../ui/layout";

export function ListenPage() {
  const { t } = useServices();
  const { back } = useNavigation();
  const state = useListening();
  return (
    <>
      <PageHeader title={t("listenTogether")} subtitle={t("listenNote")} back={back} />
      {state.session ? <Session session={state.session} /> : <Start state={state} />}
    </>
  );
}

function Start({ state }: { state: ListenState }) {
  const { api, t, run } = useServices();
  const [title, setTitle] = useState(t("listenDefaultTitle"));
  const [shared, setShared] = useState(true);
  const [invited, setInvited] = useState<string[]>([]);
  const [link, setLink] = useState("");
  const online = state.friends.filter((f) => f.online);
  const invite = (user: string, on: boolean) =>
    setInvited((now) => (on ? [...now, user] : now.filter((u) => u !== user)));
  return (
    <>
      {state.invites.map((pending) => (
        <Card key={pending.session} title={pending.title}>
          <p className="muted">{t("listenInvitedBy", { name: pending.host })}</p>
          <div className="actions">
            <Button variant="primary" onClick={() => run(() => api.listen.accept(pending.session))}>
              {t("join")}
            </Button>
            <Button onClick={() => run(() => api.listen.decline(pending.session))}>
              {t("decline")}
            </Button>
          </div>
        </Card>
      ))}
      <Card title={t("listenStartTitle")}>
        <input
          type="text"
          aria-label={t("listenName")}
          value={title}
          onChange={(event) => setTitle(event.target.value)}
        />
        <Toggle
          title={t("listenShared")}
          hint={t("listenSharedHint")}
          checked={shared}
          onChange={setShared}
        />
        {online.map((friend) => (
          <Toggle
            key={friend.user}
            title={t("listenInviteFriend", { name: friend.name })}
            checked={invited.includes(friend.user)}
            onChange={(on) => invite(friend.user, on)}
          />
        ))}
        <div className="actions">
          <Button
            variant="primary"
            icon="people"
            disabled={!title.trim()}
            onClick={() => run(() => api.listen.start(title.trim(), shared, invited))}
          >
            {t("listenStart")}
          </Button>
        </div>
      </Card>
      <Card title={t("joinByLink")}>
        <form
          className="name-row"
          onSubmit={(event) => {
            event.preventDefault();
            run(() => api.listen.join(link.trim()));
          }}
        >
          <input
            type="text"
            aria-label={t("invitationLink")}
            placeholder="mixtape://listen/…"
            value={link}
            onChange={(event) => setLink(event.target.value)}
          />
          <Button type="submit" disabled={!link.trim().startsWith("mixtape://listen/")}>
            {t("join")}
          </Button>
        </form>
      </Card>
    </>
  );
}

function Session({ session }: { session: ListenSession }) {
  const { api, t, run } = useServices();
  const [link, setLink] = useState<string>();
  const { groupRadio } = useListening();
  return (
    <>
      <Card
        title={session.title}
        aside={<span className="chip ok">{t(session.amHost ? "listenHost" : "listenGuest")}</span>}
      >
        {!session.connected && <p className="muted">{t("connecting")}</p>}
        {session.unreadable && <p className="error">{t("listenUnreadable")}</p>}
        {session.amHost ? (
          <>
            <Toggle
              title={t("listenShared")}
              hint={t("listenSharedHint")}
              checked={session.sharedControl}
              onChange={(on) => run(() => api.listen.setShared(on))}
            />
            <Toggle
              title={t("groupRadio")}
              hint={t("groupRadioHint")}
              checked={groupRadio}
              onChange={(on) => run(() => api.listen.setGroupRadio(on))}
            />
          </>
        ) : (
          <p className="muted">
            {t(session.myRights.skip ? "listenYouControl" : "listenHostControls")}
          </p>
        )}
        <div className="actions">
          {session.amHost && (
            <Button
              icon="link"
              onClick={() =>
                run(async () => {
                  const made = await api.listen.link();
                  setLink(made);
                  await navigator.clipboard?.writeText(made);
                })
              }
            >
              {t("listenCopyLink")}
            </Button>
          )}
          <Button onClick={() => run(() => api.listen.leave())}>{t("listenLeave")}</Button>
        </div>
        {link && <p className="muted selectable">{link}</p>}
      </Card>
      <Section title={t("listenPeople")}>
        {session.participants.map((person) => (
          <SettingRow
            key={person.user}
            title={person.me ? t("listenMe", { name: person.name }) : person.name}
            hint={[
              t(`listen_${person.status}`),
              person.host ? t("listenHost") : "",
              person.substitute ? t("listenSubstitute") : "",
            ]
              .filter(Boolean)
              .join(" · ")}
          >
            {session.amHost && !person.me && (
              <Button onClick={() => run(() => api.listen.transfer(person.user))}>
                {t("listenMakeHost")}
              </Button>
            )}
            <Avatar name={person.name} />
          </SettingRow>
        ))}
      </Section>
      {session.upcoming.length > 0 && (
        <Section title={t("listenNext")} hint={t("listenVoteHint")}>
          {session.upcoming.map((next) => (
            <SettingRow key={next.key} title={next.track.title} hint={next.track.artist}>
              <span className="muted">{t("listenVotes", { count: next.votes })}</span>
              <Button
                variant={next.voted ? "primary" : "secondary"}
                aria-pressed={next.voted}
                onClick={() => run(() => api.listen.vote(next.key))}
              >
                {t("listenVote")}
              </Button>
            </SettingRow>
          ))}
        </Section>
      )}
    </>
  );
}
