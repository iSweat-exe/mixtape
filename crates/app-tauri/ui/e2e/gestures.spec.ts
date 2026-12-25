// What a finger does on a phone, driven by real touch events.
import type { Page } from "@playwright/test";

import { asked, expect, test } from "./app";

test.use({
  userAgent:
    "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Mobile Safari/537.36",
  viewport: { width: 360, height: 720 },
  hasTouch: true,
  isMobile: true,
});

type Point = readonly [x: number, y: number];

/** Moves a finger along a line; `held` looks at the page before it leaves. */
async function sweep(page: Page, from: Point, to: Point, held?: () => Promise<void>) {
  const session = await page.context().newCDPSession(page);
  const at = (type: "touchStart" | "touchMove" | "touchEnd", point?: Point) =>
    session.send("Input.dispatchTouchEvent", {
      type,
      touchPoints: point ? [{ x: point[0], y: point[1] }] : [],
    });
  await at("touchStart", from);
  for (let i = 1; i <= 10; i++) {
    const part = i / 10;
    await at("touchMove", [from[0] + (to[0] - from[0]) * part, from[1] + (to[1] - from[1]) * part]);
  }
  await held?.();
  await at("touchEnd");
}

/** Entrances move things: wait for them to end, however long they take. */
async function settled(page: Page) {
  await page.waitForTimeout(250);
  await page.evaluate(async () => {
    const ending = document.getAnimations().filter(
      ({ effect, playState, timeline }) =>
        // Neither the ones that never end, nor those that follow the scroll.
        playState === "running" &&
        timeline === document.timeline &&
        effect?.getTiming().iterations !== Infinity,
    );
    await Promise.all(ending.map((animation) => animation.finished.catch(() => undefined)));
  });
}

const tab = (page: Page, index: number) => page.locator(".bottom-nav .nav-item").nth(index);

async function middle(page: Page, selector: string, index = 0): Promise<Point> {
  const box = (await page.locator(selector).nth(index).boundingBox())!;
  return [box.x + box.width / 2, box.y + box.height / 2];
}

async function queue(page: Page) {
  await tab(page, 3).click();
  await settled(page);
}

async function player(page: Page) {
  await page.locator(".now-cover").tap();
  await settled(page);
  await expect(page.locator(".full-player")).toBeVisible();
}

test("a dragged row stays under the finger, and the others make room", async ({ app }) => {
  await queue(app);
  const [x, y] = await middle(app, ".track .grip", 0);
  const height = (await app.locator(".track").first().boundingBox())!.height;
  await sweep(app, [x, y], [x, y + height * 1.1], async () => {
    await app.waitForTimeout(300);
    const [, row] = await middle(app, ".track", 0);
    expect(Math.abs(row - (y + height * 1.1))).toBeLessThan(2);
    const [, next] = await middle(app, ".track", 1);
    expect(Math.abs(next - y)).toBeLessThan(2);
  });
  expect(await asked(app, "move_track")).toHaveLength(1);
  // The application did not answer with a new order: everything goes back.
  await expect.poll(() => app.locator(".track[data-dragged]").count()).toBe(0);
  await settled(app);
  expect((await middle(app, ".track .grip", 0))[1]).toBeCloseTo(y, 0);
});

test("a row swept to the left leaves the queue, to the right joins it", async ({ app }) => {
  await queue(app);
  const [x, y] = await middle(app, ".track .names", 1);
  await sweep(app, [x, y], [x - 130, y]);
  await expect.poll(async () => (await asked(app, "remove")).length).toBe(1);
  await settled(app);
  // A short one does nothing, and is not a tap either.
  await sweep(app, [x, y], [x - 30, y], () => app.waitForTimeout(150));
  expect(await asked(app, "remove")).toHaveLength(1);
  expect(await asked(app, "jump")).toHaveLength(0);
  await tab(app, 2).click();
  await app.locator(".tabs").getByRole("button", { name: "Liked songs" }).click();
  await settled(app);
  await sweep(app, await middle(app, ".track .names", 0), [
    330,
    0 + (await middle(app, ".track .names", 0))[1],
  ]);
  await expect(app.locator(".toast")).toContainText("added to the queue");
});

test("the small player opens upwards, the large one closes downwards", async ({ app }) => {
  const [x, y] = await middle(app, ".player-bar .now");
  await sweep(app, [x, y], [x, y - 120]);
  await settled(app);
  await expect(app.locator(".full-player")).toBeVisible();
  await sweep(app, [180, 200], [180, 260], async () => {
    const box = (await app.locator(".full-player").boundingBox())!;
    expect(box.y).toBeGreaterThan(40);
    await app.waitForTimeout(150);
  });
  await settled(app);
  await expect(app.locator(".full-player")).toBeVisible();
  await sweep(app, [180, 200], [180, 420]);
  await expect(app.locator(".full-player")).toHaveCount(0);
});

test("the large player changes track to the sides", async ({ app }) => {
  await player(app);
  await sweep(app, [280, 250], [80, 250]);
  await sweep(app, [80, 250], [280, 250]);
  await expect.poll(async () => (await asked(app, "skip_next")).length).toBe(1);
  await expect.poll(async () => (await asked(app, "skip_previous")).length).toBe(1);
});

test("from the left edge, back: one step at a time", async ({ app }) => {
  await queue(app);
  await player(app);
  await app.getByRole("button", { name: "Lyrics", exact: true }).last().click();
  await settled(app);
  const edge = () => sweep(app, [6, 300], [180, 300]);
  await edge();
  await settled(app);
  await expect(app.locator(".phone-deck")).toBeVisible();
  await edge();
  await expect(app.locator(".full-player")).toHaveCount(0);
  await expect(app.getByRole("heading", { level: 1 })).toHaveText("Queue");
  await edge();
  await expect(app.getByRole("heading", { level: 1 })).not.toHaveText("Queue");
  // Android's own gesture is only taken while there is somewhere to go back to.
  const listeners = await asked(app, "plugin:app|register_listener");
  expect(listeners.length).toBeGreaterThan(0);
});

test("a sheet is pulled down to close", async ({ app }) => {
  await queue(app);
  await app.locator(".track .icon-button:not(.grip):not(.like)").first().tap();
  const menu = app.locator(".menu:popover-open");
  await expect(menu).toBeVisible();
  await settled(app);
  const box = (await menu.boundingBox())!;
  await sweep(app, [180, box.y + 20], [180, box.y + 200]);
  await expect(menu).toHaveCount(0);
  // It opens again in its place.
  await app.locator(".track .icon-button:not(.grip):not(.like)").first().tap();
  await settled(app);
  expect((await menu.boundingBox())!.y).toBeCloseTo(box.y, 0);
});

test("buttons said by their icon alone have it in the middle", async ({ app }) => {
  await tab(app, 2).click();
  await settled(app);
  const buttons = app.locator(".page-header .button.compact");
  expect(await buttons.count()).toBe(2);
  for (const button of await buttons.all()) {
    const box = (await button.boundingBox())!;
    const icon = (await button.locator(".icon").boundingBox())!;
    expect(icon.x + icon.width / 2).toBeCloseTo(box.x + box.width / 2, 0);
    expect(icon.y + icon.height / 2).toBeCloseTo(box.y + box.height / 2, 0);
  }
});

test("no keyboard shortcut is shown, even held sideways", async ({ app }) => {
  await app.setViewportSize({ width: 860, height: 400 });
  await expect(app.locator(".search-pill")).toBeVisible();
  await expect(app.locator("kbd")).toHaveCount(0);
});
