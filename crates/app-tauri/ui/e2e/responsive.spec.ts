// Nothing may stick out of the window, from the smallest phone to a large screen.
import type { Page } from "@playwright/test";

import { expect, test } from "./app";

const SIZES = [
  [360, 640],
  [390, 844],
  [768, 1024],
  [900, 600],
  [1280, 800],
  [1920, 1080],
] as const;

/**
 * What goes past the right or left edge of the window, leaving aside what a scroller of its
 * own brings into view, and what is not shown.
 */
function overflowing(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const width = document.documentElement.clientWidth;
    const clipped = (element: Element) => {
      for (let at = element.parentElement; at && at !== document.body; at = at.parentElement) {
        const { overflowX } = getComputedStyle(at);
        const own = overflowX === "auto" || overflowX === "scroll" || overflowX === "hidden";
        // A page that scrolls sideways is the fault looked for, not an excuse.
        if (own && at.tagName !== "MAIN" && !at.matches(".full-player, .shell, .window")) {
          return true;
        }
      }
      return false;
    };
    const found: string[] = [];
    for (const element of document.querySelectorAll("body *")) {
      const box = element.getBoundingClientRect();
      if (box.width === 0 || box.height === 0) continue;
      if (element.closest(".background, [popover], [inert]")) continue;
      if (getComputedStyle(element).visibility === "hidden") continue;
      if (box.right <= width + 1 && box.left >= -1) continue;
      if (clipped(element)) continue;
      const name = `${element.tagName.toLowerCase()}.${element.getAttribute("class") ?? ""}`;
      found.push(`${name} ${Math.round(box.left)}..${Math.round(box.right)} of ${width}`);
    }
    return found.slice(0, 8);
  });
}

async function check(page: Page, where: string) {
  // Entrances move things: wait for them to end.
  await page.waitForTimeout(600);
  expect(await overflowing(page), where).toEqual([]);
}

/** The sidebar on wide windows, the bottom bar on narrow ones. */
async function go(page: Page, name: string) {
  const nav = page.locator(".sidebar:visible, .bottom-nav:visible");
  await nav.getByRole("button", { name, exact: true }).first().click();
}

for (const [width, height] of SIZES) {
  test(`fits ${width}×${height}`, async ({ app }) => {
    test.slow();
    await app.setViewportSize({ width, height });
    await check(app, "home");
    await go(app, "Search");
    await app.getByRole("searchbox").fill("song");
    await check(app, "search");
    await go(app, "Library");
    for (const tab of ["Playlists", "Liked songs", "Albums", "Artists", "History"]) {
      await app.getByRole("button", { name: tab, exact: true }).click();
      await check(app, `library: ${tab}`);
    }
    await go(app, "Queue");
    await check(app, "queue");
    await app
      .locator(".player-bar")
      .getByRole("button", { name: "Open the player" })
      .first()
      .click();
    const player = app.getByRole("dialog");
    if (width > 860) {
      // Nothing of it starts above the window, where no scrolling would bring it back.
      const cover = await app.locator(".full-art > .cover").boundingBox();
      expect(cover?.y).toBeGreaterThanOrEqual(0);
    } else {
      await check(app, "player: now");
      // The controls are on screen without scrolling.
      const play = await player.locator(".transport .play").boundingBox();
      expect((play?.y ?? 0) + (play?.height ?? 0)).toBeLessThanOrEqual(height);
    }
    for (const tab of ["Lyrics", "Queue", "Credits"]) {
      await player.getByRole("button", { name: tab, exact: true }).click();
      await check(app, `player: ${tab}`);
      if (width <= 860) await player.getByRole("button", { name: "Back", exact: true }).click();
    }
    await app.keyboard.press("Escape");
    await expect(app.getByRole("dialog")).toHaveCount(0);
    await go(app, "Home");
    const settings = app.getByRole("button", { name: "Settings", exact: true });
    await settings.filter({ visible: true }).first().click();
    const tabs = [
      "Appearance",
      "Language",
      "Playback",
      "System",
      "Accounts",
      "Profile",
      "Network",
      "Notifications",
      "Discord",
      "About",
    ];
    // A phone has no Discord application to talk to.
    for (const tab of tabs.filter((name) => width > 760 || name !== "Discord")) {
      await app.locator(".tabs").getByRole("button", { name: tab, exact: true }).click();
      await check(app, `settings: ${tab}`);
    }
  });
}

test("a phone reaches friends, shared playlists and joining by link", async ({ app }) => {
  await app.setViewportSize({ width: 360, height: 640 });
  await go(app, "Library");
  await app.getByRole("button", { name: "Join with a link" }).filter({ visible: true }).click();
  await expect(app.getByRole("dialog")).toBeVisible();
  await check(app, "join dialog");
  await app.keyboard.press("Escape");
  await app
    .getByRole("button", { name: /^Friends/ })
    .filter({ visible: true })
    .first()
    .click();
  await expect(app.getByRole("heading", { level: 1, name: "Friends" })).toBeVisible();
  await check(app, "friends");
  await go(app, "Library");
  await app
    .getByRole("button", { name: /Road trip/ })
    .filter({ visible: true })
    .first()
    .click();
  await expect(app.getByRole("heading", { level: 1, name: "Road trip" })).toBeVisible();
  await check(app, "playlist");
});

test("on a phone the lyrics keep the screen, and the controls stay under them", async ({ app }) => {
  await app.setViewportSize({ width: 390, height: 844 });
  await app.locator(".player-bar").getByRole("button", { name: "Open the player" }).first().click();
  const player = app.getByRole("dialog");
  await expect(player.getByRole("button", { name: "Next" })).toBeVisible();
  await player.getByRole("button", { name: "Lyrics", exact: true }).click();
  await expect(player.locator(".full-panel")).toBeVisible();
  await expect(player.getByRole("button", { name: "Next" })).toBeVisible();
  // Back on a computer, both are there again.
  await app.setViewportSize({ width: 1280, height: 800 });
  await expect(player.getByRole("button", { name: "Next" })).toBeVisible();
  await expect(player.locator(".full-panel")).toBeVisible();
});

test("a question is asked in the application, not in a box of the system", async ({ app }) => {
  await app.getByRole("button", { name: "Library" }).first().click();
  await app.getByRole("button", { name: "History", exact: true }).click();
  await app.getByRole("button", { name: "Clear history" }).click();
  const question = app.getByRole("dialog", { name: "Clear history" });
  await expect(question).toContainText("Erase the whole listening history");
  await question.getByRole("button", { name: "Cancel" }).click();
  await expect(question).toBeHidden();
  expect(await app.evaluate(() => window.__CALLS__.map(([name]) => name))).not.toContain(
    "clear_history",
  );
  await app.getByRole("button", { name: "Clear history" }).click();
  await question.getByRole("button", { name: "Clear history" }).click();
  await expect
    .poll(() => app.evaluate(() => window.__CALLS__.map(([name]) => name)))
    .toContain("clear_history");
});
