// The window has no system decorations. A transparent strip over the top of the interface
// moves it, and holds the window buttons, drawn as Windows 11 draws them.
import { MOBILE } from "../lib/platform";
import { useWindowState } from "../hooks/useWindowState";
import { useServices } from "../state/services";

/** Phones have no window to move or close. */

const GLYPHS = {
  minimize: "M0 5.5h10",
  maximize: "M1.5 .5h7q1 0 1 1v7q0 1-1 1h-7q-1 0-1-1v-7q0-1 1-1z",
  restore: "M.5 3.5q0-1 1-1h5q1 0 1 1v5q0 1-1 1h-5q-1 0-1-1zM2.5 .5h5q2 0 2 2v5",
  close: "M.5 .5l9 9M9.5 .5l-9 9",
};

export function TitleBar() {
  return MOBILE ? null : <Bar />;
}

function Bar() {
  const { api, t, run } = useServices();
  const { maximized, focused } = useWindowState(api.window);
  const button = (glyph: keyof typeof GLYPHS, label: string, action: () => Promise<void>) => (
    <button type="button" aria-label={label} title={label} onClick={() => run(action)}>
      <svg viewBox="0 0 10 10" aria-hidden="true">
        <path d={GLYPHS[glyph]} />
      </svg>
    </button>
  );
  return (
    <div className="title-bar" data-tauri-drag-region data-focused={focused}>
      {button("minimize", t("minimize"), api.window.minimize)}
      {button(
        maximized ? "restore" : "maximize",
        t(maximized ? "restore" : "maximize"),
        api.window.toggleMaximize,
      )}
      {button("close", t("close"), api.window.close)}
    </div>
  );
}
