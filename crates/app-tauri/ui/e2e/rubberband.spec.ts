// The elastic end of a page on an Android phone, driven by real touch events.
import type { Page } from "@playwright/test";

import { expect, test } from "./app";

test.use({
  userAgent:
    "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Mobile Safari/537.36",
  viewport: { width: 360, height: 640 },
  hasTouch: true,
  isMobile: true,
});

/** How far the content of the page is moved from its place, down when positive. */
const pulled = (page: Page) =>
  page.locator("main").evaluate((main) => {
    const moves = [...main.children].map((child) =>
      parseFloat((child as HTMLElement).style.translate.split(" ")[1] ?? "0"),
    );
    return moves.reduce((most, move) => (Math.abs(move) > Math.abs(most) ? move : most), 0);
  });

const top = (page: Page) => page.locator("main").evaluate((main) => main.scrollTop);

async function finger(page: Page) {
  const session = await page.context().newCDPSession(page);
  const at = (type: "touchStart" | "touchMove" | "touchEnd", y?: number) =>
    session.send("Input.dispatchTouchEvent", {
      type,
      touchPoints: y === undefined ? [] : [{ x: 180, y }],
    });
  return { session, at };
}

test("pulled past its top, the page follows the finger then springs back", async ({ app }) => {
  const { at } = await finger(app);
  await at("touchStart", 250);
  for (let y = 270; y <= 450; y += 20) await at("touchMove", y);
  // It follows, less than the finger went, and never beyond its reach.
  await expect.poll(() => pulled(app)).toBeGreaterThan(30);
  expect(await pulled(app)).toBeLessThanOrEqual(96);
  await at("touchEnd");
  await expect.poll(() => pulled(app)).toBe(0);
  expect(await top(app)).toBe(0);
});

test("a swipe in the middle only scrolls, one that runs into the end bounces", async ({ app }) => {
  // The furthest the content was moved, caught as it happens.
  await app.evaluate(() => {
    const seen = window as unknown as { __MOVES__: number[] };
    seen.__MOVES__ = [];
    new MutationObserver((changes) => {
      for (const { target } of changes) {
        const move = (target as HTMLElement).style.translate.split(" ")[1];
        if (move) seen.__MOVES__.push(parseFloat(move));
      }
    }).observe(document.body, { subtree: true, attributeFilter: ["style"] });
  });
  const moves = () => app.evaluate(() => (window as unknown as { __MOVES__: number[] }).__MOVES__);
  const { at } = await finger(app);
  // Up the screen in a few moves: the faster they are, the harder the content is thrown.
  const swipe = async (distance: number, wait: number) => {
    await at("touchStart", 450);
    for (let step = 1; step <= 5; step++) {
      await at("touchMove", 450 + (distance * step) / 5);
      await app.waitForTimeout(wait);
    }
    await at("touchEnd");
  };

  await swipe(-80, 40);
  await expect.poll(() => top(app)).toBeGreaterThan(20);
  expect(await moves()).toEqual([]);

  const bottom = await app
    .locator("main")
    .evaluate((main) => main.scrollHeight - main.clientHeight);
  // A thrown page goes on by itself after the finger has left. The test browser does not do it,
  // so it is played here frame by frame, right after a short swipe.
  await app.locator("main").evaluate((main, y) => {
    main.scrollTop = y;
  }, bottom - 300);
  await swipe(-60, 20);
  await app.locator("main").evaluate(
    (main) =>
      new Promise<void>((done) => {
        const glide = () => {
          main.scrollTop += 24;
          if (main.scrollTop < main.scrollHeight - main.clientHeight) requestAnimationFrame(glide);
          else done();
        };
        requestAnimationFrame(glide);
      }),
  );
  await expect.poll(() => top(app)).toBe(bottom);
  await expect.poll(async () => Math.min(0, ...(await moves()))).toBeLessThan(-8);
  await expect.poll(() => pulled(app)).toBe(0);
  expect(await top(app)).toBe(bottom);
});
