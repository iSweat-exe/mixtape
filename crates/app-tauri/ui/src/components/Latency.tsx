// How far a friend is: the round trip between the two devices, and how the link goes.
import { useEffect, useState } from "react";

import type { Peer } from "../api/types";
import { useServices } from "../state/services";

/** The round trips change all the time: asked again while they are on screen. */
const EVERY_MS = 4000;

export function usePeers(): Map<string, Peer> {
  const { api } = useServices();
  const [peers, setPeers] = useState<Peer[]>([]);
  useEffect(() => {
    let alive = true;
    const ask = () =>
      void api.app.peers().then(
        (found) => alive && setPeers(found),
        // Sharing may still be starting.
        () => {},
      );
    ask();
    const timer = setInterval(ask, EVERY_MS);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, [api]);
  return new Map(peers.map((peer) => [peer.user, peer]));
}

/** Under 60 ms one does not feel it; over 150 ms one does. */
function qualityOf(rtt: number): "good" | "middling" | "bad" {
  return rtt < 60 ? "good" : rtt < 150 ? "middling" : "bad";
}

const BARS = { good: 3, middling: 2, bad: 1 };

export function Latency({ peer, short = false }: { peer: Peer | undefined; short?: boolean }) {
  const { t } = useServices();
  if (!peer || peer.rttMs === null) {
    return (
      <span className="latency" data-quality="offline">
        {t(peer ? "online" : "offline")}
      </span>
    );
  }
  const quality = qualityOf(peer.rttMs);
  return (
    <span className="latency" data-quality={quality} title={t("latencyHint")}>
      <svg width="13" height="12" viewBox="0 0 13 12" fill="currentColor" aria-hidden="true">
        {[0, 1, 2].map((bar) => (
          <rect
            key={bar}
            x={bar * 5}
            y={8 - bar * 4}
            width="3"
            height={4 + bar * 4}
            rx="1"
            opacity={bar < BARS[quality] ? 1 : 0.25}
          />
        ))}
      </svg>
      {peer.rttMs} ms{!short && ` · ${t(peer.relay ? "linkRelay" : "linkDirect")}`}
    </span>
  );
}
