import { getCurrentWindow } from "@tauri-apps/api/window";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import { tauriApi } from "./api/tauri";
import { MOBILE } from "./lib/platform";
import { lockZoom } from "./lib/zoom";
import { MiniApp } from "./mini/MiniApp";

document.documentElement.toggleAttribute("data-mobile", MOBILE);
if (MOBILE) lockZoom();

// The second window of a computer shows the mini player only.
const mini = !MOBILE && getCurrentWindow().label === "mini";

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>{mini ? <MiniApp api={tauriApi} /> : <App api={tauriApi} />}</StrictMode>,
  );
}
