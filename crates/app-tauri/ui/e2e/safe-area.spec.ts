// A phone covers the edges of its screen: nothing to touch may be under them.
import type { Page } from "@playwright/test";

import { expect, test } from "./app";

const PHONES = [
  { name: "upright", size: [390, 844], insets: { top: 47, right: 0, bottom: 34, left: 0 } },
  { name: "sideways", size: [844, 390], insets: { top: 0, right: 47, bottom: 21, left: 47 } },
] as const;

type Insets = (typeof PHONES)[number]["insets"];

// A phone by its user agent too: the styles of phones hang on it.
test.use({
  userAgent:
    "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Mobile Safari/537.36",
  hasTouch: true,
  isMobile: true,
});

/** Stands for what the system covers, as the Android side gives it. */
async function cover(page: Page, insets: Insets) {
  await page.evaluate((sizes) => {
    for (const [side, size] of Object.entries(sizes)) {
      document.documentElement.style.setProperty(`--native-inset-${side}`, `${size}px`);
    }
  }, insets);
}

/** Buttons under a covered edge, as far as the part of them a scroller lets be seen. */
function covered(page: Page, insets: Insets): Promise<string[]> {
  return page.evaluate((inset) => {
    const found: string[] = [];
    for (const element of document.querySelectorAll("button, input")) {
      if (element.closest("[inert], [popover]:not(:popover-open), .title-bar")) continue;
      if (!element.checkVisibility({ visibilityProperty: true })) continue;
      let { top, right, bottom, left } = element.getBoundingClientRect();
      for (let at = element.parentElement; at; at = at.parentElement) {
        if (getComputedStyle(at).overflow === "visible") continue;
        const box = at.getBoundingClientRect();
        top = Math.max(top, box.top);
        right = Math.min(right, box.right);
        bottom = Math.min(bottom, box.bottom);
        left = Math.max(left, box.left);
        // The page passes behind the status bar and the home indicator, under a fade: what is
        // there can be scrolled clear.
        if (at.matches("main, .phone-scroll")) {
          top = Math.max(top, inset.top);
          bottom = Math.min(bottom, window.innerHeight - inset.bottom);
        }
      }
      if (right <= left || bottom <= top) continue;
      const safe =
        top >= inset.top - 1 &&
        left >= inset.left - 1 &&
        right <= window.innerWidth - inset.right + 1 &&
        bottom <= window.innerHeight - inset.bottom + 1;
      if (!safe) {
        const name = element.getAttribute("aria-label") ?? element.textContent;
        found.push(`${name} ${Math.round(left)},${Math.round(top)}`);
      }
    }
    return found.slice(0, 8);
  }, insets);
}

for (const phone of PHONES) {
  test(`keeps clear of the covered edges, ${phone.name}`, async ({ app: page }) => {
    const [width, height] = phone.size;
    await page.setViewportSize({ width, height });
    await cover(page, phone.insets);
    const nav = page.locator(".sidebar:visible, .bottom-nav:visible");
    for (const name of ["Home", "Search", "Library", "Settings"]) {
      await nav.getByRole("button", { name, exact: true }).first().click();
      // Entrances move things: wait for them to end.
      await page.waitForTimeout(600);
      expect(await covered(page, phone.insets), name).toEqual([]);
    }
    await page
      .locator(".player-bar")
      .getByRole("button", { name: "Open the player" })
      .first()
      .click();
    const player = page.getByRole("dialog");
    const stacked = width <= 860;
    await page.waitForTimeout(600);
    if (stacked) expect(await covered(page, phone.insets), "player").toEqual([]);
    for (const tab of ["Lyrics", "Queue", "Credits"]) {
      await player.getByRole("button", { name: tab, exact: true }).click();
      await page.waitForTimeout(600);
      expect(await covered(page, phone.insets), `player: ${tab}`).toEqual([]);
      if (stacked) await player.getByRole("button", { name: "Back", exact: true }).click();
    }
  });
}

test("the lyrics under the player pass behind the home indicator", async ({ app: page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await cover(page, PHONES[0].insets);
  await page
    .locator(".player-bar")
    .getByRole("button", { name: "Open the player" })
    .first()
    .click();
  const card = page.locator(".lyrics-preview");
  await expect(card).toBeVisible();
  await page.waitForTimeout(600);
  const edges = () =>
    page.evaluate(() => {
      const bottom = (of: string) => document.querySelector(of)!.getBoundingClientRect().bottom;
      return {
        scroller: bottom(".phone-scroll"),
        controls: bottom(".phone-more"),
        card: bottom(".lyrics-preview"),
      };
    });
  // Not cut above the indicator, and the controls stay clear of it.
  const before = await edges();
  expect(before.scroller).toBe(844);
  expect(before.controls).toBeLessThan(844 - 34);
  await page.locator(".phone-scroll").evaluate((scroller) => {
    scroller.scrollTop = scroller.scrollHeight;
  });
  // The end of the card can be read above it.
  expect((await edges()).card).toBeLessThanOrEqual(844 - 34);
});
