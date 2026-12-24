import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import { tauriApi } from "./api/tauri";
import { MOBILE } from "./lib/platform";
import { lockZoom } from "./lib/zoom";

document.documentElement.toggleAttribute("data-mobile", MOBILE);
if (MOBILE) lockZoom();

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App api={tauriApi} />
    </StrictMode>,
  );
}
