import { asked, expect, test } from "./app";

test("every page opens from the navigation", async ({ app }) => {
  const sidebar = app.locator(".sidebar");
  for (const name of ["Search", "Library", "Queue", "Home"]) {
    await sidebar.getByRole("button", { name, exact: true }).click();
    await expect(sidebar.getByRole("button", { name, exact: true })).toHaveAttribute(
      "aria-current",
      "page",
    );
  }
  await sidebar.getByRole("button", { name: "Road trip" }).click();
  await expect(app.getByRole("heading", { level: 1, name: "Road trip" })).toBeVisible();
});

test("the player comes up from the bottom, changes tab and leaves", async ({ app }) => {
  await app.locator(".player-bar").getByRole("button", { name: "Open the player" }).first().click();
  const player = app.getByRole("dialog", { name: "Open the player" });
  await expect(player.getByText("A line of the sample")).toBeVisible();
  await player.getByRole("button", { name: "Queue" }).click();
  await player.getByRole("button", { name: /Third song/ }).click();
  expect(await asked(app, "jump")).toEqual([{ index: 2 }]);
  await app.keyboard.press("Escape");
  await expect(player).toHaveCount(0);
});

test("a track's menu adds it to a playlist from its submenu", async ({ app }) => {
  await app.locator(".sidebar").getByRole("button", { name: "Queue", exact: true }).click();
  await app.locator(".track").filter({ hasText: "Third song" }).click({ button: "right" });
  await app.getByRole("button", { name: "Add to a playlist" }).click();
  await app
    .getByRole("group", { name: "Add to a playlist" })
    .getByRole("button", { name: "Road trip" })
    .click();
  const [added] = await asked(app, "add_to_playlist");
  expect(added).toMatchObject({ id: "road", track: { id: "3" } });
});

test("a search asks each service that can be searched", async ({ app }) => {
  await app.locator(".sidebar").getByRole("button", { name: "Search", exact: true }).click();
  await app.getByRole("searchbox").fill("song");
  await expect
    .poll(async () => (await asked(app, "search")).map((a) => a.provider))
    .toEqual(["ytmusic", "deezer"]);
});

test("a setting is saved and kept from one page to the next", async ({ app }) => {
  await app.getByRole("button", { name: "Settings" }).click();
  await app.getByRole("button", { name: "Notifications", exact: true }).click();
  const quiet = app.getByRole("switch", { name: /Do not disturb/ });
  await quiet.click();
  await expect.poll(async () => (await asked(app, "set_settings")).length).toBe(1);
  await app.locator(".sidebar").getByRole("button", { name: "Home", exact: true }).click();
  await app.getByRole("button", { name: "Settings" }).click();
  await app.getByRole("button", { name: "Notifications", exact: true }).click();
  await expect(quiet).toBeChecked();
});

test("a podcast is found, followed and gives its older episodes", async ({ app }) => {
  await app.locator(".sidebar").getByRole("button", { name: "Search", exact: true }).click();
  await app.getByRole("searchbox").fill("show");
  await app
    .getByRole("button", { name: /The Show/ })
    .first()
    .click();
  await expect(app.getByRole("heading", { level: 1, name: "The Show" })).toBeVisible();

  await app.getByRole("button", { name: "Show more" }).click();
  await expect(app.locator(".track")).toHaveCount(3);
  await expect(app.getByRole("button", { name: "Show more" })).toHaveCount(0);
  expect(await asked(app, "podcast_more")).toEqual([{ show: "The Show", next: "older" }]);

  // It was left ten minutes in.
  await expect(app.locator(".track").filter({ hasText: "20 min left" })).toHaveCount(1);

  // The sample one is followed already.
  await app.getByRole("button", { name: "Following" }).click();
  expect(await asked(app, "toggle_podcast")).toEqual([
    { show: { id: "MPSP1", title: "The Show", author: "Ana", image: null } },
  ]);

  await app.locator(".sidebar").getByRole("button", { name: "Library", exact: true }).click();
  await app.getByRole("button", { name: "Podcasts" }).click();
  await expect(app.locator(".grid .tile")).toHaveCount(1);
});

test("one click on the timeline is enough to move", async ({ app }) => {
  const slider = app.locator(".player-bar .timeline input");
  const box = (await slider.boundingBox())!;
  await app.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  const [first, ...others] = await asked(app, "seek");
  expect(others).toEqual([]);
  expect(Math.abs((first!.ms as number) - 92_500)).toBeLessThan(2_000);

  // An iPhone moves the slider after the finger has left, not before.
  await slider.evaluate((input: HTMLInputElement) => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
    input.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, pointerType: "touch" }));
    input.dispatchEvent(new PointerEvent("pointerup", { bubbles: true, pointerType: "touch" }));
    set.call(input, "20000");
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
  });
  expect((await asked(app, "seek")).slice(1)).toEqual([{ ms: 20_000 }]);
  // The position actually played is shown again soon after.
  await expect(slider).toHaveValue("41000");
});

test("the play button keeps its size under the pointer", async ({ app }) => {
  const size = async (within: string) => {
    const play = app.locator(`${within} .transport .play`);
    await app.mouse.move(0, 0);
    const before = await play.evaluate((button) => getComputedStyle(button).width);
    await play.hover();
    return [before, await play.evaluate((button) => getComputedStyle(button).width)];
  };
  expect(await size(".player-bar")).toEqual(["40px", "40px"]);
  await app
    .locator(".player-bar")
    .getByRole("button", { name: "Lyrics", exact: true })
    .first()
    .click();
  expect(await size(".full-left")).toEqual(["58px", "58px"]);
});

test("the members of a playlist show the photo they sent", async ({ app }) => {
  await app.locator(".sidebar").getByRole("button", { name: "Road trip" }).click();
  const member = (name: string) => app.locator(".person-row").filter({ hasText: name });
  const photo = member("Lea").locator(".avatar img");
  await expect(photo).toBeVisible();
  expect(await photo.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0);
  // No photo: the initial. The lines of the tracks follow the same rule.
  await expect(member("You").locator(".avatar")).toHaveText("S");
  await expect(app.locator(".track .author img")).toHaveCount(2);
});

test("an invitation is made and copied in one click", async ({ app }) => {
  await app.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await app.locator(".sidebar").getByRole("button", { name: "Friends", exact: true }).click();
  const add = app.locator("main .add-friend");
  await add.getByRole("button", { name: "Copy the invitation link" }).click();
  await expect(add.getByRole("button", { name: "Copied" })).toBeVisible();
  await expect
    .poll(() => app.evaluate(() => navigator.clipboard.readText()))
    .toBe("mixtape://join/k7f3m9qxw2hd8rtn");
});
