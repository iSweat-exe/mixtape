import { useEffect, useRef } from "react";

import { settle, STILL } from "../lib/spectrum";
import { useServices } from "../state/services";

/** Small: the picture is blurred then enlarged. */
const WIDTH = 192;
const HEIGHT = 108;
/** About thirty pictures a second, and far fewer in silence. */
const FRAME_MS = 33;
const SILENT_MS = 200;

/** Bars following what plays, in the accent colour. */
export function Visualizer({ blur, still }: { blur: number; still: boolean }) {
  const { api } = useServices();
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    let levels: number[] = [];
    let timer: ReturnType<typeof setTimeout>;
    let alive = true;
    // One question at a time: a slow answer delays the next picture instead of piling up.
    async function frame() {
      let wait = SILENT_MS;
      if (!document.hidden) {
        const heard = still ? STILL : await api.player.spectrum().catch(() => []);
        if (!alive) return;
        levels = still ? heard : settle(levels, heard);
        draw(canvas.current, levels);
        if (levels.some((level) => level >= 0.01)) wait = FRAME_MS;
      }
      // A still picture is drawn again only now and then, for a change of colour.
      timer = setTimeout(frame, still ? 1000 : wait);
    }
    void frame();
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [api, still]);

  return (
    <canvas
      ref={canvas}
      width={WIDTH}
      height={HEIGHT}
      // Always soft, even with the blur at its minimum.
      style={{ filter: `blur(${Math.max(blur, 24) / 8}px)` }}
    />
  );
}

function draw(canvas: HTMLCanvasElement | null, levels: number[]) {
  const context = canvas?.getContext("2d");
  if (!context) return;
  const accent = getComputedStyle(document.documentElement).getPropertyValue("--accent-ink").trim();
  context.clearRect(0, 0, WIDTH, HEIGHT);
  context.fillStyle = accent || "#c9ec4b";
  const slot = WIDTH / Math.max(levels.length, 1);
  levels.forEach((level, i) => {
    const height = Math.min(Math.max(level, 0), 1) * HEIGHT * 0.85;
    // Brighter the higher it goes.
    context.globalAlpha = 0.45 + 0.55 * Math.min(level, 1);
    context.fillRect(i * slot + slot * 0.12, HEIGHT - height, slot * 0.76, height);
  });
  context.globalAlpha = 1;
}
