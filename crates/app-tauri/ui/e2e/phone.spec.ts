// The application as a phone runs it. Its styles hang on the user agent, not only on the width
// of the window: without it, none of them is tried.
import type { Page } from "@playwright/test";

import { expect, test } from "./app";

const AGENTS = {
  android:
    "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Mobile Safari/537.36",
  iphone:
    "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148",
};

/** Narrow phones, upright. */
const WIDTHS = [320, 360, 390];
const STATUS_BAR = 40;

async function open(page: Page, width: number) {
  await page.setViewportSize({ width, height: 720 });
  await page.evaluate((size) => {
    document.documentElement.style.setProperty("--native-inset-top", `${size}px`);
  }, STATUS_BAR);
}

const tab = (page: Page, index: number) => page.locator(".bottom-nav .nav-item").nth(index);

/** Entrances move things: wait for them to end. */
const settled = (page: Page) => page.waitForTimeout(700);

/** The system font size of a phone, which its web view applies to every text. */
function enlarge(page: Page) {
  return page.evaluate(() => {
    const elements = [...document.querySelectorAll<HTMLElement>("body *")];
    const sizes = elements.map((element) => parseFloat(getComputedStyle(element).fontSize));
    elements.forEach((element, i) => {
      element.style.fontSize = `${sizes[i]! * 1.25}px`;
    });
  });
}

/** The names of the tabs: how many lines each takes, and which run into the next. */
function labels(page: Page) {
  return page.evaluate(() => {
    const all = [...document.querySelectorAll<HTMLElement>(".bottom-nav .nav-label")];
    const boxes = all.map((label) => label.getBoundingClientRect());
    return {
      wrapped: all.filter(
        (label, i) => boxes[i]!.height > parseFloat(getComputedStyle(label).fontSize) * 2,
      ).length,
      cut: all.filter((label) => label.scrollWidth > label.clientWidth).length,
      overlapping: boxes.filter((box, i) => i > 0 && box.left < boxes[i - 1]!.right - 0.5).length,
    };
  });
}

/** The values over the bands: which run into one another, and which leave their card. */
function values(page: Page) {
  return page.evaluate(() => {
    const card = document.querySelector(".bands")!.getBoundingClientRect();
    const boxes = [...document.querySelectorAll(".bands output")].map((value) =>
      value.getBoundingClientRect(),
    );
    return {
      outside: boxes.filter((box) => box.left < card.left - 1 || box.right > card.right + 1).length,
      overlapping: boxes.filter((box, i) =>
        boxes.some(
          (other, j) =>
            j < i &&
            box.left < other.right - 0.5 &&
            other.left < box.right - 0.5 &&
            box.top < other.bottom &&
            other.top < box.bottom,
        ),
      ).length,
    };
  });
}

async function equalizer(page: Page) {
  await tab(page, 4).click();
  await page.locator(".tabs").getByRole("button", { name: "Playback", exact: true }).click();
  const bands = page.locator(".bands input");
  // The longest values a preset gives.
  for (const [i, gain] of ["6", "5.5", "4.5", "2.5", "0.5", "-10.5"].entries()) {
    await bands.nth(i).fill(gain);
  }
  await page.locator(".bands").scrollIntoViewIfNeeded();
  await settled(page);
}

for (const [phone, userAgent] of Object.entries(AGENTS)) {
  test.describe(phone, () => {
    test.use({ userAgent, hasTouch: true, isMobile: true });

    test("the header leaves each page its room", async ({ app: page }) => {
      await open(page, 360);
      for (let i = 0; i < 5; i++) {
        await tab(page, i).click();
        await settled(page);
        const room = await page.evaluate(() => {
          const header = document.querySelector(".top-row > button")!.getBoundingClientRect();
          // The first of the page that takes some room.
          const content = [...document.querySelectorAll("main > *")]
            .map((element) => element.getBoundingClientRect())
            .find((box) => box.height > 0)!;
          return content.top - header.bottom;
        });
        expect(room, `tab ${i}`).toBeGreaterThanOrEqual(0);
      }
    });

    test("nothing of the browser shows", async ({ app: page }) => {
      await open(page, 360);
      const style = (selector: string, property: string) =>
        page
          .locator(selector)
          .first()
          .evaluate((element, name) => getComputedStyle(element).getPropertyValue(name), property);
      // No blue box over what is tapped, and no selection of the labels.
      expect(await style(".top-row > button", "-webkit-tap-highlight-color")).toBe(
        "rgba(0, 0, 0, 0)",
      );
      expect(await style("main h1", "user-select")).toBe("none");
      // A tap leaves no hover behind it.
      const chip = page.locator(".bottom-nav .nav-item").nth(1);
      await chip.tap();
      await settled(page);
      expect(await style(".bottom-nav .nav-item[aria-current]", "background-color")).toBe(
        "rgba(0, 0, 0, 0)",
      );
      // What is typed can still be selected.
      expect(await style("input", "user-select")).toBe("text");
    });

    for (const width of WIDTHS) {
      test(`the tabs and the equalizer fit ${width} pixels`, async ({ app: page }) => {
        await open(page, width);
        await settled(page);
        expect(await labels(page)).toEqual({ wrapped: 0, cut: 0, overlapping: 0 });
        await equalizer(page);
        expect(await values(page)).toEqual({ outside: 0, overlapping: 0 });
      });

      test(`and with a larger system font, at ${width}`, async ({ app: page }) => {
        await open(page, width);
        await equalizer(page);
        await enlarge(page);
        // On the narrowest, a name may be cut short: it never wraps nor covers another.
        expect(await labels(page)).toMatchObject({ wrapped: 0, overlapping: 0 });
        expect(await values(page)).toEqual({ outside: 0, overlapping: 0 });
      });
    }
  });
}

test.describe("under a finger", () => {
  test.use({ userAgent: AGENTS.android, hasTouch: true, isMobile: true });

  test("a band of the equalizer is dragged, and the page stays", async ({ app: page }) => {
    await open(page, 360);
    await equalizer(page);
    const band = page.locator(".bands input").nth(7);
    const box = (await band.boundingBox())!;
    const x = box.x + box.width / 2;
    const top = () => page.locator("main").evaluate((main) => main.scrollTop);
    const before = { value: Number(await band.inputValue()), top: await top() };
    const finger = await page.context().newCDPSession(page);
    const at = (type: "touchStart" | "touchMove" | "touchEnd", y?: number) =>
      finger.send("Input.dispatchTouchEvent", {
        type,
        touchPoints: y === undefined ? [] : [{ x, y }],
      });
    await at("touchStart", box.y + box.height / 2);
    for (let step = 1; step <= 6; step++) await at("touchMove", box.y + box.height / 2 - step * 10);
    await at("touchEnd");
    await expect.poll(async () => Number(await band.inputValue())).toBeGreaterThan(before.value);
    expect(await top()).toBe(before.top);
  });
});
