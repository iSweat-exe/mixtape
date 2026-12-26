// Listening together: start a session or join one; then who is there, what comes next, and
// what the host lets the others do. The player is driven by the application.
import { useState } from "react";

import type { ListenSession, ListenState } from "../api/types";
import { Latency, usePeers } from "../components/Latency";
import { PersonAvatar } from "../components/PersonAvatar";
import { Timeline } from "../layout/Timeline";
import { copyWhenReady } from "../lib/clipboard";
import { useListening } from "../state/listening";
import { useNavigation } from "../state/navigation";
import { useCurrentTrack, useServices } from "../state/services";
import { Button } from "../ui/Button";
import { Cover } from "../ui/Cover";
import { Toggle } from "../ui/fields";
import { Card, PageHeader } from "../ui/layout";

export function ListenPage() {
  const state = useListening();
  return state.session ? <Session session={state.session} /> : <Start state={state} />;
}

function Start({ state }: { state: ListenState }) {
  const { api, t, run } = useServices();
  const { back } = useNavigation();
  const [title, setTitle] = useState(t("listenDefaultTitle"));
  const [shared, setShared] = useState(true);
  const [invited, setInvited] = useState<string[]>([]);
  const [wanted, setWanted] = useState("");
  const [link, setLink] = useState("");
  const peers = usePeers();
  const online = state.friends.filter((f) => f.online || peers.has(f.user));
  const found = online.filter((f) => f.name.toLowerCase().includes(wanted.trim().toLowerCase()));
  const invite = (user: string, on: boolean) =>
    setInvited((now) => (on ? [...now, user] : now.filter((u) => u !== user)));
  return (
    <>
      <PageHeader title={t("listenTogether")} subtitle={t("listenNote")} back={back} />
      {state.invites.map((pending) => (
        <div className="card invite-card" key={pending.session}>
          <PersonAvatar person={{ user: pending.hostUser, name: pending.host }} size="l" />
          <span className="names">
            <strong>{pending.title}</strong>
            <span className="muted">{t("listenInvitedBy", { name: pending.host })}</span>
          </span>
          <Button variant="primary" onClick={() => run(() => api.listen.accept(pending.session))}>
            {t("join")}
          </Button>
          <Button onClick={() => run(() => api.listen.decline(pending.session))}>
            {t("decline")}
          </Button>
        </div>
      ))}
      <div className="side-columns">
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
          {online.length > 1 && (
            <input
              type="search"
              value={wanted}
              placeholder={t("searchFriend")}
              aria-label={t("searchFriend")}
              onChange={(event) => setWanted(event.target.value)}
            />
          )}
          {found.map((friend) => (
            <div className="person-row" key={friend.user}>
              <PersonAvatar person={friend} online />
              <span className="names">
                <span>{friend.name}</span>
              </span>
              <Latency peer={peers.get(friend.user)} />
              <input
                type="checkbox"
                role="switch"
                aria-label={t("listenInviteFriend", { name: friend.name })}
                checked={invited.includes(friend.user)}
                onChange={(event) => invite(friend.user, event.target.checked)}
              />
            </div>
          ))}
          <div className="actions">
            <Button
              variant="primary"
              icon="headphones"
              disabled={!title.trim()}
              onClick={() => run(() => api.listen.start(title.trim(), shared, invited))}
            >
              {t("listenStart")}
            </Button>
          </div>
        </Card>
        <aside>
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
        </aside>
      </div>
    </>
  );
}

function Session({ session }: { session: ListenSession }) {
  const { api, t, run } = useServices();
  const { back } = useNavigation();
  const [link, setLink] = useState<string>();
  const { groupRadio } = useListening();
  const peers = usePeers();
  return (
    <>
      <PageHeader
        title={session.title}
        subtitle={t(session.amHost ? "listenYouHost" : "listenGuest")}
        back={back}
      >
        {session.amHost && (
          <Button
            variant="primary"
            icon="link"
            onClick={() =>
              run(async () => {
                const made = api.listen.link();
                void made.then(setLink, () => {});
                await copyWhenReady(made);
              })
            }
          >
            {t("listenCopyLink")}
          </Button>
        )}
        <Button icon="logOut" onClick={() => run(() => api.listen.leave())}>
          {t("listenLeave")}
        </Button>
      </PageHeader>
      {link && <p className="muted selectable">{link}</p>}
      {!session.connected && <p className="muted">{t("connecting")}</p>}
      {session.unreadable && <p className="error">{t("listenUnreadable")}</p>}
      <NowTogether count={session.participants.length} />
      <div className="two-columns">
        <div>
          <Card title={t("listenNext")}>
            <p className="muted">{t("listenVoteHint")}</p>
            {session.upcoming.length === 0 && <p className="muted">{t("nothingAfter")}</p>}
            {session.upcoming.map((next) => (
              <div className="person-row" key={next.key}>
                <Cover url={next.track.artworkUrl} />
                <span className="names">
                  <span>{next.track.title}</span>
                  <small>{next.track.artist}</small>
                  <small>{t("listenVotes", { count: next.votes })}</small>
                </span>
                <Button
                  variant={next.voted ? "primary" : "secondary"}
                  aria-pressed={next.voted}
                  onClick={() => run(() => api.listen.vote(next.key))}
                >
                  {t(next.voted ? "listenVoted" : "listenVote")}
                </Button>
              </div>
            ))}
          </Card>
        </div>
        <div>
          <Card title={t("listenPeople")}>
            {session.participants.map((person) => (
              <div className="person-row participant" key={person.user}>
                <PersonAvatar person={person} />
                <span className="names">
                  <span>{person.me ? t("listenMe", { name: person.name }) : person.name}</span>
                  <small>
                    {[
                      t(`listen_${person.status}`),
                      person.host ? t("listenHost") : "",
                      person.substitute ? t("listenSubstitute") : "",
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </small>
                </span>
                {!person.me && <Latency peer={peers.get(person.user)} short />}
                {session.amHost && !person.me && (
                  <Button onClick={() => run(() => api.listen.transfer(person.user))}>
                    {t("listenMakeHost")}
                  </Button>
                )}
              </div>
            ))}
          </Card>
          <Card>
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
          </Card>
        </div>
      </div>
    </>
  );
}

/** What everyone hears at this instant. */
function NowTogether({ count }: { count: number }) {
  const { t } = useServices();
  const track = useCurrentTrack();
  if (!track) return null;
  return (
    <div className="card now-card">
      <Cover url={track.artworkUrl} large />
      <div>
        <span className="eyebrow">{t("listenTogetherCount", { count })}</span>
        <h3>{track.title}</h3>
        <p className="muted ell">{track.artist}</p>
        <Timeline />
      </div>
    </div>
  );
}
